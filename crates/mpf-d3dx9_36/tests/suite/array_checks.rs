//! `test_D3DXVec_Array` of Wine's `dlls/d3dx9_36/tests/math.c`, with the same inputs,
//! expectations and ULP tolerances. The Wine test runs on a buffer whose first and last slots
//! must stay zero, so the output starts one stride into a seven-slot buffer. The other checks
//! cover what the Wine test does not: bit-exact agreement with the scalar methods, untouched
//! gap bytes, zero-element calls, and the buffer-length panics.

use crate::common::{ulps_apart, wine_mat, wine_projection, wine_view, wine_world, WINE_VIEWPORT};
use mpf_d3dx9_36::*;

const ELEMENTS: u32 = 5;
const STRIDE: u32 = 16;
const SLOTS: usize = 7;

/// Element `i` of `inp_vec`: `(i, 5 - i, i, 5 - i)`.
fn input_components(i: usize) -> [f32; 4] {
    let f = i as f32;
    [f, 5.0 - f, f, 5.0 - f]
}

/// `inp_vec` of the Wine test, one `D3DXVECTOR4` per 16-byte stride.
fn input_bytes() -> Vec<u8> {
    (0..ELEMENTS as usize)
        .flat_map(|i| input_components(i).into_iter().flat_map(f32::to_le_bytes))
        .collect()
}

fn vec2_at(i: usize) -> Vec2 {
    let [x, y, _, _] = input_components(i);
    Vec2 { x, y }
}

fn vec3_at(i: usize) -> Vec3 {
    let [x, y, z, _] = input_components(i);
    Vec3 { x, y, z }
}

fn vec4_at(i: usize) -> Vec4 {
    let [x, y, z, w] = input_components(i);
    Vec4 { x, y, z, w }
}

fn plane_at(i: usize) -> Plane {
    let [a, b, c, d] = input_components(i);
    Plane { a, b, c, d }
}

fn vec2_components(v: Vec2) -> [f32; 4] {
    [v.x, v.y, 0.0, 0.0]
}

fn vec3_components(v: Vec3) -> [f32; 4] {
    [v.x, v.y, v.z, 0.0]
}

fn vec4_components(v: Vec4) -> [f32; 4] {
    [v.x, v.y, v.z, v.w]
}

fn plane_components(p: Plane) -> [f32; 4] {
    [p.a, p.b, p.c, p.d]
}

fn f32_at(bytes: &[u8], at: usize) -> f32 {
    f32::from_le_bytes(bytes[at..at + 4].try_into().expect("a four byte slice"))
}

/// The four components of the output slot at `index`. A `Vec2` or `Vec3` output leaves its
/// unused components as the zeros the buffer started with.
fn slot(out: &[u8], index: usize) -> [f32; 4] {
    std::array::from_fn(|c| f32_at(out, index * STRIDE as usize + 4 * c))
}

/// `expect_*` of the Wine test: slots 0 and 6 stay zero, and slots 1 to 5 are within `ulps`
/// of the expected rows.
fn expect_slots(expected: [[f32; 4]; 5], out: &[u8], ulps: u32) {
    assert_eq!(out.len(), SLOTS * STRIDE as usize);
    assert!(
        [slot(out, 0), slot(out, 6)]
            .iter()
            .flatten()
            .all(|f| f.to_bits() == 0),
        "slots 0 and 6 must stay zero"
    );
    for (i, row) in expected.iter().enumerate() {
        for (c, (e, g)) in row.iter().zip(slot(out, i + 1)).enumerate() {
            assert!(
                ulps_apart(*e, g) <= ulps,
                "slot {}, component {c}: expected {e}, got {g} (more than {ulps} ulps)",
                i + 1
            );
        }
    }
}

/// Runs `call` on a zeroed five-slot buffer and checks every slot bit for bit against
/// `expected`.
fn expect_bits_after(call: impl FnOnce(&mut [u8]), expected: impl Fn(usize) -> [f32; 4]) {
    let mut out = vec![0u8; ELEMENTS as usize * STRIDE as usize];
    call(&mut out);
    for i in 0..ELEMENTS as usize {
        assert_eq!(
            slot(&out, i).map(f32::to_bits),
            expected(i).map(f32::to_bits),
            "element {i}"
        );
    }
}

#[test]
fn wine_vec2_transform_array() {
    let mut out = vec![0u8; SLOTS * STRIDE as usize];
    vec2_transform_array(
        &mut out[STRIDE as usize..],
        STRIDE,
        &input_bytes(),
        STRIDE,
        wine_mat(),
        ELEMENTS,
    );
    expect_slots(
        [
            [38.0, 44.0, 50.0, 56.0],
            [34.0, 40.0, 46.0, 52.0],
            [30.0, 36.0, 42.0, 48.0],
            [26.0, 32.0, 38.0, 44.0],
            [22.0, 28.0, 34.0, 40.0],
        ],
        &out,
        0,
    );
}

#[test]
fn wine_vec2_transform_coord_array() {
    let mut out = vec![0u8; SLOTS * STRIDE as usize];
    vec2_transform_coord_array(
        &mut out[STRIDE as usize..],
        STRIDE,
        &input_bytes(),
        STRIDE,
        wine_mat(),
        ELEMENTS,
    );
    expect_slots(
        [
            [0.678571403, 0.785714269, 0.0, 0.0],
            [0.653846204, 0.769230783, 0.0, 0.0],
            [0.625, 0.75, 0.0, 0.0],
            [0.590909123, 0.727272749, 0.0, 0.0],
            [0.549999952, 0.699999928, 0.0, 0.0],
        ],
        &out,
        1,
    );
}

#[test]
fn wine_vec2_transform_normal_array() {
    let mut out = vec![0u8; SLOTS * STRIDE as usize];
    vec2_transform_normal_array(
        &mut out[STRIDE as usize..],
        STRIDE,
        &input_bytes(),
        STRIDE,
        wine_mat(),
        ELEMENTS,
    );
    expect_slots(
        [
            [25.0, 30.0, 0.0, 0.0],
            [21.0, 26.0, 0.0, 0.0],
            [17.0, 22.0, 0.0, 0.0],
            [13.0, 18.0, 0.0, 0.0],
            [9.0, 14.0, 0.0, 0.0],
        ],
        &out,
        0,
    );
}

#[test]
fn wine_vec3_transform_array() {
    let mut out = vec![0u8; SLOTS * STRIDE as usize];
    vec3_transform_array(
        &mut out[STRIDE as usize..],
        STRIDE,
        &input_bytes(),
        STRIDE,
        wine_mat(),
        ELEMENTS,
    );
    expect_slots(
        [
            [38.0, 44.0, 50.0, 56.0],
            [43.0, 50.0, 57.0, 64.0],
            [48.0, 56.0, 64.0, 72.0],
            [53.0, 62.0, 71.0, 80.0],
            [58.0, 68.0, 78.0, 88.0],
        ],
        &out,
        0,
    );
}

#[test]
fn wine_vec3_transform_coord_array() {
    let mut out = vec![0u8; SLOTS * STRIDE as usize];
    vec3_transform_coord_array(
        &mut out[STRIDE as usize..],
        STRIDE,
        &input_bytes(),
        STRIDE,
        wine_mat(),
        ELEMENTS,
    );
    expect_slots(
        [
            [0.678571403, 0.785714269, 0.892857075, 0.0],
            [0.67187494, 0.78124994, 0.89062494, 0.0],
            [0.666666627, 0.777777731, 0.888888836, 0.0],
            [0.662499964, 0.774999976, 0.887499928, 0.0],
            [0.659090877, 0.772727251, 0.886363566, 0.0],
        ],
        &out,
        1,
    );
}

#[test]
fn wine_vec3_transform_normal_array() {
    let mut out = vec![0u8; SLOTS * STRIDE as usize];
    vec3_transform_normal_array(
        &mut out[STRIDE as usize..],
        STRIDE,
        &input_bytes(),
        STRIDE,
        wine_mat(),
        ELEMENTS,
    );
    expect_slots(
        [
            [25.0, 30.0, 35.0, 0.0],
            [30.0, 36.0, 42.0, 0.0],
            [35.0, 42.0, 49.0, 0.0],
            [40.0, 48.0, 56.0, 0.0],
            [45.0, 54.0, 63.0, 0.0],
        ],
        &out,
        0,
    );
}

#[test]
fn wine_vec3_project_array() {
    let mut out = vec![0u8; SLOTS * STRIDE as usize];
    vec3_project_array(
        &mut out[STRIDE as usize..],
        STRIDE,
        &input_bytes(),
        STRIDE,
        Some(WINE_VIEWPORT),
        Some(wine_projection()),
        Some(wine_view()),
        Some(wine_world()),
        ELEMENTS,
    );
    expect_slots(
        [
            [1089.5542, -226.590622, 0.215272754, 0.0],
            [1068.90344, 103.085144, 0.18304956, 0.0],
            [1051.77905, 376.46228, 0.15632908, 0.0],
            [1037.34888, 606.827393, 0.133812696, 0.0],
            [1025.02356, 803.591248, 0.114580572, 0.0],
        ],
        &out,
        8,
    );
}

#[test]
fn wine_vec3_unproject_array() {
    let mut out = vec![0u8; SLOTS * STRIDE as usize];
    vec3_unproject_array(
        &mut out[STRIDE as usize..],
        STRIDE,
        &input_bytes(),
        STRIDE,
        Some(WINE_VIEWPORT),
        Some(wine_projection()),
        Some(wine_view()),
        Some(wine_world()),
        ELEMENTS,
    );
    expect_slots(
        [
            [-6.12403107, 3.22536016, 0.620571136, 0.0],
            [-3.80710936, 2.04657936, 0.446894377, 0.0],
            [-2.92283988, 1.59668946, 0.380609393, 0.0],
            [-2.45622563, 1.35928988, 0.345631927, 0.0],
            [-2.16789746, 1.21259713, 0.324018806, 0.0],
        ],
        &out,
        4,
    );
}

#[test]
fn wine_vec4_transform_array() {
    let mut out = vec![0u8; SLOTS * STRIDE as usize];
    vec4_transform_array(
        &mut out[STRIDE as usize..],
        STRIDE,
        &input_bytes(),
        STRIDE,
        wine_mat(),
        ELEMENTS,
    );
    expect_slots(
        [
            [90.0, 100.0, 110.0, 120.0],
            [82.0, 92.0, 102.0, 112.0],
            [74.0, 84.0, 94.0, 104.0],
            [66.0, 76.0, 86.0, 96.0],
            [58.0, 68.0, 78.0, 88.0],
        ],
        &out,
        0,
    );
}

#[test]
fn wine_plane_transform_array() {
    let mut out = vec![0u8; SLOTS * STRIDE as usize];
    plane_transform_array(
        &mut out[STRIDE as usize..],
        STRIDE,
        &input_bytes(),
        STRIDE,
        wine_mat(),
        ELEMENTS,
    );
    expect_slots(
        [
            [90.0, 100.0, 110.0, 120.0],
            [82.0, 92.0, 102.0, 112.0],
            [74.0, 84.0, 94.0, 104.0],
            [66.0, 76.0, 86.0, 96.0],
            [58.0, 68.0, 78.0, 88.0],
        ],
        &out,
        0,
    );
}

#[test]
fn array_functions_match_scalar_methods_bit_for_bit() {
    let mat = wine_mat();
    let (vp, proj, view, world) = (
        Some(WINE_VIEWPORT),
        Some(wine_projection()),
        Some(wine_view()),
        Some(wine_world()),
    );
    let input = input_bytes();

    expect_bits_after(
        |out| vec2_transform_array(out, STRIDE, &input, STRIDE, mat, ELEMENTS),
        |i| vec4_components(vec2_at(i).transform(mat)),
    );
    expect_bits_after(
        |out| vec2_transform_coord_array(out, STRIDE, &input, STRIDE, mat, ELEMENTS),
        |i| vec2_components(vec2_at(i).transform_coord(mat)),
    );
    expect_bits_after(
        |out| vec2_transform_normal_array(out, STRIDE, &input, STRIDE, mat, ELEMENTS),
        |i| vec2_components(vec2_at(i).transform_normal(mat)),
    );
    expect_bits_after(
        |out| vec3_transform_array(out, STRIDE, &input, STRIDE, mat, ELEMENTS),
        |i| vec4_components(vec3_at(i).transform(mat)),
    );
    expect_bits_after(
        |out| vec3_transform_coord_array(out, STRIDE, &input, STRIDE, mat, ELEMENTS),
        |i| vec3_components(vec3_at(i).transform_coord(mat)),
    );
    expect_bits_after(
        |out| vec3_transform_normal_array(out, STRIDE, &input, STRIDE, mat, ELEMENTS),
        |i| vec3_components(vec3_at(i).transform_normal(mat)),
    );
    expect_bits_after(
        |out| vec3_project_array(out, STRIDE, &input, STRIDE, vp, proj, view, world, ELEMENTS),
        |i| vec3_components(vec3_at(i).project(vp, proj, view, world)),
    );
    expect_bits_after(
        |out| vec3_unproject_array(out, STRIDE, &input, STRIDE, vp, proj, view, world, ELEMENTS),
        |i| vec3_components(vec3_at(i).unproject(vp, proj, view, world)),
    );
    expect_bits_after(
        |out| vec4_transform_array(out, STRIDE, &input, STRIDE, mat, ELEMENTS),
        |i| vec4_components(vec4_at(i).transform(mat)),
    );
    expect_bits_after(
        |out| plane_transform_array(out, STRIDE, &input, STRIDE, mat, ELEMENTS),
        |i| plane_components(plane_at(i).transform(mat)),
    );
}

#[test]
fn strided_output_leaves_gap_bytes_untouched() {
    let mat = wine_mat();
    let mut input = vec![0x55u8; 4 * 20 + 12];
    for i in 0..ELEMENTS as usize {
        let v = vec3_at(i);
        for (c, value) in [v.x, v.y, v.z].into_iter().enumerate() {
            let at = i * 20 + 4 * c;
            input[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
    }
    let mut out = vec![0xAAu8; 5 * 32];

    vec3_transform_coord_array(&mut out, 32, &input, 20, mat, ELEMENTS);

    for i in 0..ELEMENTS as usize {
        let at = i * 32;
        let got = std::array::from_fn::<f32, 3, _>(|c| f32_at(&out, at + 4 * c));
        let want = vec3_at(i).transform_coord(mat);
        assert_eq!(
            got.map(f32::to_bits),
            [want.x, want.y, want.z].map(f32::to_bits),
            "element {i}"
        );
        assert!(
            out[at + 12..at + 32].iter().all(|&b| b == 0xAA),
            "gap after element {i} was written"
        );
    }
    assert!(
        out[4 * 32 + 12..].iter().all(|&b| b == 0xAA),
        "bytes past the last element were written"
    );
}

#[test]
fn exact_length_buffers_are_accepted() {
    let input: Vec<u8> = (0..3)
        .flat_map(|i| {
            let f = i as f32;
            [f, 5.0 - f].into_iter().flat_map(f32::to_le_bytes)
        })
        .collect();
    let mut out = [0u8; 48];

    vec2_transform_array(&mut out, 16, &input, 8, wine_mat(), 3);

    for i in 0..3 {
        let f = i as f32;
        let want = vec4_components(Vec2 { x: f, y: 5.0 - f }.transform(wine_mat()));
        assert_eq!(
            slot(&out, i).map(f32::to_bits),
            want.map(f32::to_bits),
            "element {i}"
        );
    }
}

#[test]
fn zero_elements_accept_empty_buffers() {
    let mat = wine_mat();
    let (vp, proj, view, world) = (
        Some(WINE_VIEWPORT),
        Some(wine_projection()),
        Some(wine_view()),
        Some(wine_world()),
    );
    vec2_transform_array(&mut [], u32::MAX, &[], u32::MAX, mat, 0);
    vec2_transform_coord_array(&mut [], u32::MAX, &[], u32::MAX, mat, 0);
    vec2_transform_normal_array(&mut [], u32::MAX, &[], u32::MAX, mat, 0);
    vec3_transform_array(&mut [], u32::MAX, &[], u32::MAX, mat, 0);
    vec3_transform_coord_array(&mut [], u32::MAX, &[], u32::MAX, mat, 0);
    vec3_transform_normal_array(&mut [], u32::MAX, &[], u32::MAX, mat, 0);
    vec3_project_array(&mut [], u32::MAX, &[], u32::MAX, vp, proj, view, world, 0);
    vec3_unproject_array(&mut [], u32::MAX, &[], u32::MAX, vp, proj, view, world, 0);
    vec4_transform_array(&mut [], u32::MAX, &[], u32::MAX, mat, 0);
    plane_transform_array(&mut [], u32::MAX, &[], u32::MAX, mat, 0);
}

#[test]
#[should_panic(expected = "output buffer too short")]
fn short_output_buffer_panics() {
    let mut out = [0u8; 15];
    vec2_transform_array(&mut out, 16, &input_bytes(), 16, wine_mat(), 1);
}

#[test]
#[should_panic(expected = "output buffer too short")]
fn strided_output_must_hold_the_last_element_in_full() {
    // Element 1 starts at byte 32 and needs 12 bytes, so 43 bytes is one short.
    let mut out = [0u8; 43];
    vec3_transform_coord_array(&mut out, 32, &input_bytes(), 16, wine_mat(), 2);
}

#[test]
#[should_panic(expected = "input buffer too short")]
fn short_input_buffer_panics() {
    let mut out = [0u8; 12];
    vec3_transform_coord_array(&mut out, 12, &[0u8; 11], 12, wine_mat(), 1);
}

#[test]
#[should_panic(expected = "output buffer too short")]
fn huge_element_count_panics_without_overflow() {
    vec2_transform_array(&mut [], u32::MAX, &[], u32::MAX, wine_mat(), u32::MAX);
}
