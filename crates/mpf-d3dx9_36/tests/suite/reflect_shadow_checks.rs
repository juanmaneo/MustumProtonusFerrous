//! `D3DXMatrixReflect` and `D3DXMatrixShadow` cases of Wine's `D3DXMatrixTest` in
//! `dlls/d3dx9_36/tests/math.c`, with the same inputs, expectations and ULP tolerances.

use crate::common::{c_double_to_float, expect_matrix, set_matrix};
use mpf_d3dx9_36::*;

const PLANE: Plane = Plane {
    a: -3.0,
    b: -1.0,
    c: 4.0,
    d: 7.0,
};

#[test]
fn wine_matrix_reflect() {
    expect_matrix(
        set_matrix([
            0.30769235,
            -0.23076922,
            0.92307687,
            0.0,
            -0.23076922,
            0.92307693,
            0.30769232,
            0.0,
            0.92307687,
            0.30769232,
            -0.23076922,
            0.0,
            1.6153846,
            0.53846157,
            -2.1538463,
            1.0,
        ]),
        Matrix::reflect(PLANE),
        32,
    );
}

#[test]
fn wine_matrix_shadow() {
    // Wine's `light.z` is a C `double` literal, so it is rounded from `f64` as the C code does.
    let light = Vec4 {
        x: 9.6,
        y: 8.5,
        z: c_double_to_float(7.4),
        w: 6.3,
    };
    expect_matrix(
        set_matrix([
            12.786773, 5.0009613, 4.3537784, 3.7065949, 1.8827150, 8.8056154, 1.4512594, 1.2355317,
            -7.5308599, -6.6679487, 1.3335901, -4.9421268, -13.179006, -11.668910, -10.158816,
            -1.5100943,
        ]),
        Matrix::shadow(light, PLANE),
        8,
    );
}
