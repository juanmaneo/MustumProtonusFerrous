use mpf_d3dx9_36::{Matrix, Quaternion, Vec3, Viewport};

// D3DX_PI is Wine's literal 3.14159265358979323846f; `core::f32::consts::PI` is the same value.
pub(crate) const D3DX_PI: f32 = core::f32::consts::PI;

pub(crate) const WINE_VIEWPORT: Viewport = Viewport {
    x: 10,
    y: 5,
    width: 800,
    height: 680,
    min_z: 0.2,
    max_z: 0.9,
};

/// A C `double` literal stored in a `float`: rounded to `f32` from the `f64` value, as C does, so
/// Wine's literals are reproduced bit for bit.
// The narrowing is the point of the helper; the value is the C literal being mirrored.
#[allow(clippy::cast_possible_truncation)]
pub(crate) fn c_double_to_float(value: f64) -> f32 {
    value as f32
}

pub(crate) fn ulps_apart(left: f32, right: f32) -> u32 {
    let order = |value: f32| {
        let bits = i32::from_ne_bytes(value.to_bits().to_ne_bytes());
        if bits < 0 {
            i32::MIN.wrapping_sub(bits)
        } else {
            bits
        }
    };
    order(left).wrapping_sub(order(right)).unsigned_abs()
}

pub(crate) fn set_matrix(values: [f32; 16]) -> Matrix {
    Matrix {
        m: std::array::from_fn(|row| std::array::from_fn(|column| values[4 * row + column])),
    }
}

pub(crate) fn wine_mat() -> Matrix {
    set_matrix([
        1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0,
    ])
}

pub(crate) fn wine_view() -> Matrix {
    set_matrix([
        10.0, 5.0, 7.0, 8.0, 11.0, 20.0, 16.0, 33.0, 19.0, -21.0, 30.0, 43.0, 2.0, 3.0, -4.0, -40.0,
    ])
}

pub(crate) fn wine_world() -> Matrix {
    set_matrix([
        21.0, 2.0, 3.0, 4.0, 5.0, 23.0, 7.0, 8.0, -8.0, -7.0, 25.0, -5.0, -4.0, -3.0, -2.0, 27.0,
    ])
}

pub(crate) fn wine_projection() -> Matrix {
    Matrix::perspective_fov_lh(D3DX_PI / 4.0, 20.0 / 17.0, 1.0, 1000.0)
}

/// Wine's `expect_mat`: every element must be within `max_ulps` of the expected one.
pub(crate) fn expect_matrix(expected: Matrix, got: Matrix, max_ulps: u32) {
    for row in 0..4 {
        for column in 0..4 {
            let distance = ulps_apart(expected.m[row][column], got.m[row][column]);
            assert!(
                distance <= max_ulps,
                "matrix element [{row}][{column}]: expected {:?}, got {:?}, {distance} ulps apart, allowed {max_ulps}",
                expected.m[row][column],
                got.m[row][column],
            );
        }
    }
}

/// Wine's `expect_vec3`: every component must be within `max_ulps` of the expected one.
pub(crate) fn expect_vec3(expected: Vec3, got: Vec3, max_ulps: u32) {
    assert!(
        ulps_apart(expected.x, got.x) <= max_ulps
            && ulps_apart(expected.y, got.y) <= max_ulps
            && ulps_apart(expected.z, got.z) <= max_ulps,
        "expected {expected:?}, got {got:?}, allowed {max_ulps} ulps",
    );
}

/// Wine's `compare_quaternion`: true when every component is within `max_ulps`.
pub(crate) fn compare_quaternion(expected: Quaternion, got: Quaternion, max_ulps: u32) -> bool {
    ulps_apart(expected.x, got.x) <= max_ulps
        && ulps_apart(expected.y, got.y) <= max_ulps
        && ulps_apart(expected.z, got.z) <= max_ulps
        && ulps_apart(expected.w, got.w) <= max_ulps
}

/// Wine's `expect_quaternion`: every component must be within `max_ulps` of the expected one.
pub(crate) fn expect_quaternion(expected: Quaternion, got: Quaternion, max_ulps: u32) {
    assert!(
        compare_quaternion(expected, got, max_ulps),
        "expected {expected:?}, got {got:?}, allowed {max_ulps} ulps",
    );
}
