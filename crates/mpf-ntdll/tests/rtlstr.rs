//! Integration tests for `mpf_ntdll::rtlstr`.
//!
//! The `test_*` functions are one per Wine case in `dlls/ntdll/tests/rtlstr.c`,
//! named after that case, except the IPv4 and IPv6 cases, which are in
//! `dlls/ntdll/tests/rtl.c`. The `ours_*` functions cover behaviour that Wine's
//! test does not check. They are not from Wine.
//!
//! # Skipped Wine cases
//!
//! - `RtlUpcaseUnicodeChar`, `RtlUpcaseUnicodeString`, `RtlDowncaseUnicodeString`:
//!   these read the OS locale case tables. The port folds ASCII only.
//! - The upcase column of `RtlCompareUnicodeString`: same reason.
//! - `RtlUnicodeStringToAnsiString`: needs the OS codepage tables.
//! - NULL source, result, buffer and size pointers, including the `ip`, `port`
//!   and `size` arguments of the IPv functions, invalid addresses, and odd
//!   UTF-16 source byte counts for `Rtl*UTF8*N` cannot be represented with safe
//!   slices and references.
//! - `broken()` alternatives for Windows XP and 2003, such as a non-NUL
//!   `buffer[45]` in `test_RtlIpv6AddressToString`; the port asserts the table's
//!   primary result.
//! - `win_broken_6` `broken()` alternatives for Windows XP/Vista and
//!   `win_extra_zero` alternatives on releases before Windows 11 in the IPv6
//!   parse tables; the port asserts the primary table rows.
//! - Unchanged terminator sentinels and partial IPv6 addresses Wine checks on
//!   failed non-Ex parses; safe Rust returns only `Err`, without output pointers.
//! - Partial or unchanged outputs Wine checks after failed IPv4/IPv6 Ex parses;
//!   safe Rust returns only `Err`, without output pointers.
//! - `RtlFormatMessage`: takes varargs and allocates on the process heap.
//! - `IsTextUnicode` `false_positive` case and its 0x70 flags check: Wine marks
//!   both `todo_wine`.
//!
//! # Deviations from Wine
//!
//! - `rtl_integer_to_unicode_string` with an exact fit (digits == capacity)
//!   returns `BufferOverflow`. Wine's table expects success, but its code
//!   overflows there (`broken_len`). The test asserts the overflow.
//! - `rtl_find_char_in_unicode_string` returns `Err(NotFound)` without a
//!   position. Wine sets `pos` to 0.
//! - Case-insensitive `rtl_hash_unicode_string` and
//!   `rtl_prefix_unicode_string` use the port's ASCII and Latin-1 subset upcase
//!   map, not Wine's full locale table.

use std::net::{Ipv4Addr, Ipv6Addr};

use mpf_ntdll::rtlstr::{
    rtl_append_asciiz_to_string, rtl_append_string_to_string, rtl_append_unicode_string_to_string,
    rtl_append_unicode_to_string, rtl_char_to_integer, rtl_compare_string,
    rtl_compare_unicode_string, rtl_compare_unicode_strings, rtl_copy_string,
    rtl_copy_unicode_string, rtl_create_unicode_string, rtl_duplicate_unicode_string,
    rtl_equal_computer_name, rtl_equal_domain_name, rtl_equal_string, rtl_erase_unicode_string,
    rtl_find_char_in_unicode_string, rtl_free_ansi_string, rtl_free_oem_string,
    rtl_free_unicode_string, rtl_guid_from_string, rtl_hash_unicode_string, rtl_init_ansi_string,
    rtl_init_ansi_string_ex, rtl_init_string, rtl_init_unicode_string, rtl_init_unicode_string_ex,
    rtl_integer_to_char, rtl_integer_to_unicode_string, rtl_ipv4_address_to_string_a,
    rtl_ipv4_address_to_string_ex, rtl_ipv4_address_to_string_ex_a, rtl_ipv4_address_to_string_w,
    rtl_ipv4_string_to_address, rtl_ipv4_string_to_address_a, rtl_ipv4_string_to_address_ex,
    rtl_ipv4_string_to_address_ex_a, rtl_ipv6_address_to_string_a, rtl_ipv6_address_to_string_ex,
    rtl_ipv6_address_to_string_ex_a, rtl_ipv6_address_to_string_w, rtl_ipv6_string_to_address,
    rtl_ipv6_string_to_address_a, rtl_ipv6_string_to_address_ex, rtl_ipv6_string_to_address_ex_a,
    rtl_is_text_unicode, rtl_prefix_string, rtl_prefix_unicode_string, rtl_string_from_guid,
    rtl_unicode_string_to_integer, rtl_upper_char, rtl_upper_string, AddressParseError, AnsiString,
    Guid, RtlHashAlgorithm, RtlHashCaseSensitivity, RtlResult, RtlStrError,
    RtlUnicodeCaseSensitivity, UnicodeString, IS_TEXT_UNICODE_CONTROLS, IS_TEXT_UNICODE_ODD_LENGTH,
    IS_TEXT_UNICODE_REVERSE_CONTROLS, IS_TEXT_UNICODE_REVERSE_MASK, IS_TEXT_UNICODE_UNICODE_MASK,
};

/// Expected result of a call. `None` means `Ok`.
type Status = Option<RtlStrError>;

/// `(length, maximum_length, buffer size, text)`. The buffer is `text` padded
/// with zero bytes to the size. A `None` text is a NULL buffer.
type Fields = (u16, u16, usize, Option<&'static str>);

type IntRow = (u32, u16, &'static str);
type IntTailRow = (u32, u32, u16, u16, &'static str, Status);
type IntGroup = (u32, u16, &'static [IntRow]);
type StrToIntRow = (&'static str, i32);
type StrToIntGroup = (u32, &'static [StrToIntRow]);
type FindCharRow = (i32, Option<&'static str>, Option<&'static str>, u16, Status);
type AsciizRow = (Fields, Option<&'static str>, Fields, Status);
type AppendStringRow = (Fields, Fields, Fields, Status);
type AppendUnicodeRow = (Fields, Option<&'static str>, Fields, Status);
type AppendUstrRow = (Fields, Fields, Fields, Status);
type DupRow = (i32, Fields, Fields, Status);
type HashRow = (&'static str, RtlHashCaseSensitivity, u32);

const SUCCESS: Status = None;
const INVALID: Status = Some(RtlStrError::InvalidParameter);
const NOT_FOUND: Status = Some(RtlStrError::NotFound);
const BUFFER_TOO_SMALL: Status = Some(RtlStrError::BufferTooSmall);
const BUFFER_OVERFLOW: Status = Some(RtlStrError::BufferOverflow);

const HASH_ROWS: &[HashRow] = &[
    ("T", RtlHashCaseSensitivity::CaseSensitive, 0x0000_0054),
    ("Test", RtlHashCaseSensitivity::CaseSensitive, 0x766b_b952),
    ("TeSt", RtlHashCaseSensitivity::CaseSensitive, 0x764b_b172),
    ("test", RtlHashCaseSensitivity::CaseSensitive, 0x4745_d132),
    ("test", RtlHashCaseSensitivity::CaseInsensitive, 0x6689_c132),
    ("TEST", RtlHashCaseSensitivity::CaseInsensitive, 0x6689_c132),
    ("TEST", RtlHashCaseSensitivity::CaseSensitive, 0x6689_c132),
    (
        "t\u{e9}st",
        RtlHashCaseSensitivity::CaseSensitive,
        0x8845_cfb6,
    ),
    (
        "t\u{e9}st",
        RtlHashCaseSensitivity::CaseInsensitive,
        0xa789_bfb6,
    ),
    (
        "T\u{c9}ST",
        RtlHashCaseSensitivity::CaseInsensitive,
        0xa789_bfb6,
    ),
    (
        "T\u{c9}ST",
        RtlHashCaseSensitivity::CaseSensitive,
        0xa789_bfb6,
    ),
    ("abcdef", RtlHashCaseSensitivity::CaseSensitive, 0x9713_18c3),
];

const WILD_ANSI: &[u8] = b"Some Wild String\0";
const ALPHA: &str = "abcdefghijklmnopqrstuvwxyz";
const MIRROR: &str = "abcdefghijklmmlkjihgfedcba";
const ABCD: &str = "abcdabcdabcdabcdabcdabcd";
const TEXT: &str = "This is a string";
const DASHES: &str = "--------------------";
const SZ_GUID: &str = "{01020304-0506-0708-090A-0B0C0D0E0F0A}";
const GUID_VALUE: Guid = Guid {
    data1: 0x0102_0304,
    data2: 0x0506,
    data3: 0x0708,
    data4: [0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x0A],
};

/// Width of the output buffer in Wine's integer conversion tests.
const STRI_BUFFER_LENGTH: usize = 35;

#[rustfmt::skip]
const ASCIIZ_ROWS: &[AsciizRow] = &[
    ((5, 12, 15, Some("TestS01234abcde")), Some("tring"), (10, 12, 15, Some("TestStringabcde")), SUCCESS),
    ((5, 11, 15, Some("TestS01234abcde")), Some("tring"), (10, 11, 15, Some("TestStringabcde")), SUCCESS),
    ((5, 10, 15, Some("TestS01234abcde")), Some("tring"), (10, 10, 15, Some("TestStringabcde")), SUCCESS),
    ((5, 9, 15, Some("TestS01234abcde")), Some("tring"), (5, 9, 15, Some("TestS01234abcde")), BUFFER_TOO_SMALL),
    ((5, 0, 15, Some("TestS01234abcde")), Some("tring"), (5, 0, 15, Some("TestS01234abcde")), BUFFER_TOO_SMALL),
    ((5, 14, 15, Some("TestS01234abcde")), Some("tring"), (10, 14, 15, Some("TestStringabcde")), SUCCESS),
    ((5, 14, 15, Some("TestS01234abcde")), None, (5, 14, 15, Some("TestS01234abcde")), SUCCESS),
    ((5, 14, 15, None), None, (5, 14, 15, None), SUCCESS),
    ((5, 12, 15, Some("Tst\0S01234abcde")), Some("tr\0i"), (7, 12, 15, Some("Tst\0Str234abcde")), SUCCESS),
];

#[rustfmt::skip]
const APPEND_STRING_ROWS: &[AppendStringRow] = &[
    ((5, 12, 15, Some("TestS01234abcde")), (5, 5, 7, Some("tringZY")), (10, 12, 15, Some("TestStringabcde")), SUCCESS),
    ((5, 11, 15, Some("TestS01234abcde")), (5, 5, 7, Some("tringZY")), (10, 11, 15, Some("TestStringabcde")), SUCCESS),
    ((5, 10, 15, Some("TestS01234abcde")), (5, 5, 7, Some("tringZY")), (10, 10, 15, Some("TestStringabcde")), SUCCESS),
    ((5, 9, 15, Some("TestS01234abcde")), (5, 5, 7, Some("tringZY")), (5, 9, 15, Some("TestS01234abcde")), BUFFER_TOO_SMALL),
    ((5, 0, 15, Some("TestS01234abcde")), (0, 0, 7, Some("tringZY")), (5, 0, 15, Some("TestS01234abcde")), SUCCESS),
    ((5, 14, 15, Some("TestS01234abcde")), (0, 0, 7, Some("tringZY")), (5, 14, 15, Some("TestS01234abcde")), SUCCESS),
    ((5, 14, 15, Some("TestS01234abcde")), (0, 0, 7, None), (5, 14, 15, Some("TestS01234abcde")), SUCCESS),
    ((5, 14, 15, None), (0, 0, 7, None), (5, 14, 15, None), SUCCESS),
    ((5, 12, 15, Some("Tst\0S01234abcde")), (4, 4, 7, Some("tr\0iZY")), (9, 12, 15, Some("Tst\0Str\0i4abcde")), SUCCESS),
];

#[rustfmt::skip]
const APPEND_UNICODE_ROWS: &[AppendUnicodeRow] = &[
    ((4, 12, 14, Some("Fake0123abcdef")), Some("Ustr\0"), (8, 12, 14, Some("FakeUstr\0\0cdef")), SUCCESS),
    ((4, 11, 14, Some("Fake0123abcdef")), Some("Ustr\0"), (8, 11, 14, Some("FakeUstr\0\0cdef")), SUCCESS),
    ((4, 10, 14, Some("Fake0123abcdef")), Some("Ustr\0"), (8, 10, 14, Some("FakeUstr\0\0cdef")), SUCCESS),
    ((4, 8, 14, Some("Fake0123abcdef")), Some("Ustr\0"), (8, 8, 14, Some("FakeUstrabcdef")), SUCCESS),
    ((4, 7, 14, Some("Fake0123abcdef")), Some("Ustr\0"), (4, 7, 14, Some("Fake0123abcdef")), BUFFER_TOO_SMALL),
    ((4, 0, 14, Some("Fake0123abcdef")), Some("Ustr\0"), (4, 0, 14, Some("Fake0123abcdef")), BUFFER_TOO_SMALL),
    ((4, 14, 14, Some("Fake0123abcdef")), Some("Ustr\0"), (8, 14, 14, Some("FakeUstr\0\0cdef")), SUCCESS),
    ((4, 14, 14, Some("Fake0123abcdef")), None, (4, 14, 14, Some("Fake0123abcdef")), SUCCESS),
    ((4, 14, 14, None), None, (4, 14, 14, None), SUCCESS),
    ((4, 14, 14, Some("Fake0123abcdef")), Some("U\0stri\0"), (10, 14, 14, Some("FakeU\0stri\0\0ef")), SUCCESS),
    ((6, 14, 16, Some("Te\0\0stabcdefghij")), Some("St\0\0ri"), (8, 14, 16, Some("Te\0\0stSt\0\0efghij")), SUCCESS),
];

#[rustfmt::skip]
const APPEND_USTR_ROWS: &[AppendUstrRow] = &[
    ((4, 12, 14, Some("Fake0123abcdef")), (4, 6, 8, Some("UstrZYXW")), (8, 12, 14, Some("FakeUstr\0\0cdef")), SUCCESS),
    ((4, 11, 14, Some("Fake0123abcdef")), (4, 6, 8, Some("UstrZYXW")), (8, 11, 14, Some("FakeUstr\0\0cdef")), SUCCESS),
    ((4, 10, 14, Some("Fake0123abcdef")), (4, 6, 8, Some("UstrZYXW")), (8, 10, 14, Some("FakeUstr\0\0cdef")), SUCCESS),
    ((4, 8, 14, Some("Fake0123abcdef")), (4, 6, 8, Some("UstrZYXW")), (8, 8, 14, Some("FakeUstrabcdef")), SUCCESS),
    ((4, 7, 14, Some("Fake0123abcdef")), (4, 6, 8, Some("UstrZYXW")), (4, 7, 14, Some("Fake0123abcdef")), BUFFER_TOO_SMALL),
    ((4, 0, 14, Some("Fake0123abcdef")), (0, 0, 8, Some("UstrZYXW")), (4, 0, 14, Some("Fake0123abcdef")), SUCCESS),
    ((4, 14, 14, Some("Fake0123abcdef")), (0, 0, 8, Some("UstrZYXW")), (4, 14, 14, Some("Fake0123abcdef")), SUCCESS),
    ((4, 14, 14, Some("Fake0123abcdef")), (0, 0, 8, None), (4, 14, 14, Some("Fake0123abcdef")), SUCCESS),
    ((4, 14, 14, None), (0, 0, 8, None), (4, 14, 14, None), SUCCESS),
    ((6, 14, 16, Some("Te\0\0stabcdefghij")), (6, 8, 8, Some("St\0\0riZY")), (12, 14, 16, Some("Te\0\0stSt\0\0ri\0\0ij")), SUCCESS),
];

/// Duplicate rows for `add_nul` values 0 and 1, which have the same shape.
fn plain_empty_rows(add: i32) -> [DupRow; 8] {
    [
        (add, (0, 2, 2, Some("")), (0, 0, 0, None), SUCCESS),
        (add, (0, 0, 0, Some("")), (0, 0, 0, None), SUCCESS),
        (add, (0, 2, 2, Some("")), (0, 0, 0, None), SUCCESS),
        (add, (0, 0, 0, Some("")), (0, 0, 0, None), SUCCESS),
        (add, (0, 2, 2, None), (40, 42, 42, Some(DASHES)), INVALID),
        (add, (0, 0, 0, None), (0, 0, 0, None), SUCCESS),
        (add, (0, 2, 2, None), (40, 42, 0, None), INVALID),
        (add, (0, 0, 0, None), (0, 0, 0, None), SUCCESS),
    ]
}

#[rustfmt::skip]
const DUP_FIXED: &[DupRow] = &[
    (0, (32, 34, 34, Some(TEXT)), (32, 32, 32, Some(TEXT)), SUCCESS),
    (0, (32, 32, 32, Some(TEXT)), (32, 32, 32, Some(TEXT)), SUCCESS),
    (0, (32, 30, 34, Some(TEXT)), (40, 42, 42, Some(DASHES)), INVALID),
    (0, (32, 34, 34, Some(TEXT)), (32, 32, 32, Some(TEXT)), SUCCESS),
    (0, (32, 32, 32, Some(TEXT)), (32, 32, 32, Some(TEXT)), SUCCESS),
    (0, (32, 30, 34, Some(TEXT)), (40, 42, 0, None), INVALID),
    (1, (32, 34, 34, Some(TEXT)), (32, 34, 34, Some(TEXT)), SUCCESS),
    (1, (32, 32, 32, Some(TEXT)), (32, 34, 34, Some(TEXT)), SUCCESS),
    (1, (32, 30, 34, Some(TEXT)), (40, 42, 42, Some(DASHES)), INVALID),
    (1, (32, 34, 34, Some(TEXT)), (32, 34, 34, Some(TEXT)), SUCCESS),
    (1, (32, 32, 32, Some(TEXT)), (32, 34, 34, Some(TEXT)), SUCCESS),
    (1, (32, 30, 34, Some(TEXT)), (40, 42, 0, None), INVALID),
    (2, (32, 34, 34, Some(TEXT)), (40, 42, 42, Some(DASHES)), INVALID),
    (2, (32, 32, 32, Some(TEXT)), (40, 42, 42, Some(DASHES)), INVALID),
    (2, (32, 30, 34, Some(TEXT)), (40, 42, 42, Some(DASHES)), INVALID),
    (2, (32, 34, 34, Some(TEXT)), (40, 42, 0, None), INVALID),
    (2, (32, 32, 32, Some(TEXT)), (40, 42, 0, None), INVALID),
    (2, (32, 30, 34, Some(TEXT)), (40, 42, 0, None), INVALID),
    (3, (32, 34, 34, Some(TEXT)), (32, 34, 34, Some(TEXT)), SUCCESS),
    (3, (32, 32, 32, Some(TEXT)), (32, 34, 34, Some(TEXT)), SUCCESS),
    (3, (32, 30, 32, Some(TEXT)), (40, 42, 42, Some(DASHES)), INVALID),
    (3, (32, 34, 34, Some(TEXT)), (32, 34, 34, Some(TEXT)), SUCCESS),
    (3, (32, 32, 32, Some(TEXT)), (32, 34, 34, Some(TEXT)), SUCCESS),
    (3, (32, 30, 32, Some(TEXT)), (40, 42, 0, None), INVALID),
    (2, (0, 2, 2, Some("")), (40, 42, 42, Some(DASHES)), INVALID),
    (2, (0, 0, 0, Some("")), (40, 42, 42, Some(DASHES)), INVALID),
    (2, (0, 2, 2, Some("")), (40, 42, 0, None), INVALID),
    (2, (0, 0, 0, Some("")), (40, 42, 0, None), INVALID),
    (2, (0, 2, 2, None), (40, 42, 42, Some(DASHES)), INVALID),
    (2, (0, 0, 0, None), (40, 42, 42, Some(DASHES)), INVALID),
    (2, (0, 2, 2, None), (40, 42, 0, None), INVALID),
    (2, (0, 0, 0, None), (40, 42, 0, None), INVALID),
    (3, (0, 2, 2, Some("")), (0, 2, 2, Some("")), SUCCESS),
    (3, (0, 0, 0, Some("")), (0, 2, 2, Some("")), SUCCESS),
    (3, (0, 2, 2, Some("")), (0, 2, 2, Some("")), SUCCESS),
    (3, (0, 0, 0, Some("")), (0, 2, 2, Some("")), SUCCESS),
    (3, (0, 2, 2, None), (40, 42, 42, Some(DASHES)), INVALID),
    (3, (0, 0, 0, None), (0, 2, 2, Some("")), SUCCESS),
    (3, (0, 2, 2, None), (40, 42, 0, None), INVALID),
    (3, (0, 0, 0, None), (0, 2, 2, Some("")), SUCCESS),
];

const DECIMAL: &[IntRow] = &[
    (0x8000_0000, 10, "2147483648\0"),
    (2_147_483_649, 10, "2147483649\0"),
    (4_294_967_294, 10, "4294967294\0"),
    (u32::MAX, 10, "4294967295\0"),
    (0, 1, "0\0"),
    (1, 1, "1\0"),
    (12, 2, "12\0"),
    (123, 3, "123\0"),
    (1234, 4, "1234\0"),
    (12345, 5, "12345\0"),
    (123456, 6, "123456\0"),
    (1234567, 7, "1234567\0"),
    (12345678, 8, "12345678\0"),
    (123456789, 9, "123456789\0"),
    (2147483646, 10, "2147483646\0"),
    (2147483647, 10, "2147483647\0"),
    (2147483648, 10, "2147483648\0"),
    (2147483649, 10, "2147483649\0"),
    (4294967294, 10, "4294967294\0"),
    (4294967295, 10, "4294967295\0"),
];

#[rustfmt::skip]
const BINARY: &[IntRow] = &[
    (0x8000_0000, 32, "10000000000000000000000000000000\0"),
    (2_147_483_649, 32, "10000000000000000000000000000001\0"),
    (4_294_967_294, 32, "11111111111111111111111111111110\0"),
    (u32::MAX, 32, "11111111111111111111111111111111\0"),
    (0, 1, "0\0"),
    (1, 1, "1\0"),
    (10, 4, "1010\0"),
    (100, 7, "1100100\0"),
    (1000, 10, "1111101000\0"),
    (10000, 14, "10011100010000\0"),
    (32767, 15, "111111111111111\0"),
    (65536, 17, "10000000000000000\0"),
    (100000, 17, "11000011010100000\0"),
    (1000000, 20, "11110100001001000000\0"),
    (10000000, 24, "100110001001011010000000\0"),
    (100000000, 27, "101111101011110000100000000\0"),
    (1000000000, 30, "111011100110101100101000000000\0"),
    (1073741823, 30, "111111111111111111111111111111\0"),
    (2147483646, 31, "1111111111111111111111111111110\0"),
    (2147483647, 31, "1111111111111111111111111111111\0"),
    (2147483648, 32, "10000000000000000000000000000000\0"),
    (2147483649, 32, "10000000000000000000000000000001\0"),
    (4294967294, 32, "11111111111111111111111111111110\0"),
    (4294967295, 32, "11111111111111111111111111111111\0"),
];

#[rustfmt::skip]
const OCTAL: &[IntRow] = &[
    (0x8000_0000, 11, "20000000000\0"),
    (2_147_483_649, 11, "20000000001\0"),
    (4_294_967_294, 11, "37777777776\0"),
    (u32::MAX, 11, "37777777777\0"),
    (0, 1, "0\0"),
    (1, 1, "1\0"),
    (2147483646, 11, "17777777776\0"),
    (2147483647, 11, "17777777777\0"),
    (2147483648, 11, "20000000000\0"),
    (2147483649, 11, "20000000001\0"),
    (4294967294, 11, "37777777776\0"),
    (4294967295, 11, "37777777777\0"),
];

#[rustfmt::skip]
const HEX: &[IntRow] = &[
    (0x8000_0000, 8, "80000000\0"),
    (2_147_483_649, 8, "80000001\0"),
    (4_294_967_294, 8, "FFFFFFFE\0"),
    (u32::MAX, 8, "FFFFFFFF\0"),
    (0, 1, "0\0"),
    (1, 1, "1\0"),
    (2147483646, 8, "7FFFFFFE\0"),
    (2147483647, 8, "7FFFFFFF\0"),
    (2147483648, 8, "80000000\0"),
    (2147483649, 8, "80000001\0"),
    (4294967294, 8, "FFFFFFFE\0"),
    (4294967295, 8, "FFFFFFFF\0"),
];

const INT_GROUPS: &[IntGroup] = &[
    (0, 11, DECIMAL),
    (10, 11, DECIMAL),
    (2, 33, BINARY),
    (8, 12, OCTAL),
    (16, 9, HEX),
];

#[rustfmt::skip]
const INT_TAIL: &[IntTailRow] = &[
    (2, 65536, 17, 18, "10000000000000000\0", SUCCESS),
    (2, 65536, 17, 17, "10000000000000000", SUCCESS),
    (2, 131072, 18, 19, "100000000000000000\0", SUCCESS),
    (2, 131072, 18, 18, "100000000000000000", SUCCESS),
    (16, 0xffff_ffff, 8, 9, "FFFFFFFF\0", SUCCESS),
    (16, 0xffff_ffff, 8, 8, "FFFFFFFF", SUCCESS),
    (16, 0xffff_ffff, 8, 7, "", BUFFER_OVERFLOW),
    (16, 0xa, 1, 2, "A\0", SUCCESS),
    (16, 0xa, 1, 1, "A", SUCCESS),
    (16, 0, 1, 0, "", BUFFER_OVERFLOW),
    (20, 0xdead_beef, 0, 9, "", INVALID),
    (u32::MAX - 7, 0o7654321, 0, 12, "", INVALID),
];

#[rustfmt::skip]
const BASE0_STR_TO_INT: &[StrToIntRow] = &[
    ("1011101100", 1_011_101_100),
    ("1234567", 1_234_567),
    ("-214", -214),
    ("+214", 214),
    ("--214", 0),
    ("-+214", 0),
    ("++214", 0),
    ("+-214", 0),
    ("\x01\x02\x03\x0411", 11),
    ("\x05\x06\x07\x0812", 12),
    ("\x09\x0A\x0B\x0C13", 13),
    ("\x0D\x0E\x0F\x1014", 14),
    ("\x11\x12\x13\x1415", 15),
    ("\x15\x16\x17\x1816", 16),
    ("\x19\x1A\x1B\x1C17", 17),
    ("\x1D\x1E\x1F\x2018", 18),
    (" \n \r \t214", 214),
    (" \n \r \t+214", 214),
    (" \n \r \t-214", -214),
    ("+214 0", 214),
    (" 214.01", 214),
    (" 214,01", 214),
    ("f81", 0),
    ("0x12345", 0x12345),
    ("00x12345", 0),
    ("0xx12345", 0),
    ("1x34", 1),
    ("-9999999999", -1_410_065_407),
    ("-2147483649", i32::MAX),
    ("-2147483648", i32::MIN),
    ("-2147483647", -2_147_483_647),
    ("-1", -1),
    ("0", 0),
    ("1", 1),
    ("2147483646", 2_147_483_646),
    ("2147483647", i32::MAX),
    ("2147483648", i32::MIN),
    ("2147483649", -2_147_483_647),
    ("4294967294", -2),
    ("4294967295", -1),
    ("4294967296", 0),
    ("9999999999", 1_410_065_407),
    ("056789", 56_789),
    ("b1011101100", 0),
    ("-b1011101100", 0),
    ("b10123456789", 0),
    ("0b1011101100", 748),
    ("-0b1011101100", -748),
    ("0b10123456789", 5),
    ("-0b10123456789", -5),
    ("0b1", 1),
    ("0b2", 0),
    ("0b", 0),
    ("o1234567", 0),
    ("-o1234567", 0),
    ("o56789", 0),
    ("0o1234567", 0o1234567),
    ("-0o1234567", -0o1234567),
    ("0o56789", 0o567),
    ("-0o56789", -0o567),
    ("0o7", 7),
    ("0o8", 0),
    ("0o", 0),
    ("0d1011101100", 0),
    ("x89abcdef", 0),
    ("xFEDCBA00", 0),
    ("-xFEDCBA00", 0),
    ("0x89abcdef", 0x89AB_CDEF_u32.cast_signed()),
    ("0xFEDCBA00", 0xFEDC_BA00_u32.cast_signed()),
    ("-0xFEDCBA00", 19_088_896),
    ("0xabcdefgh", 0xABCDEF),
    ("0xABCDEFGH", 0xABCDEF),
    ("0xF", 15),
    ("0xG", 0),
    ("0x", 0),
    ("", 0),
];

#[rustfmt::skip]
const BASE2_STR_TO_INT: &[StrToIntRow] = &[
    ("1011101100", 748),
    ("-1011101100", -748),
    ("2", 0),
    ("0b1011101100", 0),
    ("0o1011101100", 0),
    ("0d1011101100", 0),
    ("0x1011101100", 0),
    ("", 0),
];

#[rustfmt::skip]
const BASE8_STR_TO_INT: &[StrToIntRow] = &[
    ("1011101100", 136_610_368),
    ("-1011101100", -136_610_368),
    ("8", 0),
    ("0b1011101100", 0),
    ("0o1011101100", 0),
    ("0d1011101100", 0),
    ("0x1011101100", 0),
    ("", 0),
];

#[rustfmt::skip]
const BASE10_STR_TO_INT: &[StrToIntRow] = &[
    ("1011101100", 1_011_101_100),
    ("-1011101100", -1_011_101_100),
    ("0b1011101100", 0),
    ("0o1011101100", 0),
    ("0d1011101100", 0),
    ("0x1011101100", 0),
    ("o12345", 0),
    ("", 0),
];

#[rustfmt::skip]
const BASE16_STR_TO_INT: &[StrToIntRow] = &[
    ("1011101100", 286_265_600),
    ("-1011101100", -286_265_600),
    ("G", 0),
    ("g", 0),
    ("0b1011101100", 286_265_600),
    ("0o1011101100", 0),
    ("0d1011101100", 286_265_600),
    ("0x1011101100", 0),
    ("", 0),
];

const STR_TO_INT_GROUPS: &[StrToIntGroup] = &[
    (0, BASE0_STR_TO_INT),
    (2, BASE2_STR_TO_INT),
    (8, BASE8_STR_TO_INT),
    (10, BASE10_STR_TO_INT),
    (16, BASE16_STR_TO_INT),
];

#[rustfmt::skip]
const FIND_ROWS: &[FindCharRow] = &[
    (0, Some("Some Wild String"), Some("S"), 2, SUCCESS),
    (0, Some("This is a String"), Some("String"), 6, SUCCESS),
    (1, Some("This is a String"), Some("String"), 30, SUCCESS),
    (2, Some("This is a String"), Some("String"), 2, SUCCESS),
    (3, Some("This is a String"), Some("String"), 18, SUCCESS),
    (0, Some("This is a String"), Some("Wild"), 6, SUCCESS),
    (1, Some("This is a String"), Some("Wild"), 26, SUCCESS),
    (2, Some("This is a String"), Some("Wild"), 2, SUCCESS),
    (3, Some("This is a String"), Some("Wild"), 30, SUCCESS),
    (0, Some(ALPHA), Some(""), 0, NOT_FOUND),
    (0, Some(ALPHA), Some("123"), 0, NOT_FOUND),
    (0, Some(ALPHA), Some("a"), 2, SUCCESS),
    (0, Some(ALPHA), Some("12a34"), 2, SUCCESS),
    (0, Some(ALPHA), Some("12b34"), 4, SUCCESS),
    (0, Some(ALPHA), Some("12y34"), 50, SUCCESS),
    (0, Some(ALPHA), Some("12z34"), 52, SUCCESS),
    (0, Some(ALPHA), Some("rvz"), 36, SUCCESS),
    (0, Some(MIRROR), Some("egik"), 10, SUCCESS),
    (1, Some(ALPHA), Some(""), 0, NOT_FOUND),
    (1, Some(ALPHA), Some("rvz"), 50, SUCCESS),
    (1, Some(ALPHA), Some("ravy"), 48, SUCCESS),
    (1, Some(ALPHA), Some("raxv"), 46, SUCCESS),
    (2, Some(ALPHA), Some(""), 2, SUCCESS),
    (2, Some(ALPHA), Some("rvz"), 2, SUCCESS),
    (2, Some(ALPHA), Some("vaz"), 4, SUCCESS),
    (2, Some(ALPHA), Some("ravbz"), 6, SUCCESS),
    (3, Some(ALPHA), Some(""), 50, SUCCESS),
    (3, Some(ALPHA), Some("123"), 50, SUCCESS),
    (3, Some(ALPHA), Some("ahp"), 50, SUCCESS),
    (3, Some(ALPHA), Some("rvz"), 48, SUCCESS),
    (0, None, Some("abc"), 0, NOT_FOUND),
    (1, None, Some("abc"), 0, NOT_FOUND),
    (2, None, Some("abc"), 0, NOT_FOUND),
    (3, None, Some("abc"), 0, NOT_FOUND),
    (0, Some(ALPHA), None, 0, NOT_FOUND),
    (1, Some(ALPHA), None, 0, NOT_FOUND),
    (2, Some(ALPHA), None, 2, SUCCESS),
    (3, Some(ALPHA), None, 50, SUCCESS),
    (0, None, None, 0, NOT_FOUND),
    (1, None, None, 0, NOT_FOUND),
    (2, None, None, 0, NOT_FOUND),
    (3, None, None, 0, NOT_FOUND),
    (0, Some(ABCD), Some("abcd"), 2, SUCCESS),
    (1, Some(ABCD), Some("abcd"), 46, SUCCESS),
    (2, Some(ABCD), Some("abcd"), 0, NOT_FOUND),
    (3, Some(ABCD), Some("abcd"), 0, NOT_FOUND),
];

/// Converts a `&str` to UTF-16 units without a terminator.
fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// Converts a `&str` to UTF-16 units with a terminating NUL.
fn wide_z(text: &str) -> Vec<u16> {
    let mut units = utf16(text);
    units.push(0);
    units
}

/// Byte length of `count` units, as a `UNICODE_STRING` length field.
fn unit_bytes(count: usize) -> u16 {
    u16::try_from(count * 2).expect("test string fits in a 16-bit length")
}

/// Builds a `UnicodeString` from units, with a NUL after them in the buffer.
fn ustr(units: &[u16]) -> UnicodeString {
    let mut buffer = units.to_vec();
    buffer.push(0);
    UnicodeString {
        length: unit_bytes(units.len()),
        maximum_length: unit_bytes(units.len() + 1),
        buffer: Some(buffer),
    }
}

fn ustr_of(text: &str) -> UnicodeString {
    ustr(&utf16(text))
}

fn ansi_of(text: &str) -> AnsiString {
    rtl_init_string(Some(text.as_bytes()))
}

/// The bytes of `text`, padded with zeros or truncated to `size`.
fn ansi_bytes(text: &str, size: usize) -> Vec<u8> {
    let mut bytes = text.as_bytes().to_vec();
    bytes.resize(size, 0);
    bytes
}

/// The `size` bytes of `text` as UTF-16 units, each zero-extended from one byte.
fn table_units(text: &str, count: usize) -> Vec<u16> {
    ansi_bytes(text, count).into_iter().map(u16::from).collect()
}

/// Decodes little-endian byte pairs. A trailing odd byte is dropped.
fn le_units(bytes: &[u8]) -> Vec<u16> {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect()
}

fn units_le_bytes(units: &[u16]) -> Vec<u8> {
    units.iter().flat_map(|unit| unit.to_le_bytes()).collect()
}

/// Builds a big-endian UTF-16 buffer with a little-endian BOM in front.
fn be_with_bom(units: &[u16]) -> Vec<u8> {
    let mut bytes = 0xFFFE_u16.to_le_bytes().to_vec();
    for unit in units {
        bytes.extend(unit.to_be_bytes());
    }
    bytes
}

/// Text of a UTF-16 buffer up to the first NUL.
fn nul_text(units: &[u16]) -> String {
    let end = units
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

/// The expected wide output buffer: `text`, then dashes to the buffer size.
fn stri_expected(text: &str) -> Vec<u16> {
    let mut units = utf16(text);
    units.resize(STRI_BUFFER_LENGTH, u16::from(b'-'));
    units
}

/// The expected narrow output buffer: `text`, then dashes to the buffer size.
fn char_expected(text: &str) -> Vec<u8> {
    let mut bytes = text.as_bytes().to_vec();
    bytes.resize(STRI_BUFFER_LENGTH, b'-');
    bytes
}

fn dashes_units() -> Vec<u16> {
    vec![u16::from(b'-'); STRI_BUFFER_LENGTH]
}

/// Converts a `u32` IS_TEXT_UNICODE mask to the signed flags that the API takes.
fn flag(mask: u32) -> i32 {
    mask.cast_signed()
}

/// ASCII-only upcase of a unit, which is what the port folds.
fn ascii_fold(unit: u16) -> u16 {
    if (u16::from(b'a')..=u16::from(b'z')).contains(&unit) {
        unit - 32
    } else {
        unit
    }
}

/// Runs `rtl_is_text_unicode` with an optional mask, returning the result and
/// the updated mask.
fn text_unicode(buf: &[u8], mask: Option<i32>) -> (bool, Option<i32>) {
    match mask {
        None => (rtl_is_text_unicode(buf, None), None),
        Some(initial) => {
            let mut flags = initial;
            let ok = rtl_is_text_unicode(buf, Some(&mut flags));
            (ok, Some(flags))
        }
    }
}

/// Checks a result against the expected status and returns the value of an
/// `Ok` result. An error that does not match `status` fails the test.
fn check_status<T>(result: RtlResult<T>, status: Status) -> Option<T> {
    match result {
        Ok(value) => {
            assert_eq!(status, SUCCESS, "expected {status:?}, got Ok");
            Some(value)
        }
        Err(err) => {
            assert_eq!(status, Some(err), "unexpected error");
            None
        }
    }
}

/// The first `count` elements, or all of them if there are fewer.
fn take_prefix<T>(items: Option<&[T]>, count: usize) -> Option<&[T]> {
    items.map(|slice| &slice[..count.min(slice.len())])
}

/// Builds an `AnsiString` from a row's fields. With `terminated`, a NUL byte
/// follows the content in the buffer.
fn ansi_string((length, maximum_length, size, content): Fields, terminated: bool) -> AnsiString {
    let buffer = content.map(|text| {
        let mut bytes = ansi_bytes(text, size);
        if terminated {
            bytes.push(0);
        }
        bytes
    });
    AnsiString {
        length,
        maximum_length,
        buffer,
    }
}

/// Builds a `UnicodeString` from a row's fields. The buffer holds the text as
/// little-endian units, with a NUL unit after them.
fn unicode_string((length, maximum_length, size, content): Fields) -> UnicodeString {
    let buffer = content.map(|text| {
        let mut units = le_units(&ansi_bytes(text, size));
        units.push(0);
        units
    });
    UnicodeString {
        length,
        maximum_length,
        buffer,
    }
}

fn assert_ansi_fields(actual: &AnsiString, expected: Fields) {
    let (length, maximum_length, size, content) = expected;
    assert_eq!(actual.length, length, "length");
    assert_eq!(actual.maximum_length, maximum_length, "maximum_length");
    let expected_bytes = content.map(|text| ansi_bytes(text, size));
    assert_eq!(
        take_prefix(actual.buffer.as_deref(), size),
        expected_bytes.as_deref(),
        "buffer"
    );
}

fn assert_unicode_fields(actual: &UnicodeString, expected: Fields) {
    let (length, maximum_length, size, content) = expected;
    assert_eq!(actual.length, length, "length");
    assert_eq!(actual.maximum_length, maximum_length, "maximum_length");
    let actual_bytes = actual.buffer.as_deref().map(units_le_bytes);
    let expected_bytes = content.map(|text| ansi_bytes(text, size));
    assert_eq!(
        take_prefix(actual_bytes.as_deref(), size),
        expected_bytes.as_deref(),
        "buffer"
    );
}

/// Checks one duplicate row. `res` is compared only on success.
fn check_duplicate(
    add: i32,
    (src_len, src_max, src_size, src_text): Fields,
    (res_len, res_max, res_size, res_text): Fields,
    status: Status,
) {
    let source = UnicodeString {
        length: src_len,
        maximum_length: src_max,
        buffer: src_text.map(|text| table_units(text, src_size / 2)),
    };
    let result = rtl_duplicate_unicode_string(add, Some(&source));
    if let Some(dup) = check_status(result, status) {
        assert_eq!(dup.length, res_len, "length for add {add}");
        assert_eq!(dup.maximum_length, res_max, "maximum_length for add {add}");
        let expected = res_text.map(|text| table_units(text, res_size / 2));
        assert_eq!(
            take_prefix(dup.buffer.as_deref(), res_size / 2),
            expected.as_deref(),
            "buffer for add {add}"
        );
    }
}

fn duplicate_rows() -> Vec<DupRow> {
    let mut rows = DUP_FIXED.to_vec();
    for add in (4..=16).chain([-1, -5, -9]) {
        rows.push((
            add,
            (32, 34, 34, Some(TEXT)),
            (40, 42, 42, Some(DASHES)),
            INVALID,
        ));
    }
    rows.extend(plain_empty_rows(0));
    rows.extend(plain_empty_rows(1));
    rows
}

/// Checks one integer-to-wide-string row. An exact fit reports overflow, as
/// the deviation in the module doc describes.
fn check_int_to_unicode(
    base: u32,
    value: u32,
    digits: u16,
    capacity: u16,
    text: &str,
    status: Status,
) {
    let mut dst = UnicodeString {
        length: 0,
        maximum_length: capacity * 2,
        buffer: Some(dashes_units()),
    };
    let expected_status = if status == SUCCESS && digits == capacity {
        BUFFER_OVERFLOW
    } else {
        status
    };
    let result = rtl_integer_to_unicode_string(value, base, &mut dst);
    check_status(result, expected_status);
    assert_eq!(
        dst.length,
        digits * 2,
        "length for base {base} value {value}"
    );
    assert_eq!(
        dst.maximum_length,
        capacity * 2,
        "maximum_length for base {base} value {value}"
    );
    let expected_buffer = if expected_status.is_none() {
        stri_expected(text)
    } else {
        dashes_units()
    };
    assert_eq!(
        dst.buffer.as_deref(),
        Some(expected_buffer.as_slice()),
        "buffer for base {base} value {value}"
    );
}

/// Checks one integer-to-narrow-string row. The buffer is `STRI_BUFFER_LENGTH`
/// bytes, and `capacity` is the length passed to the call.
fn check_int_to_char(base: u32, value: u32, capacity: u16, text: &str, status: Status) {
    let mut dst = vec![b'-'; STRI_BUFFER_LENGTH];
    let result = rtl_integer_to_char(value, base, usize::from(capacity), Some(dst.as_mut_slice()));
    check_status(result, status);
    assert_eq!(
        dst,
        char_expected(text),
        "buffer for base {base} value {value}"
    );
}

/// Not from Wine.
#[test]
fn ours_init_ansi_string_keeps_full_input_and_wraps_ushort_fields() {
    assert_eq!(
        rtl_init_ansi_string(None),
        AnsiString::default(),
        "a missing ANSI input should initialize an empty string"
    );

    let string = rtl_init_ansi_string(Some(WILD_ANSI));
    assert_eq!(string.length, 16);
    assert_eq!(string.maximum_length, 17);
    assert_eq!(string.buffer.as_deref(), Some(WILD_ANSI));

    let mut source = vec![b'X'; usize::from(u16::MAX)];
    source.push(0);
    let string = rtl_init_ansi_string(Some(&source));

    assert_eq!(
        string.length,
        u16::MAX,
        "Length should retain the low 16 bits of the full C-string length"
    );
    assert_eq!(
        string.maximum_length, 0,
        "MaximumLength should wrap when the full length plus NUL exceeds u16::MAX"
    );
    assert_eq!(
        string.buffer.as_deref(),
        Some(source.as_slice()),
        "the safe model should preserve the entire source and its terminator"
    );
}

#[test]
fn test_rtl_init_string() {
    let string = rtl_init_string(Some(WILD_ANSI));
    assert_eq!(string.length, 16);
    assert_eq!(string.maximum_length, 17);
    assert_eq!(string.buffer.as_deref(), Some(WILD_ANSI));
    assert_eq!(rtl_init_string(None), AnsiString::default());
}

/// Not from Wine.
#[test]
fn ours_init_string_keeps_full_input_and_wraps_ushort_fields() {
    let mut source = vec![b'X'; usize::from(u16::MAX)];
    source.push(0);
    let string = rtl_init_string(Some(&source));

    assert_eq!(
        string.length,
        u16::MAX,
        "Length should retain the low 16 bits of the full C-string length"
    );
    assert_eq!(
        string.maximum_length, 0,
        "MaximumLength should wrap when the full length plus NUL exceeds u16::MAX"
    );
    assert_eq!(
        string.buffer.as_deref(),
        Some(source.as_slice()),
        "the safe model should preserve the entire source and its terminator"
    );
}

#[test]
fn test_rtl_init_unicode_string() {
    let wild = wide_z("Some Wild String");
    let string = rtl_init_unicode_string(Some(wild.as_slice()));
    assert_eq!(string.length, 32);
    assert_eq!(string.maximum_length, 34);
    assert_eq!(string.buffer.as_deref(), Some(wild.as_slice()));
    assert_eq!(rtl_init_unicode_string(None), UnicodeString::default());
}

#[test]
fn test_rtl_init_unicode_string_ex() {
    let wild = wide_z("Some Wild String");
    let string = rtl_init_unicode_string_ex(Some(wild.as_slice())).expect("short string fits");
    assert_eq!(string.length, 32);
    assert_eq!(string.maximum_length, 34);

    let mut big = vec![u16::from(b'X'); 1_000_000];
    big.push(0);
    assert_eq!(
        rtl_init_unicode_string_ex(Some(big.as_slice())),
        Err(RtlStrError::NameTooLong)
    );

    let plain = rtl_init_unicode_string(Some(big.as_slice()));
    assert_eq!(plain.length, 65532);
    assert_eq!(plain.maximum_length, 65534);
    let mut expected = vec![u16::from(b'X'); 32766];
    expected.push(0);
    assert_eq!(plain.buffer.as_deref(), Some(expected.as_slice()));

    assert_eq!(
        rtl_init_unicode_string_ex(None),
        Ok(UnicodeString::default())
    );
}

#[test]
fn ours_create_unicode_string_stops_at_nul_and_owns_terminator() {
    let source = [u16::from(b'A'), u16::from(b'B'), 0, u16::from(b'C')];
    let string = rtl_create_unicode_string(&source).expect("short UTF-16 string fits");

    assert_eq!(
        string.length, 4,
        "Length should exclude the terminating NUL"
    );
    assert_eq!(
        string.maximum_length, 6,
        "MaximumLength should include the NUL"
    );
    assert_eq!(
        string.buffer,
        Some(vec![u16::from(b'A'), u16::from(b'B'), 0]),
        "the owned buffer should stop at and include the first NUL"
    );
}

#[test]
fn ours_create_unicode_string_rejects_unrepresentable_length() {
    let source = vec![u16::from(b'X'); 0x7FFF];

    assert_eq!(
        rtl_create_unicode_string(&source),
        Err(RtlStrError::NameTooLong),
        "a string needing more than u16::MAX bytes should be rejected"
    );
}

#[test]
fn test_rtl_duplicate_unicode_string() {
    for (add, source, res, status) in duplicate_rows() {
        check_duplicate(add, source, res, status);
    }
}

#[test]
fn test_rtl_copy_string() {
    let mut dst = AnsiString {
        length: 0,
        maximum_length: 20,
        buffer: Some(vec![b' '; 20]),
    };
    let src = rtl_init_string(Some(WILD_ANSI));
    assert_eq!(rtl_copy_string(&mut dst, Some(&src)), Ok(()));
    assert_eq!(dst.length, 16);
    assert_eq!(
        take_prefix(dst.buffer.as_deref(), 16),
        Some(&b"Some Wild String"[..])
    );
}

#[test]
fn test_rtl_upper_char() {
    for raw in -1..=1024_i32 {
        let byte = u8::try_from(raw & 0xff).expect("masked to one byte");
        let expected = if byte.is_ascii_lowercase() {
            byte.to_ascii_uppercase()
        } else {
            byte
        };
        assert_eq!(rtl_upper_char(byte), expected, "byte {byte:#04x}");
    }
}

#[test]
fn test_rtl_upper_string() {
    let bytes: Vec<u8> = (0..=u8::MAX).collect();
    let src = AnsiString {
        length: 256,
        maximum_length: 256,
        buffer: Some(bytes.clone()),
    };
    let mut dst = AnsiString {
        length: 0,
        maximum_length: 256,
        buffer: Some(vec![0; 256]),
    };
    assert_eq!(rtl_upper_string(&mut dst, &src), Ok(()));
    assert_eq!(dst.length, 256);
    let expected: Vec<u8> = bytes.iter().map(|byte| byte.to_ascii_uppercase()).collect();
    assert_eq!(dst.buffer.as_deref(), Some(expected.as_slice()));
}

#[test]
fn test_rtl_append_asciiz_to_string() {
    for (dest, src, res, status) in ASCIIZ_ROWS.iter().copied() {
        let mut dest_string = ansi_string(dest, true);
        let result = rtl_append_asciiz_to_string(&mut dest_string, src.map(str::as_bytes));
        check_status(result, status);
        assert_ansi_fields(&dest_string, res);
    }
}

#[test]
fn test_rtl_append_string_to_string() {
    for (dest, src, res, status) in APPEND_STRING_ROWS.iter().copied() {
        let mut dest_string = ansi_string(dest, true);
        let source = ansi_string(src, false);
        let result = rtl_append_string_to_string(&mut dest_string, &source);
        check_status(result, status);
        assert_ansi_fields(&dest_string, res);
    }
}

#[test]
fn test_rtl_append_unicode_to_string() {
    for (dest, src, res, status) in APPEND_UNICODE_ROWS.iter().copied() {
        let mut dest_string = unicode_string(dest);
        let src_units = src.map(|text| le_units(text.as_bytes()));
        let result = rtl_append_unicode_to_string(&mut dest_string, src_units.as_deref());
        check_status(result, status);
        assert_unicode_fields(&dest_string, res);
    }
}

#[test]
fn test_rtl_append_unicode_string_to_string() {
    for (dest, src, res, status) in APPEND_USTR_ROWS.iter().copied() {
        let mut dest_string = unicode_string(dest);
        let source = unicode_string(src);
        let result = rtl_append_unicode_string_to_string(&mut dest_string, &source);
        check_status(result, status);
        assert_unicode_fields(&dest_string, res);
    }
}

#[test]
fn test_rtl_find_char_in_unicode_string() {
    for (flags, main_text, search_text, pos, status) in FIND_ROWS.iter().copied() {
        let main = main_text.map_or_else(UnicodeString::default, ustr_of);
        let search = search_text.map_or_else(UnicodeString::default, ustr_of);
        let result = rtl_find_char_in_unicode_string(flags, &main, &search);
        if let Some(found) = check_status(result, status) {
            assert_eq!(found, usize::from(pos), "flags {flags}");
        }
    }
}

#[test]
fn test_rtl_unicode_string_to_integer() {
    for &(base, rows) in STR_TO_INT_GROUPS {
        for &(text, value) in rows {
            assert_eq!(
                rtl_unicode_string_to_integer(&ustr_of(text), base),
                Ok(value.cast_unsigned()),
                "base {base} text {text:?}"
            );
        }
    }

    let mut uni = ustr_of("1234567890");
    uni.length = 10;
    assert_eq!(rtl_unicode_string_to_integer(&uni, 0), Ok(12345));
    uni.length = 5;
    assert_eq!(rtl_unicode_string_to_integer(&uni, 0), Ok(12));
    uni.length = 2;
    assert_eq!(rtl_unicode_string_to_integer(&uni, 0), Ok(1));

    assert_eq!(
        rtl_unicode_string_to_integer(&ustr_of("0"), 20),
        Err(RtlStrError::InvalidParameter)
    );
    assert_eq!(
        rtl_unicode_string_to_integer(&ustr_of("0"), u32::MAX - 7),
        Err(RtlStrError::InvalidParameter)
    );
}

#[test]
fn test_rtl_char_to_integer() {
    for &(base, rows) in STR_TO_INT_GROUPS {
        for &(text, value) in rows {
            assert_eq!(
                rtl_char_to_integer(text.as_bytes(), base),
                Ok(value.cast_unsigned()),
                "base {base} text {text:?}"
            );
        }
    }

    assert_eq!(
        rtl_char_to_integer(b"0", 20),
        Err(RtlStrError::InvalidParameter)
    );
    assert_eq!(
        rtl_char_to_integer(b"0", u32::MAX - 7),
        Err(RtlStrError::InvalidParameter)
    );
}

#[test]
fn test_rtl_integer_to_unicode_string() {
    for &(base, capacity, rows) in INT_GROUPS {
        for &(value, digits, text) in rows {
            check_int_to_unicode(base, value, digits, capacity, text, SUCCESS);
        }
    }
    for &(base, value, digits, capacity, text, status) in INT_TAIL {
        check_int_to_unicode(base, value, digits, capacity, text, status);
    }
}

#[test]
fn test_rtl_integer_to_char() {
    for &(base, capacity, rows) in INT_GROUPS {
        for &(value, _digits, text) in rows {
            check_int_to_char(base, value, capacity, text, SUCCESS);
        }
    }
    for &(base, value, _digits, capacity, text, status) in INT_TAIL {
        check_int_to_char(base, value, capacity, text, status);
    }

    assert_eq!(
        rtl_integer_to_char(0x8000_0000, 20, 11, None),
        Err(RtlStrError::InvalidParameter)
    );
    assert_eq!(
        rtl_integer_to_char(0x8000_0000, 20, 0, None),
        Err(RtlStrError::InvalidParameter)
    );
    assert_eq!(
        rtl_integer_to_char(0x8000_0000, 0, 0, None),
        Err(RtlStrError::BufferOverflow)
    );
    assert_eq!(
        rtl_integer_to_char(0x8000_0000, 0, 11, None),
        Err(RtlStrError::AccessViolation)
    );
}

#[test]
fn test_rtl_is_text_unicode() {
    let ascii: &[u8] = b"A simple string\0";
    let unicode_units = wide_z("A Unicode string");
    let unicode = units_le_bytes(&unicode_units);
    let unicode_no_controls = units_le_bytes(&wide_z("AUnicodestring"));
    let mixed_controls = units_le_bytes(&[0x09, 0x9000, 0x0D00, 0x0A, 0x00]);
    let be = be_with_bom(&unicode_units);
    let be_no_controls = be_with_bom(&wide_z("AUnicodestring"));
    let false_negative: &[u8] = &[0x0A, 0x0D];

    assert_eq!(text_unicode(ascii, None), (false, None));
    assert_eq!(text_unicode(&unicode, None), (true, None));
    assert_eq!(text_unicode(&unicode[..33], None), (false, None));
    assert_eq!(
        text_unicode(&unicode, Some(flag(IS_TEXT_UNICODE_UNICODE_MASK))),
        (true, Some(0x6))
    );
    assert_eq!(
        text_unicode(&unicode, Some(flag(IS_TEXT_UNICODE_REVERSE_MASK))),
        (false, Some(0))
    );
    assert_eq!(
        text_unicode(&unicode[..33], Some(flag(IS_TEXT_UNICODE_ODD_LENGTH))),
        (false, Some(0x200))
    );
    assert_eq!(text_unicode(&be, None), (false, None));
    assert_eq!(text_unicode(&be[2..], None), (false, None));
    assert!(!text_unicode(&be[2..], Some(flag(IS_TEXT_UNICODE_REVERSE_MASK))).0);
    assert_eq!(
        text_unicode(&be, Some(flag(IS_TEXT_UNICODE_REVERSE_MASK))),
        (false, Some(0xC0))
    );
    assert_eq!(
        text_unicode(&unicode_no_controls, Some(flag(IS_TEXT_UNICODE_CONTROLS))),
        (false, Some(0))
    );
    assert_eq!(
        text_unicode(&be_no_controls[..30], Some(flag(IS_TEXT_UNICODE_CONTROLS))),
        (false, Some(0))
    );
    assert_eq!(
        text_unicode(&be_no_controls, Some(flag(IS_TEXT_UNICODE_CONTROLS))),
        (false, Some(0))
    );
    assert_eq!(
        text_unicode(&unicode, Some(flag(IS_TEXT_UNICODE_CONTROLS))),
        (true, Some(0x4))
    );
    assert_eq!(
        text_unicode(&mixed_controls, Some(flag(IS_TEXT_UNICODE_CONTROLS))),
        (true, Some(0x4))
    );
    assert_eq!(
        text_unicode(
            &be_no_controls[..30],
            Some(flag(IS_TEXT_UNICODE_REVERSE_CONTROLS))
        ),
        (false, Some(0))
    );
    assert_eq!(
        text_unicode(
            &unicode_no_controls,
            Some(flag(IS_TEXT_UNICODE_REVERSE_CONTROLS))
        ),
        (false, Some(0))
    );
    assert_eq!(
        text_unicode(&unicode, Some(flag(IS_TEXT_UNICODE_REVERSE_CONTROLS))),
        (false, Some(0))
    );
    assert_eq!(
        text_unicode(&be, Some(flag(IS_TEXT_UNICODE_REVERSE_CONTROLS))),
        (false, Some(0x40))
    );
    assert_eq!(
        text_unicode(
            &mixed_controls,
            Some(flag(IS_TEXT_UNICODE_REVERSE_CONTROLS))
        ),
        (false, Some(0x40))
    );
    assert_eq!(
        text_unicode(
            &mixed_controls,
            Some(flag(
                IS_TEXT_UNICODE_CONTROLS | IS_TEXT_UNICODE_REVERSE_CONTROLS
            ))
        ),
        (false, Some(0x44))
    );
    assert!(!rtl_is_text_unicode(false_negative, None));
}

#[test]
fn test_rtl_hash_unicode_string() {
    for &(text, case_sensitivity, expected) in HASH_ROWS {
        assert_eq!(
            rtl_hash_unicode_string(&ustr_of(text), case_sensitivity, RtlHashAlgorithm::X65599),
            Ok(expected),
            "Wine's hash vector for {text:?} ({case_sensitivity:?}) should match"
        );
    }
}

#[test]
fn test_rtl_hash_unicode_string_embedded_nul() {
    let text = ustr(&[0x0054, 0x0065, 0x0073, 0x0074, 0, 0x0031]);
    assert_eq!(
        rtl_hash_unicode_string(
            &text,
            RtlHashCaseSensitivity::CaseSensitive,
            RtlHashAlgorithm::X65599
        ),
        Ok(0x3280_3083),
        "an embedded NUL within Length should contribute to the Wine hash"
    );
}

#[test]
fn ours_hash_unicode_string_empty_input_returns_zero() {
    let empty = UnicodeString::default();
    for case_sensitivity in [
        RtlHashCaseSensitivity::CaseSensitive,
        RtlHashCaseSensitivity::CaseInsensitive,
    ] {
        for algorithm in [RtlHashAlgorithm::Default, RtlHashAlgorithm::X65599] {
            assert_eq!(
                rtl_hash_unicode_string(&empty, case_sensitivity, algorithm),
                Ok(0),
                "an empty counted string should hash to zero"
            );
        }
    }
}

#[test]
fn ours_hash_unicode_string_ignores_units_after_length() {
    let mut buffer = utf16("Test");
    buffer.extend(utf16(" ignored"));
    let text = UnicodeString {
        length: unit_bytes(4),
        maximum_length: unit_bytes(buffer.len()),
        buffer: Some(buffer),
    };

    assert_eq!(
        rtl_hash_unicode_string(
            &text,
            RtlHashCaseSensitivity::CaseSensitive,
            RtlHashAlgorithm::X65599
        ),
        Ok(0x766b_b952),
        "units after Length should not affect the counted string hash"
    );
}

#[test]
fn ours_hash_unicode_string_algorithm_codes_follow_wine_constants() {
    assert_eq!(
        RtlHashAlgorithm::try_from(0),
        Ok(RtlHashAlgorithm::Default),
        "Wine algorithm constant 0 should select the default hash"
    );
    assert_eq!(
        RtlHashAlgorithm::try_from(1),
        Ok(RtlHashAlgorithm::X65599),
        "Wine algorithm constant 1 should select X65599"
    );
    for value in [2, u32::MAX] {
        assert_eq!(
            RtlHashAlgorithm::try_from(value),
            Err(RtlStrError::InvalidParameter),
            "unsupported Wine algorithm {value} should be invalid"
        );
    }
}

#[test]
fn ours_hash_unicode_string_algorithms_match() {
    let text = ustr_of("Test");
    let default_hash = rtl_hash_unicode_string(
        &text,
        RtlHashCaseSensitivity::CaseSensitive,
        RtlHashAlgorithm::Default,
    );
    let x65599_hash = rtl_hash_unicode_string(
        &text,
        RtlHashCaseSensitivity::CaseSensitive,
        RtlHashAlgorithm::X65599,
    );

    assert_eq!(
        default_hash,
        Ok(0x766b_b952),
        "the default algorithm should use Wine's X65599 recurrence"
    );
    assert_eq!(
        x65599_hash, default_hash,
        "the default and X65599 algorithms should produce identical hashes"
    );
}

#[test]
fn ours_hash_unicode_string_requires_storage_for_counted_units() {
    let missing = UnicodeString {
        length: 2,
        maximum_length: 2,
        buffer: None,
    };
    assert_eq!(
        rtl_hash_unicode_string(
            &missing,
            RtlHashCaseSensitivity::CaseSensitive,
            RtlHashAlgorithm::X65599
        ),
        Err(RtlStrError::AccessViolation),
        "a missing buffer for a counted UTF-16 unit should return access violation"
    );

    let odd_byte_count = UnicodeString {
        length: 1,
        maximum_length: 1,
        buffer: None,
    };
    assert_eq!(
        rtl_hash_unicode_string(
            &odd_byte_count,
            RtlHashCaseSensitivity::CaseSensitive,
            RtlHashAlgorithm::X65599
        ),
        Ok(0),
        "an odd trailing byte should not require a UTF-16 unit"
    );
}

#[test]
fn test_rtl_compare_unicode_string() {
    let right_strings: Vec<UnicodeString> = (0..1024_u16).map(|unit| ustr(&[unit])).collect();
    for left_unit in 0..512_u16 {
        let left = ustr(&[left_unit]);
        for (right_unit, right) in (0..1024_u16).zip(&right_strings) {
            assert_eq!(
                rtl_compare_unicode_string(&left, right, false),
                i32::from(left_unit) - i32::from(right_unit),
                "case-sensitive {left_unit} vs {right_unit}"
            );
            if left_unit < 128 && right_unit < 128 {
                assert_eq!(
                    rtl_compare_unicode_string(&left, right, true),
                    i32::from(ascii_fold(left_unit)) - i32::from(ascii_fold(right_unit)),
                    "ignore-case {left_unit} vs {right_unit}"
                );
            }
        }
    }
}

#[test]
fn test_rtl_compare_unicode_strings() {
    assert_eq!(
        rtl_compare_unicode_strings(&[0x41], &[0x61], false),
        -32,
        "case-sensitive comparison should return the first UTF-16 unit difference"
    );
    assert_eq!(
        rtl_compare_unicode_strings(&[0x41], &[0x61], true),
        0,
        "case-insensitive comparison should fold ASCII case"
    );
    assert_eq!(
        rtl_compare_unicode_strings(&[0x41], &[0x5B], true),
        -26,
        "case-insensitive ordering should compare upcased units"
    );
    assert_eq!(
        rtl_compare_unicode_strings(&[0xE9], &[0xC9], true),
        0,
        "the supported Latin-1 upcase subset should compare equal"
    );
    assert_eq!(
        rtl_compare_unicode_strings(&[0x0101], &[0x0100], true),
        1,
        "units outside the case-map subset should remain unchanged"
    );
    assert_eq!(
        rtl_compare_unicode_strings(&[0x61, 0, 0x62], &[0x61, 0, 0x63], false),
        -1,
        "embedded NULs should be compared as counted UTF-16 units"
    );
    assert_eq!(
        rtl_compare_unicode_strings(&[1, 2], &[1], false),
        1,
        "a longer prefix should return the length difference"
    );
    assert_eq!(
        rtl_compare_unicode_strings(&[1], &[1, 2], false),
        -1,
        "a shorter prefix should return the negative length difference"
    );
}

#[test]
fn test_rtl_guid_from_string() {
    assert_eq!(rtl_guid_from_string(&ustr_of(SZ_GUID)), Ok(GUID_VALUE));
    assert_eq!(
        rtl_guid_from_string(&ustr_of("{01020304-0506-0708-090A-0B0C0D0E0F0A]")),
        Err(RtlStrError::InvalidParameter)
    );
}

#[test]
fn test_rtl_string_from_guid() {
    let text = rtl_string_from_guid(&GUID_VALUE);
    assert_eq!(text.length, 76);
    assert_eq!(text.maximum_length, 78);
    let expected = wide_z(SZ_GUID);
    assert_eq!(text.buffer.as_deref(), Some(expected.as_slice()));
}

/// Not from Wine.
#[test]
fn ours_init_copy_round_trip() {
    let src = ustr_of("abc");
    let mut dst = UnicodeString {
        length: 0,
        maximum_length: 8,
        buffer: Some(vec![0; 4]),
    };
    assert_eq!(rtl_copy_unicode_string(&mut dst, Some(&src)), Ok(()));
    assert_eq!(dst.length, 6);
    let expected = utf16("abc");
    assert_eq!(
        take_prefix(dst.buffer.as_deref(), 3),
        Some(expected.as_slice())
    );
}

/// Not from Wine.
#[test]
fn ours_integer_unicode_round_trip() {
    for value in [0, 1, 255, 65_536, u32::MAX] {
        let mut dst = UnicodeString {
            length: 0,
            maximum_length: 18,
            buffer: Some(dashes_units()),
        };
        assert_eq!(rtl_integer_to_unicode_string(value, 16, &mut dst), Ok(()));
        assert_eq!(rtl_unicode_string_to_integer(&dst, 16), Ok(value));
    }
}

/// Not from Wine.
#[test]
fn ours_integer_char_round_trip() {
    let mut dst = [0u8; 8];
    assert_eq!(
        rtl_integer_to_char(0xBEEF, 16, 8, Some(dst.as_mut_slice())),
        Ok(())
    );
    assert_eq!(rtl_char_to_integer(&dst, 16), Ok(0xBEEF));
}

/// Not from Wine.
#[test]
fn ours_guid_round_trip() {
    assert_eq!(
        rtl_guid_from_string(&rtl_string_from_guid(&GUID_VALUE)),
        Ok(GUID_VALUE)
    );
}

/// Not from Wine.
#[test]
fn ours_prefix_string() {
    let wild = ansi_of("Some Wild");
    assert!(rtl_prefix_string(&ansi_of("Some"), &wild, false));
    assert!(!rtl_prefix_string(&ansi_of("some"), &wild, false));
    assert!(rtl_prefix_string(&ansi_of("some"), &wild, true));
    assert!(!rtl_prefix_string(
        &ansi_of("Some Wild Strings"),
        &wild,
        false
    ));
}

/// Not from Wine.
#[test]
fn ours_prefix_unicode_string_case_handling() {
    let text = ustr_of("Some Wild");
    assert!(
        rtl_prefix_unicode_string(
            &ustr_of("Some"),
            &text,
            RtlUnicodeCaseSensitivity::CaseSensitive
        ),
        "a matching case-sensitive UTF-16 prefix should match"
    );
    assert!(
        !rtl_prefix_unicode_string(
            &ustr_of("some"),
            &text,
            RtlUnicodeCaseSensitivity::CaseSensitive
        ),
        "a case-sensitive UTF-16 prefix should preserve case"
    );
    assert!(
        rtl_prefix_unicode_string(
            &ustr_of("some"),
            &text,
            RtlUnicodeCaseSensitivity::CaseInsensitive
        ),
        "a case-insensitive UTF-16 prefix should ignore ASCII case"
    );

    let latin1_prefix = ustr(&[0x0074, 0x00e9]);
    let latin1_text = ustr(&[0x0054, 0x00c9, 0x0053, 0x0054]);
    assert!(
        rtl_prefix_unicode_string(
            &latin1_prefix,
            &latin1_text,
            RtlUnicodeCaseSensitivity::CaseInsensitive
        ),
        "the supported Latin-1 upcase mapping should match accent case"
    );
}

/// Not from Wine.
#[test]
fn ours_prefix_unicode_string_uses_counted_units_and_safe_bounds() {
    let prefix = ustr(&[0x0054, 0]);
    let text = ustr(&[0x0054, 0, 0x0053]);
    assert!(
        rtl_prefix_unicode_string(&prefix, &text, RtlUnicodeCaseSensitivity::CaseSensitive),
        "an embedded NUL within the counted prefix should be compared"
    );

    assert!(
        !rtl_prefix_unicode_string(
            &ustr_of("Some Wild Strings"),
            &ustr_of("Some Wild"),
            RtlUnicodeCaseSensitivity::CaseSensitive
        ),
        "a counted prefix longer than the target should not match"
    );

    assert!(
        rtl_prefix_unicode_string(
            &UnicodeString::default(),
            &text,
            RtlUnicodeCaseSensitivity::CaseSensitive
        ),
        "an empty counted prefix should match without a buffer"
    );

    let short_prefix = UnicodeString {
        length: unit_bytes(4),
        maximum_length: unit_bytes(1),
        buffer: Some(vec![0x0054]),
    };
    assert!(
        !rtl_prefix_unicode_string(
            &short_prefix,
            &text,
            RtlUnicodeCaseSensitivity::CaseSensitive
        ),
        "missing counted prefix storage should not be read or treated as a match"
    );

    let short_text = UnicodeString {
        length: unit_bytes(4),
        maximum_length: unit_bytes(1),
        buffer: Some(vec![0x0054]),
    };
    assert!(
        !rtl_prefix_unicode_string(
            &prefix,
            &short_text,
            RtlUnicodeCaseSensitivity::CaseSensitive
        ),
        "missing counted target storage should not be read or treated as a match"
    );
}

/// Not from Wine.
#[test]
fn ours_equal_string_ignore_case() {
    let lower = ansi_of("abc");
    let upper = ansi_of("ABC");
    assert!(rtl_equal_string(&lower, &upper, true));
    assert!(!rtl_equal_string(&lower, &upper, false));
}

/// Not from Wine.
#[test]
fn ours_equal_computer_name() {
    assert!(rtl_equal_computer_name(
        &ustr_of("NODE01"),
        &ustr_of("node01")
    ));
}

/// Not from Wine.
#[test]
fn ours_compare_unicode_string_order() {
    assert!(rtl_compare_unicode_string(&ustr_of("abd"), &ustr_of("abc"), false) > 0);
    assert!(rtl_compare_unicode_string(&ustr_of("ab"), &ustr_of("abc"), false) < 0);
}

/// Not from Wine.
#[test]
fn ours_upper_char_leaves_non_ascii() {
    assert_eq!(rtl_upper_char(0xE9), 0xE9);
    assert_eq!(rtl_upper_char(0xFF), 0xFF);
}

#[test]
fn ours_upper_string_reports_missing_destination_storage() {
    let source = ansi_of("text");
    let mut destination = AnsiString {
        length: 0,
        maximum_length: 4,
        buffer: None,
    };

    assert_eq!(
        rtl_upper_string(&mut destination, &source),
        Err(RtlStrError::AccessViolation),
        "uppercasing nonempty ANSI text without destination storage should report access violation"
    );
}

/// Not from Wine.
#[test]
fn ours_erase_unicode_string() {
    let mut text = ustr_of("abc");
    rtl_erase_unicode_string(&mut text);
    assert_eq!(text.length, 0);
    assert_eq!(text.maximum_length, 8);
    assert_eq!(text.buffer, Some(vec![0; 4]));
}

/// Not from Wine.
#[test]
fn ours_free_unicode_string_drops_buffer_and_zeroes_the_string() {
    let mut text = UnicodeString {
        length: 2,
        maximum_length: 4,
        buffer: Some(vec![u16::from(b'A'), 0]),
    };

    rtl_free_unicode_string(&mut text);

    assert_eq!(
        text,
        UnicodeString::default(),
        "a non-null buffer should be dropped and the entire string header zeroed"
    );
}

/// Not from Wine.
#[test]
fn ours_free_unicode_string_leaves_a_null_buffer_string_unchanged() {
    let mut text = UnicodeString {
        length: 2,
        maximum_length: 8,
        buffer: None,
    };

    rtl_free_unicode_string(&mut text);

    assert_eq!(
        text.length, 2,
        "Wine should not change Length without a buffer"
    );
    assert_eq!(
        text.maximum_length, 8,
        "Wine should not change MaximumLength without a buffer"
    );
    assert_eq!(text.buffer, None, "the buffer should remain NULL");
}

/// Not from Wine.
#[test]
fn ours_free_ansi_string_drops_buffer_and_zeroes_the_string() {
    let mut text = AnsiString {
        length: 1,
        maximum_length: 2,
        buffer: Some(vec![b'A', 0]),
    };

    rtl_free_ansi_string(&mut text);

    assert_eq!(
        text,
        AnsiString::default(),
        "a non-null buffer should be dropped and the entire string header zeroed"
    );
}

/// Not from Wine.
#[test]
fn ours_free_oem_string_matches_ansi_free_alias() {
    let mut text = AnsiString {
        length: 1,
        maximum_length: 2,
        buffer: Some(vec![b'A', 0]),
    };

    rtl_free_oem_string(&mut text);

    assert_eq!(
        text,
        AnsiString::default(),
        "the OEM alias should free the buffer and zero the counted-string header"
    );
}

/// Not from Wine.
#[test]
fn ours_free_ansi_string_leaves_a_null_buffer_string_unchanged() {
    let mut text = AnsiString {
        length: 1,
        maximum_length: 4,
        buffer: None,
    };

    rtl_free_ansi_string(&mut text);

    assert_eq!(
        text.length, 1,
        "Wine should not change Length without a buffer"
    );
    assert_eq!(
        text.maximum_length, 4,
        "Wine should not change MaximumLength without a buffer"
    );
    assert_eq!(text.buffer, None, "the buffer should remain NULL");
}

/// Expected text and segments for one row of Wine's `tests` table in
/// `test_RtlIpv6AddressToString`.
type Ipv6FormatRow = (&'static str, [u16; 8]);

/// Rows of Wine's `tests` table in `test_RtlIpv6AddressToString`, lines
/// 1691-1772. Wine writes each word byte-swapped, so these segments are the
/// swapped values that `Ipv6Addr::segments` returns.
#[rustfmt::skip]
const IPV6_FORMAT_ROWS: &[Ipv6FormatRow] = &[
    ("::13.1.68.3", [0, 0, 0, 0, 0, 0, 0xd01, 0x4403]),
    ("::123.123.123.123", [0, 0, 0, 0, 0, 0, 0x7b7b, 0x7b7b]),
    ("::ffff", [0, 0, 0, 0, 0, 0, 0, 0xffff]),
    ("::0.1.0.0", [0, 0, 0, 0, 0, 0, 0x1, 0]),
    ("::ffff:13.1.68.3", [0, 0, 0, 0, 0, 0xffff, 0xd01, 0x4403]),
    ("::feff:d01:4403", [0, 0, 0, 0, 0, 0xfeff, 0xd01, 0x4403]),
    ("::fffe:d01:4403", [0, 0, 0, 0, 0, 0xfffe, 0xd01, 0x4403]),
    ("::100:d01:4403", [0, 0, 0, 0, 0, 0x100, 0xd01, 0x4403]),
    ("::1:d01:4403", [0, 0, 0, 0, 0, 0x1, 0xd01, 0x4403]),
    ("::1:0:d01:4403", [0, 0, 0, 0, 0x1, 0, 0xd01, 0x4403]),
    ("::fffe:d01:4403", [0, 0, 0, 0, 0, 0xfffe, 0xd01, 0x4403]),
    ("::fffe:0:d01:4403", [0, 0, 0, 0, 0xfffe, 0, 0xd01, 0x4403]),
    ("::ffff:0:4403", [0, 0, 0, 0, 0, 0xffff, 0, 0x4403]),
    ("::ffff:0.1.0.0", [0, 0, 0, 0, 0, 0xffff, 0x1, 0]),
    ("::ffff:13.1.0.0", [0, 0, 0, 0, 0, 0xffff, 0xd01, 0]),
    ("::ffff:0:0", [0, 0, 0, 0, 0, 0xffff, 0, 0]),
    ("::ffff:0:ffff", [0, 0, 0, 0, 0, 0xffff, 0, 0xffff]),
    ("::ffff:0:0.1.0.0", [0, 0, 0, 0, 0xffff, 0, 0x1, 0]),
    ("::ffff:0:13.1.68.3", [0, 0, 0, 0, 0xffff, 0, 0xd01, 0x4403]),
    ("::ffff:ffff:d01:4403", [0, 0, 0, 0, 0xffff, 0xffff, 0xd01, 0x4403]),
    ("::ffff:0:0:d01:4403", [0, 0, 0, 0xffff, 0, 0, 0xd01, 0x4403]),
    ("::ffff:255.255.255.255", [0, 0, 0, 0, 0, 0xffff, 0xffff, 0xffff]),
    ("::ffff:129.144.52.38", [0, 0, 0, 0, 0, 0xffff, 0x8190, 0x3426]),
    ("::5efe:0.0.0.0", [0, 0, 0, 0, 0, 0x5efe, 0, 0]),
    ("::5efe:129.144.52.38", [0, 0, 0, 0, 0, 0x5efe, 0x8190, 0x3426]),
    ("1111:2222:3333:4444:0:5efe:129.144.52.38", [0x1111, 0x2222, 0x3333, 0x4444, 0, 0x5efe, 0x8190, 0x3426]),
    ("1111:2222:3333::5efe:129.144.52.38", [0x1111, 0x2222, 0x3333, 0, 0, 0x5efe, 0x8190, 0x3426]),
    ("1111:2222::5efe:129.144.52.38", [0x1111, 0x2222, 0, 0, 0, 0x5efe, 0x8190, 0x3426]),
    ("1111::5efe:129.144.52.38", [0x1111, 0, 0, 0, 0, 0x5efe, 0x8190, 0x3426]),
    ("::300:5efe:8190:3426", [0, 0, 0, 0, 0x300, 0x5efe, 0x8190, 0x3426]),
    ("::200:5efe:129.144.52.38", [0, 0, 0, 0, 0x200, 0x5efe, 0x8190, 0x3426]),
    ("::100:5efe:8190:3426", [0, 0, 0, 0, 0x100, 0x5efe, 0x8190, 0x3426]),
    ("::1", [0, 0, 0, 0, 0, 0, 0, 0x1]),
    ("::2", [0, 0, 0, 0, 0, 0, 0, 0x2]),
    ("0:1:2:3:4:5:6:7", [0, 0x1, 0x2, 0x3, 0x4, 0x5, 0x6, 0x7]),
    ("1080::8:800:200c:417a", [0x1080, 0, 0, 0, 0x8, 0x800, 0x200c, 0x417a]),
    ("1111:2222:3333:4444:5555:6666:7b7b:7b7b", [0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0x7b7b, 0x7b7b]),
    ("1111:2222:3333:4444:5555:6666:7777:8888", [0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0x7777, 0x8888]),
    ("1111:2222:3333:4444:5555:6666::", [0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0, 0]),
    ("1111:2222:3333:4444:5555:6666:0:8888", [0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0, 0x8888]),
    ("1111:2222:3333:4444:5555::", [0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0, 0, 0]),
    ("1111:2222:3333:4444:5555:0:7b7b:7b7b", [0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0, 0x7b7b, 0x7b7b]),
    ("1111:2222:3333:4444:5555:0:7777:8888", [0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0, 0x7777, 0x8888]),
    ("1111:2222:3333:4444:5555::8888", [0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0, 0, 0x8888]),
    ("1111::", [0x1111, 0, 0, 0, 0, 0, 0, 0]),
    ("1111::7b7b:7b7b", [0x1111, 0, 0, 0, 0, 0, 0x7b7b, 0x7b7b]),
    ("1111:0:3333:4444:5555:6666:7b7b:7b7b", [0x1111, 0, 0x3333, 0x4444, 0x5555, 0x6666, 0x7b7b, 0x7b7b]),
    ("1111:0:3333:4444:5555:6666:7777:8888", [0x1111, 0, 0x3333, 0x4444, 0x5555, 0x6666, 0x7777, 0x8888]),
    ("1111::4444:5555:6666:7b7b:7b7b", [0x1111, 0, 0, 0x4444, 0x5555, 0x6666, 0x7b7b, 0x7b7b]),
    ("1111::4444:5555:6666:7777:8888", [0x1111, 0, 0, 0x4444, 0x5555, 0x6666, 0x7777, 0x8888]),
    ("1111::5555:6666:7b7b:7b7b", [0x1111, 0, 0, 0, 0x5555, 0x6666, 0x7b7b, 0x7b7b]),
    ("1111::5555:6666:7777:8888", [0x1111, 0, 0, 0, 0x5555, 0x6666, 0x7777, 0x8888]),
    ("1111::6666:7b7b:7b7b", [0x1111, 0, 0, 0, 0, 0x6666, 0x7b7b, 0x7b7b]),
    ("1111::6666:7777:8888", [0x1111, 0, 0, 0, 0, 0x6666, 0x7777, 0x8888]),
    ("1111::7777:8888", [0x1111, 0, 0, 0, 0, 0, 0x7777, 0x8888]),
    ("1111::8888", [0x1111, 0, 0, 0, 0, 0, 0, 0x8888]),
    ("1:2:3:4:5:6:102:304", [0x1, 0x2, 0x3, 0x4, 0x5, 0x6, 0x102, 0x304]),
    ("1:2:3:4:5:6:7:8", [0x1, 0x2, 0x3, 0x4, 0x5, 0x6, 0x7, 0x8]),
    ("1:2:3:4:5:6::", [0x1, 0x2, 0x3, 0x4, 0x5, 0x6, 0, 0]),
    ("1:2:3:4:5:6:0:8", [0x1, 0x2, 0x3, 0x4, 0x5, 0x6, 0, 0x8]),
    ("2001:0:1234::c1c0:abcd:876", [0x2001, 0, 0x1234, 0, 0, 0xc1c0, 0xabcd, 0x876]),
    ("2001:0:4136:e378:8000:63bf:3fff:fdd2", [0x2001, 0, 0x4136, 0xe378, 0x8000, 0x63bf, 0x3fff, 0xfdd2]),
    ("2001:db8::1428:57ab", [0x2001, 0xdb8, 0, 0, 0, 0, 0x1428, 0x57ab]),
    ("2001:db8:1234:ffff:ffff:ffff:ffff:ffff", [0x2001, 0xdb8, 0x1234, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff]),
    ("2001:0:ce49:7601:2cad:dfff:7c94:fffe", [0x2001, 0, 0xce49, 0x7601, 0x2cad, 0xdfff, 0x7c94, 0xfffe]),
    ("2001:db8:85a3::8a2e:370:7334", [0x2001, 0xdb8, 0x85a3, 0, 0, 0x8a2e, 0x370, 0x7334]),
    ("3ffe:b00::1:0:0:a", [0x3ffe, 0xb00, 0, 0, 0x1, 0, 0, 0xa]),
    ("::a:b:c:d:e", [0, 0, 0, 0xa, 0xb, 0xc, 0xd, 0xe]),
    ("ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff", [0xffff, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff]),
    ("1111:2222:3333:4444:5555:6666:7777:1", [0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0x7777, 0x1]),
    ("1111:2222:3333:4444:5555:6666:7777:8888", [0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0x7777, 0x8888]),
    ("1111:2222::", [0x1111, 0x2222, 0, 0, 0, 0, 0, 0]),
    ("1111::3333:4444:5555:6666:7777", [0x1111, 0, 0, 0x3333, 0x4444, 0x5555, 0x6666, 0x7777]),
    ("1111:2222::", [0x1111, 0x2222, 0, 0, 0, 0, 0, 0]),
    ("1111::3333", [0x1111, 0, 0, 0, 0, 0, 0, 0x3333]),
    ("2001:0:1234::c1c0:abcd:876", [0x2001, 0, 0x1234, 0, 0, 0xc1c0, 0xabcd, 0x876]),
    ("2001::ffd3", [0x2001, 0, 0, 0, 0, 0, 0, 0xffd3]),
];

/// Not from Wine.
#[test]
fn ours_ipv6_ex_brackets_port() {
    assert_eq!(
        rtl_ipv6_string_to_address_ex(&utf16("[::1]:80")),
        Ok((Ipv6Addr::LOCALHOST, 0, 80))
    );
}

/// Not from Wine.
#[test]
fn ours_ipv6_ex_mapped_ipv4() {
    assert_eq!(
        rtl_ipv6_string_to_address_ex(&utf16("::ffff:1.2.3.4")),
        Ok((Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0x0102, 0x0304), 0, 0))
    );
}

/// Not from Wine.
#[test]
fn ours_ipv6_ex_parser_rejects_nonnumeric_scope() {
    assert_eq!(
        rtl_ipv6_string_to_address_ex(&utf16("fe80::1%x")),
        Err(AddressParseError { position: 8 }),
        "an IPv6 scope identifier must be a numeric component"
    );
}

#[test]
fn ours_ipv6_ex_scope() {
    assert_eq!(
        rtl_ipv6_string_to_address_ex(&utf16("fe80::1%1")),
        Ok((Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 1), 1, 0))
    );
}

/// Not from Wine.
#[test]
fn ours_ipv4_ex_port() {
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("1.2.3.4:80"), false),
        Ok((Ipv4Addr::new(1, 2, 3, 4), 80))
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ipv4ExMode {
    Same,
    Rejects,
}

type Ipv4StringRow = (
    &'static str,
    Result<([u8; 4], usize), usize>,
    Result<([u8; 4], usize), usize>,
    Ipv4ExMode,
);

/// Rows from Wine's `ipv4_tests` table, used by
/// `test_RtlIpv4StringToAddress`, lines 1008-1187. The A API reports byte
/// positions, so the expected offsets use the ASCII byte lengths.
#[rustfmt::skip]
const IPV4_STRING_ROWS: &[Ipv4StringRow] = &[
    ("", Err(0), Err(0), Ipv4ExMode::Same),
    (" ", Err(0), Err(0), Ipv4ExMode::Same),
    ("1.1.1.1", Ok(([1, 1, 1, 1], 7)), Ok(([1, 1, 1, 1], 7)), Ipv4ExMode::Same),
    ("0.0.0.0", Ok(([0, 0, 0, 0], 7)), Ok(([0, 0, 0, 0], 7)), Ipv4ExMode::Same),
    ("255.255.255.255", Ok(([255, 255, 255, 255], 15)), Ok(([255, 255, 255, 255], 15)), Ipv4ExMode::Same),
    ("255.255.255.255:123", Ok(([255, 255, 255, 255], 15)), Ok(([255, 255, 255, 255], 15)), Ipv4ExMode::Same),
    ("255.255.255.256", Err(15), Err(15), Ipv4ExMode::Same),
    ("255.255.255.4294967295", Err(22), Err(22), Ipv4ExMode::Same),
    ("255.255.255.4294967296", Err(21), Err(21), Ipv4ExMode::Same),
    ("255.255.255.4294967297", Err(21), Err(21), Ipv4ExMode::Same),
    ("a", Err(0), Err(0), Ipv4ExMode::Same),
    ("1.1.1.0xaA", Ok(([1, 1, 1, 170], 10)), Err(8), Ipv4ExMode::Same),
    ("1.1.1.0XaA", Ok(([1, 1, 1, 170], 10)), Err(8), Ipv4ExMode::Same),
    ("1.1.1.0x", Err(8), Err(8), Ipv4ExMode::Same),
    ("1.1.1.0xff", Ok(([1, 1, 1, 255], 10)), Err(8), Ipv4ExMode::Same),
    ("1.1.1.0x100", Err(11), Err(8), Ipv4ExMode::Same),
    ("1.1.1.0xffffffff", Err(16), Err(8), Ipv4ExMode::Same),
    ("1.1.1.0x100000000", Err(16), Err(8), Ipv4ExMode::Same),
    ("1.1.1.010", Ok(([1, 1, 1, 8], 9)), Err(7), Ipv4ExMode::Same),
    ("1.1.1.00", Ok(([1, 1, 1, 0], 8)), Err(7), Ipv4ExMode::Same),
    ("1.1.1.007", Ok(([1, 1, 1, 7], 9)), Err(7), Ipv4ExMode::Same),
    ("1.1.1.08", Err(7), Err(7), Ipv4ExMode::Same),
    ("1.1.1.008", Ok(([1, 1, 1, 0], 8)), Err(7), Ipv4ExMode::Rejects),
    ("1.1.1.0a", Ok(([1, 1, 1, 0], 7)), Ok(([1, 1, 1, 0], 7)), Ipv4ExMode::Rejects),
    ("1.1.1.0o10", Ok(([1, 1, 1, 0], 7)), Ok(([1, 1, 1, 0], 7)), Ipv4ExMode::Rejects),
    ("1.1.1.0b10", Ok(([1, 1, 1, 0], 7)), Ok(([1, 1, 1, 0], 7)), Ipv4ExMode::Rejects),
    ("1.1.1.-2", Err(6), Err(6), Ipv4ExMode::Same),
    ("1", Ok(([0, 0, 0, 1], 1)), Err(1), Ipv4ExMode::Same),
    ("-1", Err(0), Err(0), Ipv4ExMode::Same),
    ("1.2", Ok(([1, 0, 0, 2], 3)), Err(3), Ipv4ExMode::Same),
    ("1000.2000", Err(9), Err(9), Ipv4ExMode::Same),
    ("1.2.", Err(4), Err(4), Ipv4ExMode::Same),
    ("1..2", Err(3), Err(3), Ipv4ExMode::Same),
    ("1...2", Err(3), Err(3), Ipv4ExMode::Same),
    ("1.2.3", Ok(([1, 2, 0, 3], 5)), Err(5), Ipv4ExMode::Same),
    ("1.2.3.", Err(6), Err(6), Ipv4ExMode::Same),
    ("203569230", Ok(([12, 34, 56, 78], 9)), Err(9), Ipv4ExMode::Same),
    ("1.223756", Ok(([1, 3, 106, 12], 8)), Err(8), Ipv4ExMode::Same),
    ("3.4.756", Ok(([3, 4, 2, 244], 7)), Err(7), Ipv4ExMode::Same),
    ("756.3.4", Err(7), Err(7), Ipv4ExMode::Same),
    ("3.756.4", Err(7), Err(7), Ipv4ExMode::Same),
    ("3.4.756.1", Err(9), Err(9), Ipv4ExMode::Same),
    ("3.4.65536", Err(9), Err(9), Ipv4ExMode::Same),
    ("3.4.5.6.7", Err(7), Err(7), Ipv4ExMode::Same),
    ("3.4.5.+6", Err(6), Err(6), Ipv4ExMode::Same),
    (" 3.4.5.6", Err(0), Err(0), Ipv4ExMode::Same),
    ("\t3.4.5.6", Err(0), Err(0), Ipv4ExMode::Same),
    ("3.4.5.6 ", Ok(([3, 4, 5, 6], 7)), Ok(([3, 4, 5, 6], 7)), Ipv4ExMode::Rejects),
    ("3. 4.5.6", Err(2), Err(2), Ipv4ExMode::Same),
    (".", Err(1), Err(1), Ipv4ExMode::Same),
    ("..", Err(1), Err(1), Ipv4ExMode::Same),
    ("1.", Err(2), Err(2), Ipv4ExMode::Same),
    ("1..", Err(3), Err(3), Ipv4ExMode::Same),
    (".1", Err(1), Err(1), Ipv4ExMode::Same),
    (".1.", Err(1), Err(1), Ipv4ExMode::Same),
    (".1.2.3", Err(1), Err(1), Ipv4ExMode::Same),
    (".1.2.3.4", Err(1), Err(1), Ipv4ExMode::Same),
    ("0.1.2.3", Ok(([0, 1, 2, 3], 7)), Ok(([0, 1, 2, 3], 7)), Ipv4ExMode::Same),
    ("0.1.2.3.", Err(7), Err(7), Ipv4ExMode::Same),
    ("[0.1.2.3]", Err(0), Err(0), Ipv4ExMode::Same),
    ("0x00010203", Ok(([0, 1, 2, 3], 10)), Err(2), Ipv4ExMode::Same),
    ("0X00010203", Ok(([0, 1, 2, 3], 10)), Err(2), Ipv4ExMode::Same),
    ("0x1234", Ok(([0, 0, 18, 52], 6)), Err(2), Ipv4ExMode::Same),
    ("0x123456789", Ok(([35, 69, 103, 137], 11)), Err(2), Ipv4ExMode::Same),
    ("0x00010Q03", Ok(([0, 0, 0, 16], 7)), Err(2), Ipv4ExMode::Rejects),
    ("x00010203", Err(0), Err(0), Ipv4ExMode::Same),
    ("1234BEEF", Ok(([0, 0, 4, 210], 4)), Err(4), Ipv4ExMode::Rejects),
    ("017700000001", Ok(([127, 0, 0, 1], 12)), Err(1), Ipv4ExMode::Same),
    ("0777", Ok(([0, 0, 1, 255], 4)), Err(1), Ipv4ExMode::Same),
    ("::1", Err(0), Err(0), Ipv4ExMode::Same),
    (":1", Err(0), Err(0), Ipv4ExMode::Same),
];

type Ipv4StringExRow = (&'static str, Option<([u8; 4], u16)>);

/// Rows from Wine's `ipv4_ex_tests` table in
/// `test_RtlIpv4StringToAddressEx`, lines 1200-1220. Ports are host-order.
#[rustfmt::skip]
const IPV4_STRING_EX_ROWS: &[Ipv4StringExRow] = &[
    ("", None),
    (" ", None),
    ("1.1.1.1:", None),
    ("1.1.1.1+", None),
    ("1.1.1.1:1", Some(([1, 1, 1, 1], 1))),
    ("256.1.1.1:1", None),
    ("-1.1.1.1:1", None),
    ("0.0.0.0:0", None),
    ("0.0.0.0:1", Some(([0, 0, 0, 0], 1))),
    ("1.2.3.4:65535", Some(([1, 2, 3, 4], 65535))),
    ("1.2.3.4:65536", None),
    ("1.2.3.4:0xffff", Some(([1, 2, 3, 4], 65535))),
    ("1.2.3.4:0XfFfF", Some(([1, 2, 3, 4], 65535))),
    ("1.2.3.4:011064", Some(([1, 2, 3, 4], 4660))),
    ("1.2.3.4:1234a", None),
    ("1.2.3.4:1234+", None),
    ("1.2.3.4: 1234", None),
    ("1.2.3.4:\t1234", None),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ipv6ExMode {
    Same,
    Rejects,
    Skipped,
}

type Ipv6StringRow = (
    &'static str,
    Result<([u16; 8], usize), Option<usize>>,
    Ipv6ExMode,
);

/// Rows from Wine's `ipv6_tests` table, shared by
/// `test_RtlIpv6StringToAddress` and `test_RtlIpv6StringToAddressEx`,
/// lines 1323-1664. Wine stores IPv6 words byte-swapped; these values are
/// the network-order segments returned by `Ipv6Addr::segments`.
#[rustfmt::skip]
const IPV6_STRING_ROWS: &[Ipv6StringRow] = &[
    ("0000:0000:0000:0000:0000:0000:0000:0000", Ok(([0, 0, 0, 0, 0, 0, 0, 0], 39)), Ipv6ExMode::Same),
    ("0000:0000:0000:0000:0000:0000:0000:0001", Ok(([0, 0, 0, 0, 0, 0, 0, 0x1], 39)), Ipv6ExMode::Same),
    ("0:0:0:0:0:0:0:0", Ok(([0, 0, 0, 0, 0, 0, 0, 0], 15)), Ipv6ExMode::Same),
    ("0:0:0:0:0:0:0:1", Ok(([0, 0, 0, 0, 0, 0, 0, 0x1], 15)), Ipv6ExMode::Same),
    ("0:0:0:0:0:0:0::", Ok(([0, 0, 0, 0, 0, 0, 0, 0], 15)), Ipv6ExMode::Same),
    ("0:0:0:0:0:0:13.1.68.3", Ok(([0, 0, 0, 0, 0, 0, 0xd01, 0x4403], 21)), Ipv6ExMode::Same),
    ("0:0:0:0:0:0::", Ok(([0, 0, 0, 0, 0, 0, 0, 0], 13)), Ipv6ExMode::Same),
    ("0:0:0:0:0::", Ok(([0, 0, 0, 0, 0, 0, 0, 0], 11)), Ipv6ExMode::Same),
    ("0:0:0:0:0:FFFF:129.144.52.38", Ok(([0, 0, 0, 0, 0, 0xffff, 0x8190, 0x3426], 28)), Ipv6ExMode::Same),
    ("0::", Ok(([0, 0, 0, 0, 0, 0, 0, 0], 3)), Ipv6ExMode::Same),
    ("0:1:2:3:4:5:6:7", Ok(([0, 0x1, 0x2, 0x3, 0x4, 0x5, 0x6, 0x7], 15)), Ipv6ExMode::Same),
    ("1080:0:0:0:8:800:200c:417a", Ok(([0x1080, 0, 0, 0, 0x8, 0x800, 0x200c, 0x417a], 26)), Ipv6ExMode::Same),
    ("0:a:b:c:d:e:f::", Ok(([0, 0xa, 0xb, 0xc, 0xd, 0xe, 0xf, 0], 15)), Ipv6ExMode::Same),
    ("1111:2222:3333:4444:5555:6666:123.123.123.123", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0x7b7b, 0x7b7b], 45)), Ipv6ExMode::Same),
    ("1111:2222:3333:4444:5555:6666:7777:8888", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0x7777, 0x8888], 39)), Ipv6ExMode::Same),
    ("1111:2222:3333:4444:0x5555:6666:7777:8888", Err(Some(21)), Ipv6ExMode::Same),
    ("1111:2222:3333:4444:x555:6666:7777:8888", Err(Some(20)), Ipv6ExMode::Same),
    ("1111:2222:3333:4444:0r5555:6666:7777:8888", Err(Some(21)), Ipv6ExMode::Same),
    ("1111:2222:3333:4444:r5555:6666:7777:8888", Err(Some(20)), Ipv6ExMode::Same),
    ("1111:2222:3333:4444:5555:6666:7777::", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0x7777, 0], 36)), Ipv6ExMode::Same),
    ("1111:2222:3333:4444:5555:6666::", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0, 0], 31)), Ipv6ExMode::Same),
    ("1111:2222:3333:4444:5555:6666::8888", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0, 0x8888], 35)), Ipv6ExMode::Same),
    ("1111:2222:3333:4444:5555:6666::7777:8888", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0, 0x7777], 35)), Ipv6ExMode::Rejects),
    ("1111:2222:3333:4444:5555:6666:7777::8888", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0x7777, 0], 36)), Ipv6ExMode::Rejects),
    ("1111:2222:3333:4444:5555::", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0, 0, 0], 26)), Ipv6ExMode::Same),
    ("1111:2222:3333:4444:5555::123.123.123.123", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0, 0x7b7b, 0x7b7b], 41)), Ipv6ExMode::Same),
    ("1111:2222:3333:4444:5555::0x1.123.123.123", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0, 0, 0x1], 27)), Ipv6ExMode::Rejects),
    ("1111:2222:3333:4444:5555::0x88", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0, 0, 0x88], 27)), Ipv6ExMode::Rejects),
    ("1111:2222:3333:4444:5555::0X88", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0, 0, 0x88], 27)), Ipv6ExMode::Rejects),
    ("1111:2222:3333:4444:5555::0X", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0, 0, 0], 27)), Ipv6ExMode::Rejects),
    ("1111:2222:3333:4444:5555::0X88:7777", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0, 0, 0x88], 27)), Ipv6ExMode::Rejects),
    ("1111:2222:3333:4444:5555::0x8888", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0, 0, 0x8888], 27)), Ipv6ExMode::Rejects),
    ("1111:2222:3333:4444:5555::0x80000000", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0, 0, 0xffff], 27)), Ipv6ExMode::Rejects),
    ("1111:2222:3333:4444::5555:0x012345678", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0, 0, 0x5555, 0x5678], 27)), Ipv6ExMode::Rejects),
    ("1111:2222:3333:4444::5555:0x123456789", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0, 0, 0x5555, 0xffff], 27)), Ipv6ExMode::Rejects),
    ("1111:2222:3333:4444:5555:6666:0x12345678", Err(Some(31)), Ipv6ExMode::Rejects),
    ("1111:2222:3333:4444:5555:6666:7777:0x80000000", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0x7777, 0xffff], 36)), Ipv6ExMode::Rejects),
    ("1111:2222:3333:4444:5555:6666:7777:0x012345678", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0x7777, 0x5678], 36)), Ipv6ExMode::Rejects),
    ("1111:2222:3333:4444:5555:6666:7777:0x123456789", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0x7777, 0xffff], 36)), Ipv6ExMode::Rejects),
    ("111:222:333:444:555:666:777:0x123456789abcdef0", Ok(([0x111, 0x222, 0x333, 0x444, 0x555, 0x666, 0x777, 0xffff], 29)), Ipv6ExMode::Rejects),
    ("1111:2222:3333:4444:5555::08888", Err(Some(31)), Ipv6ExMode::Same),
    ("1111:2222:3333:4444:5555::08888::", Err(Some(31)), Ipv6ExMode::Same),
    ("1111:2222:3333:4444:5555:6666:7777:fffff:", Err(Some(40)), Ipv6ExMode::Same),
    ("1111:2222:3333:4444:5555:6666::fffff:", Err(Some(36)), Ipv6ExMode::Same),
    ("1111:2222:3333:4444:5555::fffff", Err(Some(31)), Ipv6ExMode::Same),
    ("1111:2222:3333:4444::fffff", Err(Some(26)), Ipv6ExMode::Same),
    ("1111:2222:3333::fffff", Err(Some(21)), Ipv6ExMode::Same),
    ("1111:2222:3333:4444:5555::7777:8888", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0, 0x7777, 0x8888], 35)), Ipv6ExMode::Same),
    ("1111:2222:3333:4444:5555::8888", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0, 0, 0x8888], 30)), Ipv6ExMode::Same),
    ("1111::", Ok(([0x1111, 0, 0, 0, 0, 0, 0, 0], 6)), Ipv6ExMode::Same),
    ("1111::123.123.123.123", Ok(([0x1111, 0, 0, 0, 0, 0, 0x7b7b, 0x7b7b], 21)), Ipv6ExMode::Same),
    ("1111::3333:4444:5555:6666:123.123.123.123", Ok(([0x1111, 0, 0x3333, 0x4444, 0x5555, 0x6666, 0x7b7b, 0x7b7b], 41)), Ipv6ExMode::Same),
    ("1111::3333:4444:5555:6666:7777:8888", Ok(([0x1111, 0, 0x3333, 0x4444, 0x5555, 0x6666, 0x7777, 0x8888], 35)), Ipv6ExMode::Same),
    ("1111::4444:5555:6666:123.123.123.123", Ok(([0x1111, 0, 0, 0x4444, 0x5555, 0x6666, 0x7b7b, 0x7b7b], 36)), Ipv6ExMode::Same),
    ("1111::4444:5555:6666:7777:8888", Ok(([0x1111, 0, 0, 0x4444, 0x5555, 0x6666, 0x7777, 0x8888], 30)), Ipv6ExMode::Same),
    ("1111::5555:6666:123.123.123.123", Ok(([0x1111, 0, 0, 0, 0x5555, 0x6666, 0x7b7b, 0x7b7b], 31)), Ipv6ExMode::Same),
    ("1111::5555:6666:7777:8888", Ok(([0x1111, 0, 0, 0, 0x5555, 0x6666, 0x7777, 0x8888], 25)), Ipv6ExMode::Same),
    ("1111::6666:123.123.123.123", Ok(([0x1111, 0, 0, 0, 0, 0x6666, 0x7b7b, 0x7b7b], 26)), Ipv6ExMode::Same),
    ("1111::6666:7777:8888", Ok(([0x1111, 0, 0, 0, 0, 0x6666, 0x7777, 0x8888], 20)), Ipv6ExMode::Same),
    ("1111::7777:8888", Ok(([0x1111, 0, 0, 0, 0, 0, 0x7777, 0x8888], 15)), Ipv6ExMode::Same),
    ("1111::8888", Ok(([0x1111, 0, 0, 0, 0, 0, 0, 0x8888], 10)), Ipv6ExMode::Same),
    ("1:2:3:4:5:6:1.2.3.4", Ok(([0x1, 0x2, 0x3, 0x4, 0x5, 0x6, 0x102, 0x304], 19)), Ipv6ExMode::Same),
    ("1:2:3:4:5:6:7:8", Ok(([0x1, 0x2, 0x3, 0x4, 0x5, 0x6, 0x7, 0x8], 15)), Ipv6ExMode::Same),
    ("1:2:3:4:5:6::", Ok(([0x1, 0x2, 0x3, 0x4, 0x5, 0x6, 0, 0], 13)), Ipv6ExMode::Same),
    ("1:2:3:4:5:6::8", Ok(([0x1, 0x2, 0x3, 0x4, 0x5, 0x6, 0, 0x8], 14)), Ipv6ExMode::Same),
    ("2001:0000:1234:0000:0000:C1C0:ABCD:0876", Ok(([0x2001, 0, 0x1234, 0, 0, 0xc1c0, 0xabcd, 0x876], 39)), Ipv6ExMode::Same),
    ("2001:0000:4136:e378:8000:63bf:3fff:fdd2", Ok(([0x2001, 0, 0x4136, 0xe378, 0x8000, 0x63bf, 0x3fff, 0xfdd2], 39)), Ipv6ExMode::Same),
    ("2001:0db8:0:0:0:0:1428:57ab", Ok(([0x2001, 0xdb8, 0, 0, 0, 0, 0x1428, 0x57ab], 27)), Ipv6ExMode::Same),
    ("2001:0db8:1234:ffff:ffff:ffff:ffff:ffff", Ok(([0x2001, 0xdb8, 0x1234, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff], 39)), Ipv6ExMode::Same),
    ("2001::CE49:7601:2CAD:DFFF:7C94:FFFE", Ok(([0x2001, 0, 0xce49, 0x7601, 0x2cad, 0xdfff, 0x7c94, 0xfffe], 35)), Ipv6ExMode::Same),
    ("2001:db8:85a3::8a2e:370:7334", Ok(([0x2001, 0xdb8, 0x85a3, 0, 0, 0x8a2e, 0x370, 0x7334], 28)), Ipv6ExMode::Same),
    ("3ffe:0b00:0000:0000:0001:0000:0000:000a", Ok(([0x3ffe, 0xb00, 0, 0, 0x1, 0, 0, 0xa], 39)), Ipv6ExMode::Same),
    ("::", Ok(([0, 0, 0, 0, 0, 0, 0, 0], 2)), Ipv6ExMode::Same),
    ("::%16", Ok(([0, 0, 0, 0, 0, 0, 0, 0], 2)), Ipv6ExMode::Same),
    ("::/16", Ok(([0, 0, 0, 0, 0, 0, 0, 0], 2)), Ipv6ExMode::Rejects),
    ("::01234", Err(Some(7)), Ipv6ExMode::Same),
    ("::0", Ok(([0, 0, 0, 0, 0, 0, 0, 0], 3)), Ipv6ExMode::Same),
    ("::0:0", Ok(([0, 0, 0, 0, 0, 0, 0, 0], 5)), Ipv6ExMode::Same),
    ("::0:0:0", Ok(([0, 0, 0, 0, 0, 0, 0, 0], 7)), Ipv6ExMode::Same),
    ("::0:0:0:0", Ok(([0, 0, 0, 0, 0, 0, 0, 0], 9)), Ipv6ExMode::Same),
    ("::0:0:0:0:0", Ok(([0, 0, 0, 0, 0, 0, 0, 0], 11)), Ipv6ExMode::Same),
    ("::0:0:0:0:0:0", Ok(([0, 0, 0, 0, 0, 0, 0, 0], 13)), Ipv6ExMode::Same),
    ("::0:0:0:0:0:0:0", Ok(([0, 0, 0, 0, 0, 0, 0, 0], 15)), Ipv6ExMode::Same),
    ("::0:a:b:c:d:e:f", Ok(([0, 0, 0xa, 0xb, 0xc, 0xd, 0xe, 0xf], 15)), Ipv6ExMode::Same),
    ("::123.123.123.123", Ok(([0, 0, 0, 0, 0, 0, 0x7b7b, 0x7b7b], 17)), Ipv6ExMode::Same),
    ("ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff", Ok(([0xffff, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff], 39)), Ipv6ExMode::Same),
    ("':10.0.0.1", Err(Some(0)), Ipv6ExMode::Same),
    ("-1", Err(Some(0)), Ipv6ExMode::Same),
    ("02001:0000:1234:0000:0000:C1C0:ABCD:0876", Err(None), Ipv6ExMode::Same),
    ("2001:00000:1234:0000:0000:C1C0:ABCD:0876", Err(None), Ipv6ExMode::Same),
    ("2001:0000:01234:0000:0000:C1C0:ABCD:0876", Err(None), Ipv6ExMode::Same),
    ("2001:0000::01234.0", Err(None), Ipv6ExMode::Same),
    ("2001:0::b.0", Ok(([0x2001, 0, 0, 0, 0, 0, 0, 0xb], 9)), Ipv6ExMode::Rejects),
    ("2001::0:b.0", Ok(([0x2001, 0, 0, 0, 0, 0, 0, 0xb], 9)), Ipv6ExMode::Rejects),
    ("1.2.3.4", Err(Some(7)), Ipv6ExMode::Same),
    ("1.2.3.4:1111::5555", Err(Some(7)), Ipv6ExMode::Same),
    ("1.2.3.4::5555", Err(Some(7)), Ipv6ExMode::Same),
    ("11112222:3333:4444:5555:6666:1.2.3.4", Err(None), Ipv6ExMode::Same),
    ("11112222:3333:4444:5555:6666:7777:8888", Err(None), Ipv6ExMode::Same),
    ("1111", Err(Some(4)), Ipv6ExMode::Same),
    ("0x1111", Err(Some(1)), Ipv6ExMode::Same),
    ("1111:22223333:4444:5555:6666:1.2.3.4", Err(None), Ipv6ExMode::Same),
    ("1111:22223333:4444:5555:6666:7777:8888", Err(None), Ipv6ExMode::Same),
    ("1111:123456789:4444:5555:6666:7777:8888", Err(None), Ipv6ExMode::Same),
    ("1111:1234567890abcdef0:4444:5555:6666:7777:888", Err(None), Ipv6ExMode::Same),
    ("1111:2222:", Err(Some(10)), Ipv6ExMode::Same),
    ("1111:2222:1.2.3.4", Err(Some(17)), Ipv6ExMode::Same),
    ("1111:2222:3333", Err(Some(14)), Ipv6ExMode::Same),
    ("1111:2222:3333:4444:5555:6666::1.2.3.4", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0, 0x1], 32)), Ipv6ExMode::Rejects),
    ("1111:2222:3333:4444:5555:6666:7777:1.2.3.4", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0x7777, 0x1], 36)), Ipv6ExMode::Rejects),
    ("1111:2222:3333:4444:5555:6666:7777:8888:", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0x7777, 0x8888], 39)), Ipv6ExMode::Rejects),
    ("1111:2222:3333:4444:5555:6666:7777:8888:1.2.3.4", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0x7777, 0x8888], 39)), Ipv6ExMode::Rejects),
    ("1111:2222:3333:4444:5555:6666:7777:8888:9999", Ok(([0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0x7777, 0x8888], 39)), Ipv6ExMode::Rejects),
    ("1111:2222:::", Ok(([0x1111, 0x2222, 0, 0, 0, 0, 0, 0], 11)), Ipv6ExMode::Rejects),
    ("1111::5555:", Err(Some(11)), Ipv6ExMode::Same),
    ("1111::3333:4444:5555:6666:7777::", Ok(([0x1111, 0, 0, 0x3333, 0x4444, 0x5555, 0x6666, 0x7777], 30)), Ipv6ExMode::Rejects),
    ("1111:2222:::4444:5555:6666:1.2.3.4", Ok(([0x1111, 0x2222, 0, 0, 0, 0, 0, 0], 11)), Ipv6ExMode::Rejects),
    ("1111::3333::5555:6666:1.2.3.4", Ok(([0x1111, 0, 0, 0, 0, 0, 0, 0x3333], 10)), Ipv6ExMode::Rejects),
    ("12345::6:7:8", Err(None), Ipv6ExMode::Same),
    ("1::001.2.3.4", Ok(([0x1, 0, 0, 0, 0, 0, 0x102, 0x304], 12)), Ipv6ExMode::Same),
    ("1::1.002.3.4", Ok(([0x1, 0, 0, 0, 0, 0, 0x102, 0x304], 12)), Ipv6ExMode::Same),
    ("1::0001.2.3.4", Err(None), Ipv6ExMode::Same),
    ("1::1.0002.3.4", Err(None), Ipv6ExMode::Same),
    ("1::1.2.256.4", Err(None), Ipv6ExMode::Same),
    ("1::1.2.4294967296.4", Err(None), Ipv6ExMode::Same),
    ("1::1.2.18446744073709551616.4", Err(None), Ipv6ExMode::Same),
    ("1::1.2.3.256", Err(Some(12)), Ipv6ExMode::Same),
    ("1::1.2.3.4294967296", Err(Some(19)), Ipv6ExMode::Same),
    ("1::1.2.3.18446744073709551616", Err(Some(29)), Ipv6ExMode::Same),
    ("1::1.2.3.300", Err(Some(12)), Ipv6ExMode::Same),
    ("1::1.2.3.300.", Err(Some(12)), Ipv6ExMode::Same),
    ("1::1.2::1", Err(Some(6)), Ipv6ExMode::Same),
    ("1::1.2.3.4::1", Ok(([0x1, 0, 0, 0, 0, 0, 0x102, 0x304], 10)), Ipv6ExMode::Rejects),
    ("1::1.", Err(Some(5)), Ipv6ExMode::Same),
    ("1::1.2", Err(Some(6)), Ipv6ExMode::Same),
    ("1::1.2.", Err(Some(7)), Ipv6ExMode::Same),
    ("1::1.2.3", Err(Some(8)), Ipv6ExMode::Same),
    ("1::1.2.3.", Err(Some(9)), Ipv6ExMode::Same),
    ("1::1.2.3.4", Ok(([0x1, 0, 0, 0, 0, 0, 0x102, 0x304], 10)), Ipv6ExMode::Same),
    ("1::1.2.3.900", Err(Some(12)), Ipv6ExMode::Same),
    ("1::1.2.300.4", Err(None), Ipv6ExMode::Same),
    ("1::1.256.3.4", Err(None), Ipv6ExMode::Same),
    ("1::1.256:3.4", Err(Some(8)), Ipv6ExMode::Same),
    ("1::1.2a.3.4", Err(Some(6)), Ipv6ExMode::Same),
    ("1::256.2.3.4", Err(None), Ipv6ExMode::Same),
    ("1::1a.2.3.4", Ok(([0x1, 0, 0, 0, 0, 0, 0, 0x1a], 5)), Ipv6ExMode::Rejects),
    ("1::2::3", Ok(([0x1, 0, 0, 0, 0, 0, 0, 0x2], 4)), Ipv6ExMode::Rejects),
    ("2001:0000:1234: 0000:0000:C1C0:ABCD:0876", Err(Some(15)), Ipv6ExMode::Same),
    ("2001:0000:1234:0000:0000:C1C0:ABCD:0876  0", Ok(([0x2001, 0, 0x1234, 0, 0, 0xc1c0, 0xabcd, 0x876], 39)), Ipv6ExMode::Rejects),
    ("2001:1:1:1:1:1:255Z255X255Y255", Err(Some(18)), Ipv6ExMode::Same),
    ("2001::FFD3::57ab", Ok(([0x2001, 0, 0, 0, 0, 0, 0, 0xffd3], 10)), Ipv6ExMode::Rejects),
    (":", Err(Some(0)), Ipv6ExMode::Same),
    (":1111:2222:3333:4444:5555:6666:1.2.3.4", Err(Some(0)), Ipv6ExMode::Same),
    (":1111:2222:3333:4444:5555:6666:7777:8888", Err(Some(0)), Ipv6ExMode::Same),
    (":1111::", Err(Some(0)), Ipv6ExMode::Same),
    ("::-1", Ok(([0, 0, 0, 0, 0, 0, 0, 0], 2)), Ipv6ExMode::Rejects),
    ("::12345678", Err(Some(10)), Ipv6ExMode::Same),
    ("::123456789", Err(Some(11)), Ipv6ExMode::Same),
    ("::1234567890abcdef0", Err(Some(19)), Ipv6ExMode::Same),
    ("::0x80000000", Ok(([0, 0, 0, 0, 0, 0, 0, 0xffff], 3)), Ipv6ExMode::Rejects),
    ("::0x012345678", Ok(([0, 0, 0, 0, 0, 0, 0, 0x5678], 3)), Ipv6ExMode::Rejects),
    ("::0x123456789", Ok(([0, 0, 0, 0, 0, 0, 0, 0xffff], 3)), Ipv6ExMode::Rejects),
    ("::0x1234567890abcdef0", Ok(([0, 0, 0, 0, 0, 0, 0, 0xffff], 3)), Ipv6ExMode::Rejects),
    ("::.", Ok(([0, 0, 0, 0, 0, 0, 0, 0], 2)), Ipv6ExMode::Rejects),
    ("::..", Ok(([0, 0, 0, 0, 0, 0, 0, 0], 2)), Ipv6ExMode::Rejects),
    ("::...", Ok(([0, 0, 0, 0, 0, 0, 0, 0], 2)), Ipv6ExMode::Rejects),
    ("XXXX:XXXX:XXXX:XXXX:XXXX:XXXX:1.2.3.4", Err(Some(0)), Ipv6ExMode::Same),
    ("[::]", Err(Some(0)), Ipv6ExMode::Skipped),
];

type Ipv6StringExRow = (&'static str, Option<([u16; 8], u32, u16)>);

/// Rows from Wine's `ipv6_ex_tests` table in
/// `test_RtlIpv6StringToAddressEx`, lines 2087-2153. IPv6 words are
/// converted to network-order segments and ports from `htons` to host order.
#[rustfmt::skip]
const IPV6_STRING_EX_ROWS: &[Ipv6StringExRow] = &[
    ("[::]", Some(([0, 0, 0, 0, 0, 0, 0, 0], 0, 0))),
    ("[::1]:8080", Some(([0, 0, 0, 0, 0, 0, 0, 0x1], 0, 8080))),
    ("[::1]:0x80", Some(([0, 0, 0, 0, 0, 0, 0, 0x1], 0, 128))),
    ("[::1]:0X80", Some(([0, 0, 0, 0, 0, 0, 0, 0x1], 0, 128))),
    ("[::1]:080", None),
    ("[::1]:800000000080", None),
    ("[FEDC:BA98:7654:3210:FEDC:BA98:7654:3210]:80", Some(([0xfedc, 0xba98, 0x7654, 0x3210, 0xfedc, 0xba98, 0x7654, 0x3210], 0, 80))),
    ("[1080:0:0:0:8:800:200C:417A]:1234", Some(([0x1080, 0, 0, 0, 0x8, 0x800, 0x200c, 0x417a], 0, 1234))),
    ("[3ffe:2a00:100:7031::1]:8080", Some(([0x3ffe, 0x2a00, 0x100, 0x7031, 0, 0, 0, 0x1], 0, 8080))),
    ("[ 3ffe:2a00:100:7031::1]:8080", None),
    ("[3ffe:2a00:100:7031::1 ]:8080", None),
    ("[3ffe:2a00:100:7031::1].8080", None),
    ("[1080::8:800:200C:417A]:8080", Some(([0x1080, 0, 0, 0, 0x8, 0x800, 0x200c, 0x417a], 0, 8080))),
    ("[1080::8:800:200C:417A]!8080", None),
    ("[::FFFF:129.144.52.38]:80", Some(([0, 0, 0, 0, 0, 0xffff, 0x8190, 0x3426], 0, 80))),
    ("[::FFFF:129.144.52.38]:-80", None),
    ("[::FFFF:129.144.52.38]:999999999999", None),
    ("[::FFFF:129.144.52.38%-8]:80", None),
    ("[::FFFF:129.144.52.38]:80", Some(([0, 0, 0, 0, 0, 0xffff, 0x8190, 0x3426], 0, 80))),
    ("[12345::6:7:8]:80", None),
    ("[ff01::8:800:200C:417A%16]:8080", Some(([0xff01, 0, 0, 0, 0x8, 0x800, 0x200c, 0x417a], 16, 8080))),
    ("[ff01::8:800:200C:417A%100]:8080", Some(([0xff01, 0, 0, 0, 0x8, 0x800, 0x200c, 0x417a], 100, 8080))),
    ("[ff01::8:800:200C:417A%1000]:8080", Some(([0xff01, 0, 0, 0, 0x8, 0x800, 0x200c, 0x417a], 1000, 8080))),
    ("[ff01::8:800:200C:417A%10000]:8080", Some(([0xff01, 0, 0, 0, 0x8, 0x800, 0x200c, 0x417a], 10000, 8080))),
    ("[ff01::8:800:200C:417A%1000000]:8080", Some(([0xff01, 0, 0, 0, 0x8, 0x800, 0x200c, 0x417a], 1000000, 8080))),
    ("[ff01::8:800:200C:417A%4294967295]:8080", Some(([0xff01, 0, 0, 0, 0x8, 0x800, 0x200c, 0x417a], 4294967295, 8080))),
    ("[ff01::8:800:200C:417A%4294967296]:8080", None),
    ("[ff01::8:800:200C:417A%-1]:8080", None),
    ("[ff01::8:800:200C:417A%0]:8080", Some(([0xff01, 0, 0, 0, 0x8, 0x800, 0x200c, 0x417a], 0, 8080))),
    ("[ff01::8:800:200C:417A%1", None),
    ("[ff01::8:800:200C:417A%0x1000]:8080", None),
    ("[ff01::8:800:200C:417A/16]:8080", None),
];

/// Port of Wine's `test_RtlIpv4AddressToStringEx`, lines 879-1000, for the
/// ANSI formatter. Wine's four sizes per port are a large capacity, the exact
/// fit, one byte short, and two bytes short. The short sizes must fail and
/// report the required size.
#[test]
fn test_rtl_ipv4_address_to_string_ex_a() {
    for (port, expected) in [(80, "1.2.3.4:80"), (0, "1.2.3.4")] {
        let required_size = expected.len() + 1;
        for (capacity, succeeds) in [
            (30, true),
            (required_size, true),
            (required_size - 1, false),
            (required_size - 2, false),
        ] {
            let mut buffer = [b'#'; 30];
            let mut buffer_size = capacity;
            let result = rtl_ipv4_address_to_string_ex_a(
                Ipv4Addr::new(1, 2, 3, 4),
                port,
                &mut buffer,
                &mut buffer_size,
            );
            assert_eq!(
                buffer_size, required_size,
                "capacity {capacity} should report the required size {required_size} including NUL"
            );
            if succeeds {
                assert_eq!(
                    result,
                    Ok(()),
                    "capacity {capacity} should fit {expected:?}"
                );
                assert_eq!(
                    &buffer[..expected.len()],
                    expected.as_bytes(),
                    "the formatter should emit {expected:?}"
                );
                assert_eq!(
                    buffer[expected.len()],
                    0,
                    "the formatter should NUL-terminate {expected:?}"
                );
            } else {
                assert_eq!(
                    result,
                    Err(RtlStrError::InvalidParameter),
                    "capacity {capacity} should be too small for {expected:?}"
                );
            }
        }
    }
}

#[test]
fn ours_ipv4_address_to_string_ex_a_reports_required_size_without_writing() {
    let mut buffer = [b'#'; 30];
    let original = buffer;
    let mut buffer_size = "1.2.3.4:80".len();

    assert_eq!(
        rtl_ipv4_address_to_string_ex_a(
            Ipv4Addr::new(1, 2, 3, 4),
            80,
            &mut buffer,
            &mut buffer_size,
        ),
        Err(RtlStrError::InvalidParameter),
        "a buffer without space for NUL should return invalid parameter"
    );
    assert_eq!(
        buffer_size,
        "1.2.3.4:80".len() + 1,
        "a short caller capacity should be updated to the required size"
    );
    assert_eq!(
        buffer, original,
        "a short caller capacity should leave destination bytes unchanged"
    );

    let mut short_slice = [b'#'; 4];
    let original_slice = short_slice;
    let mut slice_capacity = 30;
    assert_eq!(
        rtl_ipv4_address_to_string_ex_a(
            Ipv4Addr::new(1, 2, 3, 4),
            80,
            &mut short_slice,
            &mut slice_capacity,
        ),
        Err(RtlStrError::InvalidParameter),
        "an undersized Rust slice should return invalid parameter safely"
    );
    assert_eq!(
        slice_capacity,
        "1.2.3.4:80".len() + 1,
        "an undersized Rust slice should report the required byte count"
    );
    assert_eq!(
        short_slice, original_slice,
        "an undersized Rust slice should remain unchanged"
    );
}

/// Port of Wine's `test_RtlIpv4AddressToString`, lines 841-877.
#[test]
fn test_rtl_ipv4_address_to_string_a_returns_terminator_offset() {
    let mut buffer = [b'#'; 20];
    let terminator_offset = rtl_ipv4_address_to_string_a(Ipv4Addr::new(1, 2, 3, 4), &mut buffer)
        .expect("a valid IPv4 output buffer should format");

    assert_eq!(
        terminator_offset, 7,
        "the returned offset should point at the terminating NUL"
    );
    assert_eq!(
        &buffer[..=terminator_offset],
        b"1.2.3.4\0",
        "the output should contain the IPv4 address followed by NUL"
    );
}

#[test]
fn ours_ipv4_address_to_string_a_rejects_short_buffer() {
    let mut buffer = [b'#'; 7];
    let original = buffer;
    assert_eq!(
        rtl_ipv4_address_to_string_a(Ipv4Addr::new(1, 2, 3, 4), &mut buffer),
        Err(RtlStrError::InvalidParameter),
        "an output without room for the NUL should fail safely"
    );
    assert_eq!(
        buffer, original,
        "a short address output buffer should remain unchanged"
    );
}

/// Not from Wine: Wine's `test_RtlIpv4AddressToString` only calls the ANSI formatter.
#[test]
fn ours_ipv4_address_to_string_w_returns_terminator_offset() {
    let mut buffer = [0x23; 20];
    let address = Ipv4Addr::new(255, 255, 255, 255);
    let terminator_offset = rtl_ipv4_address_to_string_w(address, &mut buffer)
        .expect("a full-size IPv4 output buffer should format");
    let expected = utf16("255.255.255.255\0");

    assert_eq!(terminator_offset, 15);
    assert_eq!(&buffer[..=terminator_offset], expected.as_slice());
}

#[test]
fn ours_ipv4_address_to_string_w_rejects_short_buffer() {
    let mut buffer = [0x23; 15];
    let original = buffer;
    assert_eq!(
        rtl_ipv4_address_to_string_w(Ipv4Addr::new(255, 255, 255, 255), &mut buffer),
        Err(RtlStrError::InvalidParameter),
        "an output without room for the terminating NUL should fail safely"
    );
    assert_eq!(
        buffer, original,
        "a short UTF-16 address output buffer should remain unchanged"
    );
}

/// Not from Wine.
#[test]
fn ours_ipv4_address_to_string() {
    let mut buffer = [0u16; 32];
    assert_eq!(
        rtl_ipv4_address_to_string_ex(Ipv4Addr::new(1, 2, 3, 4), 80, &mut buffer),
        Ok(())
    );
    assert_eq!(nul_text(&buffer), "1.2.3.4:80");

    let mut small = [0u16; 10];
    assert_eq!(
        rtl_ipv4_address_to_string_ex(Ipv4Addr::new(1, 2, 3, 4), 80, &mut small),
        Err(RtlStrError::InvalidParameter)
    );
}

/// Expected text, scope, host-order port, and segments for one row of Wine's
/// `test_RtlIpv6AddressToStringEx` table.
type Ipv6FormatExRow = (&'static str, u32, u16, [u16; 8]);

/// Rows from Wine's `test_RtlIpv6AddressToStringEx`, lines 1817-1868. The
/// Wine test stores ports with `htons`; the port values here are host-order,
/// and IPv6 words are swapped to network-order segments.
#[rustfmt::skip]
const IPV6_FORMAT_EX_ROWS: &[Ipv6FormatExRow] = &[
    ("::13.1.68.3", 0, 0, [0, 0, 0, 0, 0, 0, 0xd01, 0x4403]),
    ("::13.1.68.3%1", 1, 0, [0, 0, 0, 0, 0, 0, 0xd01, 0x4403]),
    ("::13.1.68.3%4294949819", 4294949819, 0, [0, 0, 0, 0, 0, 0, 0xd01, 0x4403]),
    ("[::13.1.68.3%4294949819]:65518", 4294949819, 65518, [0, 0, 0, 0, 0, 0, 0xd01, 0x4403]),
    ("[::13.1.68.3%4294949819]:256", 4294949819, 256, [0, 0, 0, 0, 0, 0, 0xd01, 0x4403]),
    ("[::13.1.68.3]:256", 0, 256, [0, 0, 0, 0, 0, 0, 0xd01, 0x4403]),
    ("::1:d01:4403", 0, 0, [0, 0, 0, 0, 0, 0x1, 0xd01, 0x4403]),
    ("::1:d01:4403%1", 1, 0, [0, 0, 0, 0, 0, 0x1, 0xd01, 0x4403]),
    ("::1:d01:4403%4294949819", 4294949819, 0, [0, 0, 0, 0, 0, 0x1, 0xd01, 0x4403]),
    ("[::1:d01:4403%4294949819]:65518", 4294949819, 65518, [0, 0, 0, 0, 0, 0x1, 0xd01, 0x4403]),
    ("[::1:d01:4403%4294949819]:256", 4294949819, 256, [0, 0, 0, 0, 0, 0x1, 0xd01, 0x4403]),
    ("[::1:d01:4403]:256", 0, 256, [0, 0, 0, 0, 0, 0x1, 0xd01, 0x4403]),
    ("1111:2222:3333:4444:0:5efe:129.144.52.38", 0, 0, [0x1111, 0x2222, 0x3333, 0x4444, 0, 0x5efe, 0x8190, 0x3426]),
    ("1111:2222:3333:4444:0:5efe:129.144.52.38%1", 1, 0, [0x1111, 0x2222, 0x3333, 0x4444, 0, 0x5efe, 0x8190, 0x3426]),
    ("1111:2222:3333:4444:0:5efe:129.144.52.38%4294949819", 4294949819, 0, [0x1111, 0x2222, 0x3333, 0x4444, 0, 0x5efe, 0x8190, 0x3426]),
    ("[1111:2222:3333:4444:0:5efe:129.144.52.38%4294949819]:65518", 4294949819, 65518, [0x1111, 0x2222, 0x3333, 0x4444, 0, 0x5efe, 0x8190, 0x3426]),
    ("[1111:2222:3333:4444:0:5efe:129.144.52.38%4294949819]:256", 4294949819, 256, [0x1111, 0x2222, 0x3333, 0x4444, 0, 0x5efe, 0x8190, 0x3426]),
    ("[1111:2222:3333:4444:0:5efe:129.144.52.38]:256", 0, 256, [0x1111, 0x2222, 0x3333, 0x4444, 0, 0x5efe, 0x8190, 0x3426]),
    ("::1", 0, 0, [0, 0, 0, 0, 0, 0, 0, 0x1]),
    ("::1%1", 1, 0, [0, 0, 0, 0, 0, 0, 0, 0x1]),
    ("::1%4294949819", 4294949819, 0, [0, 0, 0, 0, 0, 0, 0, 0x1]),
    ("[::1%4294949819]:65518", 4294949819, 65518, [0, 0, 0, 0, 0, 0, 0, 0x1]),
    ("[::1%4294949819]:256", 4294949819, 256, [0, 0, 0, 0, 0, 0, 0, 0x1]),
    ("[::1]:256", 0, 256, [0, 0, 0, 0, 0, 0, 0, 0x1]),
    ("1111:2222:3333:4444:5555:6666:7b7b:7b7b", 0, 0, [0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0x7b7b, 0x7b7b]),
    ("1111:2222:3333:4444:5555:6666:7b7b:7b7b%1", 1, 0, [0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0x7b7b, 0x7b7b]),
    ("1111:2222:3333:4444:5555:6666:7b7b:7b7b%4294949819", 4294949819, 0, [0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0x7b7b, 0x7b7b]),
    ("[1111:2222:3333:4444:5555:6666:7b7b:7b7b%4294949819]:65518", 4294949819, 65518, [0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0x7b7b, 0x7b7b]),
    ("[1111:2222:3333:4444:5555:6666:7b7b:7b7b%4294949819]:256", 4294949819, 256, [0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0x7b7b, 0x7b7b]),
    ("[1111:2222:3333:4444:5555:6666:7b7b:7b7b]:256", 0, 256, [0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0x7b7b, 0x7b7b]),
    ("1111::", 0, 0, [0x1111, 0, 0, 0, 0, 0, 0, 0]),
    ("1111::%1", 1, 0, [0x1111, 0, 0, 0, 0, 0, 0, 0]),
    ("1111::%4294949819", 4294949819, 0, [0x1111, 0, 0, 0, 0, 0, 0, 0]),
    ("[1111::%4294949819]:65518", 4294949819, 65518, [0x1111, 0, 0, 0, 0, 0, 0, 0]),
    ("[1111::%4294949819]:256", 4294949819, 256, [0x1111, 0, 0, 0, 0, 0, 0, 0]),
    ("[1111::]:256", 0, 256, [0x1111, 0, 0, 0, 0, 0, 0, 0]),
    ("2001::ffd3", 0, 0, [0x2001, 0, 0, 0, 0, 0, 0, 0xffd3]),
    ("2001::ffd3%1", 1, 0, [0x2001, 0, 0, 0, 0, 0, 0, 0xffd3]),
    ("2001::ffd3%4294949819", 4294949819, 0, [0x2001, 0, 0, 0, 0, 0, 0, 0xffd3]),
    ("[2001::ffd3%4294949819]:65518", 4294949819, 65518, [0x2001, 0, 0, 0, 0, 0, 0, 0xffd3]),
    ("[2001::ffd3%4294949819]:256", 4294949819, 256, [0x2001, 0, 0, 0, 0, 0, 0, 0xffd3]),
    ("[2001::ffd3]:256", 0, 256, [0x2001, 0, 0, 0, 0, 0, 0, 0xffd3]),
];

/// Port of Wine's `test_RtlIpv6AddressToStringEx`, lines 1805-1922, over the
/// `tests` table at lines 1817-1868.
#[test]
fn test_rtl_ipv6_address_to_string_ex_a() {
    let mut buffer = [b'#'; 70];
    let mut buffer_size = buffer.len();
    let initial_result = rtl_ipv6_address_to_string_ex_a(
        &Ipv6Addr::UNSPECIFIED,
        0,
        0,
        &mut buffer,
        &mut buffer_size,
    );
    assert_eq!(
        initial_result,
        Ok(()),
        "the unspecified IPv6 address should format successfully"
    );
    assert_eq!(
        buffer_size, 3,
        "the unspecified address should report two characters and NUL"
    );
    assert_eq!(
        &buffer[..buffer_size],
        b"::\0",
        "the unspecified address should format as \"::\" followed by NUL"
    );

    buffer.fill(b'#');
    buffer_size = 2;
    let short_result = rtl_ipv6_address_to_string_ex_a(
        &Ipv6Addr::UNSPECIFIED,
        0,
        0,
        &mut buffer,
        &mut buffer_size,
    );
    assert_eq!(
        short_result,
        Err(RtlStrError::InvalidParameter),
        "capacity two should be too small for \"::\" and NUL"
    );
    assert_eq!(
        buffer[0], b'#',
        "an undersized buffer should not be modified"
    );
    assert_eq!(
        buffer_size, 3,
        "an undersized buffer should report the required size"
    );

    for &(expected, scope, port, segments) in IPV6_FORMAT_EX_ROWS {
        buffer.fill(b'#');
        buffer_size = buffer.len();
        let address = Ipv6Addr::from(segments);
        let row_result =
            rtl_ipv6_address_to_string_ex_a(&address, scope, port, &mut buffer, &mut buffer_size);
        assert_eq!(
            row_result,
            Ok(()),
            "Wine's IPv6 address {expected:?} should format successfully"
        );
        assert_eq!(
            buffer_size,
            expected.len() + 1,
            "Wine's IPv6 address {expected:?} should report its length including NUL"
        );
        assert_eq!(
            &buffer[..expected.len()],
            expected.as_bytes(),
            "Wine's IPv6 address should format as {expected:?}"
        );
        assert_eq!(
            buffer[expected.len()],
            0,
            "Wine's IPv6 address {expected:?} should be NUL-terminated"
        );
    }
}

/// Not from Wine: Wine's `test_RtlIpv6AddressToStringEx` does not include this
/// mapped-IPv4 address with a scope and port.
#[test]
fn ours_ipv6_address_to_string_ex_a_formats_mapped_ipv4() {
    let address = Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0x0102, 0x0304);
    let expected = "[::ffff:1.2.3.4%4294949819]:65518";
    let mut buffer = [b'#'; 70];
    let mut buffer_size = buffer.len();

    assert_eq!(
        rtl_ipv6_address_to_string_ex_a(
            &address,
            0xffff_bbbb,
            65_518,
            &mut buffer,
            &mut buffer_size,
        ),
        Ok(()),
        "a mapped IPv4 address with a scope and port should format"
    );
    assert_eq!(
        buffer_size,
        expected.len() + 1,
        "the mapped IPv4 address should report its length including NUL"
    );
    assert_eq!(
        &buffer[..expected.len()],
        expected.as_bytes(),
        "the mapped IPv4 address should retain its dotted tail, scope, and port"
    );
    assert_eq!(
        buffer[expected.len()],
        0,
        "the mapped IPv4 output should be NUL-terminated"
    );
}

#[test]
fn ours_ipv6_address_to_string_ex_a_reports_required_size_without_writing() {
    let mut buffer = [b'#'; 70];
    let original = buffer;
    let mut buffer_size = 2;

    assert_eq!(
        rtl_ipv6_address_to_string_ex_a(
            &Ipv6Addr::from([0_u8; 16]),
            0,
            0,
            &mut buffer,
            &mut buffer_size,
        ),
        Err(RtlStrError::InvalidParameter),
        "a capacity short by the NUL byte should return invalid parameter"
    );
    assert_eq!(
        buffer_size, 3,
        "the short buffer should report the IPv6 unspecified address size"
    );
    assert_eq!(
        buffer, original,
        "an undersized capacity should leave the destination unchanged"
    );
}

/// Not from Wine: Wine's `test_RtlIpv6AddressToString` only calls the ANSI formatter.
#[test]
fn ours_ipv6_address_to_string_w_returns_terminator_offset() {
    let mut buffer = [0x23; 47];
    let terminator_offset = rtl_ipv6_address_to_string_w(&Ipv6Addr::LOCALHOST, &mut buffer)
        .expect("the IPv6 address buffer should satisfy Wine's 46-unit contract");
    let expected = utf16("::1\0");

    assert_eq!(terminator_offset, 3);
    assert_eq!(&buffer[..=terminator_offset], expected.as_slice());
    assert_eq!(buffer[45], 0, "Wine clears the final address-buffer unit");
    assert_eq!(
        buffer[46], 0x23,
        "the unit after Wine's buffer remains untouched"
    );
}

#[test]
fn ours_ipv6_address_to_string_w_rejects_short_buffer() {
    let mut buffer = [0x23; 45];
    let original = buffer;
    assert_eq!(
        rtl_ipv6_address_to_string_w(&Ipv6Addr::LOCALHOST, &mut buffer),
        Err(RtlStrError::InvalidParameter),
        "the safe wrapper requires space for Wine's index-45 NUL write"
    );
    assert_eq!(
        buffer, original,
        "a short destination should remain unchanged"
    );
}

/// Port of Wine's `test_RtlIpv6AddressToString`, lines 1681-1803, over the
/// `tests` table at lines 1691-1772. The buffer is 50 bytes as in Wine.
#[test]
fn test_rtl_ipv6_address_to_string_a_returns_terminator_offset() {
    let mut buffer = [b'#'; 50];
    buffer[49] = 0;
    assert_eq!(
        rtl_ipv6_address_to_string_a(&Ipv6Addr::UNSPECIFIED, &mut buffer),
        Ok(2),
        "the unspecified address should format as \"::\" with its terminator at offset 2"
    );
    assert_eq!(
        &buffer[..=2],
        b"::\0",
        "the unspecified address should be followed by NUL"
    );

    for &(text, segments) in IPV6_FORMAT_ROWS {
        buffer.fill(b'#');
        buffer[49] = 0;
        let terminator_offset =
            rtl_ipv6_address_to_string_a(&Ipv6Addr::from(segments), &mut buffer)
                .expect("a 50-byte buffer should hold every Wine IPv6 text");
        assert_eq!(
            terminator_offset,
            text.len(),
            "the terminator should follow {text:?}"
        );
        assert_eq!(
            &buffer[..=terminator_offset],
            format!("{text}\0").as_bytes(),
            "the output should be {text:?} followed by NUL"
        );
        assert_eq!(
            buffer[45], 0,
            "Wine clears the final address-buffer byte for {text:?}"
        );
        assert_eq!(
            buffer[46], b'#',
            "the byte after Wine's address buffer should remain untouched for {text:?}"
        );
    }
}

#[test]
fn ours_ipv6_address_to_string_a_rejects_short_buffer() {
    let mut buffer = [0x23; 45];
    let original = buffer;
    assert_eq!(
        rtl_ipv6_address_to_string_a(&Ipv6Addr::LOCALHOST, &mut buffer),
        Err(RtlStrError::InvalidParameter),
        "the safe wrapper requires space for Wine's index-45 NUL write"
    );
    assert_eq!(
        buffer, original,
        "a short destination should remain unchanged"
    );
}

/// Not from Wine.
#[test]
fn ours_ipv6_address_to_string() {
    let mut buffer = [0u16; 32];
    assert_eq!(
        rtl_ipv6_address_to_string_ex(&Ipv6Addr::LOCALHOST, 0, 80, &mut buffer),
        Ok(())
    );
    assert_eq!(nul_text(&buffer), "[::1]:80");

    let mut small = [0u16; 7];
    assert_eq!(
        rtl_ipv6_address_to_string_ex(&Ipv6Addr::LOCALHOST, 0, 80, &mut small),
        Err(RtlStrError::InvalidParameter)
    );
}

#[test]
fn ours_error_status_maps_each_variant_to_ntstatus() {
    use mpf_ntdll::ntstatus::{
        STATUS_ACCESS_VIOLATION, STATUS_BUFFER_OVERFLOW, STATUS_BUFFER_TOO_SMALL,
        STATUS_INVALID_PARAMETER, STATUS_NAME_TOO_LONG, STATUS_NOT_FOUND,
    };

    let rows = [
        (RtlStrError::InvalidParameter, STATUS_INVALID_PARAMETER),
        (RtlStrError::NameTooLong, STATUS_NAME_TOO_LONG),
        (RtlStrError::BufferOverflow, STATUS_BUFFER_OVERFLOW),
        (RtlStrError::BufferTooSmall, STATUS_BUFFER_TOO_SMALL),
        (RtlStrError::NotFound, STATUS_NOT_FOUND),
        (RtlStrError::AccessViolation, STATUS_ACCESS_VIOLATION),
    ];
    for (error, status) in rows {
        assert_eq!(
            error.status(),
            status,
            "each RTL error should map to its NTSTATUS"
        );
    }
}

#[test]
fn ours_error_display_formats_each_variant() {
    let rows = [
        (RtlStrError::InvalidParameter, "invalid parameter"),
        (RtlStrError::NameTooLong, "name too long"),
        (RtlStrError::BufferOverflow, "buffer overflow"),
        (RtlStrError::BufferTooSmall, "buffer too small"),
        (RtlStrError::NotFound, "not found"),
        (RtlStrError::AccessViolation, "access violation"),
    ];
    for (error, display) in rows {
        assert_eq!(
            error.to_string(),
            display,
            "each RTL error should have its documented display"
        );
    }
}

#[test]
fn ours_address_parse_error_has_position_display() {
    assert_eq!(
        AddressParseError { position: 7 }.to_string(),
        "invalid address at position 7",
        "an address parse error should display its failing input position"
    );
}

#[test]
fn ours_compare_string_handles_null_buffer_as_empty_bytes() {
    let empty_buffer = AnsiString {
        length: 2,
        maximum_length: 2,
        buffer: None,
    };
    assert_eq!(
        rtl_compare_string(&empty_buffer, &ansi_of("abc"), false),
        -1,
        "a NULL ANSI buffer should compare as empty bytes and then by declared length"
    );
}

#[test]
fn ours_append_empty_source_accepts_null_destination_buffer() {
    let mut destination = AnsiString {
        length: 0,
        maximum_length: 0,
        buffer: None,
    };
    assert_eq!(
        rtl_append_asciiz_to_string(&mut destination, Some(b"")),
        Ok(()),
        "appending an empty source should not require destination storage"
    );
}

#[test]
fn ours_append_empty_unicode_source_accepts_null_destination_buffer() {
    let mut destination = UnicodeString {
        length: 0,
        maximum_length: 0,
        buffer: None,
    };
    assert_eq!(
        rtl_append_unicode_to_string(&mut destination, Some(&[])),
        Ok(()),
        "appending an empty Unicode source should not require destination storage"
    );
    assert_eq!(
        destination.length, 0,
        "appending an empty Unicode source should preserve the destination length"
    );
}

#[test]
fn ours_unicode_compare_folds_supported_latin1_units() {
    assert_eq!(
        rtl_compare_unicode_string(&ustr(&[0x00E9]), &ustr(&[0x00C9]), true),
        0,
        "case-insensitive descriptor comparison should fold Latin-1 accents"
    );
    assert_eq!(
        rtl_compare_unicode_strings(&[0x00E9], &[0x00C9], true),
        0,
        "case-insensitive slice comparison should use the same upcase subset"
    );
}

#[test]
fn ours_unicode_compare_does_not_fold_non_latin1_units() {
    assert_eq!(
        rtl_compare_unicode_string(&ustr(&[0x0161]), &ustr(&[0x0160]), true),
        1,
        "case-insensitive comparison should leave non-Latin-1 units unchanged"
    );
}

#[test]
fn ours_copy_string_none_clears_length() {
    let mut destination = ansi_of("text");
    assert_eq!(
        rtl_copy_string(&mut destination, None),
        Ok(()),
        "a missing ANSI source should copy successfully"
    );
    assert_eq!(
        destination.length, 0,
        "copying a missing ANSI source should clear destination length"
    );
}

#[test]
fn ours_copy_unicode_none_clears_length() {
    let mut destination = ustr_of("text");
    assert_eq!(
        rtl_copy_unicode_string(&mut destination, None),
        Ok(()),
        "a missing Unicode source should copy successfully"
    );
    assert_eq!(
        destination.length, 0,
        "copying a missing Unicode source should clear destination length"
    );
}

#[test]
fn ours_copy_string_reports_missing_destination_storage() {
    let source = ansi_of("src");
    let mut destination = AnsiString {
        length: 0,
        maximum_length: 3,
        buffer: None,
    };

    assert_eq!(
        rtl_copy_string(&mut destination, Some(&source)),
        Err(RtlStrError::AccessViolation),
        "copying nonempty ANSI text without destination storage should report access violation"
    );
}

#[test]
fn ours_copy_unicode_reports_missing_destination_storage() {
    let source = ustr_of("a");
    let mut destination = UnicodeString {
        length: 0,
        maximum_length: 2,
        buffer: None,
    };

    assert_eq!(
        rtl_copy_unicode_string(&mut destination, Some(&source)),
        Err(RtlStrError::AccessViolation),
        "copying nonempty Unicode text without destination storage should report access violation"
    );
}

#[test]
fn ours_copy_unicode_reports_missing_terminator_storage() {
    let source = ustr_of("a");
    let mut destination = UnicodeString {
        length: 0,
        maximum_length: 4,
        buffer: Some(vec![0; 1]),
    };

    assert_eq!(
        rtl_copy_unicode_string(&mut destination, Some(&source)),
        Err(RtlStrError::AccessViolation),
        "a declared Unicode terminator slot without backing storage should report access violation"
    );
    assert_eq!(
        destination.length, 0,
        "a failed Unicode terminator write should leave the destination length unchanged"
    );
    assert_eq!(
        destination.buffer,
        Some(utf16("a")),
        "the text copied before a failed terminator write should remain in the buffer"
    );
}

#[test]
fn ours_copy_unicode_exact_fit_does_not_write_a_nul() {
    let source = ustr_of("abc");
    let mut destination = UnicodeString {
        length: 0,
        maximum_length: 6,
        buffer: Some(vec![0x7777; 3]),
    };
    assert_eq!(
        rtl_copy_unicode_string(&mut destination, Some(&source)),
        Ok(()),
        "an exact-fit Unicode copy should succeed"
    );
    assert_eq!(
        destination.length, 6,
        "an exact-fit Unicode copy should set the byte length"
    );
    assert_eq!(
        destination.buffer,
        Some(utf16("abc")),
        "an exact-fit Unicode copy should not require a NUL slot"
    );
}

#[test]
fn ours_duplicate_unicode_wraps_maximum_length_when_adding_nul() {
    let source = UnicodeString {
        length: u16::MAX - 1,
        maximum_length: u16::MAX - 1,
        buffer: Some(vec![u16::from(b'a'); usize::from(u16::MAX - 1) / 2]),
    };
    let duplicate = rtl_duplicate_unicode_string(1, Some(&source))
        .expect("Wine duplicates the string and wraps its 16-bit maximum length");

    assert_eq!(
        duplicate.length,
        u16::MAX - 1,
        "the duplicate should retain the source's byte length"
    );
    assert_eq!(
        duplicate.maximum_length, 0,
        "the NUL-extended 65,536-byte maximum should wrap to zero"
    );
    let duplicate_buffer = duplicate
        .buffer
        .as_deref()
        .expect("the duplicate should own its allocated buffer");
    assert_eq!(
        duplicate_buffer.len(),
        usize::from(u16::MAX - 1) / 2 + 1,
        "the backing allocation should retain space for the NUL"
    );
    assert_eq!(
        duplicate_buffer.first().copied(),
        Some(u16::from(b'a')),
        "the duplicated contents should start with the source data"
    );
    assert_eq!(
        duplicate_buffer.last().copied(),
        Some(0),
        "the allocated final unit should contain the NUL"
    );
}

#[test]
fn ours_duplicate_unicode_missing_source_is_invalid_parameter() {
    assert_eq!(
        rtl_duplicate_unicode_string(0, None),
        Err(RtlStrError::InvalidParameter),
        "duplicating a missing Unicode source should report an invalid parameter"
    );
}

#[test]
fn ours_duplicate_unicode_nonempty_null_buffer_is_access_violation() {
    let source = UnicodeString {
        length: 2,
        maximum_length: 2,
        buffer: None,
    };
    assert_eq!(
        rtl_duplicate_unicode_string(0, Some(&source)),
        Err(RtlStrError::AccessViolation),
        "duplicating a nonempty Unicode string without storage should report access violation"
    );
}

#[test]
fn ours_erase_unicode_null_buffer_preserves_length() {
    let mut text = UnicodeString {
        length: 2,
        maximum_length: 2,
        buffer: None,
    };
    rtl_erase_unicode_string(&mut text);
    assert_eq!(
        text.length, 2,
        "erasing a Unicode string without storage should leave its length unchanged"
    );
}

#[test]
fn ours_init_ansi_ex_handles_missing_and_boundary_lengths() {
    assert_eq!(
        rtl_init_ansi_string_ex(None),
        Ok(AnsiString::default()),
        "a missing ANSI input should initialize an empty string"
    );
    assert_eq!(
        rtl_init_ansi_string_ex(Some(&vec![b'a'; 0xFFFE]))
            .expect("the maximum allowed ANSI input should initialize")
            .length,
        0xFFFE,
        "the maximum ANSI input should retain its full length"
    );
    assert_eq!(
        rtl_init_ansi_string_ex(Some(&vec![b'a'; 0xFFFF])),
        Err(RtlStrError::NameTooLong),
        "an ANSI input beyond the allowed length should be rejected"
    );
}

#[test]
fn ours_equal_domain_name_ignores_ascii_case() {
    assert!(
        rtl_equal_domain_name(&ustr_of("Domain"), &ustr_of("dOMAIN")),
        "equal domain names should match regardless of ASCII case"
    );
}

#[test]
fn ours_equal_domain_name_rejects_different_names() {
    assert!(
        !rtl_equal_domain_name(&ustr_of("Domain"), &ustr_of("Other")),
        "different domain names should not match"
    );
}

#[test]
fn ours_find_unicode_char_rejects_unsupported_flags() {
    assert_eq!(
        rtl_find_char_in_unicode_string(4, &ustr_of("abc"), &ustr_of("a")),
        Err(RtlStrError::NotFound),
        "unsupported Unicode search flags should return not found"
    );
    assert_eq!(
        rtl_find_char_in_unicode_string(-1, &ustr_of("abc"), &ustr_of("a")),
        Err(RtlStrError::NotFound),
        "negative Unicode search flags should return not found"
    );
}

#[test]
fn ours_is_text_unicode_short_buffers_clear_requested_flags() {
    for bytes in [&[][..], &[0x41][..]] {
        let mut flags = 0x7f;
        assert!(
            !rtl_is_text_unicode(bytes, Some(&mut flags)),
            "buffers shorter than one UTF-16 unit should not be Unicode text"
        );
        assert_eq!(flags, 0, "short-buffer detection should clear output flags");
    }
}

#[test]
fn ours_is_text_unicode_empty_input_clears_flags() {
    let mut flags = 0x1234;
    assert!(
        !rtl_is_text_unicode(&[], Some(&mut flags)),
        "an empty buffer should not be recognized as Unicode text"
    );
    assert_eq!(flags, 0, "an empty buffer should clear the output flags");
    assert!(
        !rtl_is_text_unicode(&[], None),
        "an empty buffer without a flags output should still be rejected"
    );
}

#[test]
fn ours_is_text_unicode_detects_bom_signature() {
    let mut flags = 0x8;
    assert!(
        rtl_is_text_unicode(&[0xFF, 0xFE, 0x41, 0x00], Some(&mut flags)),
        "a UTF-16 little-endian BOM should be recognized as Unicode text"
    );
    assert_eq!(
        flags, 0x8,
        "unrequested signature flags should not be added to the returned flags"
    );
}

#[test]
fn ours_ipv4_parser_accepts_non_strict_hex_and_octal_components() {
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("0x1A.0.0.1"), false),
        Ok((Ipv4Addr::new(26, 0, 0, 1), 0)),
        "non-strict IPv4 parsing should accept hexadecimal components"
    );
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("0377.0.0.1"), false),
        Ok((Ipv4Addr::new(255, 0, 0, 1), 0)),
        "non-strict IPv4 parsing should accept octal components"
    );
}

#[test]
fn ours_ipv4_parser_rejects_empty_and_strict_non_decimal_components() {
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("1..2.3"), false),
        Err(AddressParseError { position: 3 }),
        "an empty IPv4 component should fail at its separator"
    );
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("0x1A.0.0.1"), true),
        Err(AddressParseError { position: 2 }),
        "strict IPv4 parsing should reject hexadecimal components"
    );
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("0377.0.0.1"), true),
        Err(AddressParseError { position: 1 }),
        "strict IPv4 parsing should reject leading-zero octal components"
    );
}

#[test]
fn ours_ipv4_parser_handles_zero_and_numeric_overflow() {
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("0.0.0.0"), true),
        Ok((Ipv4Addr::UNSPECIFIED, 0)),
        "zero-valued IPv4 components should parse successfully"
    );
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("4294967296"), false),
        Err(AddressParseError { position: 9 }),
        "an overflowing IPv4 component should fail at the overflowing digit"
    );
}

#[test]
fn ours_ipv4_parser_rejects_excess_fields_and_incomplete_strict_addresses() {
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("1.2.3.4.5"), false),
        Err(AddressParseError { position: 7 }),
        "a fifth IPv4 field should be rejected at its separator"
    );
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("1.2.3"), true),
        Err(AddressParseError { position: 5 }),
        "strict IPv4 parsing should require four fields"
    );
}

#[test]
fn ours_ipv4_parser_supports_compact_three_field_addresses() {
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("1.2.3"), false),
        Ok((Ipv4Addr::new(1, 2, 0, 3), 0)),
        "three-field IPv4 notation should place the final field in the low 16 bits"
    );
}

#[test]
fn ours_ipv4_parser_validates_compact_field_ranges() {
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("1.2.65536"), false),
        Err(AddressParseError { position: 9 }),
        "a three-field IPv4 tail beyond 16 bits should be rejected"
    );
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("1.16777216"), false),
        Err(AddressParseError { position: 10 }),
        "a two-field IPv4 tail beyond 24 bits should be rejected"
    );
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("1.16777215"), false),
        Ok((Ipv4Addr::new(1, 255, 255, 255), 0)),
        "the maximum two-field IPv4 tail should be accepted"
    );
}

#[test]
fn ours_ipv4_parser_rejects_first_octet_above_byte_range() {
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("256.1.1.1"), false),
        Err(AddressParseError { position: 9 }),
        "the first IPv4 octet should be limited to one byte"
    );
}

#[test]
fn ours_ipv4_parser_rejects_second_octet_above_byte_range() {
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("1.256.1.1"), false),
        Err(AddressParseError { position: 9 }),
        "the second IPv4 octet should be limited to one byte"
    );
}

#[test]
fn ours_ipv4_parser_rejects_third_octet_above_byte_range() {
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("1.1.256.1"), false),
        Err(AddressParseError { position: 9 }),
        "the third IPv4 octet should be limited to one byte"
    );
}

#[test]
fn ours_ipv4_parser_rejects_fourth_octet_above_byte_range() {
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("1.1.1.256"), false),
        Err(AddressParseError { position: 9 }),
        "the fourth IPv4 octet should be limited to one byte"
    );
}

#[test]
fn ours_ipv4_parser_rejects_compact_first_octet_above_byte_range() {
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("256.1.2"), false),
        Err(AddressParseError { position: 7 }),
        "the first octet in three-field IPv4 notation should be limited to one byte"
    );
}

#[test]
fn ours_ipv4_parser_rejects_compact_second_octet_above_byte_range() {
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("1.256.2"), false),
        Err(AddressParseError { position: 7 }),
        "the second octet in three-field IPv4 notation should be limited to one byte"
    );
}

#[test]
fn ours_ipv4_parser_rejects_two_field_first_octet_above_byte_range() {
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("256.1"), false),
        Err(AddressParseError { position: 5 }),
        "the first octet in two-field IPv4 notation should be limited to one byte"
    );
}

#[test]
fn ours_ipv4_parser_accepts_maximum_single_field_address() {
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("4294967295"), false),
        Ok((Ipv4Addr::BROADCAST, 0)),
        "the maximum single-field IPv4 address should parse as broadcast"
    );
}

#[test]
fn ours_ipv4_parser_rejects_invalid_port_and_trailing_text_in_ex_mode() {
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("1.2.3.4:0"), false),
        Err(AddressParseError { position: 9 }),
        "IPv4 port zero should be rejected"
    );
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("1.2.3.4:"), false),
        Err(AddressParseError { position: 8 }),
        "an IPv4 port without a value should be rejected at the missing value"
    );
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("1.2.3.4 "), false),
        Err(AddressParseError { position: 7 }),
        "strictly consumed IPv4 input should reject trailing whitespace"
    );
}

#[test]
fn ours_ipv4_non_ex_parser_returns_address_terminator() {
    assert_eq!(
        rtl_ipv4_string_to_address(&utf16("1.2.3.4"), false),
        Ok((Ipv4Addr::new(1, 2, 3, 4), 7)),
        "the non-Ex IPv4 parser should return the address terminator"
    );
}

#[test]
fn ours_ipv4_non_ex_parser_validates_but_does_not_consume_valid_port() {
    assert_eq!(
        rtl_ipv4_string_to_address(&utf16("1.2.3.4:80"), false),
        Ok((Ipv4Addr::new(1, 2, 3, 4), 7)),
        "the non-Ex IPv4 parser should validate but not consume a valid port"
    );
}

#[test]
fn ours_ipv4_non_ex_parser_rejects_zero_port() {
    assert_eq!(
        rtl_ipv4_string_to_address(&utf16("1.2.3.4:0"), false),
        Err(AddressParseError { position: 9 }),
        "the non-Ex IPv4 parser should reject port zero"
    );
}

#[test]
fn ours_ipv4_non_ex_parser_leaves_trailing_text_unconsumed() {
    assert_eq!(
        rtl_ipv4_string_to_address(&utf16("1.2.3.4tail"), false),
        Ok((Ipv4Addr::new(1, 2, 3, 4), 7)),
        "the non-Ex IPv4 parser should return before unrelated trailing text"
    );
}

/// Port of Wine's `test_RtlIpv4StringToAddress`, lines 1122-1187, using its
/// `ipv4_tests` rows from lines 1008-1105.
#[test]
fn test_rtl_ipv4_string_to_address() {
    for &(input, expected_nonstrict, expected_strict, _) in IPV4_STRING_ROWS {
        let nonstrict_result = rtl_ipv4_string_to_address_a(input.as_bytes(), false)
            .map(|(address, terminator)| (address.octets(), terminator))
            .map_err(|error| error.position);
        assert_eq!(
            nonstrict_result, expected_nonstrict,
            "{input:?} should match Wine's non-strict IPv4 result and byte terminator"
        );

        let strict_result = rtl_ipv4_string_to_address_a(input.as_bytes(), true)
            .map(|(address, terminator)| (address.octets(), terminator))
            .map_err(|error| error.position);
        assert_eq!(
            strict_result, expected_strict,
            "{input:?} should match Wine's strict IPv4 result and byte terminator"
        );
    }
}

/// Not from Wine: Wine's `test_RtlIpv4StringToAddress` does not check an ANSI
/// input containing trailing arbitrary text or an embedded NUL.
#[test]
fn ours_ipv4_string_to_address_a_returns_byte_terminator() {
    let address = Ipv4Addr::new(1, 2, 3, 4);
    assert_eq!(
        rtl_ipv4_string_to_address_a(b"1.2.3.4tail", false),
        Ok((address, 7)),
        "the ANSI parser should report a byte offset before trailing text"
    );
    assert_eq!(
        rtl_ipv4_string_to_address_a(b"1.2.3.4:80", true),
        Ok((address, 7)),
        "a validated port should not move the address terminator"
    );
    assert_eq!(
        rtl_ipv4_string_to_address_a(b"1.2.3.4\0ignored", false),
        Ok((address, 7)),
        "the ANSI parser should stop at the first NUL"
    );
}

#[test]
fn ours_ipv4_ansi_parser_reports_byte_failure_position() {
    assert_eq!(
        rtl_ipv4_string_to_address_a(b"1.2.3.x", false),
        Err(AddressParseError { position: 6 }),
        "ANSI parse errors should report byte positions"
    );
}

/// Port of Wine's `test_RtlIpv4StringToAddressEx`, lines 1189-1305, using its
/// `ipv4_tests` and `ipv4_ex_tests` tables.
#[test]
fn test_rtl_ipv4_string_to_address_ex() {
    for &(input, expected_nonstrict, expected_strict, ex_mode) in IPV4_STRING_ROWS {
        for (strict, expected_non_ex) in [(false, expected_nonstrict), (true, expected_strict)] {
            let expected_address = match (ex_mode, expected_non_ex) {
                (Ipv4ExMode::Same, Ok((address, _))) => Some(address),
                (Ipv4ExMode::Same | Ipv4ExMode::Rejects, _) => None,
            };
            let actual_ex = rtl_ipv4_string_to_address_ex_a(input.as_bytes(), strict);
            if let Some(expected_address_value) = expected_address {
                let (actual_address, _) =
                    actual_ex.expect("an IPv4 row accepted by Wine's Ex table should parse");
                assert_eq!(
                    actual_address.octets(),
                    expected_address_value,
                    "Wine's Ex parser should return the expected address for {input:?}, strict={strict}"
                );
            } else {
                assert!(
                    actual_ex.is_err(),
                    "Wine's Ex parser should reject {input:?}, strict={strict}"
                );
            }
        }
    }

    for &(input, expected) in IPV4_STRING_EX_ROWS {
        for strict in [false, true] {
            let actual_ex = rtl_ipv4_string_to_address_ex_a(input.as_bytes(), strict);
            if let Some((expected_address, expected_port)) = expected {
                let (actual_address, actual_port) =
                    actual_ex.expect("a successful Wine IPv4 Ex row should parse");
                assert_eq!(
                    (actual_address.octets(), actual_port),
                    (expected_address, expected_port),
                    "Wine's IPv4 Ex row {input:?} should return its address and host-order port"
                );
            } else {
                assert!(
                    actual_ex.is_err(),
                    "Wine's invalid IPv4 Ex row {input:?} should be rejected"
                );
            }
        }
    }
}

/// Not from Wine: Wine's `test_RtlIpv4StringToAddressEx` does not check embedded
/// NULs or arbitrary trailing text after a valid address.
#[test]
fn ours_ipv4_string_to_address_ex_a_consumes_input() {
    let address = Ipv4Addr::new(1, 2, 3, 4);
    assert_eq!(
        rtl_ipv4_string_to_address_ex_a(b"1.2.3.4", false),
        Ok((address, 0)),
        "an address without a port should report host-order port zero"
    );
    assert_eq!(
        rtl_ipv4_string_to_address_ex_a(b"1.2.3.4:0xffff", true),
        Ok((address, u16::MAX)),
        "the ANSI Ex parser should accept hexadecimal ports in strict mode"
    );
    assert_eq!(
        rtl_ipv4_string_to_address_ex_a(b"1.2.3.4\0ignored", false),
        Ok((address, 0)),
        "the ANSI Ex parser should stop at the first NUL"
    );
    assert_eq!(
        rtl_ipv4_string_to_address_ex_a(b"1.2.3.4tail", false),
        Err(AddressParseError { position: 7 }),
        "the Ex parser should reject trailing bytes"
    );
    assert_eq!(
        rtl_ipv4_string_to_address_ex_a(b"1.2.3.4:0", false),
        Err(AddressParseError { position: 9 }),
        "the Ex parser should reject port zero"
    );
}

#[test]
fn ours_ipv4_formatter_omits_zero_port() {
    let mut buffer = [0u16; 32];
    assert_eq!(
        rtl_ipv4_address_to_string_ex(Ipv4Addr::new(1, 2, 3, 4), 0, &mut buffer),
        Ok(()),
        "formatting IPv4 without a port should succeed"
    );
    assert_eq!(
        nul_text(&buffer),
        "1.2.3.4",
        "a zero IPv4 port should be omitted"
    );
}

#[test]
fn ours_ipv6_parser_rejects_brackets_and_single_leading_colon_without_ex_mode() {
    assert_eq!(
        rtl_ipv6_string_to_address(&utf16("[::1]")),
        Err(AddressParseError { position: 0 }),
        "the non-Ex IPv6 parser should reject bracketed input"
    );
    assert_eq!(
        rtl_ipv6_string_to_address(&utf16(":1")),
        Err(AddressParseError { position: 0 }),
        "the IPv6 parser should reject a single leading colon"
    );
}

#[test]
fn ours_ipv6_parser_accepts_compressed_addresses() {
    assert_eq!(
        rtl_ipv6_string_to_address(&utf16("1::")),
        Ok((Ipv6Addr::new(1, 0, 0, 0, 0, 0, 0, 0), 3)),
        "a trailing IPv6 compression marker should fill the remaining words with zeroes"
    );
    assert_eq!(
        rtl_ipv6_string_to_address(&utf16("::")),
        Ok((Ipv6Addr::UNSPECIFIED, 2)),
        "an all-zero compressed IPv6 address should parse"
    );
    assert_eq!(
        rtl_ipv6_string_to_address_ex(&utf16("1::")),
        Ok((Ipv6Addr::new(1, 0, 0, 0, 0, 0, 0, 0), 0, 0)),
        "the Ex IPv6 parser should accept a trailing compression marker"
    );
}

#[test]
fn ours_ipv6_parser_accepts_wide_digits_after_an_ascii_hex_starter() {
    assert_eq!(
        rtl_ipv6_string_to_address(&utf16("1\u{0660}:2:3:4:5:6:7:8")),
        Ok((Ipv6Addr::new(0x10, 2, 3, 4, 5, 6, 7, 8), 16)),
        "an IPv6 component should use Wine wcstoul's wide-digit table after its ASCII starter"
    );
}

#[test]
fn ours_ipv6_parser_rejects_uncompressed_short_or_oversized_words() {
    assert_eq!(
        rtl_ipv6_string_to_address(&utf16("g")),
        Err(AddressParseError { position: 0 }),
        "an IPv6 address starting with a non-hexadecimal unit should be rejected"
    );
    assert_eq!(
        rtl_ipv6_string_to_address(&utf16("1234")),
        Err(AddressParseError { position: 4 }),
        "an uncompressed IPv6 address should require eight words"
    );
    assert_eq!(
        rtl_ipv6_string_to_address(&utf16("12345::1")),
        Err(AddressParseError { position: 5 }),
        "an IPv6 word longer than four digits should be rejected"
    );
    assert_eq!(
        rtl_ipv6_string_to_address(&utf16("1:2:3:4:5:6:7:12345")),
        Err(AddressParseError { position: 19 }),
        "an oversized final IPv6 word should be rejected"
    );
}

#[test]
fn ours_ipv6_parser_accepts_zero_x_final_field_only_after_gap() {
    assert_eq!(
        rtl_ipv6_string_to_address(&utf16("::0x12345")),
        Ok((Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 0x2345), 3)),
        "the non-Ex IPv6 parser should accept a long hexadecimal final field after compression"
    );
    assert_eq!(
        rtl_ipv6_string_to_address_ex(&utf16("::0x12345")),
        Err(AddressParseError { position: 9 }),
        "the Ex IPv6 parser should reject the nonstandard zero-x form"
    );
    assert_eq!(
        rtl_ipv6_string_to_address(&utf16("1:0x12345")),
        Err(AddressParseError { position: 3 }),
        "a long zero-x field without compression should be rejected"
    );
}

#[test]
fn ours_ipv6_parser_rejects_compression_that_cannot_fit_embedded_ipv4() {
    assert_eq!(
        rtl_ipv6_string_to_address(&utf16("1:2:3:4:1.2.3.x")),
        Err(AddressParseError { position: 14 }),
        "an embedded IPv4 tail with a nonnumeric final octet should be rejected"
    );
    assert_eq!(
        rtl_ipv6_string_to_address(&utf16("1:2:3:4:5:6:1.2")),
        Err(AddressParseError { position: 15 }),
        "an incomplete embedded IPv4 address should be rejected"
    );
    assert_eq!(
        rtl_ipv6_string_to_address(&utf16("1:2:3:4:5:6:1.2.3.256")),
        Err(AddressParseError { position: 21 }),
        "an embedded IPv4 octet above 255 should be rejected"
    );
    assert_eq!(
        rtl_ipv6_string_to_address(&utf16("1:2:3:4:5:1.2.3.4")),
        Err(AddressParseError { position: 17 }),
        "an IPv4 tail that leaves an uncompressed IPv6 address short should be rejected"
    );
}

#[test]
fn ours_ipv6_parser_rejects_bad_ipv4_tail_and_overfull_compression() {
    assert_eq!(
        rtl_ipv6_string_to_address(&utf16("::12345")),
        Err(AddressParseError { position: 7 }),
        "an oversized IPv6 word after compression should be rejected"
    );
    assert_eq!(
        rtl_ipv6_string_to_address(&utf16("1:2:3:4:5:6:7:8:")),
        Ok((Ipv6Addr::new(1, 2, 3, 4, 5, 6, 7, 8), 15)),
        "the non-Ex IPv6 parser should return the position after eight words"
    );
}

#[test]
fn ours_ipv6_parser_rejects_short_uncompressed_word_lists() {
    assert_eq!(
        rtl_ipv6_string_to_address(&utf16("1:2:3:4:5:6:7")),
        Err(AddressParseError { position: 13 }),
        "an uncompressed IPv6 address with seven words should be rejected"
    );
    assert_eq!(
        rtl_ipv6_string_to_address(&utf16("1:2:3:4:1.2.3.4")),
        Err(AddressParseError { position: 15 }),
        "an embedded IPv4 tail should not make a short uncompressed IPv6 address valid"
    );
}

#[test]
fn ours_ipv6_ex_parser_rejects_bad_brackets_ports_and_trailing_text() {
    assert_eq!(
        rtl_ipv6_string_to_address_ex(&utf16("[::1")),
        Err(AddressParseError { position: 4 }),
        "the Ex IPv6 parser should require a closing bracket"
    );
    assert_eq!(
        rtl_ipv6_string_to_address_ex(&utf16("[::1]:")),
        Err(AddressParseError { position: 6 }),
        "the Ex IPv6 parser should reject a missing port value"
    );
    assert_eq!(
        rtl_ipv6_string_to_address_ex(&utf16("[::1]:0")),
        Err(AddressParseError { position: 7 }),
        "the Ex IPv6 parser should reject port zero"
    );
    assert_eq!(
        rtl_ipv6_string_to_address_ex(&utf16("[::1]:65536")),
        Err(AddressParseError { position: 11 }),
        "the Ex IPv6 parser should reject a port larger than 16 bits"
    );
    assert_eq!(
        rtl_ipv6_string_to_address_ex(&utf16("::1 ")),
        Err(AddressParseError { position: 3 }),
        "the Ex IPv6 parser should reject trailing whitespace"
    );
}

#[test]
fn ours_ipv6_ex_parser_accepts_brackets_without_port() {
    assert_eq!(
        rtl_ipv6_string_to_address_ex(&utf16("[::1]")),
        Ok((Ipv6Addr::LOCALHOST, 0, 0)),
        "the Ex IPv6 parser should accept a bracketed address without a port"
    );
}

#[test]
fn ours_ipv6_non_ex_parser_reports_failure_position() {
    assert_eq!(
        rtl_ipv6_string_to_address(&utf16("12345")),
        Err(AddressParseError { position: 5 }),
        "the non-Ex IPv6 parser should report the end of an oversized standalone word"
    );
}

/// Port of Wine's `test_RtlIpv6StringToAddress`, lines 1961-2043, using the
/// `ipv6_tests` rows from lines 1323-1664.
#[test]
fn test_rtl_ipv6_string_to_address() {
    for &(input, expected, _) in IPV6_STRING_ROWS {
        let actual_ansi = rtl_ipv6_string_to_address_a(input.as_bytes());
        let actual_wide = rtl_ipv6_string_to_address(&utf16(input));
        match expected {
            Ok((expected_segments, expected_terminator)) => {
                let (ansi_address, ansi_terminator) = actual_ansi
                    .expect("a successful Wine IPv6 parse should succeed through the ANSI API");
                assert_eq!(
                    ansi_address.segments(),
                    expected_segments,
                    "the ANSI API should parse the expected IPv6 address for {input:?}"
                );
                assert_eq!(
                    ansi_terminator, expected_terminator,
                    "the ANSI API should report Wine's byte terminator for {input:?}"
                );

                let (wide_address, wide_terminator) = actual_wide
                    .expect("a successful Wine IPv6 parse should succeed through the wide API");
                assert_eq!(
                    wide_address.segments(),
                    expected_segments,
                    "the wide API should parse the expected IPv6 address for {input:?}"
                );
                assert_eq!(
                    wide_terminator, expected_terminator,
                    "the wide API should report Wine's UTF-16 terminator for {input:?}"
                );
            }
            Err(Some(expected_position)) => {
                let ansi_error = actual_ansi
                    .expect_err("an invalid Wine IPv6 row should fail through the ANSI API");
                assert_eq!(
                    ansi_error.position, expected_position,
                    "the ANSI API should fail at Wine's byte position for {input:?}"
                );

                let wide_error = actual_wide
                    .expect_err("an invalid Wine IPv6 row should fail through the wide API");
                assert_eq!(
                    wide_error.position, expected_position,
                    "the wide API should fail at Wine's UTF-16 position for {input:?}"
                );
            }
            Err(None) => {
                assert!(
                    actual_ansi.is_err(),
                    "Wine's row without a terminator should still fail through the ANSI API for {input:?}"
                );
                assert!(
                    actual_wide.is_err(),
                    "Wine's row without a terminator should still fail through the wide API for {input:?}"
                );
            }
        }
    }
}

/// Not from Wine: Wine's `test_RtlIpv6StringToAddress` does not check arbitrary
/// trailing text or an embedded NUL in the ANSI input.
#[test]
fn ours_ipv6_string_to_address_a_returns_byte_terminator() {
    assert_eq!(
        rtl_ipv6_string_to_address_a(b"::1tail"),
        Ok((Ipv6Addr::LOCALHOST, 3)),
        "the ANSI IPv6 parser should return the address boundary before trailing text"
    );
    assert_eq!(
        rtl_ipv6_string_to_address_a(b"::1\0ignored"),
        Ok((Ipv6Addr::LOCALHOST, 3)),
        "the ANSI IPv6 parser should stop at the first NUL"
    );
}

#[test]
fn ours_ipv6_ansi_parser_reports_byte_failure_position() {
    assert_eq!(
        rtl_ipv6_string_to_address_a(b"not-an-ip"),
        Err(AddressParseError { position: 0 }),
        "ANSI IPv6 parse errors should report byte positions"
    );
}

/// Port of Wine's `test_RtlIpv6StringToAddressEx`, lines 2074-2305, using the
/// shared `ipv6_tests` rows and its `ipv6_ex_tests` table.
#[test]
fn test_rtl_ipv6_string_to_address_ex() {
    for &(input, expected_non_ex, mode) in IPV6_STRING_ROWS {
        let expected_address = match (mode, expected_non_ex) {
            (Ipv6ExMode::Same, Ok((segments, _))) => Some(segments),
            (Ipv6ExMode::Same | Ipv6ExMode::Rejects, _) => None,
            (Ipv6ExMode::Skipped, _) => continue,
        };
        let actual_ansi = rtl_ipv6_string_to_address_ex_a(input.as_bytes());
        let actual_wide = rtl_ipv6_string_to_address_ex(&utf16(input));
        if let Some(expected_segments) = expected_address {
            let (ansi_address, ansi_scope, ansi_port) = actual_ansi
                .expect("a successful Wine IPv6 Ex row should parse through the ANSI API");
            assert_eq!(
                ansi_address.segments(),
                expected_segments,
                "the ANSI IPv6 Ex API should return the expected address for {input:?}"
            );
            assert_ne!(
                ansi_scope, 0x0bad_f00d,
                "the ANSI IPv6 Ex API should update scope for successful row {input:?}"
            );
            assert_ne!(
                ansi_port, 0xbeef,
                "the ANSI IPv6 Ex API should update port for successful row {input:?}"
            );

            let (wide_address, wide_scope, wide_port) = actual_wide
                .expect("a successful Wine IPv6 Ex row should parse through the wide API");
            assert_eq!(
                wide_address.segments(),
                expected_segments,
                "the wide IPv6 Ex API should return the expected address for {input:?}"
            );
            assert_ne!(
                wide_scope, 0x0bad_f00d,
                "the wide IPv6 Ex API should update scope for successful row {input:?}"
            );
            assert_ne!(
                wide_port, 0xbeef,
                "the wide IPv6 Ex API should update port for successful row {input:?}"
            );
        } else {
            assert!(
                actual_ansi.is_err(),
                "Wine's IPv6 Ex parser should reject {input:?} through the ANSI API"
            );
            assert!(
                actual_wide.is_err(),
                "Wine's IPv6 Ex parser should reject {input:?} through the wide API"
            );
        }
    }

    for &(input, expected) in IPV6_STRING_EX_ROWS {
        let actual_ansi = rtl_ipv6_string_to_address_ex_a(input.as_bytes());
        let actual_wide = rtl_ipv6_string_to_address_ex(&utf16(input));
        if let Some((expected_segments, expected_scope, expected_port)) = expected {
            let (ansi_address, ansi_scope, ansi_port) = actual_ansi
                .expect("a successful Wine IPv6 Ex table row should parse through the ANSI API");
            assert_eq!(
                (
                    ansi_address.segments(),
                    ansi_scope,
                    ansi_port,
                ),
                (expected_segments, expected_scope, expected_port),
                "the ANSI IPv6 Ex row {input:?} should return its address, scope, and host-order port"
            );

            let (wide_address, wide_scope, wide_port) = actual_wide
                .expect("a successful Wine IPv6 Ex table row should parse through the wide API");
            assert_eq!(
                (
                    wide_address.segments(),
                    wide_scope,
                    wide_port,
                ),
                (expected_segments, expected_scope, expected_port),
                "the wide IPv6 Ex row {input:?} should return its address, scope, and host-order port"
            );
        } else {
            assert!(
                actual_ansi.is_err(),
                "Wine's invalid IPv6 Ex table row {input:?} should be rejected through the ANSI API"
            );
            assert!(
                actual_wide.is_err(),
                "Wine's invalid IPv6 Ex table row {input:?} should be rejected through the wide API"
            );
        }
    }
}

/// Not from Wine: this checks ANSI embedded-NUL handling and a scoped hexadecimal
/// port combination not present in Wine's `ipv6_ex_tests` table.
#[test]
fn ours_ipv6_string_to_address_ex_a_parses_scope_and_port() {
    assert_eq!(
        rtl_ipv6_string_to_address_ex_a(b"[::1%2]:0x80"),
        Ok((Ipv6Addr::LOCALHOST, 2, 128)),
        "the ANSI Ex parser should return a decimal scope and host-order hex port"
    );
    assert_eq!(
        rtl_ipv6_string_to_address_ex_a(b"[::1]\0ignored"),
        Ok((Ipv6Addr::LOCALHOST, 0, 0)),
        "the ANSI Ex parser should stop at the first NUL"
    );
    assert_eq!(
        rtl_ipv6_string_to_address_ex_a(b"[::1]tail"),
        Err(AddressParseError { position: 5 }),
        "the Ex parser should reject trailing bytes"
    );
}

#[test]
fn ours_ipv6_formatter_emits_zero_port_and_compression_forms() {
    let mut buffer = [0u16; 64];
    assert_eq!(
        rtl_ipv6_address_to_string_ex(&Ipv6Addr::LOCALHOST, 0, 0, &mut buffer),
        Ok(()),
        "formatting IPv6 without a port should succeed"
    );
    assert_eq!(
        nul_text(&buffer),
        "::1",
        "a zero IPv6 port should be omitted"
    );

    assert_eq!(
        rtl_ipv6_address_to_string_ex(&Ipv6Addr::new(1, 0, 0, 0, 0, 0, 0, 0), 0, 0, &mut buffer),
        Ok(()),
        "formatting an IPv6 address ending in a zero run should succeed"
    );
    assert_eq!(
        nul_text(&buffer),
        "1::",
        "a trailing zero run should format with a double colon"
    );

    assert_eq!(
        rtl_ipv6_address_to_string_ex(&Ipv6Addr::new(1, 2, 3, 4, 5, 6, 7, 8), 0, 0, &mut buffer),
        Ok(()),
        "formatting an IPv6 address without zero runs should succeed"
    );
    assert_eq!(
        nul_text(&buffer),
        "1:2:3:4:5:6:7:8",
        "non-zero IPv6 words should be colon-separated"
    );
}

#[test]
fn ours_ipv6_formatter_prefers_the_longest_zero_run() {
    let mut buffer = [0u16; 64];
    assert_eq!(
        rtl_ipv6_address_to_string_ex(&Ipv6Addr::new(1, 0, 0, 2, 0, 3, 4, 5), 0, 0, &mut buffer),
        Ok(()),
        "formatting an address with competing zero runs should succeed"
    );
    assert_eq!(
        nul_text(&buffer),
        "1::2:0:3:4:5",
        "the formatter should compress the longest zero run"
    );
}

#[test]
fn ours_ipv6_formatter_formats_embedded_ipv4_addresses() {
    let mut buffer = [0u16; 64];
    let compatible = Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0x0102, 0x0304);
    assert_eq!(
        rtl_ipv6_address_to_string_ex(&compatible, 0, 0, &mut buffer),
        Ok(()),
        "formatting an IPv4-compatible IPv6 address should succeed"
    );
    assert_eq!(
        nul_text(&buffer),
        "::1.2.3.4",
        "compatible IPv6 addresses should use dotted IPv4 notation"
    );

    let mapped = Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0x0102, 0x0304);
    assert_eq!(
        rtl_ipv6_address_to_string_ex(&mapped, 0, 0, &mut buffer),
        Ok(()),
        "formatting an IPv4-mapped IPv6 address should succeed"
    );
    assert_eq!(
        nul_text(&buffer),
        "::ffff:1.2.3.4",
        "mapped IPv6 addresses should use dotted IPv4 notation"
    );
}

#[test]
fn ours_ipv6_formatter_detects_isatap_addresses() {
    let isatap = Ipv6Addr::new(0, 0, 0, 0, 0x0200, 0x5efe, 0x0102, 0x0304);
    let mut buffer = [0u16; 64];
    assert_eq!(
        rtl_ipv6_address_to_string_ex(&isatap, 0, 0, &mut buffer),
        Ok(()),
        "formatting an ISATAP IPv6 address should succeed"
    );
    assert_eq!(
        nul_text(&buffer),
        "::200:5efe:1.2.3.4",
        "ISATAP addresses should use dotted IPv4 notation"
    );
}

#[test]
fn ours_ipv6_formatter_preserves_non_embedded_ipv6_segment_cases() {
    let mut buffer = [0u16; 64];
    let first = Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1);
    assert_eq!(
        rtl_ipv6_address_to_string_ex(&first, 0, 0, &mut buffer),
        Ok(()),
        "formatting a global IPv6 address should succeed"
    );
    assert_eq!(
        nul_text(&buffer),
        "2001:db8::1",
        "nonzero leading segments should prevent embedded IPv4 formatting"
    );

    let non_embedded = Ipv6Addr::new(0, 0, 0, 0, 1, 0, 0, 1);
    assert_eq!(
        rtl_ipv6_address_to_string_ex(&non_embedded, 0, 0, &mut buffer),
        Ok(()),
        "formatting an IPv6 address with a nonzero fifth segment should succeed"
    );
    assert_eq!(
        nul_text(&buffer),
        "::1:0:0:1",
        "a nonzero fifth segment should remain hexadecimal IPv6"
    );

    let non_embedded_sixth = Ipv6Addr::new(0, 0, 0, 0, 0, 1, 0, 1);
    assert_eq!(
        rtl_ipv6_address_to_string_ex(&non_embedded_sixth, 0, 0, &mut buffer),
        Ok(()),
        "formatting an IPv6 address with a nonzero sixth segment should succeed"
    );
    assert_eq!(
        nul_text(&buffer),
        "::1:0:1",
        "a nonzero sixth segment should remain hexadecimal IPv6"
    );

    let non_embedded_mapped = Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0, 1);
    assert_eq!(
        rtl_ipv6_address_to_string_ex(&non_embedded_mapped, 0, 0, &mut buffer),
        Ok(()),
        "formatting a non-embedded mapped-prefix address should succeed"
    );
    assert_eq!(
        nul_text(&buffer),
        "::ffff:0:1",
        "a mapped prefix with a zero sixth segment should remain hexadecimal IPv6"
    );

    let non_embedded_fifth_ffff = Ipv6Addr::new(0, 0, 0, 0, 0xffff, 1, 1, 1);
    assert_eq!(
        rtl_ipv6_address_to_string_ex(&non_embedded_fifth_ffff, 0, 0, &mut buffer),
        Ok(()),
        "formatting an address with a nonzero fifth segment and nonzero sixth segment should succeed"
    );
    assert_eq!(
        nul_text(&buffer),
        "::ffff:1:1:1",
        "a nonzero fifth segment should prevent dotted IPv4 formatting"
    );
}

#[test]
fn ours_ipv6_formatter_appends_scope_without_port() {
    let mut buffer = [0u16; 64];
    assert_eq!(
        rtl_ipv6_address_to_string_ex(
            &Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 1),
            1,
            0,
            &mut buffer
        ),
        Ok(()),
        "formatting an IPv6 scope without a port should succeed"
    );
    assert_eq!(
        nul_text(&buffer),
        "fe80::1%1",
        "a nonzero scope should follow the compressed IPv6 address"
    );
}

#[test]
fn ours_append_ansi_reports_missing_destination_storage() {
    let source = ansi_of("abc");
    let mut destination = AnsiString {
        length: 0,
        maximum_length: 3,
        buffer: None,
    };
    assert_eq!(
        rtl_append_string_to_string(&mut destination, &source),
        Err(RtlStrError::AccessViolation),
        "appending nonempty ANSI text without destination storage should report access violation"
    );
}

#[test]
fn ours_append_ansi_reports_destination_slice_too_short() {
    let source = ansi_of("abc");
    let mut destination = AnsiString {
        length: 0,
        maximum_length: 3,
        buffer: Some(vec![0]),
    };
    assert_eq!(
        rtl_append_string_to_string(&mut destination, &source),
        Err(RtlStrError::AccessViolation),
        "appending beyond the physical ANSI buffer should report access violation"
    );
}

#[test]
fn ours_append_unicode_reports_missing_destination_storage() {
    let source = ustr_of("a");
    let mut destination = UnicodeString {
        length: 0,
        maximum_length: 2,
        buffer: None,
    };
    assert_eq!(
        rtl_append_unicode_string_to_string(&mut destination, &source),
        Err(RtlStrError::AccessViolation),
        "appending nonempty Unicode text without destination storage should report access violation"
    );
}

#[test]
fn ours_append_unicode_reports_short_buffer_when_writing_terminator() {
    let source = ustr_of("a");
    let mut destination = UnicodeString {
        length: 0,
        maximum_length: 4,
        buffer: Some(vec![0]),
    };
    assert_eq!(
        rtl_append_unicode_string_to_string(&mut destination, &source),
        Err(RtlStrError::AccessViolation),
        "writing the optional Unicode terminator beyond physical storage should report access violation"
    );
    assert_eq!(
        destination.length, 0,
        "a failed Unicode append should preserve the destination length"
    );
}

#[test]
fn ours_integer_to_unicode_reports_missing_destination_storage() {
    let mut destination = UnicodeString {
        length: 0,
        maximum_length: 4,
        buffer: None,
    };
    assert_eq!(
        rtl_integer_to_unicode_string(1, 10, &mut destination),
        Err(RtlStrError::AccessViolation),
        "writing Unicode integer digits without storage should report access violation"
    );
}

#[test]
fn ours_integer_to_unicode_reports_missing_terminator_storage() {
    let mut destination = UnicodeString {
        length: 0,
        maximum_length: 4,
        buffer: Some(vec![0]),
    };
    assert_eq!(
        rtl_integer_to_unicode_string(1, 10, &mut destination),
        Err(RtlStrError::AccessViolation),
        "writing the Unicode integer terminator beyond physical storage should report access violation"
    );
}

#[test]
fn ours_guid_parser_rejects_invalid_high_hex_digit() {
    let mut units = utf16(SZ_GUID);
    units[1] = u16::from(b'G');
    assert_eq!(
        rtl_guid_from_string(&ustr(&units)),
        Err(RtlStrError::InvalidParameter),
        "a non-hexadecimal high nibble in GUID text should be rejected"
    );
}

#[test]
fn ours_guid_parser_rejects_invalid_low_hex_digit() {
    let mut units = utf16(SZ_GUID);
    units[2] = u16::from(b'G');
    assert_eq!(
        rtl_guid_from_string(&ustr(&units)),
        Err(RtlStrError::InvalidParameter),
        "a non-hexadecimal low nibble in GUID text should be rejected"
    );
}

#[test]
fn ours_ipv4_strict_parser_accepts_four_decimal_fields() {
    assert_eq!(
        rtl_ipv4_string_to_address_ex(&utf16("192.0.2.1"), true),
        Ok((Ipv4Addr::new(192, 0, 2, 1), 0)),
        "strict IPv4 parsing should accept four decimal fields"
    );
}

#[test]
fn ours_ipv6_parser_accepts_compressed_word_limit_boundaries() {
    assert_eq!(
        rtl_ipv6_string_to_address(&utf16("1:2:3:4:5:6:7::")),
        Ok((Ipv6Addr::new(1, 2, 3, 4, 5, 6, 7, 0), 15)),
        "a compression marker after seven words should supply the final zero word"
    );
    assert_eq!(
        rtl_ipv6_string_to_address(&utf16("1:2:3:4:5:6::7:")),
        Ok((Ipv6Addr::new(1, 2, 3, 4, 5, 6, 0, 7), 14)),
        "a one-word compression gap should expand when the remaining words fill the address"
    );
}

#[test]
fn ours_prefix_string_rejects_short_backing_buffer() {
    let prefix = AnsiString {
        length: 2,
        maximum_length: 2,
        buffer: Some(b"ab".to_vec()),
    };
    let text = AnsiString {
        length: 3,
        maximum_length: 3,
        buffer: Some(b"a".to_vec()),
    };

    assert!(
        !rtl_prefix_string(&prefix, &text, false),
        "a short physical text buffer cannot contain the declared prefix"
    );
}

#[test]
fn ours_integer_to_char_reports_short_destination_storage() {
    let mut destination = [0_u8; 1];
    assert_eq!(
        rtl_integer_to_char(123, 10, 4, Some(&mut destination)),
        Err(RtlStrError::AccessViolation),
        "integer conversion should report a physically short output buffer"
    );
}
