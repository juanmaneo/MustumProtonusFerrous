//! Conformance tests for `mpf_ntdll::string`, seeded from Wine's
//! `dlls/ntdll/tests/string.c`.
//!
//! Skipped Wine cases: `test_ulongtow` and `test_ulonglongtow` (wide output
//! of the `_itow` family), `test_wtoi`, `test_wtol`, `test_wtoi64`,
//! `test_wcstol`, `test_wcschr`, `test_wcsrchr`, `test_wcslwrupr`,
//! `test_wcsicmp`, `test_wcsncpy` and `test_wctype` (wide-character input or
//! output), `test_qsort` and `test_bsearch` (sorting, not string code),
//! `test__snprintf*`, `test__snwprintf*` and `test_printf_format` (formatted
//! output, not ported).

use mpf_ntdll::string::{
    atoi, atoi64, atol, crt_tolower, crt_toupper, i64toa, i64toa_s, isalnum, isalpha, isascii,
    iscntrl, iscsym, iscsymf, isdigit, isgraph, islower, isprint, ispunct, isspace, isupper,
    isxdigit, itoa, itoa_s, ltoa, ltoa_s, makepath_s, memccpy, memchr, memcmp, memcpy, memcpy_s,
    memicmp, memmove, memmove_s, memset, rtl_compare_memory, rtl_compare_memory_ulong,
    rtl_fill_memory, rtl_fill_memory_ulong, rtl_move_memory, rtl_zero_memory, splitpath_s, sscanf,
    strcat, strcat_s, strchr, strcmp, strcpy, strcpy_s, strcspn, stricmp, strlen, strlwr_s,
    strncat, strncat_s, strncmp, strncpy, strncpy_s, strnicmp, strnlen, strpbrk, strrchr, strspn,
    strstr, strtok_s, strtol, strtoul, strupr_s, toascii, tolower, toupper, ui64toa, ui64toa_s,
    ultoa, ultoa_s, ScanArg, StringError, TRUNCATE,
};

const C1_UPPER: u16 = 0x01;
const C1_LOWER: u16 = 0x02;
const C1_DIGIT: u16 = 0x04;
const C1_SPACE: u16 = 0x08;
const C1_PUNCT: u16 = 0x10;
const C1_CNTRL: u16 = 0x20;
const C1_BLANK: u16 = 0x40;
const C1_XDIGIT: u16 = 0x80;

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
