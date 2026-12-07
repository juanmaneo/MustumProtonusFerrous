//! Partial Rust port of Wine's `dlls/d3dx9_30`.
//!
//! `dlls/d3dx9_30` has no C sources of its own. `Makefile.in` sets `PARENTSRC = ../d3dx9_36`,
//! so the bodies of its `@ stdcall` exports come from `mpf-d3dx9_36`.
//!
//! Ported:
//! - 93 of the 264 `@ stdcall` exports resolve to a ported `mpf-d3dx9_36` item. Each row maps
//!   the C name to the Rust item re-exported below (`mpf_d3dx9_36` owns the implementation):
//!   - `D3DXColorAdjustContrast`, `D3DXColorAdjustSaturation`: [`Color::adjust_contrast`],
//!     [`Color::adjust_saturation`].
//!   - `D3DXFresnelTerm`: [`fresnel_term`].
//!   - `D3DXBoxBoundProbe`, `D3DXSphereBoundProbe`: [`box_bound_probe`], [`sphere_bound_probe`].
//!   - `D3DXCreateMatrixStack`: [`MatrixStack::new`].
//!   - `D3DXMatrix*` (multiply, transpose, inverse, determinant, look-at, ortho, perspective,
//!     rotation, scaling, translation, transformation, decompose): [`Matrix`] methods and
//!     constructors.
//!   - `D3DXPlane*` (from point normal, from points, intersect line, normalize, transform):
//!     [`Plane`] methods.
//!   - `D3DXQuaternion*` (baryCentric, exp, inverse, ln, multiply, normalize, rotation, slerp,
//!     squad, squad setup, to axis angle): [`Quaternion`] methods.
//!   - `D3DXSH*` (add, dot, eval*, rotate, rotate z, scale): [`sh_add`], [`sh_dot`],
//!     [`sh_eval_cone_light`] and the other `sh_*` functions.
//!   - `D3DXVec2*`, `D3DXVec3*`, `D3DXVec4*` (the vector transforms, interpolations and `*Array`
//!     variants): [`Vec2`], [`Vec3`], [`Vec4`] methods and the `*_array` free functions.
//! - The 68 `@ stub` exports in `d3dx9_30.spec`, with names and order from Wine's spec.
//! - The exception-record model used by `__wine_spec_unimplemented_stub`.
//! - `D3DXCheckVersion` inherited from `dlls/d3dx9_36/main.c`, using the SDK values selected by
//!   this DLL (`D3D_SDK_VERSION = 32`, `D3DX_SDK_VERSION = 30`). It is not in `mpf-d3dx9_36`,
//!   so [`d3dx_check_version`] is hand-written here.
//!
//! Stub-only (no ported body in `mpf-d3dx9_36`):
//! - 171 `@ stdcall` exports, including `D3DXCpuOptimizations`, the file, shader, effect, mesh,
//!   texture and font APIs, `D3DXPlaneTransformArray`, `D3DXFloat16To32Array`,
//!   `D3DXFloat32To16Array`, `D3DXMatrixAffineTransformation*`, `D3DXMatrixReflect`,
//!   `D3DXMatrixShadow` and `D3DXSHProjectCubeMap`.
//! - Wine's actual exception raising/control flow; [`wine_spec_unimplemented_stub`] returns the
//!   exception record instead of raising it.

mod stub;

pub use mpf_d3dx9_36::{
    box_bound_probe, fresnel_term, sh_add, sh_dot, sh_eval_cone_light, sh_eval_direction,
    sh_eval_directional_light, sh_eval_hemisphere_light, sh_eval_spherical_light, sh_multiply2,
    sh_multiply3, sh_multiply4, sh_rotate, sh_rotate_z, sh_scale, sphere_bound_probe,
    vec2_transform_array, vec2_transform_coord_array, vec2_transform_normal_array,
    vec3_project_array, vec3_transform_array, vec3_transform_coord_array,
    vec3_transform_normal_array, vec3_unproject_array, vec4_transform_array, Color, Matrix,
    MatrixStack, Plane, Quaternion, Vec2, Vec3, Vec4, Viewport,
};
pub use stub::{
    d3dx9_30_stub, stub_export, wine_spec_unimplemented_stub, StubException, D3DX9_30_DLL_NAME,
    D3DX_SDK_VERSION, D3D_SDK_VERSION, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB, STUB_EXPORTS,
};

/// `D3DXCheckVersion` from `dlls/d3dx9_36/main.c` for this DLL's SDK versions.
pub const fn d3dx_check_version(d3d_sdk_ver: u32, d3dx_sdk_ver: u32) -> bool {
    d3d_sdk_ver == D3D_SDK_VERSION && d3dx_sdk_ver == D3DX_SDK_VERSION
}

#[cfg(test)]
mod export_checks;
