//! The `test_vcomp_atomic_*` rows of Wine's `dlls/vcomp/tests/vcomp.c`, applied to the value
//! cores in `mpf_vcomp::atomic`.

use mpf_vcomp::atomic::*;

#[test]
fn i1_arithmetic_and_bitwise_rows() {
    assert_eq!(add_i1(0x11, 0x77), -0x78);
    assert_eq!(and_i1(0x11, 0x77), 0x11);
    assert_eq!(div_i1(0x77, 0x11), Ok(7));
    assert_eq!(div_i1(0x77, -0x11), Ok(-7));
    assert_eq!(mul_i1(0x11, 0x77), -0x19);
    assert_eq!(mul_i1(0x11, -0x77), 0x19);
    assert_eq!(or_i1(0x11, 0x77), 0x77);
    assert_eq!(sub_i1(0x11, 0x77), -0x66);
    assert_eq!(xor_i1(0x11, 0x77), 0x66);
}

#[test]
fn i1_shift_rows_mask_the_count_to_five_bits() {
    assert_eq!(shl_i1(0x11, 3), -0x78);
    assert_eq!(shl_i1(-0x11, 3), 0x78);
    assert_eq!(shr_i1(0x11, 3), 2);
    assert_eq!(shr_i1(-0x11, 3), -3);
    assert_eq!(shl_i1(0x11, 11), 0);
    assert_eq!(shl_i1(0x11, 19), 0);
    assert_eq!(shl_i1(0x11, 35), -0x78);
    assert_eq!(shr_i1(0x11, 11), 0);
    assert_eq!(shr_i1(0x11, 35), 2);
}

#[test]
fn unsigned_one_byte_rows() {
    assert_eq!(div_ui1(0x77, 0x11), Ok(7));
    assert_eq!(div_ui1(0x77, 0xef), Ok(0));
    assert_eq!(shr_ui1(0x11, 3), 2);
    assert_eq!(shr_ui1(0xef, 3), 0x1d);
    assert_eq!(shr_ui1(0x11, 11), 0);
    assert_eq!(shr_ui1(0x11, 35), 2);
}

#[test]
fn i2_rows() {
    assert_eq!(add_i2(0x1122, 0x7766), -0x7778);
    assert_eq!(and_i2(0x1122, 0x7766), 0x1122);
    assert_eq!(div_i2(0x7766, 0x1122), Ok(6));
    assert_eq!(div_i2(0x7766, -0x1122), Ok(-6));
    assert_eq!(mul_i2(0x1122, 0x7766), -0x5e74);
    assert_eq!(or_i2(0x1122, 0x7766), 0x7766);
    assert_eq!(sub_i2(0x1122, 0x7766), -0x6644);
    assert_eq!(xor_i2(0x1122, 0x7766), 0x6644);
}

#[test]
fn i4_rows() {
    assert_eq!(add_i4(0x11223344, 0x77665544), -0x77777778);
    assert_eq!(and_i4(0x11223344, 0x77665544), 0x11221144);
    assert_eq!(div_i4(0x77665544, 0x11223344), Ok(6));
    assert_eq!(div_i4(0x77665544, -0x11223344), Ok(-6));
    assert_eq!(mul_i4(0x11223344, 0x77665544), -0xecccdf0);
    assert_eq!(mul_i4(0x11223344, -0x77665544), 0xecccdf0);
    assert_eq!(or_i4(0x11223344, 0x77665544), 0x77667744);
    assert_eq!(sub_i4(0x11223344, 0x77665544), -0x66442200);
    assert_eq!(xor_i4(0x11223344, 0x77665544), 0x66446600);
}

#[test]
fn i4_shift_rows() {
    assert_eq!(shl_i4(0x11223344, 3), -0x76ee65e0);
    assert_eq!(shl_i4(-0x11223344, 3), 0x76ee65e0);
    assert_eq!(shr_i4(0x11223344, 3), 0x2244668);
    assert_eq!(shr_i4(-0x11223344, 3), -0x2244669);
    assert_eq!(shl_i4(0x11223344, 35), -0x76ee65e0);
    assert_eq!(shr_i4(0x11223344, 35), 0x2244668);
}

#[test]
fn i8_rows() {
    assert_eq!(
        add_i8(0x1122334455667788, 0x7766554433221100),
        -0x7777_7777_7777_7778
    );
    assert_eq!(
        and_i8(0x1122334455667788, 0x7766554433221100),
        0x1122_1144_1122_1100
    );
    assert_eq!(div_i8(0x7766554455667788, 0x1122334433221100), Ok(6));
    assert_eq!(div_i8(0x7766554455667788, -0x1122334433221100), Ok(-6));
    assert_eq!(
        mul_i8(0x1122334455667788, 0x7766554433221100),
        0x3e96_3337_c600_0800
    );
    assert_eq!(
        mul_i8(0x1122334455667788, -0x7766554433221100),
        -0x3e96_3337_c600_0800
    );
    assert_eq!(
        or_i8(0x1122334455667788, 0x7766554433221100),
        0x7766_7744_7766_7788
    );
    assert_eq!(
        sub_i8(0x1122334455667788, 0x7766554433221100),
        -0x6644_21ff_ddbb_9978
    );
    assert_eq!(
        xor_i8(0x1122334455667788, 0x7766554433221100),
        0x6644_6600_6644_6688
    );
}

#[test]
fn i8_shift_rows_mask_the_count_to_six_bits() {
    let v = 0x1122334455667788;
    assert_eq!(shl_i8(v, 3), -0x76ee_65dd_54cc_43c0);
    assert_eq!(shl_i8(v, 60), i64::MIN);
    assert_eq!(shr_i8(v, 3), 0x0224_4668_8aac_cef1);
    assert_eq!(shr_i8(v, 60), 1);
    assert_eq!(shl_i8(v, 64), v);
    assert_eq!(shl_i8(v, 67), shl_i8(v, 3));
    assert_eq!(shr_i8(v, 64), v);
    assert_eq!(shr_i8(v, 67), shr_i8(v, 3));
}

#[test]
fn unsigned_eight_byte_rows() {
    assert_eq!(div_ui8(0x7766554455667788, 0x1122334433221100), Ok(6));
    assert_eq!(div_ui8(0x7766554455667788, 0xeeddccbbaa998878), Ok(0));
}

#[test]
fn division_by_zero_traps_as_an_error() {
    assert_eq!(div_i1(1, 0), Err(AtomicError::DivideByZero));
    assert_eq!(div_i2(1, 0), Err(AtomicError::DivideByZero));
    assert_eq!(div_i4(1, 0), Err(AtomicError::DivideByZero));
    assert_eq!(div_i8(1, 0), Err(AtomicError::DivideByZero));
    assert_eq!(div_ui1(1, 0), Err(AtomicError::DivideByZero));
    assert_eq!(div_ui2(1, 0), Err(AtomicError::DivideByZero));
    assert_eq!(div_ui4(1, 0), Err(AtomicError::DivideByZero));
    assert_eq!(div_ui8(1, 0), Err(AtomicError::DivideByZero));
}

#[test]
fn min_divided_by_minus_one_overflows_for_wide_signed_operands() {
    assert_eq!(div_i4(i32::MIN, -1), Err(AtomicError::DivideOverflow));
    assert_eq!(div_i8(i64::MIN, -1), Err(AtomicError::DivideOverflow));
}

#[test]
fn narrow_signed_division_wraps_as_int_promotion_does() {
    assert_eq!(div_i1(i8::MIN, -1), Ok(i8::MIN));
    assert_eq!(div_i2(i16::MIN, -1), Ok(i16::MIN));
}

#[test]
fn float_rows_use_the_plain_operators() {
    assert_eq!(add_r4(42.0, 17.0), 59.0);
    assert_eq!(sub_r4(42.0, 17.0), 25.0);
    assert_eq!(mul_r4(42.0, 17.0), 714.0);
    assert!((div_r4(42.0, 17.0) - 2.470_588).abs() < 0.001);
    assert_eq!(add_r8(42.0, 17.0), 59.0);
    assert_eq!(sub_r8(42.0, 17.0), 25.0);
    assert_eq!(mul_r8(42.0, 17.0), 714.0);
    assert!((div_r8(42.0, 17.0) - 2.470_588).abs() < 0.001);
}

#[test]
fn float_division_by_zero_gives_an_infinity_and_does_not_trap() {
    assert!(div_r4(1.0, 0.0).is_infinite());
    assert!(div_r8(1.0, 0.0).is_infinite());
}
