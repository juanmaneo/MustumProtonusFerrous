//! Integration tests for `mpf_ntdll::large_int`.
//!
//! The table tests are ported from Wine's `dlls/ntdll/tests/large_int.c`. Wine
//! marks some `RtlInt64ToUnicodeString` rows as exact fits (`broken_len`). Its
//! table expects `STATUS_SUCCESS` for them, but its code reports
//! `STATUS_BUFFER_OVERFLOW`, because the NUL terminator would not fit. Wine's
//! test accepts either status there, so these tests assert the overflow.

use std::sync::atomic::{AtomicI64, Ordering};

use mpf_ntdll::large_int::{
    alldiv, alldvrm, allmul, allrem, aulldiv, aulldvrm, aullrem, regs_allshl, regs_allshr,
    regs_aullshr, rtl_convert_long_to_large_integer, rtl_convert_ulong_to_large_integer,
    rtl_enlarged_integer_multiply, rtl_enlarged_unsigned_divide, rtl_enlarged_unsigned_multiply,
    rtl_extended_integer_multiply, rtl_extended_large_integer_divide, rtl_extended_magic_divide,
    rtl_int64_to_unicode_string, rtl_interlocked_compare_exchange64, rtl_large_integer_add,
    rtl_large_integer_arithmetic_shift, rtl_large_integer_divide, rtl_large_integer_negate,
    rtl_large_integer_shift_left, rtl_large_integer_shift_right, rtl_large_integer_subtract,
    rtl_large_integer_to_char, LargeIntError,
};
use mpf_ntdll::ntstatus::{
    NtStatus, STATUS_ACCESS_VIOLATION, STATUS_BUFFER_OVERFLOW, STATUS_INVALID_PARAMETER,
    STATUS_SUCCESS,
};

/// Size of the buffer that Wine's string tests compare against.
const BUFFER_LEN: usize = 67;

const RANDOM_SEED: u64 = 0x9E37_79B9_7F4A_7C15;
const RANDOM_CASES: u32 = 20_000;

/// Builds an unsigned value from two halves, as Wine's `ULL(hi, lo)` does.
fn ull(high: u32, low: u32) -> u64 {
    (u64::from(high) << 32) | u64::from(low)
}

/// Builds a signed value from two halves, as Wine's `ULL(hi, lo)` does when
/// it is passed as a `LONGLONG`.
fn ull_signed(high: u32, low: u32) -> i64 {
    ull(high, low).cast_signed()
}

/// Negated `ULL(hi, lo)`, as Wine's `-ULL(hi, lo)` form.
fn neg_ull(high: u32, low: u32) -> i64 {
    ull_signed(high, low).wrapping_neg()
}

/// A dash-filled buffer, the starting contents of Wine's test buffers.
fn dashes() -> Vec<u16> {
    vec![u16::from(b'-'); BUFFER_LEN]
}

/// Expected buffer after a successful conversion into `max` units: the text,
/// a NUL when it fits, then the dash filler.
fn expected_success_buffer(text: &str, max: u16) -> Vec<u16> {
    let mut expected: Vec<u16> = text.bytes().map(u16::from).collect();
    if text.len() < usize::from(max) {
        expected.push(0);
    }
    expected.resize(BUFFER_LEN, u16::from(b'-'));
    expected
}

/// One row of Wine's `largeint2str` table.
struct Row {
    base: i32,
    value: u64,
    /// Wine's `Length` field, in characters.
    length: u16,
    /// Wine's `MaximumLength` field, in characters.
    max: u16,
    /// Expected text. Empty when Wine expects no text, such as on overflow.
    text: &'static str,
    status: NtStatus,
}

fn row(base: i32, value: u64, length: u16, max: u16, text: &'static str, status: NtStatus) -> Row {
    Row {
        base,
        value,
        length,
        max,
        text,
        status,
    }
}

/// Wine's `largeint2str` table with the commented-out rows left out.
fn largeint2str_rows() -> Vec<Row> {
    vec![
        row(10, 123, 3, 11, "123", STATUS_SUCCESS),
        row(0, 0x8000_0000, 10, 11, "2147483648", STATUS_SUCCESS),
        row(
            0,
            (-2_147_483_647_i64).cast_unsigned(),
            20,
            21,
            "18446744071562067969",
            STATUS_SUCCESS,
        ),
        row(
            0,
            (-2_i64).cast_unsigned(),
            20,
            21,
            "18446744073709551614",
            STATUS_SUCCESS,
        ),
        row(
            0,
            (-1_i64).cast_unsigned(),
            20,
            21,
            "18446744073709551615",
            STATUS_SUCCESS,
        ),
        row(0, 0, 1, 11, "0", STATUS_SUCCESS),
        row(0, 1, 1, 11, "1", STATUS_SUCCESS),
        row(0, 12, 2, 11, "12", STATUS_SUCCESS),
        row(0, 123, 3, 11, "123", STATUS_SUCCESS),
        row(0, 1234, 4, 11, "1234", STATUS_SUCCESS),
        row(0, 12345, 5, 11, "12345", STATUS_SUCCESS),
        row(0, 123456, 6, 11, "123456", STATUS_SUCCESS),
        row(0, 1234567, 7, 11, "1234567", STATUS_SUCCESS),
        row(0, 12345678, 8, 11, "12345678", STATUS_SUCCESS),
        row(0, 123456789, 9, 11, "123456789", STATUS_SUCCESS),
        row(0, 2147483646, 10, 11, "2147483646", STATUS_SUCCESS),
        row(0, 2147483647, 10, 11, "2147483647", STATUS_SUCCESS),
        row(0, 2147483648, 10, 11, "2147483648", STATUS_SUCCESS),
        row(0, 2147483649, 10, 11, "2147483649", STATUS_SUCCESS),
        row(0, 4294967294, 10, 11, "4294967294", STATUS_SUCCESS),
        row(0, 4294967295, 10, 11, "4294967295", STATUS_SUCCESS),
        row(
            0,
            ull(0x2, 0xdfdc_1c35),
            11,
            12,
            "12345678901",
            STATUS_SUCCESS,
        ),
        row(
            0,
            ull(0xe5, 0xf4c8_f374),
            12,
            13,
            "987654321012",
            STATUS_SUCCESS,
        ),
        row(
            0,
            ull(0x1c0, 0xfc16_1e3e),
            13,
            14,
            "1928374656574",
            STATUS_SUCCESS,
        ),
        row(
            0,
            ull(0xbad, 0xcafe_face),
            14,
            15,
            "12841062955726",
            STATUS_SUCCESS,
        ),
        row(
            0,
            ull(0x5bad, 0xcafe_face),
            15,
            16,
            "100801993177806",
            STATUS_SUCCESS,
        ),
        row(
            0,
            ull(0xaface, 0xbeef_cafe),
            16,
            20,
            "3090515640699646",
            STATUS_SUCCESS,
        ),
        row(
            0,
            ull(0xa5beef, 0xabcd_cafe),
            17,
            20,
            "46653307746110206",
            STATUS_SUCCESS,
        ),
        row(
            0,
            ull(0x1f8_cf9b, 0xf2df_3af1),
            18,
            20,
            "142091656963767025",
            STATUS_SUCCESS,
        ),
        row(
            0,
            ull(0x0fff_ffff, 0xffff_ffff),
            19,
            20,
            "1152921504606846975",
            STATUS_SUCCESS,
        ),
        row(
            0,
            ull(0xffff_ffff, 0xffff_fffe),
            20,
            21,
            "18446744073709551614",
            STATUS_SUCCESS,
        ),
        row(
            0,
            ull(0xffff_ffff, 0xffff_ffff),
            20,
            21,
            "18446744073709551615",
            STATUS_SUCCESS,
        ),
        row(
            2,
            0x8000_0000,
            32,
            33,
            "10000000000000000000000000000000",
            STATUS_SUCCESS,
        ),
        row(2, 0, 1, 33, "0", STATUS_SUCCESS),
        row(2, 1, 1, 33, "1", STATUS_SUCCESS),
        row(2, 10, 4, 33, "1010", STATUS_SUCCESS),
        row(2, 100, 7, 33, "1100100", STATUS_SUCCESS),
        row(2, 1000, 10, 33, "1111101000", STATUS_SUCCESS),
        row(2, 10000, 14, 33, "10011100010000", STATUS_SUCCESS),
        row(2, 32767, 15, 33, "111111111111111", STATUS_SUCCESS),
        row(2, 32768, 16, 33, "1000000000000000", STATUS_SUCCESS),
        row(2, 65535, 16, 33, "1111111111111111", STATUS_SUCCESS),
        row(2, 100000, 17, 33, "11000011010100000", STATUS_SUCCESS),
        row(2, 1000000, 20, 33, "11110100001001000000", STATUS_SUCCESS),
        row(
            2,
            10000000,
            24,
            33,
            "100110001001011010000000",
            STATUS_SUCCESS,
        ),
        row(
            2,
            100000000,
            27,
            33,
            "101111101011110000100000000",
            STATUS_SUCCESS,
        ),
        row(
            2,
            1000000000,
            30,
            33,
            "111011100110101100101000000000",
            STATUS_SUCCESS,
        ),
        row(
            2,
            1073741823,
            30,
            33,
            "111111111111111111111111111111",
            STATUS_SUCCESS,
        ),
        row(
            2,
            2147483646,
            31,
            33,
            "1111111111111111111111111111110",
            STATUS_SUCCESS,
        ),
        row(
            2,
            2147483647,
            31,
            33,
            "1111111111111111111111111111111",
            STATUS_SUCCESS,
        ),
        row(
            2,
            2147483648,
            32,
            33,
            "10000000000000000000000000000000",
            STATUS_SUCCESS,
        ),
        row(
            2,
            2147483649,
            32,
            33,
            "10000000000000000000000000000001",
            STATUS_SUCCESS,
        ),
        row(
            2,
            4294967294,
            32,
            33,
            "11111111111111111111111111111110",
            STATUS_SUCCESS,
        ),
        row(
            2,
            0xFFFF_FFFF,
            32,
            33,
            "11111111111111111111111111111111",
            STATUS_SUCCESS,
        ),
        row(8, 0x8000_0000, 11, 12, "20000000000", STATUS_SUCCESS),
        row(8, 0, 1, 12, "0", STATUS_SUCCESS),
        row(8, 1, 1, 12, "1", STATUS_SUCCESS),
        row(8, 2147483646, 11, 12, "17777777776", STATUS_SUCCESS),
        row(8, 2147483647, 11, 12, "17777777777", STATUS_SUCCESS),
        row(8, 2147483648, 11, 12, "20000000000", STATUS_SUCCESS),
        row(8, 2147483649, 11, 12, "20000000001", STATUS_SUCCESS),
        row(8, 4294967294, 11, 12, "37777777776", STATUS_SUCCESS),
        row(8, 4294967295, 11, 12, "37777777777", STATUS_SUCCESS),
        row(10, 0x8000_0000, 10, 11, "2147483648", STATUS_SUCCESS),
        row(
            10,
            (-2_147_483_647_i64).cast_unsigned(),
            20,
            21,
            "18446744071562067969",
            STATUS_SUCCESS,
        ),
        row(
            10,
            (-2_i64).cast_unsigned(),
            20,
            21,
            "18446744073709551614",
            STATUS_SUCCESS,
        ),
        row(
            10,
            (-1_i64).cast_unsigned(),
            20,
            21,
            "18446744073709551615",
            STATUS_SUCCESS,
        ),
        row(10, 0, 1, 11, "0", STATUS_SUCCESS),
        row(10, 1, 1, 11, "1", STATUS_SUCCESS),
        row(10, 2147483646, 10, 11, "2147483646", STATUS_SUCCESS),
        row(10, 2147483647, 10, 11, "2147483647", STATUS_SUCCESS),
        row(10, 2147483648, 10, 11, "2147483648", STATUS_SUCCESS),
        row(10, 2147483649, 10, 11, "2147483649", STATUS_SUCCESS),
        row(10, 4294967294, 10, 11, "4294967294", STATUS_SUCCESS),
        row(10, 4294967295, 10, 11, "4294967295", STATUS_SUCCESS),
        row(16, 0, 1, 9, "0", STATUS_SUCCESS),
        row(16, 1, 1, 9, "1", STATUS_SUCCESS),
        row(16, 2147483646, 8, 9, "7FFFFFFE", STATUS_SUCCESS),
        row(16, 2147483647, 8, 9, "7FFFFFFF", STATUS_SUCCESS),
        row(16, 0x8000_0000, 8, 9, "80000000", STATUS_SUCCESS),
        row(16, 0x8000_0001, 8, 9, "80000001", STATUS_SUCCESS),
        row(16, 0xFFFF_FFFE, 8, 9, "FFFFFFFE", STATUS_SUCCESS),
        row(16, 0xFFFF_FFFF, 8, 9, "FFFFFFFF", STATUS_SUCCESS),
        row(2, 32768, 16, 17, "1000000000000000", STATUS_SUCCESS),
        // Exact fit: Wine's table says SUCCESS.
        row(2, 32768, 16, 16, "1000000000000000", STATUS_SUCCESS),
        row(2, 65536, 17, 18, "10000000000000000", STATUS_SUCCESS),
        row(2, 65536, 17, 17, "10000000000000000", STATUS_SUCCESS),
        row(2, 131072, 18, 19, "100000000000000000", STATUS_SUCCESS),
        row(2, 131072, 18, 18, "100000000000000000", STATUS_SUCCESS),
        row(16, 0xffff_ffff, 8, 9, "FFFFFFFF", STATUS_SUCCESS),
        row(16, 0xffff_ffff, 8, 8, "FFFFFFFF", STATUS_SUCCESS),
        row(16, 0xffff_ffff, 8, 7, "", STATUS_BUFFER_OVERFLOW),
        row(16, 0xa, 1, 2, "A", STATUS_SUCCESS),
        row(16, 0xa, 1, 1, "A", STATUS_SUCCESS),
        row(16, 0, 1, 0, "", STATUS_BUFFER_OVERFLOW),
        row(20, 0xdead_beef, 0, 9, "", STATUS_INVALID_PARAMETER),
        row(-8, 0o7654321, 0, 12, "", STATUS_INVALID_PARAMETER),
    ]
}

/// Wine's `magic_divide` table, `(a, b, shift, result)`.
fn magic_divide_rows() -> Vec<(i64, i64, i32, i64)> {
    vec![
        (3, ull_signed(0x5555_5555, 0x5555_5555), 0, 0),
        (
            333_333_333,
            ull_signed(0x5555_5555, 0x5555_5555),
            0,
            111_111_110,
        ),
        (
            ull_signed(0x7fff_ffff, 0xffff_ffff),
            ull_signed(0x5555_5555, 0x5555_5555),
            0,
            ull_signed(0x2aaa_aaaa, 0xaaaa_aaaa),
        ),
        (3, ull_signed(0xaaaa_aaaa, 0xaaaa_aaaa), 1, 0),
        (
            333_333_333,
            ull_signed(0xaaaa_aaaa, 0xaaaa_aaaa),
            1,
            111_111_110,
        ),
        (
            ull_signed(0x7fff_ffff, 0xffff_ffff),
            ull_signed(0xaaaa_aaaa, 0xaaaa_aaaa),
            1,
            ull_signed(0x2aaa_aaaa, 0xaaaa_aaaa),
        ),
        (-3, ull_signed(0x5555_5555, 0x5555_5555), 0, 0),
        (
            -333_333_333,
            ull_signed(0x5555_5555, 0x5555_5555),
            0,
            -111_111_110,
        ),
        (
            neg_ull(0x7fff_ffff, 0xffff_ffff),
            ull_signed(0x5555_5555, 0x5555_5555),
            0,
            neg_ull(0x2aaa_aaaa, 0xaaaa_aaaa),
        ),
        (-3, ull_signed(0xaaaa_aaaa, 0xaaaa_aaaa), 1, 0),
        (
            -333_333_333,
            ull_signed(0xaaaa_aaaa, 0xaaaa_aaaa),
            1,
            -111_111_110,
        ),
        (
            neg_ull(0x7fff_ffff, 0xffff_ffff),
            ull_signed(0xaaaa_aaaa, 0xaaaa_aaaa),
            1,
            neg_ull(0x2aaa_aaaa, 0xaaaa_aaaa),
        ),
        (-3, neg_ull(0x5555_5555, 0x5555_5555), 0, -2),
        (
            -333_333_333,
            neg_ull(0x5555_5555, 0x5555_5555),
            0,
            -222_222_222,
        ),
        (
            neg_ull(0x7fff_ffff, 0xffff_ffff),
            neg_ull(0x5555_5555, 0x5555_5555),
            0,
            neg_ull(0x5555_5555, 0x5555_5554),
        ),
        (-3, neg_ull(0xaaaa_aaaa, 0xaaaa_aaaa), 1, 0),
        (
            -333_333_333,
            neg_ull(0xaaaa_aaaa, 0xaaaa_aaaa),
            1,
            -55_555_555,
        ),
        (
            neg_ull(0x7fff_ffff, 0xffff_ffff),
            neg_ull(0xaaaa_aaaa, 0xaaaa_aaaa),
            1,
            neg_ull(0x1555_5555, 0x5555_5555),
        ),
        (3, neg_ull(0x5555_5555, 0x5555_5555), 0, 2),
        (
            333_333_333,
            neg_ull(0x5555_5555, 0x5555_5555),
            0,
            222_222_222,
        ),
        (
            ull_signed(0x7fff_ffff, 0xffff_ffff),
            neg_ull(0x5555_5555, 0x5555_5555),
            0,
            ull_signed(0x5555_5555, 0x5555_5554),
        ),
        (3, neg_ull(0xaaaa_aaaa, 0xaaaa_aaaa), 1, 0),
        (
            333_333_333,
            neg_ull(0xaaaa_aaaa, 0xaaaa_aaaa),
            1,
            55_555_555,
        ),
        (
            ull_signed(0x7fff_ffff, 0xffff_ffff),
            neg_ull(0xaaaa_aaaa, 0xaaaa_aaaa),
            1,
            ull_signed(0x1555_5555, 0x5555_5555),
        ),
        (3, ull_signed(0xaaaa_aaaa, 0xaaaa_a800), 1, 0),
        (
            333_333_333,
            ull_signed(0xaaaa_aaaa, 0xaaaa_a800),
            1,
            111_111_110,
        ),
        (
            ull_signed(0x7fff_ffff, 0xffff_ffff),
            ull_signed(0xaaaa_aaaa, 0xaaaa_a800),
            1,
            ull_signed(0x2aaa_aaaa, 0xaaaa_a9ff),
        ),
        (5, ull_signed(0x3333_3333, 0x3333_33ff), 0, 1),
        (
            555_555_555,
            ull_signed(0x3333_3333, 0x3333_33ff),
            0,
            111_111_111,
        ),
        (
            ull_signed(0x7fff_ffff, 0xffff_ffff),
            ull_signed(0x3333_3333, 0x3333_33ff),
            0,
            ull_signed(0x1999_9999, 0x9999_99ff),
        ),
        (5, ull_signed(0x6666_6666, 0x6666_67fe), 1, 1),
        (
            555_555_555,
            ull_signed(0x6666_6666, 0x6666_67fe),
            1,
            111_111_111,
        ),
        (
            ull_signed(0x7fff_ffff, 0xffff_ffff),
            ull_signed(0x6666_6666, 0x6666_67fe),
            1,
            ull_signed(0x1999_9999, 0x9999_99ff),
        ),
        (5, ull_signed(0xcccc_cccc, 0xcccc_cffd), 2, 1),
        (
            555_555_555,
            ull_signed(0xcccc_cccc, 0xcccc_cffd),
            2,
            111_111_111,
        ),
        (
            ull_signed(0x7fff_ffff, 0xffff_ffff),
            ull_signed(0xcccc_cccc, 0xcccc_cffd),
            2,
            ull_signed(0x1999_9999, 0x9999_99ff),
        ),
        (
            ull_signed(0x0000_0add, 0xcafe_face),
            ull_signed(0x002f_1e28, 0xfd1b_5cca),
            33,
            1,
        ),
        (
            ull_signed(0x081a_c1b9, 0xc231_0a80),
            ull_signed(0x002f_1e28, 0xfd1b_5cca),
            33,
            0xbeef,
        ),
        (
            ull_signed(0x74ae_3b5f, 0x1558_c800),
            ull_signed(0x002f_1e28, 0xfd1b_5cca),
            33,
            0xabcde,
        ),
        (
            ull_signed(0x0000_0add, 0xcafe_face),
            ull_signed(0x2f1e_28fd, 0x1b5c_ca00),
            41,
            1,
        ),
        (
            ull_signed(0x081a_c1b9, 0xc231_0a80),
            ull_signed(0x2f1e_28fd, 0x1b5c_ca00),
            41,
            0xbeef,
        ),
        (
            ull_signed(0x74ae_3b5f, 0x1558_c800),
            ull_signed(0x2f1e_28fd, 0x1b5c_ca00),
            41,
            0xabcde,
        ),
    ]
}

#[test]
fn large_integer_add_adds_operands() {
    assert_eq!(
        rtl_large_integer_add(2, 3),
        5,
        "RtlLargeIntegerAdd(2, 3) should return 5"
    );
}

#[test]
fn large_integer_add_wraps_on_overflow() {
    assert_eq!(
        rtl_large_integer_add(i64::MAX, 1),
        i64::MIN,
        "RtlLargeIntegerAdd(i64::MAX, 1) should wrap to i64::MIN"
    );
}

#[test]
fn large_integer_subtract_subtracts_operands() {
    assert_eq!(
        rtl_large_integer_subtract(2, 5),
        -3,
        "RtlLargeIntegerSubtract(2, 5) should return -3"
    );
}

#[test]
fn large_integer_subtract_wraps_on_overflow() {
    assert_eq!(
        rtl_large_integer_subtract(i64::MIN, 1),
        i64::MAX,
        "RtlLargeIntegerSubtract(i64::MIN, 1) should wrap to i64::MAX"
    );
}

#[test]
fn large_integer_negate_negates_value() {
    assert_eq!(
        rtl_large_integer_negate(5),
        -5,
        "RtlLargeIntegerNegate(5) should return -5"
    );
}

#[test]
fn large_integer_negate_min_maps_to_itself() {
    assert_eq!(
        rtl_large_integer_negate(i64::MIN),
        i64::MIN,
        "RtlLargeIntegerNegate(i64::MIN) should wrap to i64::MIN"
    );
}

#[test]
fn large_integer_shift_left_shifts_bits() {
    assert_eq!(
        rtl_large_integer_shift_left(3, 4),
        48,
        "RtlLargeIntegerShiftLeft(3, 4) should return 48"
    );
}

#[test]
fn large_integer_shift_left_masks_count_to_six_bits() {
    assert_eq!(
        rtl_large_integer_shift_left(1, 64),
        1,
        "RtlLargeIntegerShiftLeft(1, 64) should mask the count to 0 and return 1"
    );
    assert_eq!(
        rtl_large_integer_shift_left(1, 65),
        2,
        "RtlLargeIntegerShiftLeft(1, 65) should mask the count to 1 and return 2"
    );
    assert_eq!(
        rtl_large_integer_shift_left(1, -1),
        i64::MIN,
        "RtlLargeIntegerShiftLeft(1, -1) should mask the count to 63 and return i64::MIN"
    );
}

#[test]
fn large_integer_shift_right_fills_with_zeros() {
    assert_eq!(
        rtl_large_integer_shift_right(-1, 60),
        0xF,
        "RtlLargeIntegerShiftRight(-1, 60) should shift in zeros and return 0xF"
    );
}

#[test]
fn large_integer_shift_right_masks_count_to_six_bits() {
    assert_eq!(
        rtl_large_integer_shift_right(-1, 64),
        -1,
        "RtlLargeIntegerShiftRight(-1, 64) should mask the count to 0 and return -1"
    );
}

#[test]
fn large_integer_arithmetic_shift_fills_with_sign() {
    assert_eq!(
        rtl_large_integer_arithmetic_shift(-16, 2),
        -4,
        "RtlLargeIntegerArithmeticShift(-16, 2) should return -4"
    );
}

#[test]
fn large_integer_arithmetic_shift_of_min_fills_with_sign_bit() {
    assert_eq!(
        rtl_large_integer_arithmetic_shift(i64::MIN, 63),
        -1,
        "RtlLargeIntegerArithmeticShift(i64::MIN, 63) should return -1"
    );
}

#[test]
fn large_integer_arithmetic_shift_masks_count_to_six_bits() {
    assert_eq!(
        rtl_large_integer_arithmetic_shift(16, 64),
        16,
        "RtlLargeIntegerArithmeticShift(16, 64) should mask the count to 0 and return 16"
    );
}

#[test]
fn large_integer_divide_returns_quotient_and_remainder() {
    let mut rem = 0;
    assert_eq!(
        rtl_large_integer_divide(100, 7, Some(&mut rem)),
        Ok(14),
        "RtlLargeIntegerDivide(100, 7) should return quotient 14"
    );
    assert_eq!(
        rem, 2,
        "RtlLargeIntegerDivide(100, 7) should set remainder 2"
    );
}

#[test]
fn large_integer_divide_without_remainder_pointer() {
    assert_eq!(
        rtl_large_integer_divide(10, 3, None),
        Ok(3),
        "RtlLargeIntegerDivide(10, 3, NULL) should return quotient 3"
    );
}

#[test]
fn large_integer_divide_by_zero_leaves_remainder_untouched() {
    let mut rem = 99;
    assert_eq!(
        rtl_large_integer_divide(100, 0, Some(&mut rem)),
        Err(LargeIntError::DivideByZero),
        "RtlLargeIntegerDivide(100, 0) should fail with DivideByZero"
    );
    assert_eq!(
        rem, 99,
        "RtlLargeIntegerDivide(100, 0) should not write the remainder"
    );
}

#[test]
fn convert_long_sign_extends() {
    assert_eq!(
        rtl_convert_long_to_large_integer(-5),
        -5,
        "RtlConvertLongToLargeInteger(-5) should sign-extend to -5"
    );
}

#[test]
fn convert_ulong_zero_extends() {
    assert_eq!(
        rtl_convert_ulong_to_large_integer(u32::MAX),
        4_294_967_295,
        "RtlConvertUlongToLargeInteger(0xFFFFFFFF) should zero-extend to 4294967295"
    );
}

#[test]
fn enlarged_integer_multiply_signed_product() {
    assert_eq!(
        rtl_enlarged_integer_multiply(-3, 4),
        -12,
        "RtlEnlargedIntegerMultiply(-3, 4) should return -12"
    );
}

#[test]
fn enlarged_integer_multiply_min_squared_does_not_overflow() {
    assert_eq!(
        rtl_enlarged_integer_multiply(i32::MIN, i32::MIN),
        0x4000_0000_0000_0000,
        "RtlEnlargedIntegerMultiply(i32::MIN, i32::MIN) should return 2^62"
    );
}

#[test]
fn enlarged_unsigned_multiply_full_product() {
    assert_eq!(
        rtl_enlarged_unsigned_multiply(u32::MAX, u32::MAX),
        0xFFFF_FFFE_0000_0001,
        "RtlEnlargedUnsignedMultiply(0xFFFFFFFF, 0xFFFFFFFF) should return the full 64-bit product"
    );
}

#[test]
fn enlarged_unsigned_divide_returns_quotient_and_remainder() {
    let mut rem = 0;
    assert_eq!(
        rtl_enlarged_unsigned_divide(100, 7, Some(&mut rem)),
        Ok(14),
        "RtlEnlargedUnsignedDivide(100, 7) should return quotient 14"
    );
    assert_eq!(
        rem, 2,
        "RtlEnlargedUnsignedDivide(100, 7) should set remainder 2"
    );
}

#[test]
fn enlarged_unsigned_divide_without_remainder_pointer() {
    assert_eq!(
        rtl_enlarged_unsigned_divide(10, 3, None),
        Ok(3),
        "RtlEnlargedUnsignedDivide(10, 3, NULL) should return quotient 3"
    );
}

#[test]
fn enlarged_unsigned_divide_by_zero_is_error() {
    let mut rem = 5;
    assert_eq!(
        rtl_enlarged_unsigned_divide(100, 0, Some(&mut rem)),
        Err(LargeIntError::DivideByZero),
        "RtlEnlargedUnsignedDivide(100, 0) should fail with DivideByZero"
    );
    assert_eq!(
        rem, 5,
        "RtlEnlargedUnsignedDivide(100, 0) should not write the remainder"
    );
}

#[cfg(not(all(target_pointer_width = "32", not(target_arch = "x86"))))]
#[test]
fn enlarged_unsigned_divide_quotient_overflow_is_error() {
    let mut rem = 5;
    assert_eq!(
        rtl_enlarged_unsigned_divide(u64::MAX, 1, Some(&mut rem)),
        Err(LargeIntError::QuotientOverflow),
        "RtlEnlargedUnsignedDivide(u64::MAX, 1) should fail with QuotientOverflow"
    );
    assert_eq!(
        rem, 5,
        "RtlEnlargedUnsignedDivide(u64::MAX, 1) should not write the remainder"
    );
}

#[cfg(all(target_pointer_width = "32", not(target_arch = "x86")))]
#[test]
fn enlarged_unsigned_divide_truncates_quotient_to_32_bits() {
    let mut rem = 5;
    assert_eq!(
        rtl_enlarged_unsigned_divide(u64::MAX, 2, Some(&mut rem)),
        Ok(u32::MAX),
        "RtlEnlargedUnsignedDivide(u64::MAX, 2) should truncate the quotient to 32 bits"
    );
    assert_eq!(
        rem, 1,
        "RtlEnlargedUnsignedDivide(u64::MAX, 2) should set remainder 1"
    );
}

#[test]
fn extended_large_integer_divide_truncates_toward_zero() {
    let mut rem = 0;
    assert_eq!(
        rtl_extended_large_integer_divide(-100, 7, Some(&mut rem)),
        Ok(-14),
        "RtlExtendedLargeIntegerDivide(-100, 7) should return -14"
    );
    assert_eq!(
        rem, -2,
        "RtlExtendedLargeIntegerDivide(-100, 7) should set remainder -2"
    );
}

#[test]
fn extended_large_integer_divide_without_remainder_pointer() {
    assert_eq!(
        rtl_extended_large_integer_divide(100, 7, None),
        Ok(14),
        "RtlExtendedLargeIntegerDivide(100, 7, NULL) should return 14"
    );
}

#[test]
fn extended_large_integer_divide_min_by_minus_one_wraps() {
    let mut rem = 7;
    assert_eq!(
        rtl_extended_large_integer_divide(i64::MIN, -1, Some(&mut rem)),
        Ok(i64::MIN),
        "RtlExtendedLargeIntegerDivide(i64::MIN, -1) should wrap to i64::MIN"
    );
    assert_eq!(
        rem, 0,
        "RtlExtendedLargeIntegerDivide(i64::MIN, -1) should set remainder 0"
    );
}

#[test]
fn extended_large_integer_divide_by_zero_is_error() {
    let mut rem = 5;
    assert_eq!(
        rtl_extended_large_integer_divide(100, 0, Some(&mut rem)),
        Err(LargeIntError::DivideByZero),
        "RtlExtendedLargeIntegerDivide(100, 0) should fail with DivideByZero"
    );
    assert_eq!(
        rem, 5,
        "RtlExtendedLargeIntegerDivide(100, 0) should not write the remainder"
    );
}

#[test]
fn extended_integer_multiply_wraps_on_overflow() {
    assert_eq!(
        rtl_extended_integer_multiply(i64::MAX, 2),
        -2,
        "RtlExtendedIntegerMultiply(i64::MAX, 2) should wrap to -2"
    );
}

#[test]
fn extended_integer_multiply_signed_product() {
    assert_eq!(
        rtl_extended_integer_multiply(-3, 4),
        -12,
        "RtlExtendedIntegerMultiply(-3, 4) should return -12"
    );
}

#[test]
fn magic_divide_matches_wine_table() {
    for (index, (dividend, inverse, shift, expected)) in magic_divide_rows().into_iter().enumerate()
    {
        assert_eq!(
            rtl_extended_magic_divide(dividend, inverse, shift),
            expected,
            "row {index}: RtlExtendedMagicDivide({dividend:#x}, {inverse:#x}, {shift}) should return {expected:#x}"
        );
    }
}

#[test]
fn magic_divide_shift_count_is_taken_modulo_64() {
    let dividend = ull_signed(0x7fff_ffff, 0xffff_ffff);
    let inverse = ull_signed(0x5555_5555, 0x5555_5555);
    assert_eq!(
        rtl_extended_magic_divide(dividend, inverse, 64),
        rtl_extended_magic_divide(dividend, inverse, 0),
        "RtlExtendedMagicDivide with shift 64 should mask the count to 0 and match shift 0"
    );
}

#[test]
fn interlocked_compare_exchange64_swaps_on_match() {
    let dest = AtomicI64::new(5);
    assert_eq!(
        rtl_interlocked_compare_exchange64(&dest, 9, 5),
        5,
        "RtlInterlockedCompareExchange64 should return the previous value 5"
    );
    assert_eq!(
        dest.load(Ordering::SeqCst),
        9,
        "RtlInterlockedCompareExchange64 should store the exchange value 9 when compare matches"
    );
}

#[test]
fn interlocked_compare_exchange64_keeps_value_on_mismatch() {
    let dest = AtomicI64::new(5);
    assert_eq!(
        rtl_interlocked_compare_exchange64(&dest, 9, 7),
        5,
        "RtlInterlockedCompareExchange64 should return the previous value 5 on mismatch"
    );
    assert_eq!(
        dest.load(Ordering::SeqCst),
        5,
        "RtlInterlockedCompareExchange64 should keep 5 when compare does not match"
    );
}

#[test]
fn large_int_to_char_matches_wine_table() {
    for (index, case) in largeint2str_rows().iter().enumerate() {
        let mut buffer = vec![b'-'; BUFFER_LEN];
        let status = rtl_large_integer_to_char(
            case.value,
            case.base.cast_unsigned(),
            usize::from(case.max),
            Some(buffer.as_mut_slice()),
        );
        assert_eq!(
            status, case.status,
            "row {index}: RtlLargeIntegerToChar({:#x}, {}, {}) should return {:#x}",
            case.value, case.base, case.max, case.status
        );
        let expected = if status == STATUS_SUCCESS {
            expected_success_buffer(case.text, case.max)
        } else {
            dashes()
        };
        let actual: Vec<u16> = buffer.iter().map(|&unit| u16::from(unit)).collect();
        assert_eq!(
            actual, expected,
            "row {index}: RtlLargeIntegerToChar({:#x}, {}, {}) should write the expected buffer and leave the rest dashed",
            case.value, case.base, case.max
        );
    }
}

#[test]
fn large_int_to_char_invalid_base_is_checked_before_buffer() {
    let mut buffer = [b'-'; 4];
    assert_eq!(
        rtl_large_integer_to_char(123, 20, 11, Some(&mut buffer)),
        STATUS_INVALID_PARAMETER,
        "RtlLargeIntegerToChar with base 20 should return STATUS_INVALID_PARAMETER"
    );
    assert_eq!(
        rtl_large_integer_to_char(123, 20, 11, None),
        STATUS_INVALID_PARAMETER,
        "RtlLargeIntegerToChar with base 20 and a NULL buffer should return STATUS_INVALID_PARAMETER"
    );
    assert_eq!(
        rtl_large_integer_to_char(123, 20, 0, None),
        STATUS_INVALID_PARAMETER,
        "RtlLargeIntegerToChar with base 20 and length 0 should return STATUS_INVALID_PARAMETER"
    );
}

#[test]
fn large_int_to_char_length_too_small_is_overflow_even_without_buffer() {
    assert_eq!(
        rtl_large_integer_to_char(123, 10, 0, None),
        STATUS_BUFFER_OVERFLOW,
        "RtlLargeIntegerToChar(123, 10, 0, NULL) should return STATUS_BUFFER_OVERFLOW"
    );
}

#[test]
fn large_int_to_char_null_buffer_is_access_violation() {
    assert_eq!(
        rtl_large_integer_to_char(123, 10, 11, None),
        STATUS_ACCESS_VIOLATION,
        "RtlLargeIntegerToChar(123, 10, 11, NULL) should return STATUS_ACCESS_VIOLATION"
    );
}

#[test]
fn large_int_to_char_short_buffer_overflows_without_writing() {
    let mut buffer = *b"xx";
    assert_eq!(
        rtl_large_integer_to_char(123, 10, 5, Some(&mut buffer)),
        STATUS_BUFFER_OVERFLOW,
        "RtlLargeIntegerToChar(123, 10, 5) into a 2-byte buffer should return STATUS_BUFFER_OVERFLOW"
    );
    assert_eq!(
        &buffer, b"xx",
        "RtlLargeIntegerToChar should not write into a buffer too short for the output"
    );
}

#[test]
fn large_int_to_char_exact_fit_omits_nul() {
    let mut buffer = [b'-'; 3];
    assert_eq!(
        rtl_large_integer_to_char(123, 10, 3, Some(&mut buffer)),
        STATUS_SUCCESS,
        "RtlLargeIntegerToChar(123, 10, 3) should return STATUS_SUCCESS"
    );
    assert_eq!(
        &buffer, b"123",
        "RtlLargeIntegerToChar(123, 10, 3) should write the digits without a NUL"
    );
}

#[test]
fn large_int_to_char_writes_nul_when_room() {
    let mut buffer = [b'-'; 4];
    assert_eq!(
        rtl_large_integer_to_char(123, 10, 5, Some(&mut buffer)),
        STATUS_SUCCESS,
        "RtlLargeIntegerToChar(123, 10, 5) should return STATUS_SUCCESS"
    );
    assert_eq!(
        &buffer, b"123\0",
        "RtlLargeIntegerToChar(123, 10, 5) should write the digits and a NUL"
    );
}

#[test]
fn large_int_to_char_base_zero_is_decimal() {
    let mut buffer = [b'-'; 3];
    assert_eq!(
        rtl_large_integer_to_char(255, 0, 3, Some(&mut buffer)),
        STATUS_SUCCESS,
        "RtlLargeIntegerToChar(255, 0, 3) should return STATUS_SUCCESS"
    );
    assert_eq!(
        &buffer, b"255",
        "RtlLargeIntegerToChar(255, 0, 3) should use base 10 and write \"255\""
    );
}

#[test]
fn int64_to_unicode_string_matches_wine_table() {
    for (index, case) in largeint2str_rows().iter().enumerate() {
        let capacity = usize::from(case.max);
        let mut buffer = dashes();
        let mut length = 0u16;
        let status = rtl_int64_to_unicode_string(
            case.value,
            case.base.cast_unsigned(),
            &mut length,
            &mut buffer[..capacity],
        );
        // Wine's table lists these exact fits as SUCCESS. Its code reports
        // BUFFER_OVERFLOW, and so does this port (see the module doc).
        let expected_status = if case.status == STATUS_SUCCESS && case.text.len() >= capacity {
            STATUS_BUFFER_OVERFLOW
        } else {
            case.status
        };
        assert_eq!(
            status, expected_status,
            "row {index}: RtlInt64ToUnicodeString({:#x}, {}, max {}) should return {:#x}",
            case.value, case.base, case.max, expected_status
        );
        assert_eq!(
            length,
            case.length * 2,
            "row {index}: RtlInt64ToUnicodeString({:#x}, {}, max {}) should set Length to {} bytes",
            case.value,
            case.base,
            case.max,
            case.length * 2
        );
        let expected = if expected_status == STATUS_SUCCESS {
            expected_success_buffer(case.text, case.max)
        } else {
            dashes()
        };
        assert_eq!(
            buffer, expected,
            "row {index}: RtlInt64ToUnicodeString({:#x}, {}, max {}) should write the expected buffer and leave the rest dashed",
            case.value, case.base, case.max
        );
    }
}

#[test]
fn int64_to_unicode_string_invalid_base_leaves_length_and_buffer() {
    let mut length = 0x1234;
    let mut buffer = dashes();
    assert_eq!(
        rtl_int64_to_unicode_string(123, 20, &mut length, &mut buffer),
        STATUS_INVALID_PARAMETER,
        "RtlInt64ToUnicodeString with base 20 should return STATUS_INVALID_PARAMETER"
    );
    assert_eq!(
        length, 0x1234,
        "RtlInt64ToUnicodeString with base 20 should leave Length unchanged"
    );
    assert_eq!(
        buffer,
        dashes(),
        "RtlInt64ToUnicodeString with base 20 should leave the buffer unchanged"
    );
}

#[test]
fn int64_to_unicode_string_exact_fit_overflows_and_reports_length() {
    let mut length = 0;
    let mut buffer = dashes();
    assert_eq!(
        rtl_int64_to_unicode_string(123, 10, &mut length, &mut buffer[..3]),
        STATUS_BUFFER_OVERFLOW,
        "RtlInt64ToUnicodeString(123) into 3 units should return STATUS_BUFFER_OVERFLOW, since the NUL would not fit"
    );
    assert_eq!(
        length, 6,
        "RtlInt64ToUnicodeString(123) on overflow should set Length to the 6-byte text length"
    );
    assert_eq!(
        buffer,
        dashes(),
        "RtlInt64ToUnicodeString should not write the buffer on overflow"
    );
}

#[test]
fn int64_to_unicode_string_writes_nul_when_room() {
    let mut length = 0;
    let mut buffer = dashes();
    assert_eq!(
        rtl_int64_to_unicode_string(123, 10, &mut length, &mut buffer[..4]),
        STATUS_SUCCESS,
        "RtlInt64ToUnicodeString(123) into 4 units should return STATUS_SUCCESS"
    );
    assert_eq!(
        length, 6,
        "RtlInt64ToUnicodeString(123) should set Length to 6 bytes"
    );
    assert_eq!(
        &buffer[..4],
        &[u16::from(b'1'), u16::from(b'2'), u16::from(b'3'), 0],
        "RtlInt64ToUnicodeString(123) should write \"123\" and a NUL"
    );
}

#[test]
fn int64_to_unicode_string_base_zero_is_decimal() {
    let mut length = 0;
    let mut buffer = dashes();
    assert_eq!(
        rtl_int64_to_unicode_string(255, 0, &mut length, &mut buffer),
        STATUS_SUCCESS,
        "RtlInt64ToUnicodeString(255, base 0) should return STATUS_SUCCESS"
    );
    assert_eq!(
        &buffer[..4],
        &[u16::from(b'2'), u16::from(b'5'), u16::from(b'5'), 0],
        "RtlInt64ToUnicodeString(255, base 0) should use base 10 and write \"255\""
    );
}

#[test]
fn int64_to_unicode_string_hex_uses_upper_case_digits() {
    let mut length = 0;
    let mut buffer = dashes();
    assert_eq!(
        rtl_int64_to_unicode_string(0xbeef, 16, &mut length, &mut buffer),
        STATUS_SUCCESS,
        "RtlInt64ToUnicodeString(0xbeef, 16) should return STATUS_SUCCESS"
    );
    assert_eq!(
        length, 8,
        "RtlInt64ToUnicodeString(0xbeef, 16) should set Length to 8 bytes"
    );
    assert_eq!(
        &buffer[..5],
        &[
            u16::from(b'B'),
            u16::from(b'E'),
            u16::from(b'E'),
            u16::from(b'F'),
            0
        ],
        "RtlInt64ToUnicodeString(0xbeef, 16) should write upper-case \"BEEF\" and a NUL"
    );
}

#[test]
fn large_int_error_messages_and_error_trait() {
    assert_eq!(
        LargeIntError::DivideByZero.to_string(),
        "division by zero",
        "LargeIntError::DivideByZero should display as \"division by zero\""
    );
    assert_eq!(
        LargeIntError::QuotientOverflow.to_string(),
        "quotient does not fit in 32 bits",
        "LargeIntError::QuotientOverflow should display as \"quotient does not fit in 32 bits\""
    );
    let error: &dyn std::error::Error = &LargeIntError::DivideByZero;
    assert_eq!(
        error.to_string(),
        "division by zero",
        "LargeIntError should be usable as a std::error::Error"
    );
}

#[test]
fn alldiv_divides_positive_operands() {
    assert_eq!(alldiv(100, 7), Ok(14), "_alldiv(100, 7) should return 14");
}

#[test]
fn alldiv_quotient_is_negative_when_signs_differ() {
    assert_eq!(
        alldiv(-100, 7),
        Ok(-14),
        "_alldiv(-100, 7) should return -14"
    );
}

#[test]
fn alldiv_quotient_is_positive_when_signs_match() {
    assert_eq!(
        alldiv(-100, -7),
        Ok(14),
        "_alldiv(-100, -7) should return 14"
    );
}

#[test]
fn alldiv_high_word_operands() {
    assert_eq!(
        alldiv(0x20_0000_0040, 0x1_0000_0007),
        Ok(0x1f),
        "_alldiv(0x2000000040, 0x100000007) should return 0x1f"
    );
}

#[test]
fn alldiv_min_by_minus_one_wraps() {
    assert_eq!(
        alldiv(i64::MIN, -1),
        Ok(i64::MIN),
        "_alldiv(i64::MIN, -1) should wrap to i64::MIN as the sign handling of _alldiv does"
    );
}

#[test]
fn alldiv_by_zero_is_error() {
    assert_eq!(
        alldiv(1, 0),
        Err(LargeIntError::DivideByZero),
        "_alldiv(1, 0) should fail with DivideByZero"
    );
}

#[test]
fn allrem_takes_sign_of_dividend() {
    assert_eq!(
        allrem(-100, 7),
        Ok(-2),
        "_allrem(-100, 7) should return -2, the sign of the dividend"
    );
}

#[test]
fn allrem_positive_remainder() {
    assert_eq!(allrem(100, 7), Ok(2), "_allrem(100, 7) should return 2");
}

#[test]
fn allrem_negative_divisor_keeps_dividend_sign() {
    assert_eq!(
        allrem(-100, -7),
        Ok(-2),
        "_allrem(-100, -7) should return -2, the sign of the dividend"
    );
}

#[test]
fn allrem_high_word_operands() {
    assert_eq!(
        allrem(0x20_0000_0040, 0x1_0000_0007),
        Ok(0xffff_ff67),
        "_allrem(0x2000000040, 0x100000007) should return 0xffffff67"
    );
}

#[test]
fn allrem_min_by_minus_one_is_zero() {
    assert_eq!(
        allrem(i64::MIN, -1),
        Ok(0),
        "_allrem(i64::MIN, -1) should return 0"
    );
}

#[test]
fn allrem_by_zero_is_error() {
    assert_eq!(
        allrem(1, 0),
        Err(LargeIntError::DivideByZero),
        "_allrem(1, 0) should fail with DivideByZero"
    );
}

#[test]
fn aulldiv_divides_unsigned_operands() {
    assert_eq!(aulldiv(100, 7), Ok(14), "_aulldiv(100, 7) should return 14");
}

#[test]
fn aulldiv_large_dividend() {
    assert_eq!(
        aulldiv((-100_i64).cast_unsigned(), 7),
        Ok(0x2492_4924_9249_2484),
        "_aulldiv(2^64 - 100, 7) should return 0x2492492492492484"
    );
}

#[test]
fn aulldiv_high_word_operands() {
    assert_eq!(
        aulldiv(0x20_0000_0040, 0x1_0000_0007),
        Ok(0x1f),
        "_aulldiv(0x2000000040, 0x100000007) should return 0x1f"
    );
}

#[test]
fn aulldiv_by_zero_is_error() {
    assert_eq!(
        aulldiv(1, 0),
        Err(LargeIntError::DivideByZero),
        "_aulldiv(1, 0) should fail with DivideByZero"
    );
}

#[test]
fn aullrem_remainder_of_small_operands() {
    assert_eq!(aullrem(100, 7), Ok(2), "_aullrem(100, 7) should return 2");
}

#[test]
fn aullrem_large_dividend_divisible_by_seven() {
    assert_eq!(
        aullrem((-100_i64).cast_unsigned(), 7),
        Ok(0),
        "_aullrem(2^64 - 100, 7) should return 0"
    );
}

#[test]
fn aullrem_high_word_operands() {
    assert_eq!(
        aullrem(0x20_0000_0040, 0x1_0000_0007),
        Ok(0xffff_ff67),
        "_aullrem(0x2000000040, 0x100000007) should return 0xffffff67"
    );
}

#[test]
fn aullrem_by_zero_is_error() {
    assert_eq!(
        aullrem(1, 0),
        Err(LargeIntError::DivideByZero),
        "_aullrem(1, 0) should fail with DivideByZero"
    );
}

#[test]
fn alldvrm_returns_quotient_and_remainder_for_each_sign_combination() {
    let cases = [
        ((-100, 7), (-14, -2)),
        ((100, -7), (-14, 2)),
        ((-100, -7), (14, -2)),
        ((100, 7), (14, 2)),
    ];
    for ((dividend, divisor), expected) in cases {
        assert_eq!(
            alldvrm(dividend, divisor),
            Ok(expected),
            "_alldvrm({dividend}, {divisor}) should return {expected:?}"
        );
    }
}

#[test]
fn alldvrm_by_zero_is_error() {
    assert_eq!(
        alldvrm(1, 0),
        Err(LargeIntError::DivideByZero),
        "_alldvrm(1, 0) should fail with DivideByZero"
    );
}

#[test]
fn aulldvrm_returns_quotient_and_remainder() {
    assert_eq!(
        aulldvrm(100, 7),
        Ok((14, 2)),
        "_aulldvrm(100, 7) should return (14, 2)"
    );
}

#[test]
fn aulldvrm_by_zero_is_error() {
    assert_eq!(
        aulldvrm(1, 0),
        Err(LargeIntError::DivideByZero),
        "_aulldvrm(1, 0) should fail with DivideByZero"
    );
}

#[test]
fn allmul_multiplies_small_operands() {
    assert_eq!(allmul(3, 4), 12, "_allmul(3, 4) should return 12");
}

#[test]
fn allmul_multiplies_high_word_operand() {
    assert_eq!(
        allmul(0x3_0000_0001, 4),
        0xc_0000_0004,
        "_allmul(0x300000001, 4) should return 0xc00000004"
    );
}

#[test]
fn allmul_wraps_on_overflow() {
    assert_eq!(
        allmul(i64::MAX, 2),
        -2,
        "_allmul(i64::MAX, 2) should wrap to -2"
    );
}

#[test]
fn regs_allshl_shifts_low_counts() {
    assert_eq!(
        regs_allshl(0x0123_4567_89ab_cdef, 12),
        0x3456_789a_bcde_f000,
        "__regs__allshl(0x0123456789abcdef, 12) should return 0x3456789abcdef000"
    );
}

#[test]
fn regs_allshl_shifts_past_half_width() {
    assert_eq!(
        regs_allshl(0x0123_4567_89ab_cdef, 44),
        0xbcde_f000_0000_0000_u64.cast_signed(),
        "__regs__allshl(0x0123456789abcdef, 44) should return 0xbcdef00000000000"
    );
}

#[test]
fn regs_allshl_counts_of_64_or_more_give_zero() {
    assert_eq!(
        regs_allshl(0x0123_4567_89ab_cdef, 88),
        0,
        "__regs__allshl(0x0123456789abcdef, 88) should return 0"
    );
    assert_eq!(
        regs_allshl(0x0123_4567_89ab_cdef, 0x88),
        0,
        "__regs__allshl(0x0123456789abcdef, 0x88) should return 0"
    );
}

#[test]
fn regs_allshl_count_is_taken_as_a_byte() {
    // Wine passes 0x108 as a 32-bit count. The helper's `unsigned char` count
    // reads it as 0x08.
    assert_eq!(
        regs_allshl(0x0123_4567_89ab_cdef, 0x08),
        0x2345_6789_abcd_ef00,
        "__regs__allshl with count 0x108 (read as the byte 0x08) should return 0x23456789abcdef00"
    );
}

#[test]
fn regs_allshl_zero_count_keeps_value() {
    assert_eq!(
        regs_allshl(0x0123_4567_89ab_cdef, 0),
        0x0123_4567_89ab_cdef,
        "__regs__allshl with count 0 should leave the value unchanged"
    );
}

#[test]
fn regs_allshr_shifts_positive_values() {
    assert_eq!(
        regs_allshr(0x0123_4567_89ab_cdef, 12),
        0x1234_5678_9abc,
        "__regs__allshr(0x0123456789abcdef, 12) should return 0x0123456789abc"
    );
    assert_eq!(
        regs_allshr(0x0123_4567_89ab_cdef, 44),
        0x01234,
        "__regs__allshr(0x0123456789abcdef, 44) should return 0x01234"
    );
}

#[test]
fn regs_allshr_counts_of_64_or_more_give_zero_for_positive_values() {
    assert_eq!(
        regs_allshr(0x0123_4567_89ab_cdef, 88),
        0,
        "__regs__allshr(0x0123456789abcdef, 88) should return 0"
    );
}

#[test]
fn regs_allshr_sign_extends_negative_values() {
    assert_eq!(
        regs_allshr(0x8123_4567_89ab_cdef_u64.cast_signed(), 12),
        0xfff8_1234_5678_9abc_u64.cast_signed(),
        "__regs__allshr(0x8123456789abcdef, 12) should sign-extend to 0xfff8123456789abc"
    );
    assert_eq!(
        regs_allshr(0x8123_4567_89ab_cdef_u64.cast_signed(), 44),
        0xffff_ffff_fff8_1234_u64.cast_signed(),
        "__regs__allshr(0x8123456789abcdef, 44) should sign-extend to 0xfffffffffff81234"
    );
}

#[test]
fn regs_allshr_counts_of_64_or_more_fill_with_sign_bit() {
    assert_eq!(
        regs_allshr(0x8123_4567_89ab_cdef_u64.cast_signed(), 88),
        -1,
        "__regs__allshr(0x8123456789abcdef, 88) should fill with the sign bit and return -1"
    );
}

#[test]
fn regs_allshr_count_is_taken_as_a_byte() {
    assert_eq!(
        regs_allshr(0x8123_4567_89ab_cdef_u64.cast_signed(), 0x08),
        0xff81_2345_6789_abcd_u64.cast_signed(),
        "__regs__allshr with count 0x108 (read as the byte 0x08) should return 0xff8123456789abcd"
    );
}

#[test]
fn regs_allshr_zero_count_keeps_value() {
    assert_eq!(
        regs_allshr(-5, 0),
        -5,
        "__regs__allshr(-5, 0) should leave the value unchanged"
    );
}

#[test]
fn regs_aullshr_shifts_values_logically() {
    assert_eq!(
        regs_aullshr(0x8123_4567_89ab_cdef, 12),
        0x0008_1234_5678_9abc,
        "__regs__aullshr(0x8123456789abcdef, 12) should return 0x8123456789abc"
    );
    assert_eq!(
        regs_aullshr(0x8123_4567_89ab_cdef, 44),
        0x81234,
        "__regs__aullshr(0x8123456789abcdef, 44) should return 0x81234"
    );
}

#[test]
fn regs_aullshr_counts_of_64_or_more_give_zero() {
    assert_eq!(
        regs_aullshr(0x8123_4567_89ab_cdef, 88),
        0,
        "__regs__aullshr(0x8123456789abcdef, 88) should return 0"
    );
}

#[test]
fn regs_aullshr_count_is_taken_as_a_byte() {
    assert_eq!(
        regs_aullshr(0x8123_4567_89ab_cdef, 0x08),
        0x0081_2345_6789_abcd,
        "__regs__aullshr with count 0x108 (read as the byte 0x08) should return 0x008123456789abcd"
    );
}

#[test]
fn regs_aullshr_zero_count_keeps_value() {
    assert_eq!(
        regs_aullshr(0x8123_4567_89ab_cdef, 0),
        0x8123_4567_89ab_cdef,
        "__regs__aullshr with count 0 should leave the value unchanged"
    );
}

/// Two-word dividend and divisor, quotient and remainder. Each case reaches one
/// branch of Wine's `udivmod`.
#[test]
fn aulldvrm_power_of_two_divisor_shifts_and_masks() {
    assert_eq!(
        aulldvrm(0xdead_beef_cafe_babe, 0x1000),
        Ok((0xd_eadb_eefc_afeb, 0xabe)),
        "_aulldvrm(0xdeadbeefcafebabe, 0x1000) should shift and mask for a power-of-two divisor"
    );
}

#[test]
fn aulldvrm_power_of_two_divisor_with_high_bit() {
    assert_eq!(
        aulldvrm(u64::MAX, 1 << 63),
        Ok((1, (1 << 63) - 1)),
        "_aulldvrm(u64::MAX, 2^63) should return (1, 2^63 - 1)"
    );
}

#[test]
fn aulldvrm_divisor_one_returns_dividend() {
    assert_eq!(
        aulldvrm(u64::MAX, 1),
        Ok((u64::MAX, 0)),
        "_aulldvrm(u64::MAX, 1) should return (u64::MAX, 0)"
    );
}

#[test]
fn aulldvrm_power_of_two_high_word_divisor() {
    assert_eq!(
        aulldvrm(u64::MAX, 1 << 40),
        Ok((0xff_ffff, 0xff_ffff_ffff)),
        "_aulldvrm(u64::MAX, 2^40) should return (0xFFFFFF, 0xFFFFFFFFFF)"
    );
}

#[test]
fn aulldvrm_small_dividend_high_divisor_gives_zero_quotient() {
    assert_eq!(
        aulldvrm(0x1234, 0x1_0000_0003),
        Ok((0, 0x1234)),
        "_aulldvrm(0x1234, 0x100000003) should return (0, 0x1234)"
    );
}

#[test]
fn aulldvrm_both_low_words_zero_divides_high_words() {
    assert_eq!(
        aulldvrm(5 << 32, 3 << 32),
        Ok((1, 2 << 32)),
        "_aulldvrm(5 << 32, 3 << 32) should return (1, 2 << 32)"
    );
}

#[test]
fn aulldvrm_high_divisor_with_low_zero_gives_zero_quotient() {
    assert_eq!(
        aulldvrm(0x1_0000_0001, 3 << 32),
        Ok((0, 0x1_0000_0001)),
        "_aulldvrm(0x100000001, 3 << 32) should return (0, dividend)"
    );
}

#[test]
fn aulldvrm_high_divisor_with_low_zero_uses_shift_division() {
    assert_eq!(
        aulldvrm(0x8000_0000_0001, 3 << 32),
        Ok((0x2aaa, 0x2_0000_0001)),
        "_aulldvrm(0x800000000001, 3 << 32) should return (0x2AAA, 0x200000001)"
    );
}

#[test]
fn aulldvrm_high_divisor_shift_two() {
    assert_eq!(
        aulldvrm(0x1_0000_0000, 0x8000_0001),
        Ok((1, 0x7fff_ffff)),
        "_aulldvrm(0x100000000, 0x80000001) should return (1, 0x7fffffff)"
    );
}

#[test]
fn aulldvrm_low_divisor_shift_thirty_two() {
    assert_eq!(
        aulldvrm(0x2_0000_0005, 7),
        Ok((1_227_133_513, 6)),
        "_aulldvrm(0x200000005, 7) should return (1227133513, 6)"
    );
}

#[test]
fn aulldvrm_low_divisor_shift_thirty_three() {
    assert_eq!(
        aulldvrm(u64::MAX, 0xffff_ffff),
        Ok((0x1_0000_0001, 0)),
        "_aulldvrm(u64::MAX, 0xFFFFFFFF) should return (0x100000001, 0)"
    );
}

#[test]
fn aulldvrm_low_divisor_shift_sixty_two() {
    assert_eq!(
        aulldvrm(u64::MAX, 7),
        Ok((2_635_249_153_387_078_802, 1)),
        "_aulldvrm(u64::MAX, 7) should return (2635249153387078802, 1)"
    );
}

#[test]
fn aulldvrm_low_divisor_shift_sixty_three() {
    assert_eq!(
        aulldvrm(u64::MAX, 3),
        Ok((0x5555_5555_5555_5555, 0)),
        "_aulldvrm(u64::MAX, 3) should return (0x5555555555555555, 0)"
    );
}

#[test]
fn aulldvrm_general_divisor_with_negative_shift_gives_zero_quotient() {
    assert_eq!(
        aulldvrm(0x1_0000_0001, 0x8000_0000_0001),
        Ok((0, 0x1_0000_0001)),
        "_aulldvrm(0x100000001, 0x800000000001) should return (0, dividend)"
    );
}

#[test]
fn aulldvrm_general_divisor_with_shift_thirty_two() {
    assert_eq!(
        aulldvrm(u64::MAX, 0x1_0000_0001),
        Ok((0xffff_ffff, 0)),
        "_aulldvrm(u64::MAX, 0x100000001) should return (0xFFFFFFFF, 0)"
    );
}

#[test]
fn aulldvrm_general_divisor_with_shift_one_and_high_bit() {
    assert_eq!(
        aulldvrm(u64::MAX, 0x8000_0001_0000_0001),
        Ok((1, 0x7fff_fffe_ffff_fffe)),
        "_aulldvrm(u64::MAX, 0x8000000100000001) should return (1, 0x7ffffffeffffffffe)"
    );
}

#[test]
fn aulldvrm_dividend_below_high_divisor_gives_zero_quotient() {
    assert_eq!(
        aulldvrm(0x8000_0000_0000_0000, u64::MAX),
        Ok((0, 0x8000_0000_0000_0000)),
        "_aulldvrm(2^63, u64::MAX) should return (0, 2^63)"
    );
}

/// Deterministic xorshift64 generator, so failures reproduce exactly.
fn next_random(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

/// Random value with a random bit length, so both small and large operands
/// occur.
fn random_operand(state: &mut u64) -> u64 {
    let value = next_random(state);
    let shift = next_random(state).to_le_bytes()[0] % 64;
    value >> shift
}

#[test]
fn aulldiv_matches_native_division_for_random_operands() {
    let mut state = RANDOM_SEED;
    for case in 0..RANDOM_CASES {
        let dividend = random_operand(&mut state);
        let divisor = random_operand(&mut state).max(1);
        assert_eq!(
            aulldiv(dividend, divisor),
            Ok(dividend / divisor),
            "case {case}: _aulldiv({dividend:#x}, {divisor:#x}) should equal the native quotient"
        );
    }
}

#[test]
fn aullrem_matches_native_remainder_for_random_operands() {
    let mut state = RANDOM_SEED;
    for case in 0..RANDOM_CASES {
        let dividend = random_operand(&mut state);
        let divisor = random_operand(&mut state).max(1);
        assert_eq!(
            aullrem(dividend, divisor),
            Ok(dividend % divisor),
            "case {case}: _aullrem({dividend:#x}, {divisor:#x}) should equal the native remainder"
        );
    }
}

#[test]
fn aulldvrm_matches_native_division_for_divisors_with_high_bit() {
    let mut state = RANDOM_SEED;
    for case in 0..RANDOM_CASES {
        let dividend = random_operand(&mut state);
        let divisor = random_operand(&mut state) | (1 << 63);
        assert_eq!(
            aulldvrm(dividend, divisor),
            Ok((dividend / divisor, dividend % divisor)),
            "case {case}: _aulldvrm({dividend:#x}, {divisor:#x}) should equal the native quotient and remainder"
        );
    }
}

#[test]
fn alldvrm_matches_wrapping_division_for_random_operands() {
    let mut state = RANDOM_SEED;
    for case in 0..RANDOM_CASES {
        let dividend = random_operand(&mut state).cast_signed();
        let random_divisor = random_operand(&mut state).cast_signed();
        let divisor = if random_divisor == 0 {
            1
        } else {
            random_divisor
        };
        assert_eq!(
            alldvrm(dividend, divisor),
            Ok((
                dividend.wrapping_div(divisor),
                dividend.wrapping_rem(divisor)
            )),
            "case {case}: _alldvrm({dividend}, {divisor}) should equal the signed quotient and remainder"
        );
    }
}
