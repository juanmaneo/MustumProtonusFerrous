//! Partial Rust port of Wine's `dlls/d3dx9_35`, an alias of `dlls/d3dx9_36`.
//!
//! `d3dx9_35/Makefile.in` sets `PARENTSRC = ../d3dx9_36`, so this DLL compiles the d3dx9_36
//! sources with `D3DX_SDK_VERSION = 35`. The d3dx9_36 port is re-exported from `mpf-d3dx9_36`
//! unchanged: nothing here is reimplemented.
//!
//! Ported:
//! - The d3dx9_36 port, through `mpf-d3dx9_36`, for 96 of the 266 `@ stdcall` exports of
//!   `d3dx9_35.spec`: `D3DXColorAdjustContrast`, `D3DXColorAdjustSaturation` and
//!   `D3DXFresnelTerm` ([`fresnel_term`], [`Color`]); `D3DXVec2*`, `D3DXVec3*` and `D3DXVec4*`
//!   ([`Vec2`], [`Vec3`], [`Vec4`], [`Viewport`] and the `vec*_array` functions); `D3DXMatrix*`
//!   and `D3DXCreateMatrixStack` ([`Matrix`], [`MatrixStack`]); `D3DXPlane*` ([`Plane`]);
//!   `D3DXQuaternion*` ([`Quaternion`]); `D3DXSH*` (the `sh_*` functions); and
//!   `D3DXSphereBoundProbe` and `D3DXBoxBoundProbe` (`sphere_bound_probe`, `box_bound_probe`).
//!   The C names are covered by the Rust items above: for example, `D3DXColorAdjustContrast` is
//!   [`Color::adjust_contrast`].
//! - `D3DXCheckVersion` inherited from `dlls/d3dx9_36/main.c`, using the SDK values selected by
//!   this DLL (`D3D_SDK_VERSION = 32`, `D3DX_SDK_VERSION = 35`).
//! - The 68 `@ stub` exports in `d3dx9_35.spec`, with names and order from Wine's spec, and the
//!   exception-record model used by `__wine_spec_unimplemented_stub`.
//! - The export implementation targets of `d3dx9_35.spec` ([`EXPORT_TARGETS`],
//!   [`resolve_export_target`]). Each callable export resolves to itself, as the spec has no
//!   explicit target. A target is listed here whether or not it is ported: see the stub-only
//!   list below.
//!
//! Stub-only, not ported: the other 169 `@ stdcall` exports of `d3dx9_35.spec`, for example the
//! shader compiler and assembler, effects, textures, meshes, the `D3DXCreate*` device objects,
//! the file and resource loaders, `D3DXMatrixReflect`, `D3DXMatrixShadow`,
//! `D3DXMatrixAffineTransformation` (and its 2D form), `D3DXSHProjectCubeMap`,
//! `D3DXPlaneTransformArray`, and `D3DXFloat16To32Array` and `D3DXFloat32To16Array`. Their
//! `@ stub` and unported `@ stdcall` names have no implementation here.
//!
//! Skipped:
//! - Wine's actual exception raising/control flow; [`wine_spec_unimplemented_stub`] returns the
//!   exception record instead of raising it.

mod exports;
mod stub;

/// The d3dx9_36 port, re-exported unchanged from `mpf-d3dx9_36`.
pub use mpf_d3dx9_36::{
    box_bound_probe, fresnel_term, sh_add, sh_dot, sh_eval_cone_light, sh_eval_direction,
    sh_eval_directional_light, sh_eval_hemisphere_light, sh_eval_spherical_light, sh_multiply2,
    sh_multiply3, sh_multiply4, sh_rotate, sh_rotate_z, sh_scale, sphere_bound_probe,
    vec2_transform_array, vec2_transform_coord_array, vec2_transform_normal_array,
    vec3_project_array, vec3_transform_array, vec3_transform_coord_array,
    vec3_transform_normal_array, vec3_unproject_array, vec4_transform_array, Color, Matrix,
    MatrixStack, Plane, Quaternion, Vec2, Vec3, Vec4, Viewport,
};

pub use exports::{resolve_export_target, EXPORT_TARGETS};
pub use stub::{
    d3dx9_35_stub, stub_export, wine_spec_unimplemented_stub, StubException, D3DX9_35_DLL_NAME,
    D3DX_SDK_VERSION, D3D_SDK_VERSION, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB, STUB_EXPORTS,
};

/// `D3DXCheckVersion` from `dlls/d3dx9_36/main.c` for this DLL's SDK versions.
pub const fn d3dx_check_version(d3d_sdk_ver: u32, d3dx_sdk_ver: u32) -> bool {
    d3d_sdk_ver == D3D_SDK_VERSION && d3dx_sdk_ver == D3DX_SDK_VERSION
}

#[cfg(test)]
mod export_checks;
