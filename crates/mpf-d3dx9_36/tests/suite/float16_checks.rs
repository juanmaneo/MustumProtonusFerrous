//! `D3DXFloat32To16Array` and `D3DXFloat16To32Array` cases of Wine's `test_D3DXFloat_Array` in
//! `dlls/d3dx9_36/tests/math.c`, with the same inputs and expectations. The inputs are bit patterns,
//! as in Wine, because INF and NaN are not reliable as literals.
//!
//! The encoding check accepts either of Wine's two platform results. They differ for INF and NaN
//! (`0x7c00` or `0x7fff` for INF, `0x7fff` or `0xffff` for NaN); this port returns `0x7fff` and
//! `0xffff` for them, which is always one of the accepted values.

use mpf_d3dx9_36::{float16_to_32_array, float32_to_16_array};

/// `(single input bits, half version 1, half version 2, single output version 1 bits, single
/// output version 2 bits)`. Each half version decodes to the single output of the same number.
const WINE_TABLE: [(u32, u16, u16, u32, u32); 27] = [
    (0x479c4000, 0x7c00, 0x7ce2, 0x47800000, 0x479c4000),
    (0x477fdf00, 0x7bff, 0x7bff, 0x477fe000, 0x477fe000),
    (0x477fe000, 0x7bff, 0x7bff, 0x477fe000, 0x477fe000),
    (0x477ff000, 0x7bff, 0x7c00, 0x477fe000, 0x47800000),
    (0x477ff100, 0x7c00, 0x7c00, 0x47800000, 0x47800000),
    (0x477ffe00, 0x7c00, 0x7c00, 0x47800000, 0x47800000),
    (0x477fff00, 0x7c00, 0x7c00, 0x47800000, 0x47800000),
    (0x47800000, 0x7c00, 0x7c00, 0x47800000, 0x47800000),
    (0xc79c4000, 0xfc00, 0xfce2, 0xc7800000, 0xc79c4000),
    (0xc77fdf00, 0xfbff, 0xfbff, 0xc77fe000, 0xc77fe000),
    (0xc77fe000, 0xfbff, 0xfbff, 0xc77fe000, 0xc77fe000),
    (0xc77ff000, 0xfbff, 0xfc00, 0xc77fe000, 0xc7800000),
    (0xc77ff100, 0xfc00, 0xfc00, 0xc7800000, 0xc7800000),
    (0xc77ffe00, 0xfc00, 0xfc00, 0xc7800000, 0xc7800000),
    (0xc77fff00, 0xfc00, 0xfc00, 0xc7800000, 0xc7800000),
    (0xc7800000, 0xfc00, 0xfc00, 0xc7800000, 0xc7800000),
    (0x7f800000, 0x7c00, 0x7fff, 0x47800000, 0x47ffe000),
    (0xff800000, 0xffff, 0xffff, 0xc7ffe000, 0xc7ffe000),
    (0x7fc00000, 0x7fff, 0xffff, 0x47ffe000, 0xc7ffe000),
    (0xffc00000, 0xffff, 0xffff, 0xc7ffe000, 0xc7ffe000),
    (0x00000000, 0x0000, 0x0000, 0x00000000, 0x00000000),
    (0x80000000, 0x8000, 0x8000, 0x80000000, 0x80000000),
    (0x330007ff, 0x0000, 0x0000, 0x00000000, 0x00000000),
    (0xb30007ff, 0x8000, 0x8000, 0x80000000, 0x80000000),
    (0x33000800, 0x0001, 0x0000, 0x33800000, 0x00000000),
    (0xb3000800, 0x8001, 0x8000, 0xb3800000, 0x80000000),
    (0x33c00000, 0x0002, 0x0001, 0x34000000, 0x33800000),
];

fn encode(bits: u32) -> u16 {
    let mut out = [0u16];
    float32_to_16_array(&mut out, &[f32::from_bits(bits)]);
    out[0]
}

fn decode(bits: u16) -> u32 {
    let mut out = [0.0f32];
    float16_to_32_array(&mut out, &[bits]);
    out[0].to_bits()
}

#[test]
fn wine_float32_to_16_array_matches_a_platform_version() {
    for (single_in, half_ver1, half_ver2, _, _) in WINE_TABLE {
        let half = encode(single_in);
        assert!(
            half == half_ver1 || half == half_ver2,
            "encoding {single_in:#010x}: expected {half_ver1:#06x} or {half_ver2:#06x}, got {half:#06x}"
        );
    }
}

#[test]
fn wine_float16_to_32_array_decodes_both_platform_versions() {
    for (_, half_ver1, half_ver2, single_out_ver1, single_out_ver2) in WINE_TABLE {
        assert_eq!(
            decode(half_ver1),
            single_out_ver1,
            "decoding {half_ver1:#06x} should give {single_out_ver1:#010x}"
        );
        assert_eq!(
            decode(half_ver2),
            single_out_ver2,
            "decoding {half_ver2:#06x} should give {single_out_ver2:#010x}"
        );
    }
}

#[test]
fn encoding_overflow_returns_the_wine_overflow_pattern() {
    // Wine returns 0x7fff for any value past the half range, including the infinities; it is
    // a NaN pattern in IEEE half, kept as Wine's result.
    let mut out = [0u16; 4];
    float32_to_16_array(&mut out, &[1.0e6, -1.0e6, f32::MAX, -f32::MAX]);
    assert_eq!(out, [0x7fff, 0xffff, 0x7fff, 0xffff]);
}

#[test]
fn encoding_below_the_subnormal_range_gives_signed_zero() {
    let mut out = [0u16; 2];
    float32_to_16_array(&mut out, &[1.0e-9, -1.0e-9]);
    assert_eq!(out, [0x0000, 0x8000]);
}

#[test]
fn encoding_smallest_subnormal_is_one_ulp_of_half() {
    // 2^-24 is the bit pattern 0x33800000, the smallest positive half subnormal.
    assert_eq!(encode(0x33800000), 0x0001);
}

#[test]
fn encoding_rounds_ties_to_even() {
    let mut out = [0u16; 4];
    float32_to_16_array(&mut out, &[1024.25, 1024.5, 1025.5, 1025.75]);
    assert_eq!(out, [0x6400, 0x6400, 0x6402, 0x6402]);
}

#[test]
fn encoding_writes_only_the_input_length() {
    let mut out = [0xaaaa_u16; 3];
    float32_to_16_array(&mut out, &[1.0]);
    assert_eq!(out, [0x3c00, 0xaaaa, 0xaaaa]);
}

#[test]
fn decoding_writes_only_the_input_length() {
    let mut out = [0.5f32; 3];
    float16_to_32_array(&mut out, &[0x3c00]);
    assert_eq!(out, [1.0, 0.5, 0.5]);
}

#[test]
fn empty_input_converts_nothing() {
    float32_to_16_array(&mut [], &[]);
    float16_to_32_array(&mut [], &[]);
}

#[test]
#[should_panic(expected = "output buffer too short")]
fn encoding_rejects_a_short_output_buffer() {
    float32_to_16_array(&mut [0u16], &[1.0, 2.0]);
}

#[test]
#[should_panic(expected = "output buffer too short")]
fn decoding_rejects_a_short_output_buffer() {
    float16_to_32_array(&mut [0.0f32], &[0x3c00, 0x3c00]);
}
