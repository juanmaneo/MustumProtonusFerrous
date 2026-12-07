//! The `test_vcomp_reduction*` rows of Wine's `dlls/vcomp/tests/vcomp.c`, applied to
//! `mpf_vcomp::reduction`.

use mpf_vcomp::reduction::{combine_f32, combine_f64, combine_i32};

const ADD: u32 = 0x100;
const MUL: u32 = 0x200;
const AND: u32 = 0x300;
const OR: u32 = 0x400;
const XOR: u32 = 0x500;
const BOOL_AND: u32 = 0x600;
const BOOL_OR: u32 = 0x700;

#[test]
fn i4_operator_rows() {
    let (a, b) = (0x11223344, 0x77665544);
    assert_eq!(combine_i32(ADD, a, b), -0x77777778);
    assert_eq!(combine_i32(MUL, a, b), -0xecccdf0);
    assert_eq!(combine_i32(AND, a, b), 0x11221144);
    assert_eq!(combine_i32(OR, a, b), 0x77667744);
    assert_eq!(combine_i32(XOR, a, b), 0x66446600);
}

#[test]
fn i4_bool_and_rows() {
    let rows = [
        (0, 0, 0),
        (0, 2, 0),
        (1, 0, 0),
        (1, 2, 1),
        (2, 0, 0),
        (2, 2, 1),
    ];
    for (old, val, want) in rows {
        assert_eq!(combine_i32(BOOL_AND, old, val), want, "old {old} val {val}");
    }
}

#[test]
fn i4_bool_or_rows() {
    let rows = [
        (0, 0, 0),
        (0, 2, 1),
        (1, 0, 1),
        (1, 2, 1),
        (2, 0, 2),
        (2, 2, 2),
    ];
    for (old, val, want) in rows {
        assert_eq!(combine_i32(BOOL_OR, old, val), want, "old {old} val {val}");
    }
}

#[test]
fn i4_flags_past_the_table_use_the_last_slot() {
    for flags in [0x800, 0x900, 0xa00, 0xb00, 0xc00, 0xd00, 0xe00, 0xf00] {
        assert_eq!(combine_i32(flags, 0, 2), 1, "flags {flags:#x}");
    }
}

#[test]
fn float_bool_and_rows() {
    let rows = [
        (-0.0, 1.0, 0.0),
        (0.0, 0.0, 0.0),
        (0.0, 2.0, 0.0),
        (1.0, -0.0, 0.0),
        (1.0, 0.0, 0.0),
        (1.0, 1e-5, 1.0),
        (1.0, 2.0, 1.0),
        (2.0, 0.0, 0.0),
        (2.0, 2.0, 1.0),
    ];
    for (old, val, want) in rows {
        assert_eq!(combine_f32(BOOL_AND, old, val), want, "old {old} val {val}");
        assert_eq!(
            combine_f64(BOOL_AND, f64::from(old), f64::from(val)),
            f64::from(want),
            "old {old} val {val}"
        );
    }
}

#[test]
fn float_bool_or_rows() {
    let rows = [
        (-0.0, 0.0, 0.0),
        (0.0, -0.0, 0.0),
        (0.0, 0.0, 0.0),
        (0.0, 1e-5, 1.0),
        (0.0, 2.0, 1.0),
        (1.0, 0.0, 1.0),
        (1.0, 2.0, 1.0),
        (2.0, 0.0, 2.0),
        (2.0, 2.0, 2.0),
    ];
    for (old, val, want) in rows {
        assert_eq!(combine_f32(BOOL_OR, old, val), want, "old {old} val {val}");
        assert_eq!(
            combine_f64(BOOL_OR, f64::from(old), f64::from(val)),
            f64::from(want),
            "old {old} val {val}"
        );
    }
}

#[test]
fn float_table_selects_bool_or_for_the_bitwise_slots() {
    for flags in [OR, XOR, AND, 0x800, 0xf00] {
        assert_eq!(combine_f32(flags, 0.0, 2.0), 1.0, "flags {flags:#x}");
        assert_eq!(combine_f64(flags, 0.0, 2.0), 1.0, "flags {flags:#x}");
    }
}

#[test]
fn float_arithmetic_rows() {
    assert_eq!(combine_f32(ADD, 42.0, 17.0), 59.0);
    assert_eq!(combine_f32(MUL, 42.0, 17.0), 714.0);
    assert_eq!(combine_f64(ADD, 42.0, 17.0), 59.0);
    assert_eq!(combine_f64(MUL, 42.0, 17.0), 714.0);
}
