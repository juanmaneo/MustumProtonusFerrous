//! `D3DXMatrixRotation*` checks of Wine's `D3DXMatrixTest` in `dlls/d3dx9_36/tests/math.c`, with
//! the same inputs, expectations and ULP tolerances. The helpers here are shared with the other
//! matrix check modules.

use crate::common::{c_double_to_float, expect_matrix, D3DX_PI};
use mpf_d3dx9_36::{Matrix, Quaternion, Vec3};

const AXIS: Vec3 = Vec3 {
    x: 1.0,
    y: -3.0,
    z: 7.0,
};
const ANGLE: f32 = D3DX_PI / 3.0;

#[test]
fn rotation_axis() {
    expect_matrix(
        Matrix {
            m: [
                [0.50847453, 0.76380461, 0.39756277, 0.0],
                [-0.81465209, 0.57627118, -0.065219201, 0.0],
                [-0.27891868, -0.29071301, 0.91525424, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        },
        Matrix::rotation_axis(AXIS, ANGLE),
        32,
    );
}

#[test]
fn rotation_quaternion() {
    let q = Quaternion {
        x: 1.0,
        y: -4.0,
        z: 7.0,
        w: -11.0,
    };
    expect_matrix(
        Matrix {
            m: [
                [-129.0, -162.0, -74.0, 0.0],
                [146.0, -99.0, -78.0, 0.0],
                [102.0, -34.0, -33.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        },
        Matrix::rotation_quaternion(q),
        0,
    );
}

#[test]
fn rotation_yaw_pitch_roll() {
    expect_matrix(
        Matrix {
            m: [
                [0.88877726, 0.091874748, -0.44903678, 0.0],
                [0.35171318, 0.49148652, 0.79670501, 0.0],
                [0.29389259, -0.86602545, 0.40450847, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        },
        Matrix::rotation_yaw_pitch_roll(3.0 * ANGLE / 5.0, ANGLE, 3.0 * ANGLE / 17.0),
        64,
    );
}

#[test]
fn rotation_x() {
    let s = c_double_to_float(3.0_f64.sqrt() / 2.0);
    expect_matrix(
        Matrix {
            m: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 0.5, s, 0.0],
                [0.0, -s, 0.5, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        },
        Matrix::rotation_x(ANGLE),
        1,
    );
}

#[test]
fn rotation_y() {
    let s = c_double_to_float(3.0_f64.sqrt() / 2.0);
    expect_matrix(
        Matrix {
            m: [
                [0.5, 0.0, -s, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [s, 0.0, 0.5, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        },
        Matrix::rotation_y(ANGLE),
        1,
    );
}

#[test]
fn rotation_z() {
    let s = c_double_to_float(3.0_f64.sqrt() / 2.0);
    expect_matrix(
        Matrix {
            m: [
                [0.5, s, 0.0, 0.0],
                [-s, 0.5, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        },
        Matrix::rotation_z(ANGLE),
        1,
    );
}
