//! Partial port of Wine's `dlls/d3dx9_40`.
//!
//! The DLL's `Makefile.in` sets `PARENTSRC = ../d3dx9_36` and
//! `D3DX_SDK_VERSION = 40`, so the math exports below are the `mpf-d3dx9_36` implementations.
//! They are re-exported here, not reimplemented.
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
//! - All 68 `@ stub` exports from `d3dx9_40.spec`, in spec order: [`STUB_EXPORTS`]. The exception
//!   record produced for these exports by [`wine_spec_unimplemented_stub`], and [`stub_export`]
//!   for looking up a record by export.
//! - `D3DXCheckVersion`, modelled as [`d3dx_check_version`]. `mpf-d3dx9_36` has no such export, so
//!   this is a local model, not an alias. Wine's `D3D_SDK_VERSION` is 32 and this DLL's D3DX SDK
//!   version is 40, so both arguments must match those values.
//! - The math exports that d3dx9_36 skips: `D3DXPlaneTransformArray`, `D3DXSHProjectCubeMap`,
//!   `D3DXMatrixAffineTransformation`, `D3DXMatrixAffineTransformation2D`, `D3DXMatrixReflect` and
//!   `D3DXMatrixShadow`.
//! - Every other export of the spec, including the mesh, texture, effect, shader, font and file
//!   APIs.
//!
//! Skipped:
//! - The non-returning exception-raising loop in Wine's stub helper. The Rust model returns the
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
    d3dx_check_version, stub_export, wine_spec_unimplemented_stub, StubException,
    D3DX9_40_DLL_NAME, D3DX_SDK_VERSION, D3D_SDK_VERSION, EXCEPTION_NONCONTINUABLE,
    EXCEPTION_WINE_STUB, STUB_EXPORTS,
};

#[cfg(test)]
mod checks;
