//! Conformance tests for `mpf_ntdll::string`, seeded from Wine's
//! `dlls/ntdll/tests/string.c`.
//!
//! # Skipped Wine cases
//!
//! - `test_wcslwrupr`'s `towlower`/`towupper` checks: they require OS NLS case
//!   tables.
//! - `test_qsort` and `test_bsearch`: sorting callbacks, not string code.
//! - `test__snprintf*`, `test__snwprintf*`, and `test_printf_format`:
//!   formatted output is outside this port.
//!
//! # Deviations from Wine
//!
//! - Wide writer and copy output-pointer identity checks are omitted because
//!   Rust APIs return `Result<(), StringError>` rather than a C pointer.
//! - Wide search pointer identity checks are represented as indices because
//!   the Rust APIs return `Option<usize>`.
//! - Wide case-conversion pointer identity checks are omitted because the Rust
//!   APIs return `()`.
//! - `_i64tow` uses the expected ntdll text; Wine's table permits the
//!   msvcrt-specific alternative on marked rows.
//! - Non-`_s` wide writers return `InvalidParameter` below radix 2 rather than
//!   exposing C's divide-by-zero or non-terminating behavior.
//! - Invalid-base `wcstol`/`wcstoul` calls report end index 0; Wine leaves the
//!   end pointer unset.

use mpf_ntdll::string::{
    atoi, atoi64, atol, crt_tolower, crt_toupper, i64toa, i64toa_s, i64tow, isalnum, isalpha,
    isascii, iscntrl, iscsym, iscsymf, isdigit, isgraph, islower, isprint, ispunct, isspace,
    isupper, iswalnum, iswalpha, iswascii, iswctype, iswdigit, iswgraph, iswlower, iswprint,
    iswspace, iswxdigit, isxdigit, itoa, itoa_s, itow, ltoa, ltoa_s, ltow, makepath_s, memccpy,
    memchr, memcmp, memcpy, memcpy_s, memicmp, memmove, memmove_s, memset, rtl_compare_memory,
    rtl_compare_memory_ulong, rtl_fill_memory, rtl_fill_memory_ulong, rtl_move_memory,
    rtl_zero_memory, splitpath_s, sscanf, strcat, strcat_s, strchr, strcmp, strcpy, strcpy_s,
    strcspn, stricmp, strlen, strlwr_s, strncat, strncat_s, strncmp, strncpy, strncpy_s, strnicmp,
    strnlen, strpbrk, strrchr, strspn, strstr, strtok_s, strtol, strtoul, strupr_s, toascii,
    tolower, toupper, ui64toa, ui64toa_s, ui64tow, ultoa, ultoa_s, ultow, wcscat, wcscat_s, wcschr,
    wcscmp, wcscpy, wcscpy_s, wcscspn, wcsicmp, wcslen, wcslwr, wcsncat, wcsncat_s, wcsncmp,
    wcsncpy, wcsncpy_s, wcsnicmp, wcsnlen, wcspbrk, wcsrchr, wcsspn, wcsstr, wcstol, wcstoul,
    wcsupr, wtoi, wtoi64, wtol, ScanArg, StringError, TRUNCATE,
};

const C1_ALPHA: u16 = 0x0100;
const C1_UPPER: u16 = 0x01;
const C1_LOWER: u16 = 0x02;
const C1_DIGIT: u16 = 0x04;
const C1_SPACE: u16 = 0x08;
const C1_PUNCT: u16 = 0x10;
const C1_CNTRL: u16 = 0x20;
const C1_BLANK: u16 = 0x40;
const C1_XDIGIT: u16 = 0x80;

// The independent reference values from Wine's `test_wctype` table.
const WIDE_TYPES: [u16; 256] = [
    // 0x00
    0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0068, 0x0028, 0x0028,
    0x0028, 0x0028, 0x0020, 0x0020, // 0x10
    0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020,
    0x0020, 0x0020, 0x0020, 0x0020, // 0x20
    0x0048, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010,
    0x0010, 0x0010, 0x0010, 0x0010, // 0x30
    0x0084, 0x0084, 0x0084, 0x0084, 0x0084, 0x0084, 0x0084, 0x0084, 0x0084, 0x0084, 0x0010, 0x0010,
    0x0010, 0x0010, 0x0010, 0x0010, // 0x40
    0x0010, 0x0181, 0x0181, 0x0181, 0x0181, 0x0181, 0x0181, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101,
    0x0101, 0x0101, 0x0101, 0x0101, // 0x50
    0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0010,
    0x0010, 0x0010, 0x0010, 0x0010, // 0x60
    0x0010, 0x0182, 0x0182, 0x0182, 0x0182, 0x0182, 0x0182, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102,
    0x0102, 0x0102, 0x0102, 0x0102, // 0x70
    0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0010,
    0x0010, 0x0010, 0x0010, 0x0020, // 0x80
    0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020,
    0x0020, 0x0020, 0x0020, 0x0020, // 0x90
    0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020,
    0x0020, 0x0020, 0x0020, 0x0020, // 0xa0
    0x0048, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010,
    0x0010, 0x0010, 0x0010, 0x0010, // 0xb0
    0x0010, 0x0010, 0x0014, 0x0014, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0014, 0x0010, 0x0010,
    0x0010, 0x0010, 0x0010, 0x0010, // 0xc0
    0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101,
    0x0101, 0x0101, 0x0101, 0x0101, // 0xd0
    0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0010, 0x0101, 0x0101, 0x0101, 0x0101,
    0x0101, 0x0101, 0x0101, 0x0102, // 0xe0
    0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102,
    0x0102, 0x0102, 0x0102, 0x0102, // 0xf0
    0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0010, 0x0102, 0x0102, 0x0102, 0x0102,
    0x0102, 0x0102, 0x0102, 0x0102,
];

const LARGE_LEN: usize = 67;

const ULONG_ROWS: &[(i32, i128, &str, u8)] = &[
    (10, 123, "123", 0x77),
    (2, 2147483648, "10000000000000000000000000000000", 0x67),
    (2, -2147483647, "10000000000000000000000000000001", 0x67),
    (2, -65537, "11111111111111101111111111111111", 0x67),
    (2, -65536, "11111111111111110000000000000000", 0x67),
    (2, -65535, "11111111111111110000000000000001", 0x67),
    (2, -32768, "11111111111111111000000000000000", 0x67),
    (2, -32767, "11111111111111111000000000000001", 0x67),
    (2, -2, "11111111111111111111111111111110", 0x67),
    (2, -1, "11111111111111111111111111111111", 0x67),
    (2, 0, "0", 0x77),
    (2, 1, "1", 0x77),
    (2, 10, "1010", 0x77),
    (2, 100, "1100100", 0x77),
    (2, 1000, "1111101000", 0x77),
    (2, 10000, "10011100010000", 0x77),
    (2, 32767, "111111111111111", 0x77),
    (2, 32768, "1000000000000000", 0x77),
    (2, 65535, "1111111111111111", 0x77),
    (2, 100000, "11000011010100000", 0x77),
    (2, 234567, "111001010001000111", 0x77),
    (2, 300000, "1001001001111100000", 0x77),
    (2, 524287, "1111111111111111111", 0x77),
    (2, 524288, "10000000000000000000", 0x67),
    (2, 1000000, "11110100001001000000", 0x67),
    (2, 10000000, "100110001001011010000000", 0x67),
    (2, 100000000, "101111101011110000100000000", 0x67),
    (2, 1000000000, "111011100110101100101000000000", 0x67),
    (2, 1073741823, "111111111111111111111111111111", 0x67),
    (2, 2147483646, "1111111111111111111111111111110", 0x67),
    (2, 2147483647, "1111111111111111111111111111111", 0x67),
    (2, 2147483648, "10000000000000000000000000000000", 0x67),
    (2, 2147483649, "10000000000000000000000000000001", 0x67),
    (2, 4294967294, "11111111111111111111111111111110", 0x67),
    (2, 4294967295, "11111111111111111111111111111111", 0x67),
    (8, 2147483648, "20000000000", 0x77),
    (8, -2147483647, "20000000001", 0x77),
    (8, -2, "37777777776", 0x77),
    (8, -1, "37777777777", 0x77),
    (8, 0, "0", 0x77),
    (8, 1, "1", 0x77),
    (8, 2147483646, "17777777776", 0x77),
    (8, 2147483647, "17777777777", 0x77),
    (8, 2147483648, "20000000000", 0x77),
    (8, 2147483649, "20000000001", 0x77),
    (8, 4294967294, "37777777776", 0x77),
    (8, 4294967295, "37777777777", 0x77),
    (10, 2147483648, "-2147483648", 0x33),
    (10, 2147483648, "2147483648", 0x44),
    (10, -2147483647, "-2147483647", 0x33),
    (10, -2147483647, "2147483649", 0x44),
    (10, -2, "-2", 0x33),
    (10, -2, "4294967294", 0x44),
    (10, -1, "-1", 0x33),
    (10, -1, "4294967295", 0x44),
    (10, 0, "0", 0x77),
    (10, 1, "1", 0x77),
    (10, 12, "12", 0x77),
    (10, 123, "123", 0x77),
    (10, 1234, "1234", 0x77),
    (10, 12345, "12345", 0x77),
    (10, 123456, "123456", 0x77),
    (10, 1234567, "1234567", 0x77),
    (10, 12345678, "12345678", 0x77),
    (10, 123456789, "123456789", 0x77),
    (10, 2147483646, "2147483646", 0x77),
    (10, 2147483647, "2147483647", 0x77),
    (10, 2147483648, "-2147483648", 0x33),
    (10, 2147483648, "2147483648", 0x44),
    (10, 2147483649, "-2147483647", 0x33),
    (10, 2147483649, "2147483649", 0x44),
    (10, 4294967294, "-2", 0x33),
    (10, 4294967294, "4294967294", 0x44),
    (10, 4294967295, "-1", 0x33),
    (10, 4294967295, "4294967295", 0x44),
    (16, 0, "0", 0x77),
    (16, 1, "1", 0x77),
    (16, 2147483646, "7ffffffe", 0x77),
    (16, 2147483647, "7fffffff", 0x77),
    (16, 2147483648, "80000000", 0x77),
    (16, 2147483649, "80000001", 0x77),
    (16, 4294967294, "fffffffe", 0x77),
    (16, 4294967295, "ffffffff", 0x77),
    (2, 32768, "1000000000000000", 0x77),
    (2, 65536, "10000000000000000", 0x77),
    (2, 131072, "100000000000000000", 0x77),
    (16, 4294967295, "ffffffff", 0x77),
    (16, 10, "a", 0x77),
    (16, 0, "0", 0x77),
    (20, 3368421, "111111", 0x77),
    (36, 62193781, "111111", 0x77),
    (37, 71270178, "111111", 0x77),
];

const ULONGLONG_ROWS: &[(i32, i128, &str, u8)] = &[
    (10, 123, "123", 0x33),
    (2, 2147483648, "10000000000000000000000000000000", 0x33),
    (
        2,
        -2147483647,
        "1111111111111111111111111111111110000000000000000000000000000001",
        0x33,
    ),
    (
        2,
        -65537,
        "1111111111111111111111111111111111111111111111101111111111111111",
        0x33,
    ),
    (
        2,
        -65536,
        "1111111111111111111111111111111111111111111111110000000000000000",
        0x33,
    ),
    (
        2,
        -65535,
        "1111111111111111111111111111111111111111111111110000000000000001",
        0x33,
    ),
    (
        2,
        -32768,
        "1111111111111111111111111111111111111111111111111000000000000000",
        0x33,
    ),
    (
        2,
        -32767,
        "1111111111111111111111111111111111111111111111111000000000000001",
        0x33,
    ),
    (
        2,
        -2,
        "1111111111111111111111111111111111111111111111111111111111111110",
        0x33,
    ),
    (
        2,
        -1,
        "1111111111111111111111111111111111111111111111111111111111111111",
        0x33,
    ),
    (2, 0, "0", 0x33),
    (2, 1, "1", 0x33),
    (2, 10, "1010", 0x33),
    (2, 100, "1100100", 0x33),
    (2, 1000, "1111101000", 0x33),
    (2, 10000, "10011100010000", 0x33),
    (2, 32767, "111111111111111", 0x33),
    (2, 32768, "1000000000000000", 0x33),
    (2, 65535, "1111111111111111", 0x33),
    (2, 100000, "11000011010100000", 0x33),
    (2, 234567, "111001010001000111", 0x33),
    (2, 300000, "1001001001111100000", 0x33),
    (2, 524287, "1111111111111111111", 0x33),
    (2, 524288, "10000000000000000000", 0x33),
    (2, 1000000, "11110100001001000000", 0x33),
    (2, 10000000, "100110001001011010000000", 0x33),
    (2, 100000000, "101111101011110000100000000", 0x33),
    (2, 1000000000, "111011100110101100101000000000", 0x33),
    (2, 1073741823, "111111111111111111111111111111", 0x33),
    (2, 2147483646, "1111111111111111111111111111110", 0x33),
    (2, 2147483647, "1111111111111111111111111111111", 0x33),
    (2, 2147483648, "10000000000000000000000000000000", 0x33),
    (2, 2147483649, "10000000000000000000000000000001", 0x33),
    (2, 4294967294, "11111111111111111111111111111110", 0x33),
    (2, 4294967295, "11111111111111111111111111111111", 0x33),
    (2, 8589934591, "111111111111111111111111111111111", 0x33),
    (2, 10000000000, "1001010100000010111110010000000000", 0x33),
    (2, 17179869183, "1111111111111111111111111111111111", 0x33),
    (2, 34359738367, "11111111111111111111111111111111111", 0x33),
    (2, 68719476735, "111111111111111111111111111111111111", 0x33),
    (
        2,
        100000000000,
        "1011101001000011101101110100000000000",
        0x33,
    ),
    (
        2,
        137438953471,
        "1111111111111111111111111111111111111",
        0x33,
    ),
    (
        2,
        274877906943,
        "11111111111111111111111111111111111111",
        0x33,
    ),
    (
        2,
        549755813887,
        "111111111111111111111111111111111111111",
        0x33,
    ),
    (
        2,
        1099511627775,
        "1111111111111111111111111111111111111111",
        0x33,
    ),
    (8, 2147483648, "20000000000", 0x33),
    (8, -2147483647, "1777777777760000000001", 0x33),
    (8, -2, "1777777777777777777776", 0x33),
    (8, -1, "1777777777777777777777", 0x33),
    (8, 0, "0", 0x33),
    (8, 1, "1", 0x33),
    (8, 2147483646, "17777777776", 0x33),
    (8, 2147483647, "17777777777", 0x33),
    (8, 2147483648, "20000000000", 0x33),
    (8, 2147483649, "20000000001", 0x33),
    (8, 4294967294, "37777777776", 0x33),
    (8, 4294967295, "37777777777", 0x33),
    (10, 2147483648, "2147483648", 0x33),
    (10, -2147483647, "-2147483647", 0x55),
    (10, -2147483647, "-18446744071562067969", 0x00),
    (10, -2147483647, "18446744071562067969", 0x22),
    (10, -2, "-2", 0x55),
    (10, -2, "-18446744073709551614", 0x00),
    (10, -2, "18446744073709551614", 0x22),
    (10, -1, "-1", 0x55),
    (10, -1, "-18446744073709551615", 0x00),
    (10, -1, "18446744073709551615", 0x22),
    (10, 0, "0", 0x33),
    (10, 1, "1", 0x33),
    (10, 12, "12", 0x33),
    (10, 123, "123", 0x33),
    (10, 1234, "1234", 0x33),
    (10, 12345, "12345", 0x33),
    (10, 123456, "123456", 0x33),
    (10, 1234567, "1234567", 0x33),
    (10, 12345678, "12345678", 0x33),
    (10, 123456789, "123456789", 0x33),
    (10, 2147483646, "2147483646", 0x33),
    (10, 2147483647, "2147483647", 0x33),
    (10, 2147483648, "2147483648", 0x33),
    (10, 2147483649, "2147483649", 0x33),
    (10, 4294967294, "4294967294", 0x33),
    (10, 4294967295, "4294967295", 0x33),
    (10, 12345678901, "12345678901", 0x33),
    (10, 987654321012, "987654321012", 0x33),
    (10, 1928374656574, "1928374656574", 0x33),
    (10, 12841062955726, "12841062955726", 0x33),
    (10, 100801993177806, "100801993177806", 0x33),
    (10, 3090515640699646, "3090515640699646", 0x33),
    (10, 46653307746110206, "46653307746110206", 0x33),
    (10, 142091656963767025, "142091656963767025", 0x33),
    (10, 1152921504606846975, "1152921504606846975", 0x33),
    (10, 9223372036854775807, "9223372036854775807", 0x33),
    (10, 9223372036854775808, "-9223372036854775808", 0x11),
    (10, 9223372036854775808, "9223372036854775808", 0x22),
    (10, 9223372036854775809, "-9223372036854775807", 0x55),
    (10, 9223372036854775809, "-9223372036854775809", 0x00),
    (10, 9223372036854775809, "9223372036854775809", 0x22),
    (10, 9223372036854775810, "-9223372036854775806", 0x55),
    (10, 9223372036854775810, "-9223372036854775810", 0x00),
    (10, 9223372036854775810, "9223372036854775810", 0x22),
    (10, 18446744073709551614, "-2", 0x55),
    (10, 18446744073709551614, "-18446744073709551614", 0x00),
    (10, 18446744073709551614, "18446744073709551614", 0x22),
    (10, 18446744073709551615, "-1", 0x55),
    (10, 18446744073709551615, "-18446744073709551615", 0x00),
    (10, 18446744073709551615, "18446744073709551615", 0x22),
    (16, 0, "0", 0x33),
    (16, 1, "1", 0x33),
    (16, 2147483646, "7ffffffe", 0x33),
    (16, 2147483647, "7fffffff", 0x33),
    (16, 2147483648, "80000000", 0x33),
    (16, 2147483649, "80000001", 0x33),
    (16, 4294967294, "fffffffe", 0x33),
    (16, 4294967295, "ffffffff", 0x33),
    (16, 4294967296, "100000000", 0x33),
    (16, 12841393176303, "baddeadbeef", 0x33),
    (16, 9223372036854775808, "8000000000000000", 0x33),
    (16, 18364758544493064720, "fedcba9876543210", 0x33),
    (16, 18446744071562067969, "ffffffff80000001", 0x33),
    (16, 18446744073709551614, "fffffffffffffffe", 0x33),
    (16, 18446744073709551615, "ffffffffffffffff", 0x33),
    (2, 32768, "1000000000000000", 0x33),
    (2, 65536, "10000000000000000", 0x33),
    (2, 131072, "100000000000000000", 0x33),
    (16, 4294967295, "ffffffff", 0x33),
    (16, 10, "a", 0x33),
    (16, 0, "0", 0x33),
    (20, 3368421, "111111", 0x33),
    (36, 62193781, "111111", 0x33),
    (37, 71270178, "111111", 0x33),
    (99, 9606940300, "111111", 0x33),
];

const STR2LONG_ROWS: &[(&[u8], i128)] = &[
    (b"1011101100", 1011101100),
    (b"1234567", 1234567),
    (b"-214", -214),
    (b"+214", 214),
    (b"--214", 0),
    (b"-+214", 0),
    (b"++214", 0),
    (b"+-214", 0),
    (b"\x0141", 0),
    (b"\x0242", 0),
    (b"\x0343", 0),
    (b"\x0444", 0),
    (b"\x0545", 0),
    (b"\x0646", 0),
    (b"\x0747", 0),
    (b"\x0850", 0),
    (b"\x0951", 51),
    (b"\x0a52", 52),
    (b"\x0b53", 53),
    (b"\x0c54", 54),
    (b"\x0d55", 55),
    (b"\x0e56", 0),
    (b"\x0f57", 0),
    (b"\x1060", 0),
    (b"\x1161", 0),
    (b"\x1262", 0),
    (b"\x1363", 0),
    (b"\x1464", 0),
    (b"\x1565", 0),
    (b"\x1666", 0),
    (b"\x1767", 0),
    (b"\x1870", 0),
    (b"\x1971", 0),
    (b"\x1a72", 0),
    (b"\x1b73", 0),
    (b"\x1c74", 0),
    (b"\x1d75", 0),
    (b"\x1e76", 0),
    (b"\x1f77", 0),
    (b" 80", 80),
    (b" \x0a \x0d \x09214", 214),
    (b" \x0a \x0d \x09+214", 214),
    (b" \x0a \x0d \x09-214", -214),
    (b"+214 0", 214),
    (b" 214.01", 214),
    (b" 214,01", 214),
    (b"f81", 0),
    (b"0x12345", 0),
    (b"00x12345", 0),
    (b"0xx12345", 0),
    (b"1x34", 1),
    (b"-9999999999", -1410065407),
    (b"-2147483649", 2147483647),
    (b"-2147483648", 2147483648),
    (b"-2147483647", -2147483647),
    (b"-1", -1),
    (b"0", 0),
    (b"1", 1),
    (b"2147483646", 2147483646),
    (b"2147483647", 2147483647),
    (b"2147483648", 2147483648),
    (b"2147483649", 2147483649),
    (b"4294967294", 4294967294),
    (b"4294967295", 4294967295),
    (b"4294967296", 0),
    (b"9999999999", 1410065407),
    (b"056789", 56789),
    (b"b1011101100", 0),
    (b"-b1011101100", 0),
    (b"b10123456789", 0),
    (b"0b1011101100", 0),
    (b"-0b1011101100", 0),
    (b"0b10123456789", 0),
    (b"-0b10123456789", 0),
    (b"0b1", 0),
    (b"0b2", 0),
    (b"0b", 0),
    (b"o1234567", 0),
    (b"-o1234567", 0),
    (b"o56789", 0),
    (b"0o1234567", 0),
    (b"-0o1234567", 0),
    (b"0o56789", 0),
    (b"-0o56789", 0),
    (b"0o7", 0),
    (b"0o8", 0),
    (b"0o", 0),
    (b"0d1011101100", 0),
    (b"x89abcdef", 0),
    (b"xFEDCBA00", 0),
    (b"-xFEDCBA00", 0),
    (b"0x89abcdef", 0),
    (b"0xFEDCBA00", 0),
    (b"-0xFEDCBA00", 0),
    (b"0xabcdefgh", 0),
    (b"0xABCDEFGH", 0),
    (b"0xF", 0),
    (b"0xG", 0),
    (b"0x", 0),
    (b"", 0),
];

const STR2LONGLONG_ROWS: &[(&[u8], i128, i32)] = &[
    (b"1011101100", 1011101100, 0),
    (b"1234567", 1234567, 0),
    (b"-214", -214, 0),
    (b"+214", 214, 0),
    (b"--214", 0, 0),
    (b"-+214", 0, 0),
    (b"++214", 0, 0),
    (b"+-214", 0, 0),
    (b"\x0141", 0, 0),
    (b"\x0242", 0, 0),
    (b"\x0343", 0, 0),
    (b"\x0444", 0, 0),
    (b"\x0545", 0, 0),
    (b"\x0646", 0, 0),
    (b"\x0747", 0, 0),
    (b"\x0850", 0, 0),
    (b"\x0951", 51, 0),
    (b"\x0a52", 52, 0),
    (b"\x0b53", 53, 0),
    (b"\x0c54", 54, 0),
    (b"\x0d55", 55, 0),
    (b"\x0e56", 0, 0),
    (b"\x0f57", 0, 0),
    (b"\x1060", 0, 0),
    (b"\x1161", 0, 0),
    (b"\x1262", 0, 0),
    (b"\x1363", 0, 0),
    (b"\x1464", 0, 0),
    (b"\x1565", 0, 0),
    (b"\x1666", 0, 0),
    (b"\x1767", 0, 0),
    (b"\x1870", 0, 0),
    (b"\x1971", 0, 0),
    (b"\x1a72", 0, 0),
    (b"\x1b73", 0, 0),
    (b"\x1c74", 0, 0),
    (b"\x1d75", 0, 0),
    (b"\x1e76", 0, 0),
    (b"\x1f77", 0, 0),
    (b" 80", 80, 0),
    (b" \x0a \x0d \x09214", 214, 0),
    (b" \x0a \x0d \x09+214", 214, 0),
    (b" \x0a \x0d \x09-214", -214, 0),
    (b"+214 0", 214, 0),
    (b" 214.01", 214, 0),
    (b" 214,01", 214, 0),
    (b"f81", 0, 0),
    (b"0x12345", 0, 0),
    (b"00x12345", 0, 0),
    (b"0xx12345", 0, 0),
    (b"1x34", 1, 0),
    (b"-99999999999999999999", -7766279631452241919, -1),
    (b"-9223372036854775809", 9223372036854775807, -1),
    (b"-9223372036854775808", 9223372036854775808, 0),
    (b"-9223372036854775807", -9223372036854775807, 0),
    (b"-9999999999", -9999999999, 0),
    (b"-2147483649", -2147483649, 0),
    (b"-2147483648", -2147483648, 0),
    (b"-2147483647", -2147483647, 0),
    (b"-1", -1, 0),
    (b"0", 0, 0),
    (b"1", 1, 0),
    (b"2147483646", 2147483646, 0),
    (b"2147483647", 2147483647, 0),
    (b"2147483648", 2147483648, 0),
    (b"2147483649", 2147483649, 0),
    (b"4294967294", 4294967294, 0),
    (b"4294967295", 4294967295, 0),
    (b"4294967296", 4294967296, 0),
    (b"9999999999", 9999999999, 0),
    (b"9223372036854775806", 9223372036854775806, 0),
    (b"9223372036854775807", 9223372036854775807, 0),
    (b"9223372036854775808", 9223372036854775808, 1),
    (b"9223372036854775809", 9223372036854775809, 1),
    (b"18446744073709551614", 18446744073709551614, 1),
    (b"18446744073709551615", 18446744073709551615, 1),
    (b"18446744073709551616", 0, 1),
    (b"99999999999999999999", 7766279631452241919, 1),
    (b"056789", 56789, 0),
    (b"b1011101100", 0, 0),
    (b"-b1011101100", 0, 0),
    (b"b10123456789", 0, 0),
    (b"0b1011101100", 0, 0),
    (b"-0b1011101100", 0, 0),
    (b"0b10123456789", 0, 0),
    (b"-0b10123456789", 0, 0),
    (b"0b1", 0, 0),
    (b"0b2", 0, 0),
    (b"0b", 0, 0),
    (b"o1234567", 0, 0),
    (b"-o1234567", 0, 0),
    (b"o56789", 0, 0),
    (b"0o1234567", 0, 0),
    (b"-0o1234567", 0, 0),
    (b"0o56789", 0, 0),
    (b"-0o56789", 0, 0),
    (b"0o7", 0, 0),
    (b"0o8", 0, 0),
    (b"0o", 0, 0),
    (b"0d1011101100", 0, 0),
    (b"x89abcdef", 0, 0),
    (b"xFEDCBA00", 0, 0),
    (b"-xFEDCBA00", 0, 0),
    (b"0x89abcdef", 0, 0),
    (b"0xFEDCBA00", 0, 0),
    (b"-0xFEDCBA00", 0, 0),
    (b"0xabcdefgh", 0, 0),
    (b"0xABCDEFGH", 0, 0),
    (b"0xF", 0, 0),
    (b"0xG", 0, 0),
    (b"0x", 0, 0),
    (b"", 0, 0),
];

const WCSTOL_ROWS: &[(&str, i32, u32, i32, usize)] = &[
    ("9", 9, 9, 10, 1),
    (" ", 0, 0, 0, 0),
    ("-1234", -1234, u32::MAX - 1233, 0, 5),
    ("\t\n\u{000b}\u{000c}\r -123", -123, u32::MAX - 122, 0, 10),
    ("\u{00a0} +44", 44, 44, 0, 5),
    ("\u{2002}\u{2003} +55", 0, 0, 0, 0),
    ("\u{3000} +66", 0, 0, 0, 0),
    ("\u{3231}", 0, 0, 0, 0),
    ("\u{4e00}", 0, 0, 0, 0),
    ("\u{0bef}", 0, 0, 0, 0),
    ("\u{0e59}", 9, 9, 0, 1),
    ("\u{ff19}", 9, 9, 0, 1),
    ("\u{00b9}", 0, 0, 0, 0),
    ("-\u{0e50}x\u{ff19}1", -0x91, u32::MAX - 0x90, 0, 5),
    ("+\u{0e50}\u{ff17}1", 57, 57, 0, 4),
    ("\u{ff19}f\u{0e59}\u{ff46}", 0x9f9, 0x9f9, 16, 3),
    ("2147483647", i32::MAX, 2147483647, 0, 10),
    ("2147483648", i32::MAX, 2147483648, 0, 10),
    ("4294967295", i32::MAX, u32::MAX, 0, 10),
    ("4294967296", i32::MAX, u32::MAX, 0, 10),
    ("9223372036854775807", i32::MAX, u32::MAX, 0, 19),
    ("-2147483647", -2147483647, 2147483649, 0, 11),
    ("-2147483648", i32::MIN, 2147483648, 0, 11),
    ("-4294967295", i32::MIN, 1, 0, 11),
    ("-4294967296", i32::MIN, 1, 0, 11),
    ("-9223372036854775807", i32::MIN, 1, 0, 20),
];

const WCSTOL_ZEROES: [u16; 17] = [
    0x0660, 0x06f0, 0x0966, 0x09e6, 0x0a66, 0x0ae6, 0x0b66, 0x0c66, 0x0ce6, 0x0d66, 0x0e50, 0x0ed0,
    0x0f20, 0x1040, 0x17e0, 0x1810, 0xff10,
];

const CTYPES: [u16; 128] = [
    0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0028, 0x0028, 0x0028,
    0x0028, 0x0028, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020,
    0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0048, 0x0010, 0x0010, 0x0010,
    0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010,
    0x0084, 0x0084, 0x0084, 0x0084, 0x0084, 0x0084, 0x0084, 0x0084, 0x0084, 0x0084, 0x0010, 0x0010,
    0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0181, 0x0181, 0x0181, 0x0181, 0x0181, 0x0181, 0x0101,
    0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101,
    0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010,
    0x0010, 0x0182, 0x0182, 0x0182, 0x0182, 0x0182, 0x0182, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102,
    0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102,
    0x0102, 0x0102, 0x0102, 0x0010, 0x0010, 0x0010, 0x0010, 0x0020,
];

fn wrap_u32(value: i128) -> u32 {
    u32::try_from(value.rem_euclid(1i128 << 32)).expect("reduced modulo 2^32")
}

fn wrap32(value: i128) -> i32 {
    wrap_u32(value).cast_signed()
}

fn wrap_u64(value: i128) -> u64 {
    u64::try_from(value.rem_euclid(1i128 << 64)).expect("reduced modulo 2^64")
}

fn wrap64(value: i128) -> i64 {
    wrap_u64(value).cast_signed()
}

/// A buffer of `LARGE_LEN` dashes followed by NUL, as the Wine test prepares.
fn dash_buffer() -> [u8; LARGE_LEN + 1] {
    let mut buf = [b'-'; LARGE_LEN + 1];
    buf[LARGE_LEN] = 0;
    buf
}

/// Checks that the first `LARGE_LEN` bytes are `text`, a NUL, then dashes.
fn assert_buffer(buf: &[u8; LARGE_LEN + 1], text: &str, label: &str) {
    let mut expected = [b'-'; LARGE_LEN];
    expected[..text.len()].copy_from_slice(text.as_bytes());
    expected[text.len()] = 0;
    assert_eq!(&buf[..LARGE_LEN], &expected[..], "{label}");
    assert_eq!(buf[LARGE_LEN], 0, "{label}: sentinel byte overwritten");
}

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn wide_bytes(bytes: &[u8]) -> Vec<u16> {
    bytes.iter().copied().map(u16::from).collect()
}

fn wide_dash_buffer() -> [u16; LARGE_LEN + 1] {
    let mut buf = [u16::from(b'-'); LARGE_LEN + 1];
    buf[LARGE_LEN] = 0;
    buf
}

fn assert_wide_buffer(buf: &[u16; LARGE_LEN + 1], text: &str, label: &str) {
    let expected_text = utf16(text);
    let mut expected = [u16::from(b'-'); LARGE_LEN];
    expected[..expected_text.len()].copy_from_slice(&expected_text);
    expected[expected_text.len()] = 0;
    assert_eq!(&buf[..LARGE_LEN], &expected[..], "{label}");
    assert_eq!(buf[LARGE_LEN], 0, "{label}: sentinel unit overwritten");
}

#[test]
fn test_ulongtoa() {
    for (i, &(base, value, text, mask)) in ULONG_ROWS.iter().enumerate() {
        if (mask & 0x01) != 0 {
            let mut buf = dash_buffer();
            itoa(wrap32(value), &mut buf, base).expect("itoa");
            assert_buffer(&buf, text, &format!("row {i}: _itoa"));
        }
        if (mask & 0x02) != 0 {
            let mut buf2 = dash_buffer();
            ltoa(wrap32(value), &mut buf2, base).expect("ltoa");
            assert_buffer(&buf2, text, &format!("row {i}: _ltoa"));
        }
        if (mask & 0x04) != 0 {
            let mut buf3 = dash_buffer();
            ultoa(wrap_u32(value), &mut buf3, base).expect("ultoa");
            assert_buffer(&buf3, text, &format!("row {i}: _ultoa"));
        }
    }
}

#[test]
fn test_ulonglongtoa() {
    for (i, &(base, value, text, mask)) in ULONGLONG_ROWS.iter().enumerate() {
        if (mask & 0x01) != 0 {
            let mut buf = dash_buffer();
            i64toa(wrap64(value), &mut buf, base).expect("i64toa");
            assert_buffer(&buf, text, &format!("row {i}: _i64toa"));
        }
        if (mask & 0x02) != 0 {
            let mut buf2 = dash_buffer();
            ui64toa(wrap_u64(value), &mut buf2, base).expect("ui64toa");
            assert_buffer(&buf2, text, &format!("row {i}: _ui64toa"));
        }
    }
}

/// Port of Wine's `test_ulongtow`, lines 471-511.
#[test]
fn test_ulongtow() {
    for (row, &(base, value, text, mask)) in ULONG_ROWS.iter().enumerate() {
        if (mask & 0x10) != 0 {
            let mut buf = wide_dash_buffer();
            itow(wrap32(value), &mut buf, base).expect("_itow should write the expected digits");
            assert_wide_buffer(&buf, text, &format!("row {row}: _itow"));
        }
        if (mask & 0x20) != 0 {
            let mut buf2 = wide_dash_buffer();
            ltow(wrap32(value), &mut buf2, base).expect("_ltow should write the expected digits");
            assert_wide_buffer(&buf2, text, &format!("row {row}: _ltow"));
        }
        if (mask & 0x40) != 0 {
            let mut buf3 = wide_dash_buffer();
            ultow(wrap_u32(value), &mut buf3, base)
                .expect("_ultow should write the expected digits");
            assert_wide_buffer(&buf3, text, &format!("row {row}: _ultow"));
        }
    }
}

/// Port of Wine's `test_ulonglongtow`, lines 814-847.
#[test]
fn test_ulonglongtow() {
    for (row, &(base, value, text, mask)) in ULONGLONG_ROWS.iter().enumerate() {
        if (mask & 0x10) != 0 {
            let mut buf = wide_dash_buffer();
            i64tow(wrap64(value), &mut buf, base)
                .expect("_i64tow should write the expected digits");
            assert_wide_buffer(&buf, text, &format!("row {row}: _i64tow"));
        }
        if (mask & 0x20) != 0 {
            let mut buf2 = wide_dash_buffer();
            ui64tow(wrap_u64(value), &mut buf2, base)
                .expect("_ui64tow should write the expected digits");
            assert_wide_buffer(&buf2, text, &format!("row {row}: _ui64tow"));
        }
    }
}

/// Port of Wine's `test_wcschr`, lines 1264-1274.
#[test]
fn test_wcschr() {
    let mut text = utf16("abracadabra");
    text.push(0);

    assert_eq!(
        wcschr(&text, u16::from(b'a')),
        Some(0),
        "wcschr should find the first a"
    );
    assert_eq!(
        wcschr(&text, 0),
        Some(11),
        "wcschr should find the terminator"
    );
    assert_eq!(
        wcschr(&text, u16::from(b'x')),
        None,
        "wcschr should report a missing character"
    );
}

/// Port of Wine's `test_wcsrchr`, lines 1276-1286.
#[test]
fn test_wcsrchr() {
    let mut text = utf16("abracadabra");
    text.push(0);

    assert_eq!(
        wcsrchr(&text, u16::from(b'a')),
        Some(10),
        "wcsrchr should find the last a"
    );
    assert_eq!(
        wcsrchr(&text, 0),
        Some(11),
        "wcsrchr should find the terminator"
    );
    assert_eq!(
        wcsrchr(&text, u16::from(b'x')),
        None,
        "wcsrchr should report a missing character"
    );
}

/// Port of Wine's `test_wcsncpy`, lines 2237-2252.
#[test]
fn test_wcsncpy() {
    let mut dst = [0xbbbb_u16; 8];
    let src = utf16("1234567");
    wcsncpy(&mut dst, &src, 6).expect("six UTF-16 units should fit");

    let expected = utf16("123456");
    assert_eq!(
        &dst[..6],
        expected.as_slice(),
        "wcsncpy should copy the requested six units"
    );
    assert_eq!(dst[6], 0xbbbb, "wcsncpy should not write past its count");

    let mut dst2 = [0xbbbb_u16; 8];
    let src2 = utf16("123");
    wcsncpy(&mut dst2, &src2, 5).expect("five UTF-16 units should fit");
    assert_eq!(dst2[4], 0, "wcsncpy should pad the output with NUL");
    assert_eq!(dst2[5], 0xbbbb, "wcsncpy should not write past its count");
}

#[test]
fn ours_wcsncpy_pads_after_the_source_nul() {
    let mut dst = [0xbbbb_u16; 5];
    let src = utf16("123");
    wcsncpy(&mut dst, &src, 5).expect("the destination should hold five padded units");

    let mut expected = utf16("123");
    expected.extend([0, 0]);
    assert_eq!(dst.as_slice(), expected.as_slice());
}

#[test]
fn ours_wcsncpy_rejects_a_short_destination_without_writing() {
    let mut dst = [0xbbbb_u16; 4];
    let src = utf16("123");
    let result = wcsncpy(&mut dst, &src, 5);

    assert_eq!(result, Err(StringError::OutOfBounds));
    assert_eq!(
        dst, [0xbbbb; 4],
        "a short destination should remain unchanged"
    );
}

#[test]
fn ours_wcsncpy_zero_length_is_a_noop() {
    let mut dst = [0xbbbb_u16; 3];
    let src = utf16("123");
    wcsncpy(&mut dst, &src, 0).expect("a zero-length copy should succeed");

    assert_eq!(dst, [0xbbbb; 3], "a zero-length copy should not write");
}

#[test]
fn wide_copy_and_append_preserve_raw_units_and_destination_tails() {
    let source = [0xd800, 0x0100, 0, 0xffff];
    let mut copied = [0xaaaa; 5];
    wcscpy(&mut copied, &source).expect("wide source and terminator fit");
    assert_eq!(copied, [0xd800, 0x0100, 0, 0xaaaa, 0xaaaa]);

    let mut bounded = [0xbbbb; 4];
    wcsncpy(&mut bounded, &source, 3).expect("three units fit");
    assert_eq!(bounded, [0xd800, 0x0100, 0, 0xbbbb]);

    let mut appended = [0xcccc, 0xdddd, 0, 0xeeee, 0xffff];
    wcscat(&mut appended, &[0xdfff, 0, 0x1234]).expect("append fits");
    assert_eq!(appended, [0xcccc, 0xdddd, 0xdfff, 0, 0xffff]);

    let mut bounded_append = [0x0041, 0, 0xaaaa, 0xbbbb, 0xcccc];
    wcsncat(&mut bounded_append, &[0xd800, 0xdfff, 0], 1).expect("one unit fits");
    assert_eq!(bounded_append, [0x0041, 0xd800, 0, 0xbbbb, 0xcccc]);
}

#[test]
fn wide_checked_copy_apis_match_wine_capacity_and_count_rules() {
    let mut copied = [0xaaaa; 4];
    wcscpy_s(Some(&mut copied), Some(&[0x0041, 0, 0xffff])).expect("source terminator fits");
    assert_eq!(copied, [0x0041, 0, 0xaaaa, 0xaaaa]);

    let mut copy_error = [0xbbbb; 2];
    assert_eq!(
        wcscpy_s(Some(&mut copy_error), Some(&[1, 2])),
        Err(StringError::Range)
    );
    assert_eq!(copy_error, [0, 2]);

    let mut truncated = [0xcccc; 4];
    assert_eq!(
        wcsncpy_s(Some(&mut truncated), Some(&[1, 2, 3, 4]), TRUNCATE),
        Err(StringError::Truncated)
    );
    assert_eq!(truncated, [1, 2, 3, 0]);

    let mut exact = [0xdddd; 4];
    wcsncpy_s(Some(&mut exact), Some(&[1, 2]), 2).expect("finite count below capacity succeeds");
    assert_eq!(
        exact,
        [1, 2, 0, 0xdddd],
        "finite count should append a terminator"
    );
    let mut range = [0xeeee; 3];
    assert_eq!(
        wcsncpy_s(Some(&mut range), Some(&[1, 2, 3]), 3),
        Err(StringError::Range)
    );
    assert_eq!(
        range,
        [0, 2, 0xeeee],
        "range failure should retain partial writes"
    );

    let mut zero_count = [0xffff; 2];
    wcsncpy_s(Some(&mut zero_count), None, 0).expect("zero count does not require a source");
    assert_eq!(zero_count, [0, 0xffff]);
}

#[test]
fn wide_checked_append_apis_match_wine_count_and_truncation_rules() {
    let mut appended = [0x0041, 0, 0xaaaa, 0xbbbb];
    wcscat_s(Some(&mut appended), Some(&[0x0100, 0])).expect("source terminator fits");
    assert_eq!(appended, [0x0041, 0x0100, 0, 0xbbbb]);

    let mut trunc = [0x0041, 0, 0xcccc, 0xdddd];
    assert_eq!(
        wcsncat_s(Some(&mut trunc), Some(&[0x0100, 0x0101]), TRUNCATE),
        Err(StringError::Truncated)
    );
    assert_eq!(
        trunc,
        [0x0041, 0x0100, 0x0101, 0],
        "truncation should retain the prefix that fits"
    );

    let mut finite = [0x0041, 0, 0xeeee, 0xffff];
    wcsncat_s(Some(&mut finite), Some(&[0x0100, 0x0101]), 1)
        .expect("bounded append includes its terminator");
    assert_eq!(finite, [0x0041, 0x0100, 0, 0xffff]);

    let mut zero_count = [0x1234, 0x5678];
    wcsncat_s(Some(&mut zero_count), None, 0)
        .expect("zero count does not require a source or terminator");
    assert_eq!(zero_count, [0x1234, 0x5678]);

    let mut unterminated = [0x1111; 2];
    assert_eq!(
        wcscat_s(Some(&mut unterminated), Some(&[])),
        Err(StringError::Range)
    );
    assert_eq!(unterminated, [0, 0x1111]);
}

#[test]
fn wide_copy_and_append_reject_short_destinations_without_writing() {
    let mut copy = [0xbbbb_u16; 2];
    assert_eq!(
        wcscpy(&mut copy, &[1, 2]),
        Err(StringError::OutOfBounds),
        "wcscpy should reject a destination without room for the NUL"
    );
    assert_eq!(copy, [0xbbbb; 2], "a failed wcscpy should not write");

    let mut short = [1_u16, 0];
    assert_eq!(
        wcscat(&mut short, &[2]),
        Err(StringError::OutOfBounds),
        "wcscat should reject a result without room for the NUL"
    );
    assert_eq!(short, [1, 0], "a failed wcscat should not write");

    let mut unterminated = [1_u16, 2];
    assert_eq!(
        wcscat(&mut unterminated, &[3]),
        Err(StringError::OutOfBounds),
        "wcscat should reject a destination with no NUL in the slice"
    );
    assert_eq!(unterminated, [1, 2], "a failed wcscat should not write");

    let mut bounded = [1_u16, 0];
    assert_eq!(
        wcsncat(&mut bounded, &[2, 3], 2),
        Err(StringError::OutOfBounds),
        "wcsncat should reject a result without room for the NUL"
    );
    assert_eq!(bounded, [1, 0], "a failed wcsncat should not write");

    let mut empty: [u16; 0] = [];
    assert_eq!(
        wcsncat(&mut empty, &[], 0),
        Err(StringError::OutOfBounds),
        "wcsncat should reject an empty destination even for a zero count"
    );
}

#[test]
fn wide_checked_apis_reject_missing_and_empty_arguments() {
    let mut empty: [u16; 0] = [];
    let src: &[u16] = &[1];
    assert_eq!(
        wcscpy_s(None, Some(src)),
        Err(StringError::InvalidParameter),
        "wcscpy_s should reject a missing destination"
    );
    assert_eq!(
        wcscpy_s(Some(&mut empty), Some(src)),
        Err(StringError::InvalidParameter),
        "wcscpy_s should reject an empty destination"
    );
    assert_eq!(
        wcscat_s(None, Some(src)),
        Err(StringError::InvalidParameter),
        "wcscat_s should reject a missing destination"
    );
    assert_eq!(
        wcscat_s(Some(&mut empty), Some(src)),
        Err(StringError::InvalidParameter),
        "wcscat_s should reject an empty destination"
    );
    assert_eq!(
        wcsncpy_s(None, Some(src), 1),
        Err(StringError::InvalidParameter),
        "wcsncpy_s should reject a missing destination for a nonzero count"
    );
    assert_eq!(
        wcsncpy_s(Some(&mut empty), Some(src), 1),
        Err(StringError::InvalidParameter),
        "wcsncpy_s should reject an empty destination for a nonzero count"
    );
    assert_eq!(
        wcsncat_s(None, Some(src), 1),
        Err(StringError::InvalidParameter),
        "wcsncat_s should reject a missing destination"
    );
    assert_eq!(
        wcsncat_s(Some(&mut empty), Some(src), 0),
        Err(StringError::InvalidParameter),
        "wcsncat_s should reject an empty destination before checking the count"
    );
    assert_eq!(
        wcsncpy_s(None, None, 0),
        Ok(()),
        "wcsncpy_s with a zero count should succeed without a destination"
    );
    assert_eq!(
        wcsncpy_s(Some(&mut empty), None, 0),
        Ok(()),
        "wcsncpy_s with a zero count should succeed with an empty destination"
    );

    type Checked = fn(Option<&mut [u16]>, Option<&[u16]>) -> Result<(), StringError>;
    let missing_source: [(&str, Checked); 2] = [("wcscpy_s", wcscpy_s), ("wcscat_s", wcscat_s)];
    for (name, function) in missing_source {
        let mut dst = [1_u16, 2];
        assert_eq!(
            function(Some(&mut dst), None),
            Err(StringError::InvalidParameter),
            "{name} should reject a missing source"
        );
        assert_eq!(
            dst,
            [0, 2],
            "{name} should clear the first destination unit"
        );
    }

    let mut copy_count = [1_u16, 2];
    assert_eq!(
        wcsncpy_s(Some(&mut copy_count), None, 1),
        Err(StringError::InvalidParameter),
        "wcsncpy_s should reject a missing source for a nonzero count"
    );
    assert_eq!(copy_count, [0, 2], "wcsncpy_s should clear the first unit");

    let mut append_count = [1_u16, 2];
    assert_eq!(
        wcsncat_s(Some(&mut append_count), None, 1),
        Err(StringError::InvalidParameter),
        "wcsncat_s should reject a missing source for a nonzero count"
    );
    assert_eq!(
        append_count,
        [0, 2],
        "wcsncat_s should clear the first unit"
    );

    let mut unterminated = [1_u16, 2];
    assert_eq!(
        wcsncat_s(Some(&mut unterminated), Some(src), 1),
        Err(StringError::InvalidParameter),
        "wcsncat_s should reject a destination with no NUL in the slice"
    );
    assert_eq!(
        unterminated,
        [0, 2],
        "wcsncat_s should clear the first unit"
    );
}

#[test]
fn wide_checked_apis_report_range_truncation_and_early_nul_edges() {
    let mut append_range = [1_u16, 0];
    assert_eq!(
        wcsncat_s(Some(&mut append_range), Some(&[2, 3]), 5),
        Err(StringError::Range),
        "wcsncat_s should report Range when a finite-count result does not fit"
    );
    assert_eq!(
        append_range,
        [0, 2],
        "wcsncat_s should clear the first unit and retain other partial writes"
    );

    let mut append_truncate = [1_u16, 0];
    assert_eq!(
        wcsncat_s(Some(&mut append_truncate), Some(&[]), TRUNCATE),
        Err(StringError::Truncated),
        "wcsncat_s with TRUNCATE should truncate at the last slot before reading the source"
    );
    assert_eq!(append_truncate, [1, 0], "truncation should keep the prefix");

    let mut copy_truncate = [0xbbbb_u16; 3];
    assert_eq!(
        wcsncpy_s(Some(&mut copy_truncate), Some(&[1, 2]), TRUNCATE),
        Err(StringError::Truncated),
        "wcsncpy_s with TRUNCATE should truncate even on an exact fit"
    );
    assert_eq!(copy_truncate, [1, 2, 0], "truncation should append a NUL");

    let mut early_nul = [0xbbbb_u16; 4];
    wcsncpy_s(Some(&mut early_nul), Some(&[1, 0, 9]), 3)
        .expect("a source NUL before the copy limit should succeed");
    assert_eq!(
        early_nul,
        [1, 0, 0xbbbb, 0xbbbb],
        "wcsncpy_s should not pad after the source NUL"
    );

    let mut zero_clears = [1_u16, 2];
    wcsncpy_s(Some(&mut zero_clears), None, 0).expect("zero count should succeed");
    assert_eq!(
        zero_clears,
        [0, 2],
        "a zero count should clear the first unit"
    );

    let mut empty_source = [1_u16, 0];
    wcscat_s(Some(&mut empty_source), Some(&[])).expect("an empty source should fit");
    assert_eq!(
        empty_source,
        [1, 0],
        "appending nothing should keep the string"
    );
}

/// Port of Wine's `test_wcslwrupr`, lines 1288-1330.
#[test]
fn test_wcslwrupr() {
    let mut sample = utf16("abracadabra");
    sample.push(0);
    wcslwr(&mut sample);

    let mut lowercase_sample = utf16("abracadabra");
    lowercase_sample.push(0);
    assert_eq!(
        sample.as_slice(),
        lowercase_sample.as_slice(),
        "wcslwr should preserve lowercase ASCII"
    );

    wcsupr(&mut sample);
    let mut uppercase_sample = utf16("ABRACADABRA");
    uppercase_sample.push(0);
    assert_eq!(
        sample.as_slice(),
        uppercase_sample.as_slice(),
        "wcsupr should convert ASCII letters to uppercase"
    );

    let mut empty = [0_u16; 1];
    wcslwr(&mut empty);
    wcsupr(&mut empty);
    assert_eq!(
        empty,
        [0],
        "case conversion should preserve an empty string"
    );

    let mut lowercase_buffer: Vec<u16> = (1_u16..=u16::MAX).collect();
    lowercase_buffer.push(0);
    wcslwr(&mut lowercase_buffer);
    let lowercase_mismatch = (1_u16..=u16::MAX)
        .zip(lowercase_buffer.iter().copied())
        .position(|(unit, actual)| {
            let expected = if (u16::from(b'A')..=u16::from(b'Z')).contains(&unit) {
                unit + 0x20
            } else {
                unit
            };
            actual != expected
        });
    assert_eq!(
        lowercase_mismatch, None,
        "wcslwr should apply the Wine ASCII mapping to every UTF-16 unit"
    );

    let mut uppercase_buffer: Vec<u16> = (1_u16..=u16::MAX).collect();
    uppercase_buffer.push(0);
    wcsupr(&mut uppercase_buffer);
    let uppercase_mismatch = (1_u16..=u16::MAX)
        .zip(uppercase_buffer.iter().copied())
        .position(|(unit, actual)| {
            let expected = if (u16::from(b'a')..=u16::from(b'z')).contains(&unit) {
                unit - 0x20
            } else {
                unit
            };
            actual != expected
        });
    assert_eq!(
        uppercase_mismatch, None,
        "wcsupr should apply the Wine ASCII mapping to every UTF-16 unit"
    );
}

/// Port of Wine's `test_wcsicmp`, lines 1332-1352.
#[test]
fn test_wcsicmp() {
    let mut buf_a = [0_u16; 2];
    let mut buf_b = [0_u16; 2];

    for left in 0_u16..0x300_u16 {
        let lowercase_left = if (u16::from(b'A')..=u16::from(b'Z')).contains(&left) {
            left + 0x20
        } else {
            left
        };
        buf_a[0] = left;
        for right in 0_u16..0x300_u16 {
            let lowercase_right = if (u16::from(b'A')..=u16::from(b'Z')).contains(&right) {
                right + 0x20
            } else {
                right
            };
            let expected = i32::from(lowercase_left) - i32::from(lowercase_right);
            buf_b[0] = right;
            assert_eq!(
                wcsicmp(&buf_a, &buf_b),
                expected,
                "wcsicmp({left:#06x}, {right:#06x}) should return the first difference"
            );
            assert_eq!(
                wcsnicmp(&buf_a, &buf_b, 2),
                expected,
                "wcsnicmp({left:#06x}, {right:#06x}, 2) should return the first difference"
            );
        }
    }
}

#[test]
fn ours_wcslwr_stops_at_the_first_nul() {
    let uppercase_a = u16::from(b'A');
    let uppercase_b = u16::from(b'B');
    let lowercase_a = u16::from(b'a');
    let mut text = [uppercase_a, 0, uppercase_b, 0];

    wcslwr(&mut text);

    assert_eq!(
        text,
        [lowercase_a, 0, uppercase_b, 0],
        "wcslwr should not convert units after the first NUL"
    );
}

#[test]
fn ours_wcsupr_stops_at_the_first_nul() {
    let lowercase_a = u16::from(b'a');
    let lowercase_b = u16::from(b'b');
    let uppercase_a = u16::from(b'A');
    let mut text = [lowercase_a, 0, lowercase_b, 0];

    wcsupr(&mut text);

    assert_eq!(
        text,
        [uppercase_a, 0, lowercase_b, 0],
        "wcsupr should not convert units after the first NUL"
    );
}

#[test]
fn ours_wcsnicmp_compares_at_most_n_units() {
    let left = utf16("abx");
    let right = utf16("aby");

    assert_eq!(
        wcsnicmp(&left, &right, 2),
        0,
        "wcsnicmp should ignore differences after its count"
    );
    assert_eq!(
        wcsnicmp(&left, &right, 3),
        -1,
        "wcsnicmp should report a difference within its count"
    );
}

#[test]
fn ours_wcsicmp_treats_slice_end_as_nul() {
    let without_nul = utf16("A");
    let with_nul = [u16::from(b'a'), 0];

    assert_eq!(
        wcsicmp(&without_nul, &with_nul),
        0,
        "wcsicmp should treat the end of a slice as the terminator"
    );
}

#[test]
fn ours_wide_searches_use_slice_end_as_the_terminator() {
    let text = utf16("aba");

    assert_eq!(
        wcschr(&text, 0),
        Some(3),
        "wcschr should match the implicit NUL at the slice end"
    );
    assert_eq!(
        wcsrchr(&text, 0),
        Some(3),
        "wcsrchr should match the implicit NUL at the slice end"
    );
}

#[test]
fn ours_wide_searches_stop_at_the_first_embedded_nul() {
    let text = [u16::from(b'a'), u16::from(b'b'), 0, u16::from(b'a'), 0];

    assert_eq!(
        wcschr(&text, u16::from(b'a')),
        Some(0),
        "wcschr should ignore matches after the first NUL"
    );
    assert_eq!(
        wcsrchr(&text, u16::from(b'a')),
        Some(0),
        "wcsrchr should ignore matches after the first NUL"
    );
}

// These read-only wide cases are derived from Wine 11.22's `dlls/ntdll/wcstring.c`
// bodies, not additional cases from `dlls/ntdll/tests/string.c`, which directly
// tests only wcschr/wcsrchr among these searches. Slice-end cases test our bounded contract.
#[test]
fn ours_wcslen_counts_units_until_nul_or_slice_end() {
    let cases: &[(&[u16], usize)] = &[
        (&[], 0),
        (&[0], 0),
        (&[0, 0xffff], 0),
        (&[0x0100, 0], 1),
        (&[0x0100, 0, 0xffff], 1),
        (&[0x0100], 1),
        (&[0xd83d, 0xde00, 0], 2),
        (&[0xd800, 0xffff], 2),
    ];

    for &(text, expected) in cases {
        assert_eq!(
            wcslen(text),
            expected,
            "wcslen should count raw units before the first NUL or slice end: {text:x?}"
        );
    }
}

#[test]
fn ours_wcsnlen_respects_count_nul_and_slice_bounds() {
    let cases: &[(&[u16], usize, usize)] = &[
        (&[], 0, 0),
        (&[], usize::MAX, 0),
        (&[0, 0xffff], usize::MAX, 0),
        (&[0x0100, 0xd800, 0, 0xffff], 0, 0),
        (&[0x0100, 0xd800, 0, 0xffff], 1, 1),
        (&[0x0100, 0xd800, 0, 0xffff], 2, 2),
        (&[0x0100, 0xd800, 0, 0xffff], 3, 2),
        (&[0x0100, 0xd800, 0, 0xffff], usize::MAX, 2),
        (&[0xd83d, 0xde00], 0, 0),
        (&[0xd83d, 0xde00], 1, 1),
        (&[0xd83d, 0xde00], 2, 2),
        (&[0xd83d, 0xde00], 3, 2),
        (&[0xd83d, 0xde00], usize::MAX, 2),
    ];

    for &(text, count, expected) in cases {
        assert_eq!(
            wcsnlen(text, count),
            expected,
            "wcsnlen should stop at its count, the first NUL, or slice end: {text:x?}, {count}"
        );
    }
}

#[test]
fn ours_wcscmp_and_unlimited_wcsncmp_return_exact_unsigned_unit_differences() {
    let cases: &[(&[u16], &[u16], i32)] = &[
        (&[], &[], 0),
        (&[], &[0, 0xffff], 0),
        (&[0, 0xffff], &[0, 1], 0),
        (&[0x0041], &[0x0061], -32),
        (&[0xffff, 0], &[1, 0], 65534),
        (&[1, 0], &[0xffff, 0], -65534),
        (&[0xffff], &[], 65535),
        (&[], &[0xffff], -65535),
        (&[0xd800], &[0xe000], -2048),
        (&[0x1234], &[0x1234, 0], 0),
        (&[0x1234], &[0x1234, 0xffff], -65535),
        (&[0x1234, 0xffff], &[0x1234], 65535),
        (&[0x0041, 0, 0xffff], &[0x0041, 0, 1], 0),
        (&[0x0041, 0x0100, 0], &[0x0041, 0x0300, 0], -512),
    ];

    for &(left, right, expected) in cases {
        assert_eq!(
            wcscmp(left, right),
            expected,
            "wcscmp should return the exact first unit difference, stopping at NUL or slice end: {left:x?}, {right:x?}"
        );
        assert_eq!(
            wcsncmp(left, right, usize::MAX),
            expected,
            "unlimited wcsncmp should preserve the exact bounded comparison result: {left:x?}, {right:x?}"
        );
    }
}

#[test]
fn ours_wcsncmp_ignores_units_outside_its_count() {
    let cases: &[(&[u16], &[u16], usize, i32)] = &[
        (&[0xffff], &[1], 0, 0),
        (&[], &[0xffff], 0, 0),
        (&[0xffff], &[], 0, 0),
        (&[], &[], 0, 0),
        (&[0x0100, 0x0041], &[0x0100, 0x0061], 1, 0),
        (&[0x0100, 0x0041], &[0x0100, 0x0061], 2, -32),
        (&[0x0100], &[0x0100, 0xffff], 1, 0),
        (&[0x0100], &[0x0100, 0xffff], 2, -65535),
        (&[0x0100, 0, 0xffff], &[0x0100, 0, 1], 3, 0),
        (&[0x0100, 0], &[0x0100], 3, 0),
    ];

    for &(left, right, count, expected) in cases {
        assert_eq!(
            wcsncmp(left, right, count),
            expected,
            "wcsncmp should compare at most {count} units and stop at the first NUL or slice end: {left:x?}, {right:x?}"
        );
    }
}

#[test]
fn ours_wcsstr_finds_the_first_complete_case_sensitive_match() {
    let cases = [
        ("ababa\0", "aba\0", Some(0)),
        ("aaab\0", "aab\0", Some(1)),
        ("abc\0", "abc\0", Some(0)),
        ("abc", "bc", Some(1)),
        ("abc", "c", Some(2)),
        ("abc", "d", None),
        ("abc", "abcd", None),
        ("ab", "ac", None),
        ("Aa", "aa", None),
        ("a😀xy", "xy", Some(3)),
    ];

    for (text, needle, expected) in cases {
        assert_eq!(
            wcsstr(&utf16(text), &utf16(needle)),
            expected,
            "wcsstr should return the first complete match in code-unit indices: {text:?}, {needle:?}"
        );
    }
}

#[test]
fn ours_wcsstr_respects_nul_and_slice_ends_including_wines_empty_haystack_rule() {
    let cases = [
        ("", "", None),
        ("", "a", None),
        ("\0ignored", "", None),
        ("\0ignored", "\0ignored", None),
        ("a", "", Some(0)),
        ("a", "\0ignored", Some(0)),
        ("a\0match", "match", None),
        ("a\0b", "ab", None),
        ("abc\0ignored", "bc\0different", Some(1)),
        ("a", "a\0tail", Some(0)),
    ];

    for (text, needle, expected) in cases {
        assert_eq!(
            wcsstr(&utf16(text), &utf16(needle)),
            expected,
            "wcsstr should stop both strings at NUL or slice end and never match an empty haystack: {text:?}, {needle:?}"
        );
    }
}

#[test]
fn ours_wcsstr_matches_raw_units_without_decoding_surrogates() {
    let text = [0xd83d, 0xde00, 0xd800, 0xffff, 0];

    assert_eq!(
        wcsstr(&text, &[0xde00, 0xd800, 0xffff]),
        Some(1),
        "wcsstr should permit a match starting inside a surrogate pair and ending at NUL"
    );
    assert_eq!(
        wcsstr(&text, &[0xd800, 0x00ff]),
        None,
        "wcsstr should compare all sixteen bits of each unit"
    );
}

#[test]
fn ours_wide_span_family_respects_sets_nul_and_slice_bounds() {
    let empty: &[u16] = &[];
    let cases = [
        (empty, empty, 0, 0, None),
        (&[], &[0xffff], 0, 0, None),
        (&[0, 0xffff], &[0, 0xffff], 0, 0, None),
        (&[0x0100, 0x0200, 0], &[], 0, 2, None),
        (&[0x0100, 0x0200, 0], &[0xffff, 0], 0, 2, None),
        (&[0x0100, 0x0200, 0], &[0x0200, 0], 0, 1, Some(1)),
        (&[0x0100, 0x0200], &[0x0200, 0x0100], 2, 0, Some(0)),
        (
            &[0x0100, 0x0200, 0x0100, 0x0300, 0],
            &[0x0100, 0x0200, 0],
            3,
            0,
            Some(0),
        ),
        (&[0xffff, 0, 0x0100], &[0, 0xffff], 0, 1, None),
        (&[0x0100, 0, 0xffff], &[0xffff], 0, 1, None),
        (&[0x0100, 0, 0xffff], &[0x0100, 0, 0xffff], 1, 0, Some(0)),
        (&[0x0100, 0x0200], &[0x0200, 0, 0x0100], 0, 1, Some(1)),
        (&[0xd800, 0xffff, 0], &[0xffff, 0xd800], 2, 0, Some(0)),
        (&[0x0100, 0xffff, 0], &[0x00ff], 0, 2, None),
    ];

    for (text, set, accepted, rejected, first) in cases {
        assert_eq!(
            wcsspn(text, set),
            accepted,
            "wcsspn should count only the accepted initial raw units: {text:x?}, {set:x?}"
        );
        assert_eq!(
            wcscspn(text, set),
            rejected,
            "wcscspn should stop at the first rejected unit, NUL, or slice end: {text:x?}, {set:x?}"
        );
        assert_eq!(
            wcspbrk(text, set),
            first,
            "wcspbrk should return the first accepted code-unit index, never NUL or post-NUL units: {text:x?}, {set:x?}"
        );
    }
}

#[test]
fn ours_wide_integer_writers_reject_radix_below_two_without_writing() {
    let mut buf1 = [0xaaaa_u16; 4];
    let mut buf2 = [0xaaaa_u16; 4];
    let mut buf3 = [0xaaaa_u16; 4];
    let mut buf4 = [0xaaaa_u16; 4];
    let mut buf5 = [0xaaaa_u16; 4];

    for radix in [-1, 0, 1] {
        assert_eq!(
            itow(123, &mut buf1, radix),
            Err(StringError::InvalidParameter)
        );
        assert_eq!(
            ltow(123, &mut buf2, radix),
            Err(StringError::InvalidParameter)
        );
        assert_eq!(
            ultow(123, &mut buf3, radix),
            Err(StringError::InvalidParameter)
        );
        assert_eq!(
            i64tow(123, &mut buf4, radix),
            Err(StringError::InvalidParameter)
        );
        assert_eq!(
            ui64tow(123, &mut buf5, radix),
            Err(StringError::InvalidParameter)
        );
        assert_eq!(
            buf1, [0xaaaa; 4],
            "invalid radix should not write _itow output"
        );
        assert_eq!(
            buf2, [0xaaaa; 4],
            "invalid radix should not write _ltow output"
        );
        assert_eq!(
            buf3, [0xaaaa; 4],
            "invalid radix should not write _ultow output"
        );
        assert_eq!(
            buf4, [0xaaaa; 4],
            "invalid radix should not write _i64tow output"
        );
        assert_eq!(
            buf5, [0xaaaa; 4],
            "invalid radix should not write _ui64tow output"
        );
    }
}

#[test]
fn ours_wide_integer_writers_report_short_buffers_without_writing() {
    let mut buf1 = [0xaaaa_u16; 3];
    let mut buf2 = [0xaaaa_u16; 3];
    let mut buf3 = [0xaaaa_u16; 3];
    let mut buf4 = [0xaaaa_u16; 3];
    let mut buf5 = [0xaaaa_u16; 3];

    assert_eq!(itow(123, &mut buf1, 10), Err(StringError::OutOfBounds));
    assert_eq!(ltow(123, &mut buf2, 10), Err(StringError::OutOfBounds));
    assert_eq!(ultow(123, &mut buf3, 10), Err(StringError::OutOfBounds));
    assert_eq!(i64tow(123, &mut buf4, 10), Err(StringError::OutOfBounds));
    assert_eq!(ui64tow(123, &mut buf5, 10), Err(StringError::OutOfBounds));
    assert_eq!(
        buf1, [0xaaaa; 3],
        "short output should not modify _itow buffer"
    );
    assert_eq!(
        buf2, [0xaaaa; 3],
        "short output should not modify _ltow buffer"
    );
    assert_eq!(
        buf3, [0xaaaa; 3],
        "short output should not modify _ultow buffer"
    );
    assert_eq!(
        buf4, [0xaaaa; 3],
        "short output should not modify _i64tow buffer"
    );
    assert_eq!(
        buf5, [0xaaaa; 3],
        "short output should not modify _ui64tow buffer"
    );
}

#[test]
fn ours_wide_integer_writers_accept_a_buffer_of_exactly_the_text_and_nul() {
    let mut buf = [0xaaaa_u16; 4];
    itow(123, &mut buf, 10).expect("an exactly sized wide buffer should fit");

    let mut expected = utf16("123");
    expected.push(0);
    assert_eq!(buf.as_slice(), expected.as_slice());
}

#[test]
fn test_atoi() {
    for (i, &(input, value)) in STR2LONG_ROWS.iter().enumerate() {
        assert_eq!(atoi(input), wrap32(value), "row {i}");
    }
}

#[test]
fn test_atol() {
    for (i, &(input, value)) in STR2LONG_ROWS.iter().enumerate() {
        assert_eq!(atol(input), wrap32(value), "row {i}");
    }
}

#[test]
fn test_atoi64() {
    for (i, &(input, value, overflow)) in STR2LONGLONG_ROWS.iter().enumerate() {
        let result = atoi64(input);
        let expected = wrap64(value);
        if overflow == 0 {
            assert_eq!(result, expected, "row {i}");
        } else {
            let saturated = if overflow == -1 { i64::MIN } else { i64::MAX };
            assert!(
                result == expected || result == saturated,
                "row {i}: got {result}, expected {expected} or {saturated}"
            );
        }
    }
}

/// Port of Wine's `test_wtoi`, lines 960-974.
#[test]
fn test_wtoi() {
    for (row, &(input, expected)) in STR2LONG_ROWS.iter().enumerate() {
        let wide_input = wide_bytes(input);
        assert_eq!(
            wtoi(&wide_input),
            wrap32(expected),
            "row {row}: _wtoi should match the Wine value"
        );
    }
}

/// Port of Wine's `test_wtol`, lines 1002-1020.
#[test]
fn test_wtol() {
    for (row, &(input, expected)) in STR2LONG_ROWS.iter().enumerate() {
        let wide_input = wide_bytes(input);
        assert_eq!(
            wtol(&wide_input),
            wrap32(expected),
            "row {row}: _wtol should match the Wine value"
        );
    }

    let wine_spaces = utf16("\t\u{00a0}\n 12");
    assert_eq!(
        wtol(&wine_spaces),
        12,
        "_wtol should skip Wine whitespace including NBSP"
    );
    let unsupported_space = utf16("\u{3000} 12");
    assert_eq!(
        wtol(&unsupported_space),
        0,
        "_wtol should not skip U+3000 in Wine's fixed whitespace table"
    );
}

/// Port of Wine's `test_wtoi64`, lines 1169-1196.
#[test]
fn test_wtoi64() {
    for (row, &(input, expected, overflow)) in STR2LONGLONG_ROWS.iter().enumerate() {
        let wide_input = wide_bytes(input);
        let result = wtoi64(&wide_input);
        let wrapped = wrap64(expected);
        if overflow == 0 {
            assert_eq!(
                result, wrapped,
                "row {row}: _wtoi64 should match the Wine value"
            );
        } else {
            let saturated = if overflow == -1 { i64::MIN } else { i64::MAX };
            assert!(
                result == wrapped || result == saturated,
                "row {row}: got {result}, expected {wrapped} or {saturated}"
            );
        }
    }

    let wine_spaces = utf16("\t\u{00a0}\n 12");
    assert_eq!(
        wtoi64(&wine_spaces),
        12,
        "_wtoi64 should skip Wine whitespace including NBSP"
    );
    let unsupported_spaces = utf16("\u{2002}\u{2003} 12");
    assert_eq!(
        wtoi64(&unsupported_spaces),
        0,
        "_wtoi64 should not skip U+2002 or U+2003"
    );
}

/// Port of Wine's `test_wcstol`, lines 1198-1262.
#[test]
fn test_wcstol() {
    for (row, &(text, expected_signed, expected_unsigned, base, expected_end)) in
        WCSTOL_ROWS.iter().enumerate()
    {
        let input = utf16(text);
        let (signed, signed_end) = wcstol(&input, base);
        let (unsigned, unsigned_end) = wcstoul(&input, base);
        assert_eq!(
            signed, expected_signed,
            "row {row}: wcstol should match the Wine signed value"
        );
        assert_eq!(
            unsigned, expected_unsigned,
            "row {row}: wcstoul should match the Wine unsigned value"
        );
        assert_eq!(
            signed_end, expected_end,
            "row {row}: wcstol should report the end of parsed UTF-16 digits"
        );
        assert_eq!(
            unsigned_end, expected_end,
            "row {row}: wcstoul should report the end of parsed UTF-16 digits"
        );
    }

    for zero in WCSTOL_ZEROES {
        let decimal = [zero + 4, zero, zero + 5, 0];
        assert_eq!(
            wcstol(&decimal, 0).0,
            405,
            "wcstol should parse Unicode digits after U+{zero:04x}"
        );
        assert_eq!(
            wcstoul(&decimal, 0).0,
            405,
            "wcstoul should parse Unicode digits after U+{zero:04x}"
        );

        let hexadecimal = [zero + 4, zero + 10, zero + 5, 0];
        assert_eq!(
            wcstol(&hexadecimal, 16).0,
            4,
            "wcstol should stop at the first non-digit after U+{zero:04x}"
        );
        assert_eq!(
            wcstoul(&hexadecimal, 16).0,
            4,
            "wcstoul should stop at the first non-digit after U+{zero:04x}"
        );
    }
}

#[test]
fn ours_wide_atoi_family_ignores_unicode_decimal_digits() {
    let thai_digit = utf16("\u{0e51}");

    assert_eq!(
        wtoi(&thai_digit),
        0,
        "_wtoi should accept only ASCII digits"
    );
    assert_eq!(
        wtol(&thai_digit),
        0,
        "_wtol should accept only ASCII digits"
    );
    assert_eq!(
        wtoi64(&thai_digit),
        0,
        "_wtoi64 should accept only ASCII digits"
    );
}

#[test]
fn ours_wide_atoi_family_stops_at_an_embedded_nul() {
    let input = [u16::from(b'1'), 0, u16::from(b'2')];

    assert_eq!(wtoi(&input), 1, "_wtoi should stop at the first NUL");
    assert_eq!(wtol(&input), 1, "_wtol should stop at the first NUL");
    assert_eq!(wtoi64(&input), 1, "_wtoi64 should stop at the first NUL");
}

#[test]
fn ours_wcstol_rejects_invalid_bases() {
    let input = utf16("12");

    for base in [-1, 1, 37] {
        assert_eq!(
            wcstol(&input, base),
            (0, 0),
            "wcstol should return zero and the initial index for invalid base {base}"
        );
        assert_eq!(
            wcstoul(&input, base),
            (0, 0),
            "wcstoul should return zero and the initial index for invalid base {base}"
        );
    }
}

#[test]
fn ours_wcstol_reports_prefix_and_stop_indices() {
    let uppercase_prefix = utf16("0X1");
    assert_eq!(
        wcstol(&uppercase_prefix, 16),
        (1, 3),
        "wcstol should accept an uppercase hexadecimal prefix"
    );
    assert_eq!(
        wcstoul(&uppercase_prefix, 16),
        (1, 3),
        "wcstoul should accept an uppercase hexadecimal prefix"
    );

    let uppercase_digits = utf16("FF");
    assert_eq!(
        wcstol(&uppercase_digits, 16),
        (255, 2),
        "wcstol should accept uppercase hexadecimal digits"
    );
    let base_36_digit = utf16("Z");
    assert_eq!(
        wcstol(&base_36_digit, 36),
        (35, 1),
        "wcstol should accept uppercase base-36 digits"
    );

    let decimal_prefix = utf16("0x1");
    assert_eq!(
        wcstol(&decimal_prefix, 10),
        (0, 1),
        "wcstol should leave x unconsumed for base 10"
    );
    let trailing_text = utf16("12x");
    assert_eq!(
        wcstol(&trailing_text, 10),
        (12, 2),
        "wcstol should stop before the first invalid digit"
    );
    let missing_digits = utf16("0x");
    assert_eq!(
        wcstol(&missing_digits, 16),
        (0, 0),
        "wcstol should report the initial index when a prefix has no digits"
    );
}

#[test]
fn ours_wcstol_stops_at_an_embedded_nul() {
    let input = [u16::from(b'1'), u16::from(b'2'), 0, u16::from(b'3')];

    assert_eq!(
        wcstol(&input, 10),
        (12, 2),
        "wcstol should stop at the first NUL and return the end index"
    );
    assert_eq!(
        wcstoul(&input, 10),
        (12, 2),
        "wcstoul should stop at the first NUL and return the end index"
    );
}

#[test]
fn ours_wcstol_handles_an_empty_slice() {
    assert_eq!(
        wcstol(&[], 10),
        (0, 0),
        "wcstol should return zero and the initial index for an empty string"
    );
    assert_eq!(
        wcstoul(&[], 10),
        (0, 0),
        "wcstoul should return zero and the initial index for an empty string"
    );
}

#[test]
fn test_tolower() {
    for i in -512..512_i32 {
        let low = u8::try_from(i.rem_euclid(256)).expect("low byte");
        let expected = if low.is_ascii_uppercase() { i + 32 } else { i };
        assert_eq!(tolower(i), expected, "tolower({i})");
    }
}

#[test]
fn test_toupper() {
    for i in -512..0xffff_i32 {
        let low = u8::try_from(i.rem_euclid(256)).expect("low byte");
        // Bytes >= 0x80 depend on the active code page, which this port does not model.
        if low >= 0x80 {
            continue;
        }
        let expected = i32::from(low.to_ascii_uppercase());
        assert_eq!(toupper(i), expected, "toupper({i:#x})");
    }
}

// The name keeps the Wine case name `test__strnicmp`, which has a double underscore.
#[allow(non_snake_case)]
#[test]
fn test__strnicmp() {
    assert_eq!(strnicmp(b"a", b"C", 1), -2);
    assert_eq!(strnicmp(b"a", b"c", 1), -2);
    assert_eq!(strnicmp(b"C", b"a", 1), 2);
    assert_eq!(strnicmp(b"c", b"a", 1), 2);
    assert_eq!(strnicmp(b"ijk0", b"IJK1", 3), 0);
    assert_eq!(strnicmp(b"ijk0", b"IJK1", 4), -1);
    assert_eq!(strnicmp(b"ijk\0X", b"IJK\0Y", 5), 0);
}

#[test]
fn test_sscanf() {
    let mut i = 0_i32;
    let ret = sscanf(b"10", b"%d", &mut [ScanArg::Int(&mut i)]).expect("%d");
    assert_eq!(ret, 1);
    assert_eq!(i, 10);

    for format in [&b"%f"[..], b"%g", b"%e", b"%lf", b"%lg", b"%le"] {
        let ret2 = sscanf(b"10", format, &mut []).expect("unsupported conversion");
        assert_eq!(ret2, 0, "format {}", String::from_utf8_lossy(format));
    }
}

#[test]
fn ours_sscanf_accepts_uppercase_pointer_conversion() {
    let mut pointer = 0_i64;
    let conversions = sscanf(b"2a", b"%P", &mut [ScanArg::LongLong(&mut pointer)])
        .expect("uppercase pointer conversion should be accepted");

    assert_eq!(conversions, 1, "%P should count one conversion");
    assert_eq!(
        pointer, 0x2A,
        "%P should parse hexadecimal into a 64-bit destination"
    );
}

#[test]
fn test_ctype() {
    for i in -1..256_i32 {
        let class = match usize::try_from(i) {
            Ok(index) => CTYPES.get(index).copied().unwrap_or(0),
            Err(_) => 0,
        };
        let checks: [(&str, i32, u16); 11] = [
            ("isalnum", isalnum(i), C1_DIGIT | C1_LOWER | C1_UPPER),
            ("isalpha", isalpha(i), C1_LOWER | C1_UPPER),
            ("iscntrl", iscntrl(i), C1_CNTRL),
            ("isdigit", isdigit(i), C1_DIGIT),
            (
                "isgraph",
                isgraph(i),
                C1_DIGIT | C1_PUNCT | C1_LOWER | C1_UPPER,
            ),
            ("islower", islower(i), C1_LOWER),
            (
                "isprint",
                isprint(i),
                C1_DIGIT | C1_BLANK | C1_PUNCT | C1_LOWER | C1_UPPER,
            ),
            ("ispunct", ispunct(i), C1_PUNCT),
            ("isspace", isspace(i), C1_SPACE),
            ("isupper", isupper(i), C1_UPPER),
            ("isxdigit", isxdigit(i), C1_XDIGIT),
        ];
        for (name, got, mask) in checks {
            assert_eq!(got, i32::from(class & mask), "{i}: {name}");
        }
    }
}

#[test]
fn test_memchr() {
    let s = b"ab";
    assert_eq!(memchr(s, i32::from(b'z')), None);
    assert_eq!(memchr(s, i32::from(b'a')), Some(0));
    assert_eq!(memchr(s, 0x100 + i32::from(b'a')), Some(0));
    assert_eq!(memchr(s, -0x100 + i32::from(b'a')), Some(0));
}

#[test]
fn strcat_appends_and_terminates() {
    let mut dst = *b"ab\0\0\0\0";
    strcat(&mut dst, b"cd").expect("fits");
    assert_eq!(&dst[..5], b"abcd\0");

    let mut small = *b"a\0";
    assert!(strcat(&mut small, b"bc").is_err());
}

#[test]
fn strcat_s_checks_size_and_clears_on_error() {
    let mut dst = *b"a\0\0\0";
    strcat_s(Some(&mut dst), Some(b"bc")).expect("fits");
    assert_eq!(&dst[..4], b"abc\0");

    let mut no_nul = *b"ab";
    assert_eq!(
        strcat_s(Some(&mut no_nul), Some(b"c")),
        Err(StringError::Range)
    );
    assert_eq!(no_nul[0], 0);

    let mut dst2 = *b"a\0\0\0";
    assert_eq!(
        strcat_s(Some(&mut dst2), None),
        Err(StringError::InvalidParameter)
    );
    assert_eq!(dst2[0], 0);

    assert_eq!(
        strcat_s(None, Some(b"x")),
        Err(StringError::InvalidParameter)
    );
}

#[test]
fn strcpy_s_reports_range_and_clears() {
    let mut dst = [9_u8; 3];
    assert_eq!(
        strcpy_s(Some(&mut dst), Some(b"abcdef")),
        Err(StringError::Range)
    );
    assert_eq!(dst[0], 0);

    let mut dst2 = [9_u8; 4];
    strcpy_s(Some(&mut dst2), Some(b"abc")).expect("fits");
    assert_eq!(dst2, *b"abc\0");
}

#[test]
fn strcpy_fills_and_rejects_short_destination() {
    let mut dst = [9_u8; 4];
    strcpy(&mut dst, b"abc").expect("fits");
    assert_eq!(dst, *b"abc\0");

    let mut short = [9_u8; 3];
    assert_eq!(strcpy(&mut short, b"abc"), Err(StringError::OutOfBounds));
}

#[test]
fn strncat_appends_at_most_len_bytes() {
    let mut dst = *b"a\0\0\0\0";
    strncat(&mut dst, b"bcdef", 2).expect("fits");
    assert_eq!(dst, *b"abc\0\0");
}

#[test]
fn strncat_s_truncates_with_truncate_marker() {
    let mut dst = *b"a\0\0\0\0";
    assert_eq!(
        strncat_s(Some(&mut dst), Some(b"bcdef"), TRUNCATE),
        Err(StringError::Truncated)
    );
    assert_eq!(dst, *b"abcd\0");

    let mut dst2 = *b"a\0\0\0\0";
    strncat_s(Some(&mut dst2), Some(b"bcdef"), 2).expect("count fits");
    assert_eq!(dst2, *b"abc\0\0");

    let mut dst3 = *b"a\0\0\0\0";
    strncat_s(Some(&mut dst3), Some(b"bcdef"), 0).expect("count of zero is a no-op");
    assert_eq!(dst3, *b"a\0\0\0\0");

    let mut dst4 = [0_u8; 4];
    strncat_s(Some(&mut dst4), Some(b"x"), 1).expect("empty destination");
    assert_eq!(dst4, [b'x', 0, 0, 0]);

    let mut dst5 = [b'a'; 4];
    assert_eq!(
        strncat_s(Some(&mut dst5), Some(b"x"), 1),
        Err(StringError::InvalidParameter)
    );
    assert_eq!(dst5[0], 0);
}

#[test]
fn strncpy_pads_with_nul_and_stops_at_len() {
    let mut dst = [9_u8; 5];
    strncpy(&mut dst, b"ab", 4).expect("fits");
    assert_eq!(dst, [b'a', b'b', 0, 0, 9]);

    let mut short = [9_u8; 3];
    assert_eq!(
        strncpy(&mut short, b"abc", 4),
        Err(StringError::OutOfBounds)
    );
}

#[test]
fn strncpy_s_copies_truncate_and_range() {
    let mut dst = [9_u8; 5];
    strncpy_s(Some(&mut dst), Some(b"abcdef"), 3).expect("count fits");
    assert_eq!(dst, [b'a', b'b', b'c', 0, 9]);

    let mut dst2 = [9_u8; 3];
    assert_eq!(
        strncpy_s(Some(&mut dst2), Some(b"abcdef"), TRUNCATE),
        Err(StringError::Truncated)
    );
    assert_eq!(dst2, [b'a', b'b', 0]);

    let mut dst3 = [9_u8; 3];
    assert_eq!(
        strncpy_s(Some(&mut dst3), Some(b"abcdef"), 5),
        Err(StringError::Range)
    );
    assert_eq!(dst3[0], 0);

    let mut dst4 = [9_u8; 3];
    strncpy_s(Some(&mut dst4), Some(b"abcdef"), 0).expect("count of zero");
    assert_eq!(dst4[0], 0);
}

#[test]
fn strtok_s_splits_on_delimiters() {
    let mut buf = *b"a,b,,c\0";
    let mut ctx = Some(0);
    assert_eq!(strtok_s(&mut buf, Some(b","), &mut ctx), Some(0));
    assert_eq!(buf[1], 0);
    assert_eq!(strtok_s(&mut buf, Some(b","), &mut ctx), Some(2));
    assert_eq!(strtok_s(&mut buf, Some(b","), &mut ctx), Some(5));
    assert_eq!(strtok_s(&mut buf, Some(b","), &mut ctx), None);
}

#[test]
fn strtol_parses_sign_base_and_end() {
    assert_eq!(strtol(b"0x1F", 0), (31, 4));
    assert_eq!(strtol(b"012", 0), (10, 3));
    assert_eq!(strtol(b"-12abc", 10), (-12, 3));
    assert_eq!(strtol(b"777", 8), (511, 3));
    assert_eq!(strtol(b"zz", 36), (1295, 2));
    assert_eq!(strtol(b"12", 1), (0, 0));
    assert_eq!(strtol(b"", 10), (0, 0));
}

#[test]
fn strtoul_parses_and_negates_at_32_bits() {
    assert_eq!(strtoul(b"ff", 16), (255, 2));
    assert_eq!(strtoul(b"-1", 10), (u32::MAX, 2));
    assert_eq!(strtoul(b"12", 1), (0, 0));
}

#[test]
fn ltoa_s_itoa_s_and_ui64toa_s_report_errors() {
    let mut out = [9_u8; 8];
    ltoa_s(-12, Some(&mut out), 10).expect("fits");
    assert_eq!(&out[..4], b"-12\0");

    let mut out2 = [9_u8; 8];
    itoa_s(255, Some(&mut out2), 16).expect("fits");
    assert_eq!(&out2[..3], b"ff\0");

    let mut small = [9_u8; 3];
    assert_eq!(ltoa_s(-12, Some(&mut small), 10), Err(StringError::Range));
    assert_eq!(small[0], 0);

    let mut small2 = [9_u8; 3];
    assert_eq!(
        ui64toa_s(1000, Some(&mut small2), 10),
        Err(StringError::Range)
    );
    assert_eq!(small2[0], 0);

    let mut bad = [9_u8; 8];
    assert_eq!(
        ltoa_s(5, Some(&mut bad), 1),
        Err(StringError::InvalidParameter)
    );
    assert_eq!(bad[0], 0);

    assert_eq!(i64toa_s(5, None, 10), Err(StringError::InvalidParameter));
}

#[test]
fn ultoa_writes_digits_for_its_radix() {
    let mut out = [0_u8; 8];
    ultoa(0xff, &mut out, 16).expect("fits");
    assert_eq!(&out[..3], b"ff\0");

    let mut out2 = [0_u8; 8];
    assert_eq!(ultoa(1, &mut out2, 1), Err(StringError::InvalidParameter));
}

#[test]
fn ultoa_s_reports_range_for_small_buffer() {
    let mut small = [9_u8; 2];
    assert_eq!(
        ultoa_s(12345, Some(&mut small), 10),
        Err(StringError::Range)
    );
    assert_eq!(small[0], 0);
}

#[test]
fn memcpy_copies_or_rejects_short_source() {
    let mut dst = [0_u8; 4];
    memcpy(&mut dst, &[1, 2, 3], 3).expect("fits");
    assert_eq!(dst, [1, 2, 3, 0]);

    let mut short = [0_u8; 2];
    assert_eq!(
        memcpy(&mut short, &[1, 2, 3], 3),
        Err(StringError::OutOfBounds)
    );
}

#[test]
fn memcpy_s_zeroes_destination_on_range_error() {
    let mut dst = [9_u8; 4];
    memcpy_s(Some(&mut dst), Some(&[1, 2]), 2).expect("fits");
    assert_eq!(dst, [1, 2, 9, 9]);

    let mut dst2 = [9_u8; 2];
    assert_eq!(
        memcpy_s(Some(&mut dst2), Some(&[1, 2, 3]), 3),
        Err(StringError::Range)
    );
    assert_eq!(dst2, [0, 0]);

    let mut empty: [u8; 0] = [];
    assert_eq!(
        memcpy_s(Some(&mut empty), Some(&[1]), 1),
        Err(StringError::Range)
    );

    let mut dst3 = [9_u8; 2];
    assert_eq!(
        memcpy_s(None, Some(&[1]), 1),
        Err(StringError::InvalidParameter)
    );
    assert_eq!(dst3, [9, 9]);
    assert_eq!(
        memcpy_s(Some(&mut dst3), None, 1),
        Err(StringError::InvalidParameter)
    );
    assert_eq!(dst3, [0, 0]);
}

#[test]
fn memmove_s_checks_count_before_writing() {
    let mut dst = [9_u8; 4];
    memmove_s(Some(&mut dst), Some(&[1, 2, 3, 4]), 3).expect("fits");
    assert_eq!(dst, [1, 2, 3, 9]);

    let mut dst2 = [9_u8; 4];
    assert_eq!(
        memmove_s(Some(&mut dst2), Some(&[1, 2, 3, 4, 5]), 5),
        Err(StringError::Range)
    );
    assert_eq!(dst2, [9, 9, 9, 9]);
}

#[test]
fn memmove_handles_overlap() {
    let mut buf = [1_u8, 2, 3, 4, 5];
    memmove(&mut buf, 1, 0, 3).expect("in bounds");
    assert_eq!(buf, [1, 1, 2, 3, 5]);

    let mut buf2 = [1_u8, 2, 3, 4, 5];
    rtl_move_memory(&mut buf2, 0, 1, 3).expect("in bounds");
    assert_eq!(buf2, [2, 3, 4, 4, 5]);

    let mut buf3 = [0_u8; 2];
    assert_eq!(memmove(&mut buf3, 0, 0, 3), Err(StringError::OutOfBounds));
}

#[test]
fn memset_and_rtl_fill_write_bytes() {
    let mut dst = [0_u8; 4];
    memset(&mut dst, i32::from(b'A'), 3).expect("fits");
    assert_eq!(dst, [b'A', b'A', b'A', 0]);

    let mut dst2 = [0_u8; 4];
    rtl_fill_memory(&mut dst2, 2, 0x7f).expect("fits");
    assert_eq!(dst2, [0x7f, 0x7f, 0, 0]);

    let mut dst3 = [1_u8; 4];
    rtl_zero_memory(&mut dst3, 2).expect("fits");
    assert_eq!(dst3, [0, 0, 1, 1]);

    let mut dst4 = [0_u8; 2];
    assert_eq!(memset(&mut dst4, 0, 3), Err(StringError::OutOfBounds));
}

#[test]
fn memcmp_orders_by_first_difference() {
    assert_eq!(memcmp(b"abc", b"abc", 3), Ok(0));
    assert!(memcmp(b"abc", b"abd", 3).expect("in bounds") < 0);
    assert!(memcmp(b"abd", b"abc", 3).expect("in bounds") > 0);
    assert_eq!(memcmp(b"abd", b"abc", 2), Ok(0));
    assert_eq!(memcmp(b"ab", b"abc", 3), Err(StringError::OutOfBounds));
}

#[test]
fn rtl_compare_memory_counts_equal_bytes() {
    assert_eq!(rtl_compare_memory(b"abcd", b"abxd", 4), Ok(2));
    assert_eq!(rtl_compare_memory(b"abcd", b"abcd", 4), Ok(4));
}

#[test]
fn rtl_compare_and_fill_memory_ulong_work_on_words() {
    assert_eq!(rtl_compare_memory_ulong(&[5, 5, 6], 12, 5), Ok(8));
    assert_eq!(rtl_compare_memory_ulong(&[5, 5, 5], 12, 5), Ok(12));
    assert_eq!(
        rtl_compare_memory_ulong(&[5, 5], 12, 5),
        Err(StringError::OutOfBounds)
    );

    let mut dest = [0_u32; 4];
    rtl_fill_memory_ulong(&mut dest, 8, 0xdead_beef).expect("fits");
    assert_eq!(dest, [0xdead_beef, 0xdead_beef, 0, 0]);
    assert_eq!(
        rtl_fill_memory_ulong(&mut dest, 20, 1),
        Err(StringError::OutOfBounds)
    );
}

#[test]
fn memccpy_stops_after_character() {
    let mut dst = [0_u8; 8];
    assert_eq!(memccpy(&mut dst, b"ab,cd", i32::from(b','), 5), Ok(Some(3)));
    assert_eq!(&dst[..3], b"ab,");

    let mut dst2 = [0_u8; 8];
    assert_eq!(memccpy(&mut dst2, b"abc", i32::from(b','), 3), Ok(None));
}

#[test]
fn memicmp_ignores_ascii_case() {
    assert_eq!(memicmp(b"ABC", b"abc", 3), Ok(0));
    assert!(memicmp(b"abc", b"abd", 3).expect("in bounds") < 0);
}

#[test]
fn strlen_and_strnlen_stop_at_nul() {
    assert_eq!(strlen(b"abc\0def"), 3);
    assert_eq!(strnlen(b"abc", 2), 2);
    assert_eq!(strnlen(b"ab\0c", 10), 2);
}

#[test]
fn strchr_and_strrchr_find_positions() {
    assert_eq!(strchr(b"hello", i32::from(b'l')), Some(2));
    assert_eq!(strchr(b"hello", i32::from(b'z')), None);
    assert_eq!(strchr(b"hello", 0), Some(5));
    assert_eq!(strrchr(b"hello", i32::from(b'l')), Some(3));
}

#[test]
fn strstr_finds_substring() {
    assert_eq!(strstr(b"hello world", b"wor"), Some(6));
    assert_eq!(strstr(b"hello", b"xyz"), None);
    assert_eq!(strstr(b"hello", b""), Some(0));
}

#[test]
fn strspn_family_measures_spans() {
    assert_eq!(strcspn(b"abcdef", b"cd"), 2);
    assert_eq!(strspn(b"aabbc", b"ab"), 4);
    assert_eq!(strpbrk(b"hello", b"lo"), Some(2));
    assert_eq!(strpbrk(b"hello", b"xyz"), None);
}

#[test]
fn strcmp_family_orders_strings() {
    assert_eq!(strcmp(b"abc", b"abc"), 0);
    assert!(strcmp(b"abc", b"abd") < 0);
    assert!(strcmp(b"ab", b"abc") < 0);
    assert_eq!(strncmp(b"abcX", b"abcY", 3), 0);
    assert!(strncmp(b"abcX", b"abcY", 4) < 0);
    assert_eq!(stricmp(b"HeLLo", b"hello"), 0);
}

#[test]
fn strupr_and_strlwr_convert_until_nul() {
    let mut buf = *b"ab1c\0x";
    mpf_ntdll::string::strupr(&mut buf);
    assert_eq!(buf, *b"AB1C\0x");

    let mut buf2 = *b"AB1C\0X";
    mpf_ntdll::string::strlwr(&mut buf2);
    assert_eq!(buf2, *b"ab1c\0X");

    let mut buf3 = *b"ab";
    assert_eq!(
        strupr_s(Some(&mut buf3)),
        Err(StringError::InvalidParameter)
    );
    assert_eq!(buf3[0], 0);

    let mut buf4 = *b"AB\0";
    strlwr_s(Some(&mut buf4)).expect("terminated");
    assert_eq!(buf4, *b"ab\0");
}

#[test]
fn crt_case_and_ascii_helpers() {
    assert_eq!(crt_toupper(i32::from(b'a')), i32::from(b'A'));
    assert_eq!(crt_tolower(i32::from(b'A')), i32::from(b'a'));
    assert_eq!(toupper(0x141), 0x41);
    assert_ne!(isascii(0x7f), 0);
    assert_eq!(isascii(0x80), 0);
    assert_eq!(toascii(0x141), 0x41);
}

#[test]
fn iscsym_and_iscsymf_return_flags() {
    assert_eq!(iscsym(i32::from(b'_')), 1);
    assert_eq!(iscsym(i32::from(b'9')), 1);
    assert_eq!(iscsym(i32::from(b'-')), 0);
    assert_eq!(iscsymf(i32::from(b'9')), 0);
    assert_eq!(iscsymf(i32::from(b'_')), 1);
    assert_eq!(iscsymf(i32::from(b'z')), 1);
}

#[test]
fn test_nt_wctype() {
    let selected_mask = C1_ALPHA | C1_SPACE | C1_XDIGIT;

    for wc in 0..=u16::MAX {
        let expected = match WIDE_TYPES.get(usize::from(wc)) {
            Some(class) => *class,
            None => 0,
        };
        assert_eq!(
            iswctype(wc, u16::MAX),
            i32::from(expected),
            "U+{wc:04X}: full class mask should match Wine's table"
        );
        assert_eq!(
            iswctype(wc, selected_mask),
            i32::from(expected & selected_mask),
            "U+{wc:04X}: selective class mask should keep only requested bits"
        );
        assert_eq!(
            iswalnum(wc),
            i32::from(expected & (C1_ALPHA | C1_UPPER | C1_LOWER | C1_DIGIT)),
            "U+{wc:04X}: iswalnum should return its Wine class mask"
        );
        assert_eq!(
            iswalpha(wc),
            i32::from(expected & (C1_ALPHA | C1_UPPER | C1_LOWER)),
            "U+{wc:04X}: iswalpha should return its Wine class mask"
        );
        assert_eq!(
            iswdigit(wc),
            i32::from(expected & C1_DIGIT),
            "U+{wc:04X}: iswdigit should return its Wine class mask"
        );
        assert_eq!(
            iswgraph(wc),
            i32::from(expected & (C1_ALPHA | C1_UPPER | C1_LOWER | C1_DIGIT | C1_PUNCT)),
            "U+{wc:04X}: iswgraph should return its Wine class mask"
        );
        assert_eq!(
            iswlower(wc),
            i32::from(expected & C1_LOWER),
            "U+{wc:04X}: iswlower should return its Wine class mask"
        );
        assert_eq!(
            iswprint(wc),
            i32::from(expected & (C1_ALPHA | C1_UPPER | C1_LOWER | C1_DIGIT | C1_PUNCT | C1_BLANK)),
            "U+{wc:04X}: iswprint should return its Wine class mask"
        );
        assert_eq!(
            iswspace(wc),
            i32::from(expected & C1_SPACE),
            "U+{wc:04X}: iswspace should return its Wine class mask"
        );
        assert_eq!(
            iswxdigit(wc),
            i32::from(expected & C1_XDIGIT),
            "U+{wc:04X}: iswxdigit should return its Wine class mask"
        );
        assert_eq!(
            iswascii(wc),
            i32::from(wc < 0x80),
            "U+{wc:04X}: iswascii should accept only the 7-bit range"
        );
    }
}

#[test]
fn splitpath_s_splits_and_checks_sizes() {
    let mut drive = [0_u8; 4];
    let mut dir = [0_u8; 16];
    let mut fname = [0_u8; 16];
    let mut ext = [0_u8; 16];
    splitpath_s(
        b"C:\\dir\\sub\\file.txt",
        Some(&mut drive),
        Some(&mut dir),
        Some(&mut fname),
        Some(&mut ext),
    )
    .expect("fits");
    assert_eq!(&drive[..3], b"C:\0");
    assert_eq!(&dir[..10], b"\\dir\\sub\\\0");
    assert_eq!(&fname[..5], b"file\0");
    assert_eq!(&ext[..5], b".txt\0");

    let mut small = [9_u8; 2];
    let mut fname2 = [9_u8; 16];
    assert_eq!(
        splitpath_s(
            b"C:\\dir\\file.txt",
            Some(&mut small),
            None,
            Some(&mut fname2),
            None,
        ),
        Err(StringError::Range)
    );
    assert_eq!(small[0], 0);
    assert_eq!(fname2[0], 0);

    let mut empty: [u8; 0] = [];
    assert_eq!(
        splitpath_s(b"C:\\a", Some(&mut empty), None, None, None),
        Err(StringError::InvalidParameter)
    );
}

#[test]
fn makepath_s_joins_parts() {
    let mut path = [0_u8; 32];
    makepath_s(
        Some(&mut path),
        Some(b"C"),
        Some(b"\\dir\\"),
        Some(b"file"),
        Some(b"txt"),
    )
    .expect("fits");
    assert_eq!(&path[..16], b"C:\\dir\\file.txt\0");

    let mut small = [9_u8; 5];
    assert_eq!(
        makepath_s(
            Some(&mut small),
            Some(b"C"),
            Some(b"\\dir\\"),
            Some(b"file"),
            Some(b"txt"),
        ),
        Err(StringError::Range)
    );
    assert_eq!(small[0], 0);
}

#[test]
fn sscanf_string_char_and_set_conversions() {
    let mut s = [0_u8; 16];
    let ret = sscanf(b"hello world", b"%s", &mut [ScanArg::Chars(&mut s)]).expect("%s");
    assert_eq!(ret, 1);
    assert_eq!(&s[..6], b"hello\0");

    let mut c = [0_u8; 4];
    let ret2 = sscanf(b"xyz", b"%c", &mut [ScanArg::Chars(&mut c)]).expect("%c");
    assert_eq!(ret2, 1);
    assert_eq!(c[0], b'x');

    let mut set = [0_u8; 8];
    let ret3 = sscanf(b"abc123", b"%[a-z]", &mut [ScanArg::Chars(&mut set)]).expect("%[");
    assert_eq!(ret3, 1);
    assert_eq!(&set[..4], b"abc\0");
}

#[test]
fn sscanf_counts_consumed_bytes_with_percent_n() {
    let mut s = [0_u8; 16];
    let mut n = 0_i32;
    let ret = sscanf(
        b"abc",
        b"%s%n",
        &mut [ScanArg::Chars(&mut s), ScanArg::Int(&mut n)],
    )
    .expect("%s%n");
    assert_eq!(ret, 1);
    assert_eq!(n, 3);
}

#[test]
fn sscanf_reads_several_sizes_and_reports_mismatches() {
    let mut a = 0_i32;
    let mut b = 0_i32;
    let ret = sscanf(
        b"1 2",
        b"%d %d",
        &mut [ScanArg::Int(&mut a), ScanArg::Int(&mut b)],
    )
    .expect("two ints");
    assert_eq!(ret, 2);
    assert_eq!((a, b), (1, 2));

    let mut h = 0_i16;
    sscanf(b"-5", b"%hd", &mut [ScanArg::Short(&mut h)]).expect("%hd");
    assert_eq!(h, -5);

    let mut ll = 0_i64;
    sscanf(b"123456789012", b"%lld", &mut [ScanArg::LongLong(&mut ll)]).expect("%lld");
    assert_eq!(ll, 123_456_789_012);

    let mut s = [0_u8; 4];
    assert_eq!(
        sscanf(b"10", b"%d", &mut [ScanArg::Chars(&mut s)]),
        Err(StringError::ArgumentMismatch)
    );
    assert_eq!(
        sscanf(b"10", b"%d", &mut []),
        Err(StringError::MissingArgument)
    );
}

#[test]
fn string_error_display_names_every_variant() {
    assert_eq!(
        StringError::InvalidParameter.to_string(),
        "invalid parameter",
        "invalid-parameter errors should have their documented display text"
    );
    assert_eq!(
        StringError::Range.to_string(),
        "destination buffer too small",
        "range errors should have their documented display text"
    );
    assert_eq!(
        StringError::Truncated.to_string(),
        "output truncated",
        "truncation errors should have their documented display text"
    );
    assert_eq!(
        StringError::OutOfBounds.to_string(),
        "access past the end of the buffer",
        "bounds errors should have their documented display text"
    );
    assert_eq!(
        StringError::MissingArgument.to_string(),
        "missing conversion argument",
        "missing-argument errors should have their documented display text"
    );
    assert_eq!(
        StringError::ArgumentMismatch.to_string(),
        "argument type does not match conversion",
        "type-mismatch errors should have their documented display text"
    );
    assert_eq!(
        StringError::TooLarge.to_string(),
        "count does not fit in the result",
        "oversized-count errors should have their documented display text"
    );
}

#[test]
fn memmove_s_accepts_zero_and_reports_missing_slices() {
    assert_eq!(
        memmove_s(None, None, 0),
        Ok(()),
        "zero-byte moves should not require source or destination slices"
    );
    assert_eq!(
        memmove_s(None, Some(b"x"), 1),
        Err(StringError::InvalidParameter),
        "a nonempty move without a destination should be rejected"
    );
    let mut dst = [9_u8; 1];
    assert_eq!(
        memmove_s(Some(&mut dst), None, 1),
        Err(StringError::InvalidParameter),
        "a nonempty move without a source should be rejected"
    );
}

#[test]
fn memmove_s_propagates_a_short_source_error() {
    let mut dst = [9_u8; 3];
    assert_eq!(
        memmove_s(Some(&mut dst), Some(b"x"), 2),
        Err(StringError::OutOfBounds),
        "a source shorter than the requested move should be rejected"
    );
}

#[test]
fn memcpy_s_accepts_zero_and_propagates_a_short_source_error() {
    assert_eq!(
        memcpy_s(None, None, 0),
        Ok(()),
        "zero-byte copies should not require source or destination slices"
    );
    let mut dst = [9_u8; 3];
    assert_eq!(
        memcpy_s(Some(&mut dst), Some(b"x"), 2),
        Err(StringError::OutOfBounds),
        "a source shorter than the requested copy should be rejected"
    );
}

#[test]
fn rtl_copy_memory_copies_and_rejects_short_slices() {
    let mut dst = [0_u8; 3];
    mpf_ntdll::string::rtl_copy_memory(&mut dst, b"abc", 3)
        .expect("the requested bytes should be copied");
    assert_eq!(
        dst, *b"abc",
        "the RTL copy should copy exactly the requested bytes"
    );
    assert_eq!(
        mpf_ntdll::string::rtl_copy_memory(&mut dst, b"x", 2),
        Err(StringError::OutOfBounds),
        "an RTL copy from a short source should fail with a bounds error"
    );
}

#[test]
fn rtl_memory_helpers_report_bounds_errors() {
    assert_eq!(
        rtl_compare_memory(b"a", b"a", 2),
        Err(StringError::OutOfBounds),
        "matching slices shorter than the requested comparison should be rejected"
    );
    assert_eq!(
        rtl_compare_memory_ulong(&[5], 8, 5),
        Err(StringError::OutOfBounds),
        "matching words shorter than the requested comparison should be rejected"
    );
}

#[test]
fn memccpy_rejects_short_buffers() {
    let mut enough_dst = [0_u8; 2];
    assert_eq!(
        memccpy(&mut enough_dst, b"x", i32::from(b'b'), 2),
        Err(StringError::OutOfBounds),
        "memccpy should reject a source shorter than its count"
    );
    let mut short_dst = [0_u8; 1];
    assert_eq!(
        memccpy(&mut short_dst, b"ab", i32::from(b'b'), 2),
        Err(StringError::OutOfBounds),
        "memccpy should reject a destination shorter than its count"
    );
}

#[test]
fn memicmp_rejects_short_matching_slices() {
    assert_eq!(
        memicmp(b"a", b"A", 2),
        Err(StringError::OutOfBounds),
        "matching case-insensitive slices shorter than len should be rejected"
    );
}

#[test]
fn strcat_s_reports_range_when_result_does_not_fit() {
    let mut dst = [b'a', b'b', 0, 0];
    assert_eq!(
        strcat_s(Some(&mut dst), Some(b"cde\0")),
        Err(StringError::Range),
        "an append that overflows the destination should report a range error"
    );
    assert_eq!(dst[0], 0, "the destination should be cleared on overflow");
}

#[test]
fn strrchr_finds_the_terminator() {
    assert_eq!(
        strrchr(b"hello", 0),
        Some(5),
        "searching for NUL should return the terminator index"
    );
}

#[test]
fn strcpy_s_rejects_missing_destination_and_source() {
    assert_eq!(
        strcpy_s(None, Some(b"a\0")),
        Err(StringError::InvalidParameter),
        "a NULL destination should be rejected"
    );
    let mut empty: [u8; 0] = [];
    assert_eq!(
        strcpy_s(Some(&mut empty), Some(b"a\0")),
        Err(StringError::InvalidParameter),
        "an empty destination should be rejected"
    );
    let mut dst = [b'x'; 3];
    assert_eq!(
        strcpy_s(Some(&mut dst), None),
        Err(StringError::InvalidParameter),
        "a NULL source should be rejected"
    );
    assert_eq!(
        dst[0], 0,
        "the destination should be cleared on a NULL source"
    );
}

#[test]
fn strncat_s_rejects_missing_arguments_and_overflow() {
    assert_eq!(
        strncat_s(None, Some(b"a\0"), 1),
        Err(StringError::InvalidParameter),
        "a NULL destination should be rejected"
    );
    let mut dst = [b'a', 0, 0, 0];
    assert_eq!(
        strncat_s(Some(&mut dst), None, 1),
        Err(StringError::InvalidParameter),
        "a NULL source should be rejected"
    );
    assert_eq!(
        dst[0], 0,
        "the destination should be cleared on a NULL source"
    );
    let mut small = [b'a', b'b', 0, 0];
    assert_eq!(
        strncat_s(Some(&mut small), Some(b"cdef\0"), 5),
        Err(StringError::Range),
        "an append that overflows the destination should report a range error"
    );
    assert_eq!(small[0], 0, "the destination should be cleared on overflow");
}

#[test]
fn strupr_s_and_strlwr_s_convert_and_reject_bad_buffers() {
    let mut upper = *b"aBc\0";
    strupr_s(Some(&mut upper)).expect("a terminated string should convert");
    assert_eq!(&upper, b"ABC\0", "strupr_s should uppercase the string");
    let mut lower = *b"aBc\0";
    strlwr_s(Some(&mut lower)).expect("a terminated string should convert");
    assert_eq!(&lower, b"abc\0", "strlwr_s should lowercase the string");

    assert_eq!(
        strupr_s(None),
        Err(StringError::InvalidParameter),
        "strupr_s should reject a NULL buffer"
    );
    assert_eq!(
        strlwr_s(None),
        Err(StringError::InvalidParameter),
        "strlwr_s should reject a NULL buffer"
    );
    let mut unterminated_upper = *b"abc";
    assert_eq!(
        strupr_s(Some(&mut unterminated_upper)),
        Err(StringError::InvalidParameter),
        "strupr_s should reject a buffer without NUL"
    );
    assert_eq!(unterminated_upper[0], 0, "strupr_s should clear the buffer");
    let mut unterminated_lower = *b"ABC";
    assert_eq!(
        strlwr_s(Some(&mut unterminated_lower)),
        Err(StringError::InvalidParameter),
        "strlwr_s should reject a buffer without NUL"
    );
    assert_eq!(unterminated_lower[0], 0, "strlwr_s should clear the buffer");
}

#[test]
fn strncpy_s_handles_zero_count_missing_arguments_and_short_source() {
    let mut dst = [b'x'; 4];
    assert_eq!(
        strncpy_s(Some(&mut dst), Some(b"abc\0"), 0),
        Ok(()),
        "a zero count should succeed"
    );
    assert_eq!(dst[0], 0, "a zero count should clear the destination");
    assert_eq!(
        strncpy_s(None, Some(b"abc\0"), 2),
        Err(StringError::InvalidParameter),
        "a NULL destination should be rejected"
    );
    let mut filled = [b'x'; 4];
    assert_eq!(
        strncpy_s(Some(&mut filled), None, 2),
        Err(StringError::InvalidParameter),
        "a NULL source should be rejected"
    );
    assert_eq!(
        filled[0], 0,
        "the destination should be cleared on a NULL source"
    );
    let mut roomy = [b'x'; 4];
    assert_eq!(
        strncpy_s(Some(&mut roomy), Some(b"a\0"), 3),
        Ok(()),
        "a source shorter than the count should copy fully"
    );
    assert_eq!(
        &roomy[..2],
        b"a\0",
        "the short source should be NUL terminated"
    );
}

#[test]
fn toupper_keeps_non_ascii_low_bytes() {
    assert_eq!(
        toupper(0xe9),
        0xe9,
        "a codepage byte should be returned unchanged"
    );
}

#[test]
fn strtok_s_scans_multi_byte_tokens() {
    let mut buf = *b"abc,def\0";
    let mut ctx = Some(0);
    assert_eq!(
        strtok_s(&mut buf, Some(b",\0"), &mut ctx),
        Some(0),
        "the first token should start at 0"
    );
    assert_eq!(
        strtok_s(&mut buf, Some(b",\0"), &mut ctx),
        Some(4),
        "the second token should start after the separator"
    );
}

#[test]
fn strtol_and_strtoul_skip_space_and_clamp() {
    assert_eq!(
        strtol(b"  12", 10),
        (12, 4),
        "leading space should be skipped"
    );
    assert_eq!(
        strtol(b"-99999999999", 10),
        (i32::MIN, 12),
        "a too-small value should clamp to the minimum"
    );
    assert_eq!(
        strtol(b"99999999999", 10),
        (i32::MAX, 11),
        "a too-large value should clamp to the maximum"
    );
    assert_eq!(
        strtoul(b"99999999999", 10),
        (u32::MAX, 11),
        "a too-large unsigned value should clamp to the maximum"
    );
}

#[test]
fn memcpy_reports_short_sources_and_accepts_zero_count() {
    let mut dst = [0x55_u8; 3];
    assert_eq!(
        memcpy(&mut dst, b"ab", 3),
        Err(StringError::OutOfBounds),
        "a source shorter than the copy count should be rejected"
    );
    assert_eq!(
        dst, [0x55; 3],
        "a failed copy should not partially modify the destination"
    );

    let mut empty_dst: [u8; 0] = [];
    assert_eq!(
        memcpy(&mut empty_dst, b"", 0),
        Ok(()),
        "a zero-byte copy should accept empty slices"
    );
    assert_eq!(
        mpf_ntdll::string::rtl_copy_memory(&mut empty_dst, b"x", 0),
        Ok(()),
        "a zero-byte RTL copy should not inspect the source"
    );

    let mut short_dst = [0_u8; 1];
    assert_eq!(
        mpf_ntdll::string::rtl_copy_memory(&mut short_dst, b"ab", 2),
        Err(StringError::OutOfBounds),
        "an RTL destination shorter than the copy count should be rejected"
    );

    let mut untouched = [1_u8, 2, 3];
    assert_eq!(
        memccpy(&mut untouched, b"abc", i32::from(b'z'), 0),
        Ok(None),
        "a zero-byte memccpy should not find or copy a character"
    );
    assert_eq!(
        untouched,
        [1, 2, 3],
        "a zero-byte memccpy should leave its destination unchanged"
    );
}

#[test]
fn memmove_rejects_each_invalid_range_and_checked_add_overflow() {
    let mut buf = [1_u8, 2];
    assert_eq!(
        memmove(&mut buf, 0, 1, 2),
        Err(StringError::OutOfBounds),
        "a source range past the buffer should be rejected"
    );
    assert_eq!(
        memmove(&mut buf, 1, 0, 2),
        Err(StringError::OutOfBounds),
        "a destination range past the buffer should be rejected"
    );
    assert_eq!(
        memmove(&mut buf, 0, usize::MAX, 1),
        Err(StringError::OutOfBounds),
        "overflow while calculating the source end should be rejected"
    );
    assert_eq!(
        memmove(&mut buf, usize::MAX, 0, 1),
        Err(StringError::OutOfBounds),
        "overflow while calculating the destination end should be rejected"
    );

    assert_eq!(
        memmove(&mut buf, 0, 0, 0),
        Ok(()),
        "a zero-byte move within the buffer should succeed"
    );
}

#[test]
fn string_search_and_span_handle_empty_and_unterminated_slices() {
    assert_eq!(
        strlen(b"abc"),
        3,
        "an unterminated slice ends at its length"
    );
    assert_eq!(strnlen(b"abc", 0), 0, "a zero strnlen limit returns zero");
    assert_eq!(
        strnlen(b"abc", usize::MAX),
        3,
        "strnlen should not read past an unterminated slice"
    );
    assert_eq!(
        strchr(b"abc", 0x161),
        Some(0),
        "strchr should compare the low byte of its character argument"
    );
    assert_eq!(
        strrchr(b"abc", i32::from(b'z')),
        None,
        "an absent byte has no last index"
    );
    assert_eq!(
        strchr(b"", 0),
        Some(0),
        "the empty string has a NUL terminator at index zero"
    );
    assert_eq!(
        strstr(b"", b""),
        None,
        "an empty haystack does not match even an empty needle"
    );
    assert_eq!(
        strstr(b"", b"x"),
        None,
        "a nonempty needle is absent from an empty string"
    );
    assert_eq!(
        strcspn(b"abc", b"xyz"),
        3,
        "strcspn should return the full unterminated slice when no byte is rejected"
    );
    assert_eq!(
        strspn(b"abc", b"abc"),
        3,
        "strspn should accept the full matching prefix"
    );
    assert_eq!(
        strspn(b"abc", b"x"),
        0,
        "strspn should allow an empty matching prefix"
    );
    assert_eq!(
        strpbrk(b"", b"abc"),
        None,
        "strpbrk should not find a byte in an empty string"
    );
}

#[test]
fn strncat_requires_room_for_a_terminator_and_strncpy_zero_is_a_noop() {
    let mut unterminated = *b"abc";
    assert_eq!(
        strncat(&mut unterminated, b"", 0),
        Err(StringError::OutOfBounds),
        "strncat should reject a destination with no room for its terminator"
    );
    assert_eq!(
        unterminated, *b"abc",
        "a failed zero-count append should not change the destination"
    );

    let mut unchanged = [1_u8, 2, 3];
    strncpy(&mut unchanged, b"x", 0).expect("a zero-byte strncpy should fit");
    assert_eq!(
        unchanged,
        [1, 2, 3],
        "a zero-byte strncpy should leave its destination unchanged"
    );
}

#[test]
fn checked_string_apis_reject_empty_destinations() {
    let mut empty: [u8; 0] = [];
    assert_eq!(
        strcat_s(Some(&mut empty), Some(b"x")),
        Err(StringError::InvalidParameter),
        "strcat_s should reject an empty destination"
    );
    assert_eq!(
        strcpy_s(Some(&mut empty), Some(b"x")),
        Err(StringError::InvalidParameter),
        "strcpy_s should reject an empty destination"
    );
    assert_eq!(
        strncat_s(Some(&mut empty), Some(b"x"), 1),
        Err(StringError::InvalidParameter),
        "strncat_s should reject an empty destination"
    );
    assert_eq!(
        strncpy_s(Some(&mut empty), Some(b"x"), 0),
        Ok(()),
        "a zero-count strncpy_s should succeed even with an empty destination"
    );
    assert_eq!(
        strncpy_s(Some(&mut empty), Some(b"x"), 1),
        Err(StringError::InvalidParameter),
        "a nonzero-count strncpy_s should reject an empty destination"
    );
    assert_eq!(
        strupr_s(Some(&mut empty)),
        Err(StringError::InvalidParameter),
        "strupr_s should reject an empty destination"
    );
    assert_eq!(
        strlwr_s(Some(&mut empty)),
        Err(StringError::InvalidParameter),
        "strlwr_s should reject an empty destination"
    );
    assert_eq!(
        ultoa_s(1, Some(&mut empty), 10),
        Err(StringError::InvalidParameter),
        "ultoa_s should reject an empty destination"
    );
    assert_eq!(
        splitpath_s(b"x", Some(&mut empty), None, None, None),
        Err(StringError::InvalidParameter),
        "splitpath_s should reject an empty provided output"
    );
    assert_eq!(
        makepath_s(Some(&mut empty), None, None, None, None),
        Err(StringError::InvalidParameter),
        "makepath_s should reject an empty path buffer"
    );
}

#[test]
fn strtok_s_handles_missing_state_and_empty_delimiters() {
    let mut missing_delimiter_buf = *b"a,b\0";
    let original_missing_delimiter_buf = missing_delimiter_buf;
    let mut missing_delimiter_ctx = Some(0);
    assert_eq!(
        strtok_s(&mut missing_delimiter_buf, None, &mut missing_delimiter_ctx),
        None,
        "strtok_s should return no token when the delimiter slice is absent"
    );
    assert_eq!(
        missing_delimiter_buf, original_missing_delimiter_buf,
        "a missing delimiter should leave the input untouched"
    );
    assert_eq!(
        missing_delimiter_ctx,
        Some(0),
        "a missing delimiter should leave the scan position untouched"
    );

    let mut no_context_buf = *b"a,b\0";
    let mut no_context: Option<usize> = None;
    assert_eq!(
        strtok_s(&mut no_context_buf, Some(b","), &mut no_context),
        None,
        "strtok_s should return no token when the context is absent"
    );

    let mut empty_delimiter_buf = *b"abc";
    let mut empty_delimiter_ctx = Some(0);
    assert_eq!(
        strtok_s(
            &mut empty_delimiter_buf,
            Some(b""),
            &mut empty_delimiter_ctx
        ),
        Some(0),
        "an empty delimiter set should return the whole remaining slice as a token"
    );
    assert_eq!(
        empty_delimiter_ctx,
        Some(3),
        "the context should advance to the end of an unterminated token"
    );
    assert_eq!(
        strtok_s(
            &mut empty_delimiter_buf,
            Some(b""),
            &mut empty_delimiter_ctx
        ),
        None,
        "the end of an unterminated slice should end tokenization"
    );

    let mut out_of_range_buf = *b"x\0";
    let mut out_of_range_ctx = Some(usize::MAX);
    assert_eq!(
        strtok_s(&mut out_of_range_buf, Some(b","), &mut out_of_range_ctx),
        None,
        "an out-of-range context should behave like the end of the input"
    );
}

#[test]
fn strtol_and_strtoul_cover_prefix_sign_and_no_digit_edges() {
    assert_eq!(
        strtol(b"\t+0X2a!", 0),
        (42, 6),
        "strtol should parse an uppercase hexadecimal prefix after whitespace and a plus sign"
    );
    assert_eq!(
        strtol(b"0x10", 16),
        (16, 4),
        "an explicit hexadecimal base should accept the 0x prefix"
    );
    assert_eq!(
        strtol(b"08", 0),
        (0, 1),
        "base zero should stop before a digit that is invalid in its octal prefix"
    );
    assert_eq!(
        strtol(b"-0x", 0),
        (0, 0),
        "a sign and hexadecimal prefix without digits should report no conversion"
    );
    assert_eq!(
        strtol(b"z", 36),
        (35, 1),
        "base 36 should accept lowercase alphabetic digits"
    );
    assert_eq!(
        strtol(b"5", 37),
        (0, 0),
        "a base above 36 should be rejected"
    );

    assert_eq!(
        strtoul(b" +0x10!", 0),
        (16, 6),
        "strtoul should skip whitespace and parse a positive hexadecimal prefix"
    );
    assert_eq!(
        strtoul(b"-2", 10),
        (u32::MAX - 1, 2),
        "a negative strtoul result should wrap at 32 bits"
    );
    assert_eq!(
        strtoul(b"4294967296", 10),
        (u32::MAX, 10),
        "an overflowing strtoul value should clamp to the unsigned maximum"
    );
    assert_eq!(
        strtoul(b"Z", 36),
        (35, 1),
        "strtoul should accept uppercase alphabetic digits"
    );
}

#[test]
fn number_formatters_report_empty_and_short_outputs() {
    let mut empty: [u8; 0] = [];
    assert_eq!(
        ultoa_s(1, Some(&mut empty), 10),
        Err(StringError::InvalidParameter),
        "an empty checked-format destination should be invalid"
    );

    let mut short = [0x55_u8; 2];
    assert_eq!(
        ultoa(12, &mut short, 10),
        Err(StringError::OutOfBounds),
        "the non-checked formatter should reject a buffer without room for its NUL"
    );
    assert_eq!(
        short, [0x55; 2],
        "a failed non-checked format should not partially write output"
    );

    let mut base36 = [0_u8; 2];
    ultoa(35, &mut base36, 36).expect("the one-digit base-36 result should fit");
    assert_eq!(
        base36, *b"z\0",
        "base 36 should use lowercase alphabetic digits"
    );
}

#[test]
fn sscanf_handles_empty_input_literals_and_suppressed_conversions() {
    assert_eq!(
        sscanf(b"abc", b"", &mut []),
        Ok(0),
        "an empty format should perform no conversions"
    );
    assert_eq!(
        sscanf(b"", b"%d", &mut []),
        Ok(-1),
        "empty input should return EOF before requiring a conversion argument"
    );
    assert_eq!(
        sscanf(b"abc", b"abx", &mut []),
        Ok(0),
        "a mismatched literal should stop the scan without a conversion"
    );
    assert_eq!(
        sscanf(b"x", b"%", &mut []),
        Ok(0),
        "a trailing percent should stop without matching a conversion"
    );

    let mut parsed_after_suppression = 0_i32;
    let conversions = sscanf(
        b" 12 34",
        b"%*d %d",
        &mut [ScanArg::Int(&mut parsed_after_suppression)],
    )
    .expect("the unsuppressed integer should be stored");
    assert_eq!(
        conversions, 1,
        "a suppressed integer should not increase the conversion count"
    );
    assert_eq!(
        parsed_after_suppression, 34,
        "the conversion after a suppressed integer should receive the next value"
    );
    assert_eq!(
        sscanf(b"word", b"%*s", &mut []),
        Ok(0),
        "a suppressed string should be scanned without an output argument"
    );
    assert_eq!(
        sscanf(b"x", b"%*c", &mut []),
        Ok(0),
        "a suppressed character should be scanned without an output argument"
    );
    assert_eq!(
        sscanf(b"x", b"%*n", &mut []),
        Ok(0),
        "a suppressed percent-n conversion should not require an argument or count"
    );
}

#[test]
fn sscanf_parses_integer_bases_modifiers_and_field_widths() {
    let mut signed = 0_i32;
    let mut octal = 0_i32;
    let mut hexadecimal = 0_i32;
    let mut unsigned = 0_i32;
    let mut inferred_octal = 0_i32;
    let mut long_int = 0_i32;
    let mut double_short = 0_i32;
    let mut inferred_decimal = 0_i32;
    let conversions = sscanf(
        b"-42 17 0Xff 99 012 7 8 11",
        b"%d %o %X %u %i %ld %hhd %i",
        &mut [
            ScanArg::Int(&mut signed),
            ScanArg::Int(&mut octal),
            ScanArg::Int(&mut hexadecimal),
            ScanArg::Int(&mut unsigned),
            ScanArg::Int(&mut inferred_octal),
            ScanArg::Int(&mut long_int),
            ScanArg::Int(&mut double_short),
            ScanArg::Int(&mut inferred_decimal),
        ],
    )
    .expect("the integer conversions should match their destinations");
    assert_eq!(
        conversions, 8,
        "each stored integer should count as a conversion"
    );
    assert_eq!(signed, -42, "%d should parse a signed decimal value");
    assert_eq!(octal, 15, "%o should parse a base-eight value");
    assert_eq!(
        hexadecimal, 255,
        "%X should accept an uppercase hexadecimal prefix"
    );
    assert_eq!(unsigned, 99, "%u should parse an unsigned decimal value");
    assert_eq!(
        inferred_octal, 10,
        "%i should infer octal from a leading zero"
    );
    assert_eq!(long_int, 7, "%ld should store in the int destination");
    assert_eq!(double_short, 8, "%hhd should use the int-sized destination");
    assert_eq!(
        inferred_decimal, 11,
        "%i should infer decimal without a leading zero"
    );

    let mut width_limited = 0_i32;
    let mut pointer = 0_i64;
    let mut int64 = 0_i64;
    let width_conversions = sscanf(
        b"12 2a 900",
        b"%2d %p %I64d",
        &mut [
            ScanArg::Int(&mut width_limited),
            ScanArg::LongLong(&mut pointer),
            ScanArg::LongLong(&mut int64),
        ],
    )
    .expect("the width-limited, pointer, and 64-bit conversions should match");
    assert_eq!(
        width_conversions, 3,
        "each stored conversion should be counted"
    );
    assert_eq!(
        width_limited, 12,
        "a numeric width should limit the consumed digits"
    );
    assert_eq!(
        pointer, 42,
        "%p should parse hexadecimal into a 64-bit destination"
    );
    assert_eq!(int64, 900, "%I64d should parse into a 64-bit destination");

    let mut unmatched_number = 0_i32;
    assert_eq!(
        sscanf(b"x", b"%d", &mut [ScanArg::Int(&mut unmatched_number)]),
        Ok(0),
        "an integer conversion with no initial digit should stop without a match"
    );
}

#[test]
fn sscanf_writes_wide_words_and_characters() {
    let mut wide_word = [0_u16; 4];
    let mut wide_char = [0_u16; 1];
    let conversions = sscanf(
        b"abc Z",
        b"%ws %C",
        &mut [
            ScanArg::WideChars(&mut wide_word),
            ScanArg::WideChars(&mut wide_char),
        ],
    )
    .expect("wide string and character outputs should be accepted");
    assert_eq!(conversions, 2, "both wide conversions should be counted");
    assert_eq!(
        wide_word,
        [u16::from(b'a'), u16::from(b'b'), u16::from(b'c'), 0],
        "%ws should widen bytes and append a UTF-16 NUL"
    );
    assert_eq!(
        wide_char,
        [u16::from(b'Z')],
        "%C should widen one character without appending a terminator"
    );
    assert_eq!(
        sscanf(b"wide", b"%*ws", &mut []),
        Ok(0),
        "a suppressed wide string should not require a wide output buffer"
    );
}

#[test]
fn sscanf_scans_bracketed_inverted_and_descending_sets() {
    let mut leading_bracket = [0_u8; 8];
    let bracket_conversions = sscanf(
        b"]abc!",
        b"%[]a-z]",
        &mut [ScanArg::Chars(&mut leading_bracket)],
    )
    .expect("a closing bracket at the start of a set should be treated literally");
    assert_eq!(
        bracket_conversions, 1,
        "the bracketed set should match one conversion"
    );
    assert_eq!(
        &leading_bracket[..5],
        b"]abc\0",
        "the leading closing bracket and ascending range should be copied"
    );

    let mut inverted = [0_u8; 8];
    sscanf(b"abc,def", b"%[^,]", &mut [ScanArg::Chars(&mut inverted)])
        .expect("an inverted scanset should stop at the excluded comma");
    assert_eq!(
        &inverted[..4],
        b"abc\0",
        "an inverted scanset should copy bytes not in its set"
    );

    let mut descending = [0_u8; 4];
    sscanf(b"m", b"%[z-a]", &mut [ScanArg::Chars(&mut descending)])
        .expect("a descending scanset range should be handled");
    assert_eq!(
        &descending[..2],
        b"m\0",
        "a descending scanset range should include its interior bytes"
    );

    let mut after_suppressed_set = [0_u8; 1];
    let suppressed_conversions = sscanf(
        b"abc!",
        b"%*[^!]%c",
        &mut [ScanArg::Chars(&mut after_suppressed_set)],
    )
    .expect("a suppressed scanset should leave the following character available");
    assert_eq!(
        suppressed_conversions, 1,
        "a suppressed scanset should not increase the conversion count"
    );
    assert_eq!(
        after_suppressed_set,
        [b'!'],
        "the character after a suppressed scanset should be stored"
    );

    let mut no_match = [9_u8; 4];
    assert_eq!(
        sscanf(b"1", b"%[a-z]", &mut [ScanArg::Chars(&mut no_match)]),
        Ok(0),
        "a scanset that matches no input should stop without a conversion"
    );
    assert_eq!(
        no_match,
        [0, 9, 9, 9],
        "a nonmatching scanset should only write its empty-string terminator"
    );
}

#[test]
fn sscanf_reports_conversion_mismatches_and_short_outputs() {
    let mut word_without_terminator_room = [9_u8; 2];
    assert_eq!(
        sscanf(
            b"ab",
            b"%s",
            &mut [ScanArg::Chars(&mut word_without_terminator_room)]
        ),
        Err(StringError::OutOfBounds),
        "a string output must have room for its NUL terminator"
    );
    assert_eq!(
        word_without_terminator_room, *b"ab",
        "characters copied before a missing string terminator slot should remain visible"
    );

    let mut integer_for_word = 0_i32;
    assert_eq!(
        sscanf(b"x", b"%s", &mut [ScanArg::Int(&mut integer_for_word)]),
        Err(StringError::ArgumentMismatch),
        "a string conversion should reject an integer destination"
    );

    let mut narrow_for_wide = [0_u8; 2];
    assert_eq!(
        sscanf(b"x", b"%ws", &mut [ScanArg::Chars(&mut narrow_for_wide)]),
        Err(StringError::ArgumentMismatch),
        "a wide string conversion should reject a narrow destination"
    );

    let mut wide_without_terminator_room = [9_u16; 2];
    assert_eq!(
        sscanf(
            b"ab",
            b"%ws",
            &mut [ScanArg::WideChars(&mut wide_without_terminator_room)]
        ),
        Err(StringError::OutOfBounds),
        "a wide string output must have room for its UTF-16 NUL terminator"
    );

    let mut short_chars = [0_u8; 1];
    assert_eq!(
        sscanf(b"xy", b"%2c", &mut [ScanArg::Chars(&mut short_chars)]),
        Err(StringError::OutOfBounds),
        "a character conversion should reject a buffer shorter than its width"
    );

    let mut short_for_percent_n = 0_i16;
    assert_eq!(
        sscanf(b"x", b"%n", &mut [ScanArg::Short(&mut short_for_percent_n)]),
        Err(StringError::ArgumentMismatch),
        "%n should reject a non-int destination"
    );

    let mut unused_word = [9_u8; 2];
    assert_eq!(
        sscanf(b"a", b"a%s", &mut [ScanArg::Chars(&mut unused_word)]),
        Ok(0),
        "a string conversion after the input ends should not match"
    );
    assert_eq!(
        unused_word,
        [9, 9],
        "a string conversion with no input should leave its destination untouched"
    );
    let mut unused_char = [9_u8; 1];
    assert_eq!(
        sscanf(b"a", b"a%c", &mut [ScanArg::Chars(&mut unused_char)]),
        Ok(0),
        "a character conversion after the input ends should not match"
    );
}

#[test]
fn splitpath_s_handles_relative_paths_optional_outputs_and_late_errors() {
    let mut drive = [9_u8; 4];
    let mut dir = [9_u8; 16];
    let mut fname = [9_u8; 16];
    let mut ext = [9_u8; 16];
    splitpath_s(
        b"folder/name",
        Some(&mut drive),
        Some(&mut dir),
        Some(&mut fname),
        Some(&mut ext),
    )
    .expect("a relative path without an extension should split");
    assert_eq!(
        drive[0], 0,
        "a path without a drive should produce an empty drive"
    );
    assert_eq!(
        &dir[..8],
        b"folder/\0",
        "the directory should include its final separator"
    );
    assert_eq!(
        &fname[..5],
        b"name\0",
        "the final path component should be the file name"
    );
    assert_eq!(
        ext[0], 0,
        "a path without an extension should produce an empty extension"
    );
    assert_eq!(
        splitpath_s(b"folder/name", None, None, None, None),
        Ok(()),
        "splitpath_s should succeed when every optional output is omitted"
    );

    let mut drive_before_late_error = [9_u8; 4];
    let mut small_dir = [9_u8; 2];
    let mut fname_after_late_error = [9_u8; 16];
    let mut ext_after_late_error = [9_u8; 16];
    assert_eq!(
        splitpath_s(
            b"C:\\dir\\file.txt",
            Some(&mut drive_before_late_error),
            Some(&mut small_dir),
            Some(&mut fname_after_late_error),
            Some(&mut ext_after_late_error),
        ),
        Err(StringError::Range),
        "a directory that does not fit should report a range error"
    );
    assert_eq!(
        drive_before_late_error[0], 0,
        "a later output error should clear an earlier successful drive output"
    );
    assert_eq!(
        small_dir[0], 0,
        "a failing directory output should be cleared"
    );
    assert_eq!(
        fname_after_late_error[0], 0,
        "a later output error should clear the file-name output"
    );
    assert_eq!(
        ext_after_late_error[0], 0,
        "a later output error should clear the extension output"
    );
}

#[test]
fn splitpath_s_handles_a_filename_without_a_directory() {
    let mut drive = [9_u8; 4];
    let mut dir = [9_u8; 8];
    let mut fname = [9_u8; 8];
    let mut ext = [9_u8; 8];
    splitpath_s(
        b"readme.txt",
        Some(&mut drive),
        Some(&mut dir),
        Some(&mut fname),
        Some(&mut ext),
    )
    .expect("a filename without a directory should split");
    assert_eq!(
        drive[0], 0,
        "a filename-only path should have an empty drive"
    );
    assert_eq!(
        dir[0], 0,
        "a filename-only path should have an empty directory"
    );
    assert_eq!(
        &fname[..7],
        b"readme\0",
        "the filename should be separated from its extension"
    );
    assert_eq!(
        &ext[..5],
        b".txt\0",
        "the filename extension should include its leading dot"
    );
}

#[test]
fn splitpath_uses_legacy_fixed_output_sizes() {
    let mut fixed_drive = [0x55_u8; 4];
    let mut fixed_dir = [0_u8; 256];
    let mut fixed_fname = [0_u8; 256];
    let mut fixed_ext = [0_u8; 256];
    mpf_ntdll::string::splitpath(
        b"D:/folder/file.ext",
        Some(&mut fixed_drive),
        Some(&mut fixed_dir),
        Some(&mut fixed_fname),
        Some(&mut fixed_ext),
    )
    .expect("the legacy fixed-size outputs should accept a short path");
    assert_eq!(
        &fixed_drive[..3],
        b"D:\0",
        "the drive output should use three bytes"
    );
    assert_eq!(
        fixed_drive[3], 0x55,
        "the legacy drive output should not write beyond its fixed three-byte size"
    );
    assert_eq!(
        &fixed_dir[..9],
        b"/folder/\0",
        "the directory should preserve its slash"
    );
    assert_eq!(
        &fixed_fname[..5],
        b"file\0",
        "the fixed output should contain the file name"
    );
    assert_eq!(
        &fixed_ext[..5],
        b".ext\0",
        "the fixed output should contain the extension"
    );

    let mut too_short_drive = [9_u8; 2];
    assert_eq!(
        mpf_ntdll::string::splitpath(b"x", Some(&mut too_short_drive), None, None, None),
        Err(StringError::OutOfBounds),
        "the legacy split should reject a drive buffer shorter than three bytes"
    );

    let mut drive_for_short_dir = [0_u8; 3];
    let mut too_short_dir = [9_u8; 255];
    assert_eq!(
        mpf_ntdll::string::splitpath(
            b"x",
            Some(&mut drive_for_short_dir),
            Some(&mut too_short_dir),
            None,
            None,
        ),
        Err(StringError::OutOfBounds),
        "the legacy split should reject a directory buffer shorter than 256 bytes"
    );

    let mut drive_for_short_name = [0_u8; 3];
    let mut dir_for_short_name = [0_u8; 256];
    let mut too_short_name = [9_u8; 255];
    assert_eq!(
        mpf_ntdll::string::splitpath(
            b"x",
            Some(&mut drive_for_short_name),
            Some(&mut dir_for_short_name),
            Some(&mut too_short_name),
            None,
        ),
        Err(StringError::OutOfBounds),
        "the legacy split should reject a file-name buffer shorter than 256 bytes"
    );

    let mut drive_for_short_ext = [0_u8; 3];
    let mut dir_for_short_ext = [0_u8; 256];
    let mut name_for_short_ext = [0_u8; 256];
    let mut too_short_ext = [9_u8; 255];
    assert_eq!(
        mpf_ntdll::string::splitpath(
            b"x",
            Some(&mut drive_for_short_ext),
            Some(&mut dir_for_short_ext),
            Some(&mut name_for_short_ext),
            Some(&mut too_short_ext),
        ),
        Err(StringError::OutOfBounds),
        "the legacy split should reject an extension buffer shorter than 256 bytes"
    );
}

#[test]
fn makepath_s_handles_optional_parts_and_separator_variants() {
    let mut inserted_separator = [0_u8; 32];
    makepath_s(
        Some(&mut inserted_separator),
        None,
        Some(b"folder"),
        Some(b"file"),
        Some(b".txt"),
    )
    .expect("a missing directory separator should be inserted");
    assert_eq!(
        &inserted_separator[..16],
        b"folder\\file.txt\0",
        "makepath_s should insert a backslash and avoid duplicating an extension dot"
    );

    let mut forward_separator = [0_u8; 32];
    makepath_s(
        Some(&mut forward_separator),
        Some(b""),
        Some(b"folder/"),
        Some(b"file"),
        Some(b"txt"),
    )
    .expect("a directory ending in a forward slash should be preserved");
    assert_eq!(
        &forward_separator[..16],
        b"folder/file.txt\0",
        "makepath_s should preserve a forward slash and add a missing extension dot"
    );

    let mut empty_parts = [9_u8; 1];
    makepath_s(Some(&mut empty_parts), None, None, None, None)
        .expect("all absent path parts should produce an empty string");
    assert_eq!(
        empty_parts,
        [0],
        "all absent path parts should write an empty NUL-terminated path"
    );
    assert_eq!(
        makepath_s(None, None, None, None, None),
        Err(StringError::InvalidParameter),
        "makepath_s should reject a missing output buffer"
    );
}

#[test]
fn comparison_helpers_stop_at_differences_before_short_slice_errors() {
    assert_eq!(
        memcmp(b"a", b"b", 2),
        Ok(-1),
        "memcmp should return a known first difference even when the requested tail is short"
    );
    assert_eq!(
        memcmp(b"b", b"a", 2),
        Ok(1),
        "memcmp should preserve the sign of the first differing byte"
    );
    assert_eq!(
        memcmp(b"", b"", 0),
        Ok(0),
        "a zero-length memcmp should succeed on empty slices"
    );
    assert_eq!(
        memicmp(b"a", b"B", 2),
        Ok(-1),
        "memicmp should return an available case-folded difference before a bounds error"
    );
    assert_eq!(
        mpf_ntdll::string::rtl_compare_memory(b"a", b"b", 2),
        Ok(0),
        "RTL comparison should report the matching prefix before a short-slice boundary"
    );
    assert_eq!(
        mpf_ntdll::string::rtl_compare_memory(b"ab", b"ac", 3),
        Ok(1),
        "RTL comparison should return the matching prefix when a short slice differs"
    );
}

#[test]
fn string_count_limits_cover_zero_and_counts_past_the_source() {
    assert_eq!(
        strncmp(b"a", b"b", 0),
        0,
        "a zero-length strncmp should not inspect either string"
    );
    assert_eq!(
        strnicmp(b"A", b"b", 0),
        0,
        "a zero-length strnicmp should not inspect either string"
    );

    let mut appended = *b"a\0\0\0";
    strncat(&mut appended, b"bc", usize::MAX)
        .expect("a count beyond the source should append the full source");
    assert_eq!(
        appended, *b"abc\0",
        "strncat should append the full source when its count exceeds the source length"
    );

    let mut zero_count_dst = *b"a\0\0";
    assert_eq!(
        strncat_s(Some(&mut zero_count_dst), None, 0),
        Ok(()),
        "a zero-count strncat_s should succeed before checking its source"
    );
    assert_eq!(
        zero_count_dst, *b"a\0\0",
        "a zero-count strncat_s should leave the destination unchanged"
    );
    assert_eq!(
        strncpy_s(None, None, 0),
        Ok(()),
        "a zero-count strncpy_s should succeed without either buffer"
    );
}

#[test]
fn identifier_and_ascii_helpers_enforce_range_boundaries() {
    assert_eq!(
        iscsym(127),
        0,
        "DEL should not be allowed in a C identifier"
    );
    assert_eq!(
        iscsym(128),
        0,
        "non-ASCII bytes should not be allowed in a C identifier"
    );
    assert_eq!(iscsymf(127), 0, "DEL should not start a C identifier");
    assert_eq!(
        iscsymf(-1),
        0,
        "negative character values should not start a C identifier"
    );
    assert_eq!(
        isascii(-1),
        0,
        "negative values are outside the ASCII range"
    );
    assert_eq!(toascii(-1), 127, "toascii should retain the low seven bits");
}

#[test]
fn strtok_s_skips_leading_and_repeated_separators() {
    let mut buf = *b",,,a,,b,\0";
    let mut ctx = Some(0);
    assert_eq!(
        strtok_s(&mut buf, Some(b","), &mut ctx),
        Some(3),
        "leading separators should be skipped before the first token"
    );
    assert_eq!(
        strtok_s(&mut buf, Some(b","), &mut ctx),
        Some(6),
        "repeated separators should be skipped before the next token"
    );
    assert_eq!(
        strtok_s(&mut buf, Some(b","), &mut ctx),
        None,
        "a trailing separator should not create an empty token"
    );
    assert_eq!(
        ctx,
        Some(8),
        "the context should stop at the input terminator"
    );
}

#[test]
fn sscanf_handles_auto_hex_zeroes_and_width_limited_strings() {
    let mut inferred_hex = 0_i32;
    let mut zero_padded = 0_i32;
    let mut signed_with_width = 0_i32;
    let conversions = sscanf(
        b"0x2a 0007 -1",
        b"%i %d %2d",
        &mut [
            ScanArg::Int(&mut inferred_hex),
            ScanArg::Int(&mut zero_padded),
            ScanArg::Int(&mut signed_with_width),
        ],
    )
    .expect("automatic-base and width-limited integer conversions should succeed");
    assert_eq!(conversions, 3, "each integer conversion should be counted");
    assert_eq!(
        inferred_hex, 42,
        "%i should infer hexadecimal after a 0x prefix"
    );
    assert_eq!(zero_padded, 7, "%d should skip repeated leading zeroes");
    assert_eq!(
        signed_with_width, -1,
        "the numeric width should include the sign"
    );

    let mut word = [0_u8; 4];
    sscanf(b"hello", b"%3s", &mut [ScanArg::Chars(&mut word)])
        .expect("a width-limited word should fit with its terminator");
    assert_eq!(&word, b"hel\0", "%3s should copy only three input bytes");

    let mut set = [0_u8; 3];
    sscanf(b"abc", b"%2[a-z]", &mut [ScanArg::Chars(&mut set)])
        .expect("a width-limited scanset should fit with its terminator");
    assert_eq!(
        &set, b"ab\0",
        "a scanset width should limit copied characters"
    );
}

#[test]
fn sscanf_handles_additional_wide_modifiers_and_literal_matches() {
    let mut uppercase_wide_word = [0_u16; 2];
    let mut long_wide_word = [0_u16; 2];
    let mut prefixed_wide_char = [0_u16; 1];
    let mut int_without_i64_prefix = 0_i32;
    let conversions = sscanf(
        b"a b C 7",
        b"%S %ls %wc %Id",
        &mut [
            ScanArg::WideChars(&mut uppercase_wide_word),
            ScanArg::WideChars(&mut long_wide_word),
            ScanArg::WideChars(&mut prefixed_wide_char),
            ScanArg::Int(&mut int_without_i64_prefix),
        ],
    )
    .expect("the alternate wide and I modifiers should accept matching destinations");
    assert_eq!(
        conversions, 4,
        "each unsuppressed conversion should be counted"
    );
    assert_eq!(
        uppercase_wide_word,
        [u16::from(b'a'), 0],
        "%S should select a wide string destination"
    );
    assert_eq!(
        long_wide_word,
        [u16::from(b'b'), 0],
        "%ls should select a wide string destination"
    );
    assert_eq!(
        prefixed_wide_char,
        [u16::from(b'C')],
        "%wc should select a wide character destination"
    );
    assert_eq!(
        int_without_i64_prefix, 7,
        "an I modifier without 64 should retain the int-sized conversion"
    );
    assert_eq!(
        sscanf(b"?", b"%?", &mut []),
        Ok(0),
        "an unknown conversion matching its literal input should consume no argument"
    );
}

#[test]
fn strtol_base_zero_defaults_to_decimal_and_strtoul_reports_no_digits() {
    assert_eq!(
        strtol(b"42", 0),
        (42, 2),
        "base zero should select decimal when the input has no radix prefix"
    );
    assert_eq!(
        strtoul(b"+x", 10),
        (0, 0),
        "strtoul should report no conversion when the input has no valid digit"
    );
}

#[test]
fn non_checked_formatters_reject_invalid_radices_and_i64_s_formats() {
    let mut out = [0x55_u8; 8];
    assert_eq!(
        ltoa(1, &mut out, 1),
        Err(StringError::InvalidParameter),
        "ltoa should reject a radix below two"
    );
    assert_eq!(
        ui64toa(1, &mut out, 1),
        Err(StringError::InvalidParameter),
        "ui64toa should reject a radix below two"
    );
    assert_eq!(
        i64toa(1, &mut out, 1),
        Err(StringError::InvalidParameter),
        "i64toa should reject a radix below two"
    );
    assert_eq!(
        out, [0x55; 8],
        "invalid-radix errors should leave the output unchanged"
    );

    let mut signed64 = [0_u8; 8];
    i64toa_s(-42, Some(&mut signed64), 10)
        .expect("a signed 64-bit decimal value should fit in the checked output");
    assert_eq!(
        &signed64[..4],
        b"-42\0",
        "i64toa_s should format a negative decimal value with its sign"
    );
}

#[test]
fn sscanf_reports_missing_arguments_for_each_conversion_kind() {
    assert_eq!(
        sscanf(b"1", b"%p", &mut []),
        Err(StringError::MissingArgument),
        "%p should require a destination argument"
    );
    assert_eq!(
        sscanf(b"1", b"%x", &mut []),
        Err(StringError::MissingArgument),
        "%x should require a destination argument"
    );
    assert_eq!(
        sscanf(b"1", b"%o", &mut []),
        Err(StringError::MissingArgument),
        "%o should require a destination argument"
    );
    assert_eq!(
        sscanf(b"1", b"%i", &mut []),
        Err(StringError::MissingArgument),
        "%i should require a destination argument"
    );
    assert_eq!(
        sscanf(b"x", b"%s", &mut []),
        Err(StringError::MissingArgument),
        "%s should require a destination argument"
    );
    assert_eq!(
        sscanf(b"x", b"%c", &mut []),
        Err(StringError::MissingArgument),
        "%c should require a destination argument"
    );
    assert_eq!(
        sscanf(b"x", b"%[a-z]", &mut []),
        Err(StringError::MissingArgument),
        "%[ should require a destination argument"
    );
    assert_eq!(
        sscanf(b"x", b"%n", &mut []),
        Err(StringError::MissingArgument),
        "%n should require an int destination when it is not suppressed"
    );
}

#[test]
fn sscanf_scanset_reports_data_and_terminator_bounds_errors() {
    let mut no_data_slot: [u8; 0] = [];
    assert_eq!(
        sscanf(b"a", b"%[a-z]", &mut [ScanArg::Chars(&mut no_data_slot)]),
        Err(StringError::OutOfBounds),
        "a matching scanset byte should fail when the destination has no data slot"
    );

    let mut no_terminator_slot = [0_u8; 1];
    assert_eq!(
        sscanf(
            b"a!",
            b"%[a-z]",
            &mut [ScanArg::Chars(&mut no_terminator_slot)]
        ),
        Err(StringError::OutOfBounds),
        "a scanset result should fail when its NUL terminator has no destination slot"
    );
    assert_eq!(
        no_terminator_slot,
        [b'a'],
        "a matching byte should remain written when only the terminator does not fit"
    );
}

#[test]
fn splitpath_s_clears_outputs_when_the_file_name_does_not_fit() {
    let mut drive = [9_u8; 4];
    let mut dir = [9_u8; 8];
    let mut fname = [9_u8; 4];
    let mut ext = [9_u8; 8];
    assert_eq!(
        splitpath_s(
            b"C:\\dir\\file.txt",
            Some(&mut drive),
            Some(&mut dir),
            Some(&mut fname),
            Some(&mut ext),
        ),
        Err(StringError::Range),
        "splitpath_s should reject a filename with no room for its terminator"
    );
    assert_eq!(
        drive[0], 0,
        "a filename range error should clear the drive output"
    );
    assert_eq!(
        dir[0], 0,
        "a filename range error should clear the directory output"
    );
    assert_eq!(
        fname[0], 0,
        "a filename range error should clear the failing output"
    );
    assert_eq!(
        ext[0], 0,
        "a filename range error should clear the extension output"
    );
}
