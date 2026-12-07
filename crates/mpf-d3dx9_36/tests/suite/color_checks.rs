//! `D3DXColorTest` and `D3DXFresnelTest` of Wine's `dlls/d3dx9_36/tests/math.c`, with the same
//! inputs, expectations and ULP tolerances. The DWORD conversion rows follow the
//! `d3dx9math.inl` C++ operators and are not part of those tests.

use crate::common::ulps_apart;
use mpf_d3dx9_36::*;

fn expect_color(expected: [f32; 4], got: Color, ulps: u32) {
    let channels = [got.r, got.g, got.b, got.a];
    for (e, g) in expected.into_iter().zip(channels) {
        assert!(
            ulps_apart(e, g) <= ulps,
            "expected {expected:?}, got {channels:?} (more than {ulps} ulps)"
        );
    }
}

fn color(r: f32, g: f32, b: f32, a: f32) -> Color {
    Color { r, g, b, a }
}

const COLOR: Color = Color {
    r: 0.2,
    g: 0.75,
    b: 0.41,
    a: 0.93,
};
const COLOR1: Color = Color {
    r: 0.6,
    g: 0.55,
    b: 0.23,
    a: 0.82,
};
const COLOR2: Color = Color {
    r: 0.3,
    g: 0.5,
    b: 0.76,
    a: 0.11,
};
const SCALE: f32 = 0.3;

#[test]
fn color_add() {
    expect_color([0.9, 1.05, 0.99, 0.93], COLOR1 + COLOR2, 1);
}

#[test]
fn color_adjust_contrast() {
    expect_color([0.41, 0.575, 0.473, 0.93], COLOR.adjust_contrast(SCALE), 0);
}

#[test]
fn color_adjust_saturation() {
    expect_color(
        [0.486028, 0.651028, 0.549028, 0.93],
        COLOR.adjust_saturation(SCALE),
        16,
    );
}

#[test]
fn color_lerp() {
    expect_color([0.32, 0.69, 0.356, 0.897], COLOR.lerp(COLOR1, SCALE), 0);
}

#[test]
fn color_modulate() {
    expect_color([0.18, 0.275, 0.1748, 0.0902], COLOR1.modulate(COLOR2), 0);
}

#[test]
fn color_negative() {
    expect_color([0.8, 0.25, 0.59, 0.93], COLOR.negative(), 1);
}

#[test]
fn color_negative_above_one_is_not_clamped() {
    let out = color(0.2, 1.75, 0.41, 0.93).negative();
    expect_color([0.8, -0.75, 0.59, 0.93], out, 1);
}

#[test]
fn color_negative_below_zero_is_not_clamped() {
    let out = color(0.2, -0.75, 0.41, 0.93).negative();
    expect_color([0.8, 1.75, 0.59, 0.93], out, 1);
}

#[test]
fn color_scale() {
    expect_color([0.06, 0.225, 0.123, 0.279], COLOR.scale(SCALE), 1);
}

#[test]
fn color_subtract() {
    expect_color([-0.1, 0.25, -0.35, 0.82], COLOR.subtract(COLOR2), 1);
}

#[test]
fn fresnel_term_matches_wine() {
    let fresnel = fresnel_term(0.5, 1.5);
    assert!(
        ulps_apart(fresnel, 8.918_671_28e-2) <= 1,
        "got unexpected Fresnel term {fresnel:e}"
    );
}

#[test]
fn ulps_apart_crosses_zero() {
    assert_eq!(ulps_apart(0.0, -0.0), 0);
    assert_eq!(ulps_apart(f32::from_bits(1), -f32::from_bits(1)), 2);
}

#[test]
fn from_argb_unpacks_channels() {
    let out = Color::from_argb(0x80ff_3300);
    let f = 1.0f32 / 255.0;
    assert_eq!(out, color(f * 255.0, f * 51.0, 0.0, f * 128.0));
}

#[test]
fn to_argb_saturates_and_rounds() {
    assert_eq!(color(1.5, -0.25, 0.5, 1.0).to_argb(), 0xffff_0080);
    assert_eq!(color(0.0, 1.0, 0.2, 0.0).to_argb(), 0x0000_ff33);
}

#[test]
fn argb_roundtrip_keeps_every_byte() {
    for value in [0x0000_0000, 0xffff_ffff, 0x1234_5678, 0x80ff_3300] {
        assert_eq!(Color::from_argb(value).to_argb(), value);
    }
}
