//! The stride-based `*Array` functions of Wine's `dlls/d3dx9_36/math.c`. Each one applies the
//! scalar function to `elements` values, reading the input every `in_stride` bytes and writing
//! the output every `out_stride` bytes. The buffers are byte slices, so a short buffer panics
//! where the C code would read or write out of bounds. C allows the input and output to be the
//! same memory, which a `&mut` and `&` pair cannot express.

use crate::{Matrix, Plane, Vec2, Vec3, Vec4, Viewport};

/// A vector stored in a strided buffer, as little-endian `f32` components.
trait Element: Copy {
    /// The number of bytes the C struct occupies at the start of each stride.
    const SIZE: usize;
    fn load(bytes: &[u8]) -> Self;
    fn store(self, bytes: &mut [u8]);
}

fn read_f32(bytes: &[u8], offset: usize) -> f32 {
    f32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn write_f32(bytes: &mut [u8], offset: usize, value: f32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

impl Element for Vec2 {
    const SIZE: usize = 8;

    fn load(bytes: &[u8]) -> Self {
        Self {
            x: read_f32(bytes, 0),
            y: read_f32(bytes, 4),
        }
    }

    fn store(self, bytes: &mut [u8]) {
        write_f32(bytes, 0, self.x);
        write_f32(bytes, 4, self.y);
    }
}

impl Element for Vec3 {
    const SIZE: usize = 12;

    fn load(bytes: &[u8]) -> Self {
        Self {
            x: read_f32(bytes, 0),
            y: read_f32(bytes, 4),
            z: read_f32(bytes, 8),
        }
    }

    fn store(self, bytes: &mut [u8]) {
        write_f32(bytes, 0, self.x);
        write_f32(bytes, 4, self.y);
        write_f32(bytes, 8, self.z);
    }
}

impl Element for Vec4 {
    const SIZE: usize = 16;

    fn load(bytes: &[u8]) -> Self {
        Self {
            x: read_f32(bytes, 0),
            y: read_f32(bytes, 4),
            z: read_f32(bytes, 8),
            w: read_f32(bytes, 12),
        }
    }

    fn store(self, bytes: &mut [u8]) {
        write_f32(bytes, 0, self.x);
        write_f32(bytes, 4, self.y);
        write_f32(bytes, 8, self.z);
        write_f32(bytes, 12, self.w);
    }
}

impl Element for Plane {
    const SIZE: usize = 16;

    fn load(bytes: &[u8]) -> Self {
        Self {
            a: read_f32(bytes, 0),
            b: read_f32(bytes, 4),
            c: read_f32(bytes, 8),
            d: read_f32(bytes, 12),
        }
    }

    fn store(self, bytes: &mut [u8]) {
        write_f32(bytes, 0, self.a);
        write_f32(bytes, 4, self.b);
        write_f32(bytes, 8, self.c);
        write_f32(bytes, 12, self.d);
    }
}

/// The loop shared by every `*Array` function. Nothing is read or written when `elements` is
/// zero, so the buffers may be empty in that case. Otherwise both buffers must hold the last
/// element in full.
fn map_array<I: Element, O: Element>(
    out: &mut [u8],
    out_stride: u32,
    input: &[u8],
    in_stride: u32,
    elements: u32,
    f: impl Fn(I) -> O,
) {
    if elements == 0 {
        return;
    }
    let last = u64::from(elements - 1);
    assert!(
        last * u64::from(out_stride) + O::SIZE as u64 <= out.len() as u64,
        "output buffer too short"
    );
    assert!(
        last * u64::from(in_stride) + I::SIZE as u64 <= input.len() as u64,
        "input buffer too short"
    );
    // The asserts above bound every offset by its buffer length, so the usize products below
    // cannot overflow. A u32 to usize `as` cast is lossless on every target Rust supports with
    // 32-bit or wider pointers.
    let in_step = in_stride as usize;
    let out_step = out_stride as usize;
    for i in 0..elements {
        let index = i as usize;
        f(I::load(&input[index * in_step..])).store(&mut out[index * out_step..]);
    }
}

/// `D3DXVec2TransformArray`: each `Vec2` is transformed to a `Vec4` by `matrix`.
pub fn vec2_transform_array(
    out: &mut [u8],
    out_stride: u32,
    input: &[u8],
    in_stride: u32,
    matrix: Matrix,
    elements: u32,
) {
    map_array(out, out_stride, input, in_stride, elements, |v: Vec2| {
        v.transform(matrix)
    });
}

/// `D3DXVec2TransformCoordArray`.
pub fn vec2_transform_coord_array(
    out: &mut [u8],
    out_stride: u32,
    input: &[u8],
    in_stride: u32,
    matrix: Matrix,
    elements: u32,
) {
    map_array(out, out_stride, input, in_stride, elements, |v: Vec2| {
        v.transform_coord(matrix)
    });
}

/// `D3DXVec2TransformNormalArray`.
pub fn vec2_transform_normal_array(
    out: &mut [u8],
    out_stride: u32,
    input: &[u8],
    in_stride: u32,
    matrix: Matrix,
    elements: u32,
) {
    map_array(out, out_stride, input, in_stride, elements, |v: Vec2| {
        v.transform_normal(matrix)
    });
}

/// `D3DXVec3TransformArray`: each `Vec3` is transformed to a `Vec4` by `matrix`.
pub fn vec3_transform_array(
    out: &mut [u8],
    out_stride: u32,
    input: &[u8],
    in_stride: u32,
    matrix: Matrix,
    elements: u32,
) {
    map_array(out, out_stride, input, in_stride, elements, |v: Vec3| {
        v.transform(matrix)
    });
}

/// `D3DXVec3TransformCoordArray`.
pub fn vec3_transform_coord_array(
    out: &mut [u8],
    out_stride: u32,
    input: &[u8],
    in_stride: u32,
    matrix: Matrix,
    elements: u32,
) {
    map_array(out, out_stride, input, in_stride, elements, |v: Vec3| {
        v.transform_coord(matrix)
    });
}

/// `D3DXVec3TransformNormalArray`.
pub fn vec3_transform_normal_array(
    out: &mut [u8],
    out_stride: u32,
    input: &[u8],
    in_stride: u32,
    matrix: Matrix,
    elements: u32,
) {
    map_array(out, out_stride, input, in_stride, elements, |v: Vec3| {
        v.transform_normal(matrix)
    });
}

/// `D3DXVec3ProjectArray`. Each element is projected as by `Vec3::project`.
// The argument list mirrors the C signature, which takes the viewport and the three matrices as
// separate optional pointers; bundling them would change the API the port exposes.
#[allow(clippy::too_many_arguments)]
pub fn vec3_project_array(
    out: &mut [u8],
    out_stride: u32,
    input: &[u8],
    in_stride: u32,
    viewport: Option<Viewport>,
    projection: Option<Matrix>,
    view: Option<Matrix>,
    world: Option<Matrix>,
    elements: u32,
) {
    map_array(out, out_stride, input, in_stride, elements, |v: Vec3| {
        v.project(viewport, projection, view, world)
    });
}

/// `D3DXVec3UnprojectArray`. Each element is unprojected as by `Vec3::unproject`.
// The argument list mirrors the C signature, which takes the viewport and the three matrices as
// separate optional pointers; bundling them would change the API the port exposes.
#[allow(clippy::too_many_arguments)]
pub fn vec3_unproject_array(
    out: &mut [u8],
    out_stride: u32,
    input: &[u8],
    in_stride: u32,
    viewport: Option<Viewport>,
    projection: Option<Matrix>,
    view: Option<Matrix>,
    world: Option<Matrix>,
    elements: u32,
) {
    map_array(out, out_stride, input, in_stride, elements, |v: Vec3| {
        v.unproject(viewport, projection, view, world)
    });
}

/// `D3DXVec4TransformArray`.
pub fn vec4_transform_array(
    out: &mut [u8],
    out_stride: u32,
    input: &[u8],
    in_stride: u32,
    matrix: Matrix,
    elements: u32,
) {
    map_array(out, out_stride, input, in_stride, elements, |v: Vec4| {
        v.transform(matrix)
    });
}

/// `D3DXPlaneTransformArray`: each `Plane` is transformed by `matrix` as by `Plane::transform`.
/// The planes are not normalized first, as in C.
pub fn plane_transform_array(
    out: &mut [u8],
    out_stride: u32,
    input: &[u8],
    in_stride: u32,
    matrix: Matrix,
    elements: u32,
) {
    map_array(out, out_stride, input, in_stride, elements, |p: Plane| {
        p.transform(matrix)
    });
}
