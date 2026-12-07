//! `D3DXVector3Test` of Wine's `dlls/d3dx9_36/tests/math.c`, with the same inputs, expectations
//! and ULP tolerances. The matrices and viewport are shared with the `*Array` checks.

use crate::common::{ulps_apart, wine_mat, wine_projection, wine_view, wine_world, WINE_VIEWPORT};
use mpf_d3dx9_36::*;

fn expect_vec3(expected: Vec3, actual: Vec3, ulps: u32) {
    let close = [
        (expected.x, actual.x),
        (expected.y, actual.y),
        (expected.z, actual.z),
    ]
    .iter()
    .all(|&(left, right)| ulps_apart(left, right) <= ulps);
    assert!(
        close,
        "expected {expected:?}, got {actual:?} (more than {ulps} ulps)"
    );
}

const fn vec3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3 { x, y, z }
}

const U: Vec3 = vec3(9.0, 6.0, 2.0);
const V: Vec3 = vec3(2.0, -3.0, -4.0);
const W: Vec3 = vec3(3.0, -5.0, 7.0);
const X: Vec3 = vec3(4.0, 1.0, 11.0);
const SCALE: f32 = -6.5;

const PROJECTED: Vec3 = vec3(1_135.721_9, 147.086_91, 0.153_412);
const UNPROJECTED: Vec3 = vec3(-2.913411, 1.593215, 0.380724);

fn expect_float(expected: f32, got: f32, ulps: u32) {
    assert!(
        ulps_apart(expected, got) <= ulps,
        "expected {expected}, got {got} (more than {ulps} ulps)"
    );
}

fn expect_vec4(expected: Vec4, got: Vec4, ulps: u32) {
    let close = [
        (expected.x, got.x),
        (expected.y, got.y),
        (expected.z, got.z),
        (expected.w, got.w),
    ]
    .iter()
    .all(|&(e, g)| ulps_apart(e, g) <= ulps);
    assert!(
        close,
        "expected {expected:?}, got {got:?} (more than {ulps} ulps)"
    );
}

fn assert_bits(expected: Vec3, got: Vec3) {
    assert_eq!(
        [expected.x, expected.y, expected.z].map(f32::to_bits),
        [got.x, got.y, got.z].map(f32::to_bits),
        "expected {expected:?}, got {got:?}"
    );
}

#[test]
fn add() {
    expect_vec3(vec3(11.0, 3.0, -2.0), U + V, 0);
}

#[test]
fn subtract() {
    expect_vec3(vec3(7.0, 9.0, 6.0), U.subtract(V), 0);
}

#[test]
fn scale() {
    expect_vec3(vec3(-58.5, -39.0, -13.0), U.scale(SCALE), 0);
}

#[test]
fn lerp() {
    expect_vec3(vec3(54.5, 64.5, 41.0), U.lerp(V, SCALE), 0);
}

#[test]
fn maximize() {
    expect_vec3(U, U.maximize(V), 0);
    expect_vec3(U, V.maximize(U), 0);
}

#[test]
fn minimize() {
    expect_vec3(V, U.minimize(V), 0);
    expect_vec3(V, V.minimize(U), 0);
}

#[test]
fn maximize_and_minimize_keep_second_operand_on_ties() {
    let zero = vec3(0.0, 0.0, 0.0);
    let neg_zero = vec3(-0.0, -0.0, -0.0);
    assert_bits(neg_zero, zero.maximize(neg_zero));
    assert_bits(zero, neg_zero.maximize(zero));
    assert_bits(neg_zero, zero.minimize(neg_zero));
    assert_bits(zero, neg_zero.minimize(zero));
}

#[test]
fn maximize_and_minimize_keep_second_operand_on_nan() {
    let nan = vec3(f32::NAN, f32::NAN, f32::NAN);
    let one = vec3(1.0, 1.0, 1.0);
    assert_bits(one, nan.maximize(one));
    assert_bits(one, nan.minimize(one));

    let maximized_nan = one.maximize(nan);
    assert!(maximized_nan.x.is_nan() && maximized_nan.y.is_nan() && maximized_nan.z.is_nan());
    let minimized_nan = one.minimize(nan);
    assert!(minimized_nan.x.is_nan() && minimized_nan.y.is_nan() && minimized_nan.z.is_nan());
}

#[test]
fn bary_centric() {
    expect_vec3(vec3(-35.0, -67.0, 15.0), U.bary_centric(V, W, 2.0, 5.0), 0);
}

#[test]
fn catmull_rom() {
    expect_vec3(
        vec3(1458.0, 22.1875, 4141.375),
        U.catmull_rom(V, W, X, SCALE),
        0,
    );
}

#[test]
fn hermite() {
    expect_vec3(
        vec3(-6045.75, -6650.0, 1358.875),
        U.hermite(V, W, X, SCALE),
        0,
    );
}

#[test]
fn cross() {
    let cross = U.cross(V);
    expect_vec3(vec3(-18.0, 40.0, -39.0), cross, 0);
    expect_vec3(vec3(-277.0, -150.0, -26.0), cross.cross(V), 0);
}

#[test]
fn dot() {
    expect_float(-8.0, U.dot(V), 0);
}

#[test]
fn length() {
    expect_float(11.0, U.length(), 0);
}

#[test]
fn length_sq() {
    expect_float(121.0, U.length_sq(), 0);
}

#[test]
fn normalize() {
    expect_vec3(vec3(9.0 / 11.0, 6.0 / 11.0, 2.0 / 11.0), U.normalize(), 1);
    expect_vec3(vec3(0.0, 0.0, 0.0), vec3(0.0, 0.0, 0.0).normalize(), 0);
}

#[test]
fn transform() {
    expect_vec4(
        Vec4 {
            x: 70.0,
            y: 88.0,
            z: 106.0,
            w: 124.0,
        },
        U.transform(wine_mat()),
        0,
    );
}

#[test]
fn transform_coord() {
    expect_vec3(
        vec3(70.0 / 124.0, 88.0 / 124.0, 106.0 / 124.0),
        U.transform_coord(wine_mat()),
        1,
    );
}

#[test]
fn transform_normal() {
    expect_vec3(vec3(57.0, 74.0, 91.0), U.transform_normal(wine_mat()), 0);
}

#[test]
fn project() {
    let vp = Some(WINE_VIEWPORT);
    let proj = wine_projection();
    let view = wine_view();
    let world = wine_world();
    expect_vec3(
        PROJECTED,
        U.project(vp, Some(proj), Some(view), Some(world)),
        32,
    );
    expect_vec3(
        PROJECTED,
        U.project(vp, Some(proj), Some(world.multiply(view)), None),
        32,
    );
    expect_vec3(
        PROJECTED,
        U.project(vp, None, Some(view.multiply(proj)), Some(world)),
        32,
    );
    expect_vec3(
        PROJECTED,
        U.project(vp, Some(proj), None, Some(world.multiply(view))),
        32,
    );
    expect_vec3(
        vec3(4010.0, -1695.0, 1.6),
        U.project(vp, None, None, None),
        2,
    );
    expect_vec3(
        vec3(1.814305, 0.582097, -0.066555),
        U.project(None, Some(proj), Some(view), Some(world)),
        64,
    );
}

#[test]
fn unproject() {
    let vp = Some(WINE_VIEWPORT);
    let proj = wine_projection();
    let view = wine_view();
    let world = wine_world();
    expect_vec3(
        UNPROJECTED,
        U.unproject(vp, Some(proj), Some(view), Some(world)),
        16,
    );
    expect_vec3(
        UNPROJECTED,
        U.unproject(vp, Some(proj), Some(world.multiply(view)), None),
        16,
    );
    expect_vec3(
        UNPROJECTED,
        U.unproject(vp, None, Some(view.multiply(proj)), Some(world)),
        32,
    );
    expect_vec3(
        UNPROJECTED,
        U.unproject(vp, Some(proj), None, Some(world.multiply(view))),
        16,
    );
    expect_vec3(
        vec3(-1.0025, 0.997059, 2.571429),
        U.unproject(vp, None, None, None),
        4,
    );
    expect_vec3(
        vec3(-11.018396, 3.218991, 1.380329),
        U.unproject(None, Some(proj), Some(view), Some(world)),
        8,
    );
}

#[test]
fn singular_project_and_unproject_use_the_unmodified_product() {
    let singular = Matrix::scaling(0.0, 2.0, 3.0);
    expect_vec3(
        vec3(0.0, 12.0, 6.0),
        U.project(None, Some(singular), None, None),
        0,
    );
    expect_vec3(
        vec3(0.0, 12.0, 6.0),
        U.unproject(None, Some(singular), None, None),
        0,
    );
}
