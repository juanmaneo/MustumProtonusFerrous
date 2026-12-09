//! Integration tests for `mpf_ntdll::rtlstr`.
//!
//! The `test_*` functions are one per Wine case in `dlls/ntdll/tests/rtlstr.c`,
//! named after that case. The `ours_*` functions cover behaviour that Wine's
//! test does not check. They are not from Wine.
//!
//! # Skipped Wine cases
//!
//! - `RtlUpcaseUnicodeChar`, `RtlUpcaseUnicodeString`, `RtlDowncaseUnicodeString`:
//!   these read the OS locale case tables. The port folds ASCII only.
//! - The upcase column of `RtlCompareUnicodeString`: same reason.
//! - `RtlUnicodeStringToAnsiString`: needs the OS codepage tables.
//! - `RtlHashUnicodeString`: its case folding uses the OS locale tables.
//! - `RtlUnicodeToUTF8N`, `RtlUTF8ToUnicodeN`: need the OS UTF-8 converter.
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

use std::net::{Ipv4Addr, Ipv6Addr};

use mpf_ntdll::rtlstr::{
    rtl_append_asciiz_to_string, rtl_append_string_to_string, rtl_append_unicode_string_to_string,
    rtl_append_unicode_to_string, rtl_char_to_integer, rtl_compare_unicode_string, rtl_copy_string,
    rtl_copy_unicode_string, rtl_duplicate_unicode_string, rtl_equal_computer_name,
    rtl_equal_string, rtl_erase_unicode_string, rtl_find_char_in_unicode_string,
    rtl_guid_from_string, rtl_init_string, rtl_init_unicode_string, rtl_init_unicode_string_ex,
    rtl_integer_to_char, rtl_integer_to_unicode_string, rtl_ipv4_address_to_string_ex,
    rtl_ipv4_string_to_address_ex, rtl_ipv6_address_to_string_ex, rtl_ipv6_string_to_address_ex,
    rtl_is_text_unicode, rtl_prefix_string, rtl_string_from_guid, rtl_unicode_string_to_integer,
    rtl_upper_char, rtl_upper_string, AnsiString, Guid, RtlResult, RtlStrError, UnicodeString,
    IS_TEXT_UNICODE_CONTROLS, IS_TEXT_UNICODE_ODD_LENGTH, IS_TEXT_UNICODE_REVERSE_CONTROLS,
    IS_TEXT_UNICODE_REVERSE_MASK, IS_TEXT_UNICODE_UNICODE_MASK,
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

const SUCCESS: Status = None;
const INVALID: Status = Some(RtlStrError::InvalidParameter);
const NOT_FOUND: Status = Some(RtlStrError::NotFound);
const BUFFER_TOO_SMALL: Status = Some(RtlStrError::BufferTooSmall);
const BUFFER_OVERFLOW: Status = Some(RtlStrError::BufferOverflow);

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

#[test]
fn test_rtl_init_string() {
    let string = rtl_init_string(Some(WILD_ANSI));
    assert_eq!(string.length, 16);
    assert_eq!(string.maximum_length, 17);
    assert_eq!(string.buffer.as_deref(), Some(WILD_ANSI));
    assert_eq!(rtl_init_string(None), AnsiString::default());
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
