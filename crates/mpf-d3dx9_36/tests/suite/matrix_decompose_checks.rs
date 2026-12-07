//! `D3DXMatrixDecompose` checks of Wine's `test_Matrix_Decompose` in
//! `dlls/d3dx9_36/tests/math.c`, with the same matrices, expectations and ULP tolerances.
//! Generated from the C source, then formatted with rustfmt.

use crate::common::{
    c_double_to_float, compare_quaternion, expect_quaternion, expect_vec3, set_matrix,
};
use mpf_d3dx9_36::{Quaternion, Vec3};

#[test]
fn decompose_case_1() {
    let pm = set_matrix([
        -9.23879206e-01_f32,
        2.70598471e-01_f32,
        -2.70598441e-01_f32,
        0.00000000e+00_f32,
        -2.70598412e-01_f32,
        3.80604863e-02_f32,
        9.61939573e-01_f32,
        0.00000000e+00_f32,
        2.70598441e-01_f32,
        9.61939573e-01_f32,
        3.80603075e-02_f32,
        0.00000000e+00_f32,
        -5.00000000e+00_f32,
        0.00000000e+00_f32,
        1.00000000e+01_f32,
        1.00000000e+00_f32,
    ]);
    let exp_scale = Vec3 {
        x: 9.99999881e-01_f32,
        y: 9.99999881e-01_f32,
        z: 9.99999881e-01_f32,
    };
    let exp_rotation = Quaternion {
        x: 2.14862776e-08_f32,
        y: 6.93519890e-01_f32,
        z: 6.93519890e-01_f32,
        w: 1.95090637e-01_f32,
    };
    let exp_translation = Vec3 {
        x: -5.0_f32,
        y: 0.0_f32,
        z: 10.0_f32,
    };
    let (got_scale, got_rotation, got_translation) = pm.decompose();
    expect_vec3(exp_scale, got_scale, 1);
    expect_quaternion(
        exp_rotation,
        got_rotation.expect("D3DXMatrixDecompose gives a rotation for a non-singular scale"),
        1,
    );
    expect_vec3(exp_translation, got_translation, 0);
}

#[test]
fn decompose_case_2() {
    let pm = set_matrix([
        -2.255813_f32,
        1.302327_f32,
        1.488371_f32,
        0.0_f32,
        1.302324_f32,
        -0.7209296_f32,
        2.604651_f32,
        0.0_f32,
        1.488373_f32,
        2.60465_f32,
        -0.02325551_f32,
        0.0_f32,
        1.0_f32,
        2.0_f32,
        3.0_f32,
        1.0_f32,
    ]);
    let exp_scale = Vec3 {
        x: 2.99999928e+00_f32,
        y: 2.99999905e+00_f32,
        z: 2.99999952e+00_f32,
    };
    let exp_rotation = Quaternion {
        x: 3.52180451e-01_f32,
        y: 6.16315663e-01_f32,
        z: 7.04360664e-01_f32,
        w: 3.38489343e-07_f32,
    };
    let exp_translation = Vec3 {
        x: 1.0_f32,
        y: 2.0_f32,
        z: 3.0_f32,
    };
    let (got_scale, got_rotation, got_translation) = pm.decompose();
    expect_vec3(exp_scale, got_scale, 0);
    expect_quaternion(
        exp_rotation,
        got_rotation.expect("D3DXMatrixDecompose gives a rotation for a non-singular scale"),
        2,
    );
    expect_vec3(exp_translation, got_translation, 0);
}

#[test]
fn decompose_case_3() {
    let pm = set_matrix([
        2.427051_f32,
        0.0_f32,
        -1.763355_f32,
        0.0_f32,
        0.0_f32,
        3.0_f32,
        0.0_f32,
        0.0_f32,
        1.763355_f32,
        0.0_f32,
        2.427051_f32,
        0.0_f32,
        5.0_f32,
        5.0_f32,
        5.0_f32,
        1.0_f32,
    ]);
    let exp_scale = Vec3 {
        x: 2.99999976e+00_f32,
        y: 3.00000000e+00_f32,
        z: 2.99999976e+00_f32,
    };
    let exp_rotation = Quaternion {
        x: 0.00000000e+00_f32,
        y: 3.09016883e-01_f32,
        z: 0.00000000e+00_f32,
        w: 9.51056540e-01_f32,
    };
    let exp_translation = Vec3 {
        x: 5.0_f32,
        y: 5.0_f32,
        z: 5.0_f32,
    };
    let (got_scale, got_rotation, got_translation) = pm.decompose();
    expect_vec3(exp_scale, got_scale, 1);
    expect_quaternion(
        exp_rotation,
        got_rotation.expect("D3DXMatrixDecompose gives a rotation for a non-singular scale"),
        1,
    );
    expect_vec3(exp_translation, got_translation, 0);
}

#[test]
fn decompose_case_4() {
    let pm = set_matrix([
        -9.23879206e-01_f32,
        2.70598471e-01_f32,
        -2.70598441e-01_f32,
        0.00000000e+00_f32,
        -2.70598412e-01_f32,
        3.80604863e-02_f32,
        9.61939573e-01_f32,
        0.00000000e+00_f32,
        2.70598441e-01_f32,
        9.61939573e-01_f32,
        3.80603075e-02_f32,
        0.00000000e+00_f32,
        -5.00000000e+00_f32,
        0.00000000e+00_f32,
        1.00000000e+01_f32,
        1.00000000e+00_f32,
    ]);
    let exp_scale = Vec3 {
        x: 9.99999881e-01_f32,
        y: 9.99999881e-01_f32,
        z: 9.99999881e-01_f32,
    };
    let exp_rotation = Quaternion {
        x: 2.14862776e-08_f32,
        y: 6.93519890e-01_f32,
        z: 6.93519890e-01_f32,
        w: 1.95090637e-01_f32,
    };
    let exp_translation = Vec3 {
        x: -5.0_f32,
        y: 0.0_f32,
        z: 10.0_f32,
    };
    let (got_scale, got_rotation, got_translation) = pm.decompose();
    expect_vec3(exp_scale, got_scale, 1);
    expect_quaternion(
        exp_rotation,
        got_rotation.expect("D3DXMatrixDecompose gives a rotation for a non-singular scale"),
        1,
    );
    expect_vec3(exp_translation, got_translation, 0);
}

#[test]
fn decompose_case_5() {
    let pm = set_matrix([
        -9.23878908e-01_f32,
        2.70598322e-01_f32,
        -2.70598352e-01_f32,
        0.00000000e+00_f32,
        -5.41196704e-01_f32,
        7.61209577e-02_f32,
        1.92387879e+00_f32,
        0.00000000e+00_f32,
        8.11795175e-01_f32,
        2.88581824e+00_f32,
        1.14180908e-01_f32,
        0.00000000e+00_f32,
        -5.00000000e+00_f32,
        0.00000000e+00_f32,
        1.00000000e+01_f32,
        1.00000000e+00_f32,
    ]);
    let exp_scale = Vec3 {
        x: 9.99999583e-01_f32,
        y: 1.99999940e+00_f32,
        z: 2.99999928e+00_f32,
    };
    let exp_rotation = Quaternion {
        x: 1.07431388e-08_f32,
        y: 6.93519890e-01_f32,
        z: 6.93519831e-01_f32,
        w: 1.95090622e-01_f32,
    };
    let exp_translation = Vec3 {
        x: -5.0_f32,
        y: 0.0_f32,
        z: 10.0_f32,
    };
    let (got_scale, got_rotation, got_translation) = pm.decompose();
    expect_vec3(exp_scale, got_scale, 1);
    let got = got_rotation.expect("D3DXMatrixDecompose gives a rotation for a non-singular scale");
    let mut equal = compare_quaternion(exp_rotation, got, 1);
    equal |= compare_quaternion(
        Quaternion {
            x: 0.0,
            ..exp_rotation
        },
        got,
        2,
    );
    assert!(equal, "got unexpected quaternion {got:?}");
    expect_vec3(exp_translation, got_translation, 0);
}

#[test]
fn decompose_case_6() {
    let pm = set_matrix([
        0.7156004_f32,
        -0.6612288_f32,
        -0.2251499_f32,
        0.0_f32,
        -0.5098283_f32,
        -0.7147621_f32,
        0.4787385_f32,
        0.0_f32,
        -0.4774843_f32,
        -0.2277977_f32,
        -0.8485972_f32,
        0.0_f32,
        -5.0_f32,
        0.0_f32,
        10.0_f32,
        1.0_f32,
    ]);
    let exp_scale = Vec3 {
        x: 9.99999940e-01_f32,
        y: 1.00000012e+00_f32,
        z: 1.00000012e+00_f32,
    };
    let exp_rotation = Quaternion {
        x: 9.05394852e-01_f32,
        y: -3.23355347e-01_f32,
        z: -1.94013178e-01_f32,
        w: 1.95090592e-01_f32,
    };
    let exp_translation = Vec3 {
        x: -5.0_f32,
        y: 0.0_f32,
        z: 10.0_f32,
    };
    let (got_scale, got_rotation, got_translation) = pm.decompose();
    expect_vec3(exp_scale, got_scale, 0);
    expect_quaternion(
        exp_rotation,
        got_rotation.expect("D3DXMatrixDecompose gives a rotation for a non-singular scale"),
        1,
    );
    expect_vec3(exp_translation, got_translation, 0);
}

#[test]
fn decompose_case_7() {
    let pm = set_matrix([
        0.06554436_f32,
        -0.9617381_f32,
        0.2660144_f32,
        0.0_f32,
        -0.6873012_f32,
        -0.2367795_f32,
        -0.6866967_f32,
        0.0_f32,
        0.7234092_f32,
        -0.1378230_f32,
        -0.6765233_f32,
        0.0_f32,
        -5.0_f32,
        0.0_f32,
        10.0_f32,
        1.0_f32,
    ]);
    let exp_scale = Vec3 {
        x: 9.99999940e-01_f32,
        y: 9.99999940e-01_f32,
        z: 9.99999881e-01_f32,
    };
    let exp_rotation = Quaternion {
        x: 7.03357518e-01_f32,
        y: -5.86131275e-01_f32,
        z: 3.51678789e-01_f32,
        w: -1.95090577e-01_f32,
    };
    let exp_translation = Vec3 {
        x: -5.0_f32,
        y: 0.0_f32,
        z: 10.0_f32,
    };
    let (got_scale, got_rotation, got_translation) = pm.decompose();
    expect_vec3(exp_scale, got_scale, 1);
    expect_quaternion(
        exp_rotation,
        got_rotation.expect("D3DXMatrixDecompose gives a rotation for a non-singular scale"),
        2,
    );
    expect_vec3(exp_translation, got_translation, 0);
}

#[test]
fn decompose_case_8() {
    let pm = set_matrix([
        7.12104797e+00_f32,
        5.88348627e+00_f32,
        1.18184204e+01_f32,
        0.00000000e+00_f32,
        -5.88348627e+00_f32,
        -1.06065865e+01_f32,
        8.82523155e+00_f32,
        0.00000000e+00_f32,
        1.18184204e+01_f32,
        -8.82523251e+00_f32,
        -2.72764111e+00_f32,
        0.00000000e+00_f32,
        -5.00000000e+00_f32,
        0.00000000e+00_f32,
        2.00000000e+00_f32,
        1.00000000e+00_f32,
    ]);
    let exp_scale = Vec3 {
        x: 1.49999933e+01_f32,
        y: 1.49999933e+01_f32,
        z: 1.49999943e+01_f32,
    };
    let exp_rotation = Quaternion {
        x: 7.68714130e-01_f32,
        y: 0.00000000e+00_f32,
        z: 5.12475967e-01_f32,
        w: 3.82683903e-01_f32,
    };
    let exp_translation = Vec3 {
        x: -5.0_f32,
        y: 0.0_f32,
        z: 2.0_f32,
    };
    let (got_scale, got_rotation, got_translation) = pm.decompose();
    expect_vec3(exp_scale, got_scale, 0);
    expect_quaternion(
        exp_rotation,
        got_rotation.expect("D3DXMatrixDecompose gives a rotation for a non-singular scale"),
        1,
    );
    expect_vec3(exp_translation, got_translation, 0);
}

#[test]
fn decompose_case_9() {
    let pm = set_matrix([
        0.0_f32,
        0.0_f32,
        0.0_f32,
        0.0_f32,
        4.0_f32,
        -10.60660_f32,
        8.8252320_f32,
        0.0_f32,
        5.0_f32,
        -8.825232_f32,
        c_double_to_float(2.727645_f64),
        0.0_f32,
        -5.0_f32,
        6.0_f32,
        3.0_f32,
        1.0_f32,
    ]);
    assert!(pm.decompose().1.is_none());
}
