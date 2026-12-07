//! First-pass, partial port of Wine's `dlls/d3dx9_38`.
//!
//! `dlls/d3dx9_38/Makefile.in` sets `PARENTSRC = ../d3dx9_36`, so the math exports below are the
//! `mpf-d3dx9_36` implementations. They are re-exported here, not reimplemented.
//!
//! Ported (re-exported from `mpf-d3dx9_36`):
//! - `D3DXFresnelTerm` as [`fresnel_term`]; `D3DXBoxBoundProbe` and `D3DXSphereBoundProbe` as
//!   [`box_bound_probe`] and [`sphere_bound_probe`]; the `D3DXSH*` functions as the `sh_*`
//!   functions; and the `D3DXVec2`, `D3DXVec3` and `D3DXVec4` `*Array` transforms and projections
//!   as the `vec*_array` functions.
//! - The types [`Color`], [`Matrix`], [`MatrixStack`], [`Plane`], [`Quaternion`], [`Vec2`],
//!   [`Vec3`], [`Vec4`] and [`Viewport`] implement, as methods, the `D3DXColor*`, `D3DXMatrix*`,
//!   `D3DXPlane*`, `D3DXQuaternion*` and non-array `D3DXVec*` exports that d3dx9_36 ports.
//!   [`MatrixStack`] is the value type behind `D3DXCreateMatrixStack`, without the COM interface.
//!   The divergences from the C bodies are documented in `mpf-d3dx9_36`.
//!
//! Stub-only (not ported):
//! - `D3DXCheckVersion`, modelled by [`d3dx9_38_check_version`]. `mpf-d3dx9_36` has no such
//!   export, so this is a local model, not an alias. Wine's `D3D_SDK_VERSION` is 32 and this
//!   DLL's `D3DX_SDK_VERSION` is 38 (from `Makefile.in`); both arguments must match.
//! - The 68 `@ stub` exports, preserved in spec order as [`STUB_EXPORTS`]. [`stub_export`]
//!   returns the [`StubException`] record associated with a listed export;
//!   [`wine_spec_unimplemented_stub`] models the record raised by Wine's
//!   `__wine_spec_unimplemented_stub` (the non-returning exception loop is represented as a
//!   returned value).
//! - The math exports that d3dx9_36 skips: `D3DXPlaneTransformArray`, `D3DXSHProjectCubeMap`,
//!   `D3DXMatrixAffineTransformation`, `D3DXMatrixAffineTransformation2D`, `D3DXMatrixReflect` and
//!   `D3DXMatrixShadow`.
//! - Every other export of the spec, including the mesh, texture, effect, shader, font and file
//!   APIs.
//!
//! Skipped:
//! - The shared-parent `@ stdcall` exports that this crate does not re-export, and the D3DX9 APIs
//!   declared by this spec. This crate does not implement the D3DX9 library as a whole.
//! - `D3DXCpuOptimizations` and other shared-parent behavior not requested as an export by this
//!   spec, and Wine's tracing/diagnostics, native ABI details, ordinals, and exception dispatch.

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
    d3dx9_38_stub, stub_export, wine_spec_unimplemented_stub, StubException, D3DX9_38_DLL_NAME,
    EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB, STUB_EXPORTS,
};

/// `D3D_SDK_VERSION`, from Wine's `include/d3d9.h`.
pub const D3D_SDK_VERSION: u32 = 32;

/// `D3DX_SDK_VERSION` from `dlls/d3dx9_38/Makefile.in`.
pub const D3DX_SDK_VERSION: u32 = 38;

/// Model of the shared-parent `D3DXCheckVersion` export.
///
/// Wine returns `TRUE` only when both SDK versions match the versions used to build this DLL.
pub fn d3dx9_38_check_version(d3d_sdk_version: u32, d3dx_sdk_version: u32) -> bool {
    d3d_sdk_version == D3D_SDK_VERSION && d3dx_sdk_version == D3DX_SDK_VERSION
}

#[cfg(test)]
mod checks;
