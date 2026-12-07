//! View, projection and 2D transformation checks of Wine's `D3DXMatrixTest` and
//! `test_Matrix_Transformation2D` in `dlls/d3dx9_36/tests/math.c`, with the same inputs,
//! expectations and ULP tolerances. The `D3DXMatrixTransformation` and `D3DXMatrixDecompose`
//! checks are in their own modules.

use crate::common::{c_double_to_float, expect_matrix, set_matrix, D3DX_PI};
use mpf_d3dx9_36::{Matrix, Vec2, Vec3};

const EYE: Vec3 = Vec3 {
    x: 8.0,
    y: -5.0,
    z: 5.75,
};
const AT: Vec3 = Vec3 {
    x: -2.0,
    y: 13.0,
    z: -9.0,
};
const UP: Vec3 = Vec3 {
    x: 1.0,
    y: -3.0,
    z: 7.0,
};

#[test]
fn look_at_lh() {
    expect_matrix(
        set_matrix([
            -0.82246518_f32,
            -0.40948939_f32,
            -0.39480308_f32,
            0.0_f32,
            -0.55585691_f32,
            0.43128574_f32,
            0.71064550_f32,
            0.0_f32,
            -0.12072885_f32,
            0.80393475_f32,
            -0.58233452_f32,
            0.0_f32,
            4.4946337_f32,
            0.80971903_f32,
            10.060076_f32,
            1.0_f32,
        ]),
        Matrix::look_at_lh(EYE, AT, UP),
        32,
    );
}

#[test]
fn look_at_rh() {
    expect_matrix(
        set_matrix([
            0.82246518_f32,
            -0.40948939_f32,
            0.39480308_f32,
            0.0_f32,
            0.55585691_f32,
            0.43128574_f32,
            -0.71064550_f32,
            0.0_f32,
            0.12072885_f32,
            0.80393475_f32,
            0.58233452_f32,
            0.0_f32,
            -4.4946337_f32,
            0.80971903_f32,
            -10.060076_f32,
            1.0_f32,
        ]),
        Matrix::look_at_rh(EYE, AT, UP),
        32,
    );
}

#[test]
fn ortho() {
    expect_matrix(
        set_matrix([
            0.8_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.27027027_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            -0.15151515_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            -0.48484848_f32,
            1.0_f32,
        ]),
        Matrix::ortho_lh(2.5, 7.4, -3.2, -9.8),
        16,
    );
    expect_matrix(
        set_matrix([
            0.8_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.27027027_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.15151515_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            -0.48484848_f32,
            1.0_f32,
        ]),
        Matrix::ortho_rh(2.5, 7.4, -3.2, -9.8),
        16,
    );
}

#[test]
fn ortho_off_center() {
    expect_matrix(
        set_matrix([
            3.6363636_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.18018018_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            -0.045662100_f32,
            0.0_f32,
            -1.7272727_f32,
            -0.56756757_f32,
            0.42465753_f32,
            1.0_f32,
        ]),
        Matrix::ortho_off_center_lh(
            0.2,
            0.75,
            -2.4,
            8.7,
            c_double_to_float(9.3_f64),
            c_double_to_float(-12.6_f64),
        ),
        32,
    );
    expect_matrix(
        set_matrix([
            3.6363636_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.18018018_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.045662100_f32,
            0.0_f32,
            -1.7272727_f32,
            -0.56756757_f32,
            0.42465753_f32,
            1.0_f32,
        ]),
        Matrix::ortho_off_center_rh(
            0.2,
            0.75,
            -2.4,
            8.7,
            c_double_to_float(9.3_f64),
            c_double_to_float(-12.6_f64),
        ),
        32,
    );
}

#[test]
fn perspective_fov() {
    expect_matrix(
        set_matrix([
            13.288858_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            9.9666444_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.78378378_f32,
            1.0_f32,
            0.0_f32,
            0.0_f32,
            1.8810811_f32,
            0.0_f32,
        ]),
        Matrix::perspective_fov_lh(0.2, 0.75, -2.4, 8.7),
        4,
    );
    expect_matrix(
        set_matrix([
            13.288858_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            9.9666444_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            -0.78378378_f32,
            -1.0_f32,
            0.0_f32,
            0.0_f32,
            1.8810811_f32,
            0.0_f32,
        ]),
        Matrix::perspective_fov_rh(0.2, 0.75, -2.4, 8.7),
        4,
    );
}

#[test]
fn perspective() {
    expect_matrix(
        set_matrix([
            -24.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            -6.4_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.78378378_f32,
            1.0_f32,
            0.0_f32,
            0.0_f32,
            1.8810811_f32,
            0.0_f32,
        ]),
        Matrix::perspective_lh(0.2, 0.75, -2.4, 8.7),
        4,
    );
    expect_matrix(
        set_matrix([
            -24.0_f32,
            -0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            -6.4_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            -0.78378378_f32,
            -1.0_f32,
            0.0_f32,
            0.0_f32,
            1.8810811_f32,
            0.0_f32,
        ]),
        Matrix::perspective_rh(0.2, 0.75, -2.4, 8.7),
        4,
    );
}

#[test]
fn perspective_off_center() {
    expect_matrix(
        set_matrix([
            11.636364_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.57657658_f32,
            0.0_f32,
            0.0_f32,
            -1.7272727_f32,
            -0.56756757_f32,
            0.84079602_f32,
            1.0_f32,
            0.0_f32,
            0.0_f32,
            -2.6905473_f32,
            0.0_f32,
        ]),
        Matrix::perspective_off_center_lh(0.2, 0.75, -2.4, 8.7, 3.2, -16.9),
        8,
    );
    expect_matrix(
        set_matrix([
            11.636364_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.57657658_f32,
            0.0_f32,
            0.0_f32,
            1.7272727_f32,
            0.56756757_f32,
            -0.84079602_f32,
            -1.0_f32,
            0.0_f32,
            0.0_f32,
            -2.6905473_f32,
            0.0_f32,
        ]),
        Matrix::perspective_off_center_rh(0.2, 0.75, -2.4, 8.7, 3.2, -16.9),
        8,
    );
}

const D3DX_ROT: f32 = D3DX_PI / 3.0;
const D3DX_SCA_ROT: f32 = 5.0 * D3DX_PI / 4.0;

#[test]
fn transformation_2d() {
    expect_matrix(
        set_matrix([
            -4.245192_f32,
            7.647113_f32,
            0.0_f32,
            0.0_f32,
            -0.147116_f32,
            8.745192_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            1.0_f32,
            0.0_f32,
            45.265373_f32,
            -13.401899_f32,
            0.0_f32,
            1.0_f32,
        ]),
        Matrix::transformation_2d(
            Some(Vec2 { x: 9.0, y: -5.0 }),
            D3DX_SCA_ROT,
            Some(Vec2 { x: 12.0, y: -3.0 }),
            Some(Vec2 { x: 3.0, y: 4.0 }),
            D3DX_ROT,
            Some(Vec2 { x: -6.0, y: 7.0 }),
        ),
        64,
    );
    expect_matrix(
        set_matrix([
            0.50_f32,
            0.866025_f32,
            0.0_f32,
            0.0_f32,
            -0.866025_f32,
            0.50_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            1.0_f32,
            0.0_f32,
            -6.0_f32,
            7.0_f32,
            0.0_f32,
            1.0_f32,
        ]),
        Matrix::transformation_2d(
            Some(Vec2 { x: 9.0, y: -5.0 }),
            D3DX_SCA_ROT,
            None,
            None,
            D3DX_ROT,
            Some(Vec2 { x: -6.0, y: 7.0 }),
        ),
        8,
    );
    expect_matrix(
        set_matrix([
            0.50_f32,
            0.866025_f32,
            0.0_f32,
            0.0_f32,
            -0.866025_f32,
            0.50_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            1.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            1.0_f32,
        ]),
        Matrix::transformation_2d(None, D3DX_SCA_ROT, None, None, D3DX_ROT, None),
        8,
    );
}
