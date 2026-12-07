//! `D3DXMatrixAffineTransformation` cases of Wine's `D3DXMatrixTest` and
//! `test_Matrix_AffineTransformation2D` in `dlls/d3dx9_36/tests/math.c`, with the same inputs,
//! expectations and ULP tolerances. The C NULL pointers are `None` here, so each NULL case of
//! the C test is one `None` argument.

use crate::common::{expect_matrix, set_matrix, D3DX_PI};
use mpf_d3dx9_36::*;

const AT: Vec3 = Vec3 {
    x: -2.0,
    y: 13.0,
    z: -9.0,
};

const AXIS: Vec3 = Vec3 {
    x: 1.0,
    y: -3.0,
    z: 7.0,
};

fn rotation() -> Quaternion {
    Quaternion {
        x: 1.0,
        y: -4.0,
        z: 7.0,
        w: -11.0,
    }
}

/// The 3x3 part of the full call, rows 0 to 2 in row-major order.
const ROTATED: [f32; 12] = [
    -459.239990,
    -576.719971,
    -263.440002,
    0.0,
    519.760010,
    -352.440002,
    -277.679993,
    0.0,
    363.119995,
    -121.040001,
    -117.479996,
    0.0,
];

/// The 3x3 part of the call without a rotation: `3.56` on the diagonal.
const SCALED: [f32; 12] = [
    3.56, 0.0, 0.0, 0.0, 0.0, 3.56, 0.0, 0.0, 0.0, 0.0, 3.56, 0.0,
];

fn expected_with_row3(rows: [f32; 12], row3: [f32; 4]) -> Matrix {
    let mut flat = [0.0; 16];
    flat[..12].copy_from_slice(&rows);
    flat[12..].copy_from_slice(&row3);
    set_matrix(flat)
}

#[test]
fn wine_affine_transformation_with_center_and_translation() {
    expect_matrix(
        expected_with_row3(ROTATED, [-1239.0, 667.0, 567.0, 1.0]),
        Matrix::affine_transformation(3.56, Some(AT), Some(rotation()), Some(AXIS)),
        0,
    );
}

#[test]
fn wine_affine_transformation_without_center() {
    expect_matrix(
        expected_with_row3(ROTATED, [1.0, -3.0, 7.0, 1.0]),
        Matrix::affine_transformation(3.56, None, Some(rotation()), Some(AXIS)),
        0,
    );
}

#[test]
fn wine_affine_transformation_without_translation() {
    expect_matrix(
        expected_with_row3(ROTATED, [-1240.0, 670.0, 560.0, 1.0]),
        Matrix::affine_transformation(3.56, Some(AT), Some(rotation()), None),
        0,
    );
}

#[test]
fn wine_affine_transformation_without_center_or_translation() {
    expect_matrix(
        expected_with_row3(ROTATED, [0.0, 0.0, 0.0, 1.0]),
        Matrix::affine_transformation(3.56, None, Some(rotation()), None),
        0,
    );
}

#[test]
fn wine_affine_transformation_without_rotation() {
    expect_matrix(
        expected_with_row3(SCALED, [1.0, -3.0, 7.0, 1.0]),
        Matrix::affine_transformation(3.56, None, None, Some(AXIS)),
        0,
    );
    expect_matrix(
        expected_with_row3(SCALED, [1.0, -3.0, 7.0, 1.0]),
        Matrix::affine_transformation(3.56, Some(AT), None, Some(AXIS)),
        0,
    );
}

#[test]
fn wine_affine_transformation_without_rotation_or_translation() {
    expect_matrix(
        expected_with_row3(SCALED, [0.0, 0.0, 0.0, 1.0]),
        Matrix::affine_transformation(3.56, Some(AT), None, None),
        0,
    );
    expect_matrix(
        expected_with_row3(SCALED, [0.0, 0.0, 0.0, 1.0]),
        Matrix::affine_transformation(3.56, None, None, None),
        0,
    );
}

#[test]
fn wine_affine_transformation_2d_with_center_and_translation() {
    let angle = D3DX_PI / 3.0;
    expect_matrix(
        Matrix {
            m: [
                [10.0, 17.320507, 0.0, 0.0],
                [-17.320507, 10.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [-1.035898, 6.401924, 0.0, 1.0],
            ],
        },
        Matrix::affine_transformation_2d(
            20.0,
            Some(Vec2 { x: 3.0, y: 4.0 }),
            angle,
            Some(Vec2 { x: -6.0, y: 7.0 }),
        ),
        2,
    );
}

#[test]
fn wine_affine_transformation_2d_without_translation() {
    expect_matrix(
        Matrix {
            m: [
                [10.0, 17.320507, 0.0, 0.0],
                [-17.320507, 10.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [4.964102, -0.598076, 0.0, 1.0],
            ],
        },
        Matrix::affine_transformation_2d(20.0, Some(Vec2 { x: 3.0, y: 4.0 }), D3DX_PI / 3.0, None),
        8,
    );
}

#[test]
fn wine_affine_transformation_2d_without_center() {
    expect_matrix(
        Matrix {
            m: [
                [10.0, 17.320507, 0.0, 0.0],
                [-17.320507, 10.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [-6.0, 7.0, 0.0, 1.0],
            ],
        },
        Matrix::affine_transformation_2d(20.0, None, D3DX_PI / 3.0, Some(Vec2 { x: -6.0, y: 7.0 })),
        1,
    );
}

#[test]
fn wine_affine_transformation_2d_without_center_or_translation() {
    expect_matrix(
        Matrix {
            m: [
                [14.142133, 14.142133, 0.0, 0.0],
                [-14.142133, 14.142133, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        },
        Matrix::affine_transformation_2d(-20.0, None, 5.0 * D3DX_PI / 4.0, None),
        8,
    );
}
