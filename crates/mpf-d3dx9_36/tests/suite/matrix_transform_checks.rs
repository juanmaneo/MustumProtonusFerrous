//! `D3DXMatrixTransformation` checks of Wine's `D3DXMatrixTest` in `dlls/d3dx9_36/tests/math.c`:
//! the calls and expectations of its `D3DXMatrixTransformation` block, in the same order, with
//! the same ULP tolerances. The inputs `q`, `axis` are reassigned between calls, as in the test.

use crate::common::{c_double_to_float, expect_matrix, set_matrix};
use mpf_d3dx9_36::{Matrix, Quaternion, Vec3};

#[test]
fn transformation() {
    let mut q = Quaternion {
        x: 1.0_f32,
        y: -4.0_f32,
        z: 7.0_f32,
        w: -11.0_f32,
    };
    let r = Quaternion {
        x: 0.87_f32,
        y: 0.65_f32,
        z: 0.43_f32,
        w: 0.21_f32,
    };
    let at = Vec3 {
        x: -2.0_f32,
        y: 13.0_f32,
        z: -9.0_f32,
    };
    let mut axis = Vec3 {
        x: 1.0_f32,
        y: -3.0_f32,
        z: 7.0_f32,
    };
    let eye = Vec3 {
        x: 8.0_f32,
        y: -5.0_f32,
        z: 5.75_f32,
    };
    let last = Vec3 {
        x: 9.7_f32,
        y: -8.6_f32,
        z: 1.3_f32,
    };
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32,
        ]),
        Matrix::transformation(None, None, None, None, None, None),
        0,
    );
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 1.0_f32, 0.0_f32, 9.7_f32, -8.6_f32, 1.3_f32, 1.0_f32,
        ]),
        Matrix::transformation(None, None, None, None, None, Some(last)),
        0,
    );
    expect_matrix(
        set_matrix([
            -0.2148_f32,
            1.3116_f32,
            0.4752_f32,
            0.0_f32,
            0.9504_f32,
            -0.8836_f32,
            0.9244_f32,
            0.0_f32,
            1.0212_f32,
            0.1936_f32,
            -1.3588_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            1.0_f32,
        ]),
        Matrix::transformation(None, None, None, None, Some(r), None),
        8,
    );
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32,
        ]),
        Matrix::transformation(None, None, None, Some(eye), None, None),
        0,
    );
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, -3.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 7.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32,
        ]),
        Matrix::transformation(None, None, Some(axis), None, None, None),
        0,
    );
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), None, None, None, None),
        0,
    );
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32,
        ]),
        Matrix::transformation(Some(at), None, None, None, None, None),
        0,
    );
    expect_matrix(
        set_matrix([
            -0.2148_f32,
            1.3116_f32,
            0.4752_f32,
            0.0_f32,
            0.9504_f32,
            -0.8836_f32,
            0.9244_f32,
            0.0_f32,
            1.0212_f32,
            0.1936_f32,
            -1.3588_f32,
            0.0_f32,
            9.7_f32,
            -8.6_f32,
            1.3_f32,
            1.0_f32,
        ]),
        Matrix::transformation(None, None, None, None, Some(r), Some(last)),
        8,
    );
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 1.0_f32, 0.0_f32, 9.7_f32, -8.6_f32, 1.3_f32, 1.0_f32,
        ]),
        Matrix::transformation(None, None, None, Some(eye), None, Some(last)),
        0,
    );
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, -3.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 7.0_f32, 0.0_f32, 9.7_f32, -8.6_f32, 1.3_f32, 1.0_f32,
        ]),
        Matrix::transformation(None, None, Some(axis), None, None, Some(last)),
        0,
    );
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 1.0_f32, 0.0_f32, 9.7_f32, -8.6_f32, 1.3_f32, 1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), None, None, None, Some(last)),
        0,
    );
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 1.0_f32, 0.0_f32, 9.7_f32, -8.6_f32, 1.3_f32, 1.0_f32,
        ]),
        Matrix::transformation(Some(at), None, None, None, None, Some(last)),
        0,
    );
    expect_matrix(
        set_matrix([
            -0.2148_f32,
            1.3116_f32,
            0.4752_f32,
            0.0_f32,
            0.9504_f32,
            -0.8836_f32,
            0.9244_f32,
            0.0_f32,
            1.0212_f32,
            0.1936_f32,
            -1.3588_f32,
            0.0_f32,
            8.5985_f32,
            -21.024_f32,
            c_double_to_float(14.383499_f64),
            1.0_f32,
        ]),
        Matrix::transformation(None, None, None, Some(eye), Some(r), None),
        8,
    );
    expect_matrix(
        set_matrix([
            -0.2148_f32,
            1.3116_f32,
            0.4752_f32,
            0.0_f32,
            -2.8512_f32,
            2.6508_f32,
            -2.7732_f32,
            0.0_f32,
            7.148399_f32,
            1.3552_f32,
            -9.5116_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            1.0_f32,
        ]),
        Matrix::transformation(None, None, Some(axis), None, Some(r), None),
        8,
    );
    expect_matrix(
        set_matrix([
            -0.2148_f32,
            1.3116_f32,
            0.4752_f32,
            0.0_f32,
            0.9504_f32,
            -0.8836_f32,
            0.9244_f32,
            0.0_f32,
            1.0212_f32,
            0.1936_f32,
            -1.3588_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), None, None, Some(r), None),
        8,
    );
    expect_matrix(
        set_matrix([
            -0.2148_f32,
            1.3116_f32,
            0.4752_f32,
            0.0_f32,
            0.9504_f32,
            -0.8836_f32,
            0.9244_f32,
            0.0_f32,
            1.0212_f32,
            0.1936_f32,
            -1.3588_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            1.0_f32,
        ]),
        Matrix::transformation(Some(at), None, None, None, Some(r), None),
        8,
    );
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, -3.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 7.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32,
        ]),
        Matrix::transformation(None, None, Some(axis), Some(eye), None, None),
        0,
    );
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), None, Some(eye), None, None),
        0,
    );
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32,
        ]),
        Matrix::transformation(Some(at), None, None, Some(eye), None, None),
        0,
    );
    expect_matrix(
        set_matrix([
            25521.0_f32,
            39984.0_f32,
            20148.0_f32,
            0.0_f32,
            39984.0_f32,
            4933.0_f32,
            -3324.0_f32,
            0.0_f32,
            20148.0_f32,
            -3324.0_f32,
            -5153.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), None, None, None),
        0,
    );
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, -3.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 7.0_f32, 0.0_f32, 0.0_f32, 52.0_f32, 54.0_f32, 1.0_f32,
        ]),
        Matrix::transformation(Some(at), None, Some(axis), None, None, None),
        0,
    );
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32,
        ]),
        Matrix::transformation(Some(at), Some(q), None, None, None, None),
        0,
    );
    expect_matrix(
        set_matrix([
            -0.2148_f32,
            1.3116_f32,
            0.4752_f32,
            0.0_f32,
            0.9504_f32,
            -0.8836_f32,
            0.9244_f32,
            0.0_f32,
            1.0212_f32,
            0.1936_f32,
            -1.3588_f32,
            0.0_f32,
            18.2985_f32,
            -29.624001_f32,
            15.683499_f32,
            1.0_f32,
        ]),
        Matrix::transformation(None, None, None, Some(eye), Some(r), Some(last)),
        8,
    );
    expect_matrix(
        set_matrix([
            -0.2148_f32,
            1.3116_f32,
            0.4752_f32,
            0.0_f32,
            -2.8512_f32,
            2.6508_f32,
            -2.7732_f32,
            0.0_f32,
            7.148399_f32,
            1.3552_f32,
            -9.5116_f32,
            0.0_f32,
            9.7_f32,
            -8.6_f32,
            1.3_f32,
            1.0_f32,
        ]),
        Matrix::transformation(None, None, Some(axis), None, Some(r), Some(last)),
        8,
    );
    expect_matrix(
        set_matrix([
            -0.2148_f32,
            1.3116_f32,
            0.4752_f32,
            0.0_f32,
            0.9504_f32,
            -0.8836_f32,
            0.9244_f32,
            0.0_f32,
            1.0212_f32,
            0.1936_f32,
            -1.3588_f32,
            0.0_f32,
            9.7_f32,
            -8.6_f32,
            1.3_f32,
            1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), None, None, Some(r), Some(last)),
        8,
    );
    expect_matrix(
        set_matrix([
            -0.2148_f32,
            1.3116_f32,
            0.4752_f32,
            0.0_f32,
            0.9504_f32,
            -0.8836_f32,
            0.9244_f32,
            0.0_f32,
            1.0212_f32,
            0.1936_f32,
            -1.3588_f32,
            0.0_f32,
            9.7_f32,
            -8.6_f32,
            1.3_f32,
            1.0_f32,
        ]),
        Matrix::transformation(Some(at), None, None, None, Some(r), Some(last)),
        8,
    );
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, -3.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 7.0_f32, 0.0_f32, 9.7_f32, -8.6_f32, 1.3_f32, 1.0_f32,
        ]),
        Matrix::transformation(None, None, Some(axis), Some(eye), None, Some(last)),
        0,
    );
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 1.0_f32, 0.0_f32, 9.7_f32, -8.6_f32, 1.3_f32, 1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), None, Some(eye), None, Some(last)),
        0,
    );
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 1.0_f32, 0.0_f32, 9.7_f32, -8.6_f32, 1.3_f32, 1.0_f32,
        ]),
        Matrix::transformation(Some(at), None, None, Some(eye), None, Some(last)),
        0,
    );
    expect_matrix(
        set_matrix([
            25521.0_f32,
            39984.0_f32,
            20148.0_f32,
            0.0_f32,
            39984.0_f32,
            4933.0_f32,
            -3324.0_f32,
            0.0_f32,
            20148.0_f32,
            -3324.0_f32,
            -5153.0_f32,
            0.0_f32,
            9.7_f32,
            -8.6_f32,
            1.3_f32,
            1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), None, None, Some(last)),
        0,
    );
    expect_matrix(
        set_matrix([
            1.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            -3.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            7.0_f32,
            0.0_f32,
            9.7_f32,
            43.400002_f32,
            55.299999_f32,
            1.0_f32,
        ]),
        Matrix::transformation(Some(at), None, Some(axis), None, None, Some(last)),
        0,
    );
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 1.0_f32, 0.0_f32, 9.7_f32, -8.6_f32, 1.3_f32, 1.0_f32,
        ]),
        Matrix::transformation(Some(at), Some(q), None, None, None, Some(last)),
        0,
    );
    expect_matrix(
        set_matrix([
            -0.2148_f32,
            1.3116_f32,
            0.4752_f32,
            0.0_f32,
            -2.8512_f32,
            2.6508_f32,
            -2.7732_f32,
            0.0_f32,
            7.148399_f32,
            1.3552_f32,
            -9.5116_f32,
            0.0_f32,
            8.5985_f32,
            -21.024_f32,
            c_double_to_float(14.383499_f64),
            1.0_f32,
        ]),
        Matrix::transformation(None, None, Some(axis), Some(eye), Some(r), None),
        8,
    );
    expect_matrix(
        set_matrix([
            -0.2148_f32,
            1.3116_f32,
            0.4752_f32,
            0.0_f32,
            0.9504_f32,
            -0.8836_f32,
            0.9244_f32,
            0.0_f32,
            1.0212_f32,
            0.1936_f32,
            -1.3588_f32,
            0.0_f32,
            8.5985_f32,
            -21.024_f32,
            c_double_to_float(14.383499_f64),
            1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), None, Some(eye), Some(r), None),
        8,
    );
    expect_matrix(
        set_matrix([
            -0.2148_f32,
            1.3116_f32,
            0.4752_f32,
            0.0_f32,
            0.9504_f32,
            -0.8836_f32,
            0.9244_f32,
            0.0_f32,
            1.0212_f32,
            0.1936_f32,
            -1.3588_f32,
            0.0_f32,
            8.5985_f32,
            -21.024_f32,
            c_double_to_float(14.383499_f64),
            1.0_f32,
        ]),
        Matrix::transformation(Some(at), None, None, Some(eye), Some(r), None),
        8,
    );
    expect_matrix(
        set_matrix([
            53094.015625_f32,
            2044.133789_f32,
            21711.687500_f32,
            0.0_f32,
            -7294.705078_f32,
            47440.683594_f32,
            c_double_to_float(28077.113281_f64),
            0.0_f32,
            -12749.161133_f32,
            28365.580078_f32,
            13503.520508_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), None, Some(r), None),
        32,
    );
    expect_matrix(
        set_matrix([
            -0.2148_f32,
            1.3116_f32,
            0.4752_f32,
            0.0_f32,
            -2.8512_f32,
            2.6508_f32,
            -2.7732_f32,
            0.0_f32,
            7.148399_f32,
            1.3552_f32,
            -9.5116_f32,
            0.0_f32,
            104.565598_f32,
            -35.492798_f32,
            -25.306400_f32,
            1.0_f32,
        ]),
        Matrix::transformation(Some(at), None, Some(axis), None, Some(r), None),
        8,
    );
    expect_matrix(
        set_matrix([
            -0.2148_f32,
            1.3116_f32,
            0.4752_f32,
            0.0_f32,
            0.9504_f32,
            -0.8836_f32,
            0.9244_f32,
            0.0_f32,
            1.0212_f32,
            0.1936_f32,
            -1.3588_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            1.0_f32,
        ]),
        Matrix::transformation(Some(at), Some(q), None, None, Some(r), None),
        8,
    );
    expect_matrix(
        set_matrix([
            25521.0_f32,
            39984.0_f32,
            20148.0_f32,
            0.0_f32,
            39984.0_f32,
            4933.0_f32,
            -3324.0_f32,
            0.0_f32,
            20148.0_f32,
            -3324.0_f32,
            -5153.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), Some(eye), None, None),
        0,
    );
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, -3.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 7.0_f32, 0.0_f32, 0.0_f32, 52.0_f32, 54.0_f32, 1.0_f32,
        ]),
        Matrix::transformation(Some(at), None, Some(axis), Some(eye), None, None),
        0,
    );
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32,
        ]),
        Matrix::transformation(Some(at), Some(q), None, Some(eye), None, None),
        0,
    );
    expect_matrix(
        set_matrix([
            25521.0_f32,
            39984.0_f32,
            20148.0_f32,
            0.0_f32,
            39984.0_f32,
            4933.0_f32,
            -3324.0_f32,
            0.0_f32,
            20148.0_f32,
            -3324.0_f32,
            -5153.0_f32,
            0.0_f32,
            -287420.0_f32,
            -14064.0_f32,
            37122.0_f32,
            1.0_f32,
        ]),
        Matrix::transformation(Some(at), Some(q), Some(axis), None, None, None),
        0,
    );
    expect_matrix(
        set_matrix([
            -0.2148_f32,
            1.3116_f32,
            0.4752_f32,
            0.0_f32,
            -2.8512_f32,
            2.6508_f32,
            -2.7732_f32,
            0.0_f32,
            7.148399_f32,
            1.3552_f32,
            -9.5116_f32,
            0.0_f32,
            18.2985_f32,
            -29.624001_f32,
            15.683499_f32,
            1.0_f32,
        ]),
        Matrix::transformation(None, None, Some(axis), Some(eye), Some(r), Some(last)),
        8,
    );
    expect_matrix(
        set_matrix([
            -0.2148_f32,
            1.3116_f32,
            0.4752_f32,
            0.0_f32,
            0.9504_f32,
            -0.8836_f32,
            0.9244_f32,
            0.0_f32,
            1.0212_f32,
            0.1936_f32,
            -1.3588_f32,
            0.0_f32,
            18.2985_f32,
            -29.624001_f32,
            15.683499_f32,
            1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), None, Some(eye), Some(r), Some(last)),
        8,
    );
    expect_matrix(
        set_matrix([
            -0.2148_f32,
            1.3116_f32,
            0.4752_f32,
            0.0_f32,
            0.9504_f32,
            -0.8836_f32,
            0.9244_f32,
            0.0_f32,
            1.0212_f32,
            0.1936_f32,
            -1.3588_f32,
            0.0_f32,
            18.2985_f32,
            -29.624001_f32,
            15.683499_f32,
            1.0_f32,
        ]),
        Matrix::transformation(Some(at), None, None, Some(eye), Some(r), Some(last)),
        8,
    );
    expect_matrix(
        set_matrix([
            53094.015625_f32,
            2044.133789_f32,
            21711.687500_f32,
            0.0_f32,
            -7294.705078_f32,
            47440.683594_f32,
            c_double_to_float(28077.113281_f64),
            0.0_f32,
            -12749.161133_f32,
            28365.580078_f32,
            13503.520508_f32,
            0.0_f32,
            9.7_f32,
            -8.6_f32,
            1.3_f32,
            1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), None, Some(r), Some(last)),
        32,
    );
    expect_matrix(
        set_matrix([
            -0.2148_f32,
            1.3116_f32,
            0.4752_f32,
            0.0_f32,
            -2.8512_f32,
            2.6508_f32,
            -2.7732_f32,
            0.0_f32,
            7.148399_f32,
            1.3552_f32,
            -9.5116_f32,
            0.0_f32,
            114.265594_f32,
            -44.092796_f32,
            -24.006401_f32,
            1.0_f32,
        ]),
        Matrix::transformation(Some(at), None, Some(axis), None, Some(r), Some(last)),
        8,
    );
    expect_matrix(
        set_matrix([
            -0.2148_f32,
            1.3116_f32,
            0.4752_f32,
            0.0_f32,
            0.9504_f32,
            -0.8836_f32,
            0.9244_f32,
            0.0_f32,
            1.0212_f32,
            0.1936_f32,
            -1.3588_f32,
            0.0_f32,
            9.7_f32,
            -8.6_f32,
            1.3_f32,
            1.0_f32,
        ]),
        Matrix::transformation(Some(at), Some(q), None, None, Some(r), Some(last)),
        8,
    );
    expect_matrix(
        set_matrix([
            25521.0_f32,
            39984.0_f32,
            20148.0_f32,
            0.0_f32,
            39984.0_f32,
            4933.0_f32,
            -3324.0_f32,
            0.0_f32,
            20148.0_f32,
            -3324.0_f32,
            -5153.0_f32,
            0.0_f32,
            9.7_f32,
            -8.6_f32,
            1.3_f32,
            1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), Some(eye), None, Some(last)),
        0,
    );
    expect_matrix(
        set_matrix([
            1.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            -3.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            7.0_f32,
            0.0_f32,
            9.7_f32,
            43.400002_f32,
            55.299999_f32,
            1.0_f32,
        ]),
        Matrix::transformation(Some(at), None, Some(axis), Some(eye), None, Some(last)),
        0,
    );
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 1.0_f32, 0.0_f32, 9.7_f32, -8.6_f32, 1.3_f32, 1.0_f32,
        ]),
        Matrix::transformation(Some(at), Some(q), None, Some(eye), None, Some(last)),
        0,
    );
    expect_matrix(
        set_matrix([
            25521.0_f32,
            39984.0_f32,
            20148.0_f32,
            0.0_f32,
            39984.0_f32,
            4933.0_f32,
            -3324.0_f32,
            0.0_f32,
            20148.0_f32,
            -3324.0_f32,
            -5153.0_f32,
            0.0_f32,
            -287410.3125_f32,
            -14072.599609_f32,
            37123.300781_f32,
            1.0_f32,
        ]),
        Matrix::transformation(Some(at), Some(q), Some(axis), None, None, Some(last)),
        0,
    );
    expect_matrix(
        set_matrix([
            53094.015625_f32,
            2044.133789_f32,
            21711.687500_f32,
            0.0_f32,
            -7294.705078_f32,
            47440.683594_f32,
            c_double_to_float(28077.113281_f64),
            0.0_f32,
            -12749.161133_f32,
            28365.580078_f32,
            13503.520508_f32,
            0.0_f32,
            8.598499_f32,
            -21.024_f32,
            14.383499_f32,
            1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), Some(eye), Some(r), None),
        32,
    );
    expect_matrix(
        set_matrix([
            -0.2148_f32,
            1.3116_f32,
            0.4752_f32,
            0.0_f32,
            -2.8512_f32,
            2.6508_f32,
            -2.7732_f32,
            0.0_f32,
            7.148399_f32,
            1.3552_f32,
            -9.5116_f32,
            0.0_f32,
            113.164093_f32,
            -56.5168_f32,
            -10.922897_f32,
            1.0_f32,
        ]),
        Matrix::transformation(Some(at), None, Some(axis), Some(eye), Some(r), None),
        8,
    );
    expect_matrix(
        set_matrix([
            -0.2148_f32,
            1.3116_f32,
            0.4752_f32,
            0.0_f32,
            0.9504_f32,
            -0.8836_f32,
            0.9244_f32,
            0.0_f32,
            1.0212_f32,
            0.1936_f32,
            -1.3588_f32,
            0.0_f32,
            8.5985_f32,
            -21.024_f32,
            c_double_to_float(14.383499_f64),
            1.0_f32,
        ]),
        Matrix::transformation(Some(at), Some(q), None, Some(eye), Some(r), None),
        8,
    );
    expect_matrix(
        set_matrix([
            53094.015625_f32,
            2044.133789_f32,
            21711.687500_f32,
            0.0_f32,
            -7294.705078_f32,
            47440.683594_f32,
            c_double_to_float(28077.113281_f64),
            0.0_f32,
            -12749.161133_f32,
            28365.580078_f32,
            13503.520508_f32,
            0.0_f32,
            86280.34375_f32,
            -357366.3125_f32,
            -200024.125_f32,
            1.0_f32,
        ]),
        Matrix::transformation(Some(at), Some(q), Some(axis), None, Some(r), None),
        32,
    );
    expect_matrix(
        set_matrix([
            25521.0_f32,
            39984.0_f32,
            20148.0_f32,
            0.0_f32,
            39984.0_f32,
            4933.0_f32,
            -3324.0_f32,
            0.0_f32,
            20148.0_f32,
            -3324.0_f32,
            -5153.0_f32,
            0.0_f32,
            -287410.3125_f32,
            -14064.0_f32,
            37122.0_f32,
            1.0_f32,
        ]),
        Matrix::transformation(Some(at), Some(q), Some(axis), Some(eye), None, None),
        512,
    );
    expect_matrix(
        set_matrix([
            53094.015625_f32,
            2044.133789_f32,
            21711.687500_f32,
            0.0_f32,
            -7294.705078_f32,
            47440.683594_f32,
            c_double_to_float(28077.113281_f64),
            0.0_f32,
            -12749.161133_f32,
            28365.580078_f32,
            13503.520508_f32,
            0.0_f32,
            86280.34375_f32,
            -357366.3125_f32,
            -200009.75_f32,
            1.0_f32,
        ]),
        Matrix::transformation(Some(at), Some(q), Some(axis), Some(eye), Some(r), None),
        2048,
    );
    expect_matrix(
        set_matrix([
            25521.0_f32,
            39984.0_f32,
            20148.0_f32,
            0.0_f32,
            39984.0_f32,
            4933.0_f32,
            -3324.0_f32,
            0.0_f32,
            20148.0_f32,
            -3324.0_f32,
            -5153.0_f32,
            0.0_f32,
            -287410.3125_f32,
            -14072.599609_f32,
            37123.300781_f32,
            1.0_f32,
        ]),
        Matrix::transformation(Some(at), Some(q), Some(axis), Some(eye), None, Some(last)),
        0,
    );
    expect_matrix(
        set_matrix([
            53094.015625_f32,
            2044.133789_f32,
            21711.687500_f32,
            0.0_f32,
            -7294.705078_f32,
            47440.683594_f32,
            c_double_to_float(28077.113281_f64),
            0.0_f32,
            -12749.161133_f32,
            28365.580078_f32,
            13503.520508_f32,
            0.0_f32,
            86290.046875_f32,
            -357374.90625_f32,
            -200022.828125_f32,
            1.0_f32,
        ]),
        Matrix::transformation(Some(at), Some(q), Some(axis), None, Some(r), Some(last)),
        32,
    );
    expect_matrix(
        set_matrix([
            -0.21480007_f32,
            1.3116000_f32,
            0.47520003_f32,
            0.0_f32,
            0.95040143_f32,
            -0.88360137_f32,
            0.92439979_f32,
            0.0_f32,
            1.0212044_f32,
            0.19359307_f32,
            -1.3588026_f32,
            0.0_f32,
            18.298532_f32,
            -29.624001_f32,
            15.683499_f32,
            1.0_f32,
        ]),
        Matrix::transformation(Some(at), Some(q), None, Some(eye), Some(r), Some(last)),
        512,
    );
    expect_matrix(
        set_matrix([
            -0.2148_f32,
            1.3116_f32,
            0.4752_f32,
            0.0_f32,
            -2.8512_f32,
            2.6508_f32,
            -2.7732_f32,
            0.0_f32,
            7.148399_f32,
            1.3552_f32,
            -9.5116_f32,
            0.0_f32,
            122.86409_f32,
            -65.116798_f32,
            -9.622897_f32,
            1.0_f32,
        ]),
        Matrix::transformation(Some(at), None, Some(axis), Some(eye), Some(r), Some(last)),
        8,
    );
    expect_matrix(
        set_matrix([
            53094.015625_f32,
            2044.133789_f32,
            21711.687500_f32,
            0.0_f32,
            -7294.705078_f32,
            47440.683594_f32,
            c_double_to_float(28077.113281_f64),
            0.0_f32,
            -12749.161133_f32,
            28365.580078_f32,
            13503.520508_f32,
            0.0_f32,
            18.2985_f32,
            -29.624001_f32,
            15.683499_f32,
            1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), Some(eye), Some(r), Some(last)),
        32,
    );
    q = Quaternion {
        x: 1.0_f32,
        y: 1.0_f32,
        z: 1.0_f32,
        w: 1.0_f32,
    };
    axis = Vec3 {
        x: 1.0_f32,
        y: 1.0_f32,
        z: 2.0_f32,
    };
    expect_matrix(
        set_matrix([
            41.0_f32, -12.0_f32, -24.0_f32, 0.0_f32, -12.0_f32, 25.0_f32, -12.0_f32, 0.0_f32,
            -24.0_f32, -12.0_f32, 34.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), None, None, None),
        0,
    );
    q = Quaternion {
        x: 1.0_f32,
        y: 1.0_f32,
        z: 1.0_f32,
        w: 1.0_f32,
    };
    axis = Vec3 {
        x: 1.0_f32,
        y: 1.0_f32,
        z: 3.0_f32,
    };
    expect_matrix(
        set_matrix([
            57.0_f32, -12.0_f32, -36.0_f32, 0.0_f32, -12.0_f32, 25.0_f32, -12.0_f32, 0.0_f32,
            -36.0_f32, -12.0_f32, 43.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), None, None, None),
        0,
    );
    q = Quaternion {
        x: 1.0_f32,
        y: 1.0_f32,
        z: 1.0_f32,
        w: 0.0_f32,
    };
    axis = Vec3 {
        x: 1.0_f32,
        y: 1.0_f32,
        z: 3.0_f32,
    };
    expect_matrix(
        set_matrix([
            25.0_f32, 0.0_f32, -20.0_f32, 0.0_f32, 0.0_f32, 25.0_f32, -20.0_f32, 0.0_f32,
            -20.0_f32, -20.0_f32, 35.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), None, None, None),
        0,
    );
    q = Quaternion {
        x: 1.0_f32,
        y: 1.0_f32,
        z: 0.0_f32,
        w: 0.0_f32,
    };
    axis = Vec3 {
        x: 1.0_f32,
        y: 1.0_f32,
        z: 3.0_f32,
    };
    expect_matrix(
        set_matrix([
            5.0_f32, -4.0_f32, 0.0_f32, 0.0_f32, -4.0_f32, 5.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 27.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), None, None, None),
        0,
    );
    q = Quaternion {
        x: 1.0_f32,
        y: 0.0_f32,
        z: 0.0_f32,
        w: 0.0_f32,
    };
    axis = Vec3 {
        x: 5.0_f32,
        y: 2.0_f32,
        z: 1.0_f32,
    };
    expect_matrix(
        set_matrix([
            5.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 2.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), None, None, None),
        0,
    );
    q = Quaternion {
        x: 1.0_f32,
        y: 0.0_f32,
        z: 0.0_f32,
        w: 0.0_f32,
    };
    axis = Vec3 {
        x: 1.0_f32,
        y: 4.0_f32,
        z: 1.0_f32,
    };
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 4.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), None, None, None),
        0,
    );
    q = Quaternion {
        x: 0.0_f32,
        y: 1.0_f32,
        z: 0.0_f32,
        w: 0.0_f32,
    };
    axis = Vec3 {
        x: 1.0_f32,
        y: 4.0_f32,
        z: 1.0_f32,
    };
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 4.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), None, None, None),
        0,
    );
    q = Quaternion {
        x: 1.0_f32,
        y: 0.0_f32,
        z: 0.0_f32,
        w: 1.0_f32,
    };
    axis = Vec3 {
        x: 1.0_f32,
        y: 4.0_f32,
        z: 1.0_f32,
    };
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 8.0_f32, -6.0_f32, 0.0_f32, 0.0_f32,
            -6.0_f32, 17.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), None, None, None),
        0,
    );
    q = Quaternion {
        x: 1.0_f32,
        y: 0.0_f32,
        z: 0.0_f32,
        w: 1.0_f32,
    };
    axis = Vec3 {
        x: 0.0_f32,
        y: 4.0_f32,
        z: 0.0_f32,
    };
    expect_matrix(
        set_matrix([
            0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 4.0_f32, -8.0_f32, 0.0_f32, 0.0_f32,
            -8.0_f32, 16.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), None, None, None),
        0,
    );
    q = Quaternion {
        x: 0.0_f32,
        y: 1.0_f32,
        z: 0.0_f32,
        w: 1.0_f32,
    };
    axis = Vec3 {
        x: 1.0_f32,
        y: 4.0_f32,
        z: 1.0_f32,
    };
    expect_matrix(
        set_matrix([
            5.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 4.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 5.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), None, None, None),
        0,
    );
    q = Quaternion {
        x: 1.0_f32,
        y: 0.0_f32,
        z: 0.0_f32,
        w: 0.0_f32,
    };
    axis = Vec3 {
        x: 1.0_f32,
        y: 1.0_f32,
        z: 3.0_f32,
    };
    expect_matrix(
        set_matrix([
            1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32, 0.0_f32, 0.0_f32, 0.0_f32,
            0.0_f32, 3.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), None, None, None),
        0,
    );
    q = Quaternion {
        x: 11.0_f32,
        y: 13.0_f32,
        z: 15.0_f32,
        w: 17.0_f32,
    };
    axis = Vec3 {
        x: 3.0_f32,
        y: 3.0_f32,
        z: 3.0_f32,
    };
    expect_matrix(
        set_matrix([
            3796587.0_f32,
            -1377948.0_f32,
            -1589940.0_f32,
            0.0_f32,
            -1377948.0_f32,
            3334059.0_f32,
            -1879020.0_f32,
            0.0_f32,
            -1589940.0_f32,
            -1879020.0_f32,
            2794443.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), None, None, None),
        0,
    );
    q = Quaternion {
        x: 11.0_f32,
        y: 13.0_f32,
        z: 15.0_f32,
        w: 17.0_f32,
    };
    axis = Vec3 {
        x: 1.0_f32,
        y: 1.0_f32,
        z: 1.0_f32,
    };
    expect_matrix(
        set_matrix([
            1265529.0_f32,
            -459316.0_f32,
            -529980.0_f32,
            0.0_f32,
            -459316.0_f32,
            1111353.0_f32,
            -626340.0_f32,
            0.0_f32,
            -529980.0_f32,
            -626340.0_f32,
            931481.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), None, None, None),
        0,
    );
    q = Quaternion {
        x: 11.0_f32,
        y: 13.0_f32,
        z: 15.0_f32,
        w: 17.0_f32,
    };
    axis = Vec3 {
        x: 1.0_f32,
        y: 1.0_f32,
        z: 3.0_f32,
    };
    expect_matrix(
        set_matrix([
            2457497.0_f32,
            -434612.0_f32,
            -1423956.0_f32,
            0.0_f32,
            -434612.0_f32,
            1111865.0_f32,
            -644868.0_f32,
            0.0_f32,
            -1423956.0_f32,
            -644868.0_f32,
            1601963.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), None, None, None),
        0,
    );
    q = Quaternion {
        x: 11.0_f32,
        y: 13.0_f32,
        z: 15.0_f32,
        w: 17.0_f32,
    };
    axis = Vec3 {
        x: 0.0_f32,
        y: 0.0_f32,
        z: 3.0_f32,
    };
    expect_matrix(
        set_matrix([
            1787952.0_f32,
            37056.0_f32,
            -1340964.0_f32,
            0.0_f32,
            37056.0_f32,
            768.0_f32,
            -27792.0_f32,
            0.0_f32,
            -1340964.0_f32,
            -27792.0_f32,
            1005723.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), None, None, None),
        0,
    );
    q = Quaternion {
        x: 11.0_f32,
        y: 13.0_f32,
        z: 15.0_f32,
        w: 17.0_f32,
    };
    axis = Vec3 {
        x: 0.0_f32,
        y: 0.0_f32,
        z: 1.0_f32,
    };
    expect_matrix(
        set_matrix([
            595984.0_f32,
            12352.0_f32,
            -446988.0_f32,
            0.0_f32,
            12352.0_f32,
            256.0_f32,
            -9264.0_f32,
            0.0_f32,
            -446988.0_f32,
            -9264.0_f32,
            335241.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), None, None, None),
        0,
    );
    q = Quaternion {
        x: 11.0_f32,
        y: 13.0_f32,
        z: 15.0_f32,
        w: 17.0_f32,
    };
    axis = Vec3 {
        x: 0.0_f32,
        y: 3.0_f32,
        z: 0.0_f32,
    };
    expect_matrix(
        set_matrix([
            150528.0_f32,
            464352.0_f32,
            -513408.0_f32,
            0.0_f32,
            464352.0_f32,
            1432443.0_f32,
            -1583772.0_f32,
            0.0_f32,
            -513408.0_f32,
            -1583772.0_f32,
            1751088.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), None, None, None),
        0,
    );
    q = Quaternion {
        x: 11.0_f32,
        y: 13.0_f32,
        z: 15.0_f32,
        w: 17.0_f32,
    };
    axis = Vec3 {
        x: 0.0_f32,
        y: 1.0_f32,
        z: 0.0_f32,
    };
    expect_matrix(
        set_matrix([
            50176.0_f32,
            154784.0_f32,
            -171136.0_f32,
            0.0_f32,
            154784.0_f32,
            477481.0_f32,
            -527924.0_f32,
            0.0_f32,
            -171136.0_f32,
            -527924.0_f32,
            583696.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), None, None, None),
        0,
    );
    q = Quaternion {
        x: 11.0_f32,
        y: 13.0_f32,
        z: 15.0_f32,
        w: 17.0_f32,
    };
    axis = Vec3 {
        x: 1.0_f32,
        y: 0.0_f32,
        z: 0.0_f32,
    };
    expect_matrix(
        set_matrix([
            619369.0_f32,
            -626452.0_f32,
            88144.0_f32,
            0.0_f32,
            -626452.0_f32,
            633616.0_f32,
            -89152.0_f32,
            0.0_f32,
            88144.0_f32,
            -89152.0_f32,
            12544.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            0.0_f32,
            1.0_f32,
        ]),
        Matrix::transformation(None, Some(q), Some(axis), None, None, None),
        0,
    );
}
