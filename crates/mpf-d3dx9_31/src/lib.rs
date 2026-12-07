//! Partial Rust port of Wine's `dlls/d3dx9_31`.
//!
//! Ported:
//! - The 66 `@ stub` exports in `d3dx9_31.spec`, with names and order from Wine's spec.
//! - The exception-record model used by `__wine_spec_unimplemented_stub`.
//! - `D3DXCheckVersion` inherited from `dlls/d3dx9_36/main.c`, using the SDK values selected by
//!   this DLL (`D3D_SDK_VERSION = 32`, `D3DX_SDK_VERSION = 31`).
//! - The math behind the `@ stdcall` exports that `d3dx9_31.spec` shares with `dlls/d3dx9_36`
//!   (`dlls/d3dx9_31/Makefile.in` sets `PARENTSRC = ../d3dx9_36`). `mpf-d3dx9_36` ports it, and
//!   this crate re-exports the free functions and types of that port. The `D3DXMatrix*`,
//!   `D3DXVec*`, `D3DXQuaternion*`, `D3DXPlane*` and `D3DXColor*` exports are methods on the
//!   re-exported types.
//!
//! Skipped:
//! - The `@ stdcall` exports that are not math (shaders, meshes, textures, effects, fonts and
//!   files), and `D3DXSHProjectCubeMap`, which `mpf-d3dx9_36` does not port. This crate is a
//!   partial port, not a full D3DX9 implementation.
//! - Wine's actual exception raising/control flow; [`wine_spec_unimplemented_stub`] returns the
//!   exception record instead of raising it.

mod stub;

pub use mpf_d3dx9_36::{
    box_bound_probe, float16_to_32_array, float32_to_16_array, fresnel_term, plane_transform_array,
    sh_add, sh_dot, sh_eval_cone_light, sh_eval_direction, sh_eval_directional_light,
    sh_eval_hemisphere_light, sh_eval_spherical_light, sh_rotate, sh_rotate_z, sh_scale,
    sphere_bound_probe, vec2_transform_array, vec2_transform_coord_array,
    vec2_transform_normal_array, vec3_project_array, vec3_transform_array,
    vec3_transform_coord_array, vec3_transform_normal_array, vec3_unproject_array,
    vec4_transform_array, Color, Matrix, MatrixStack, Plane, Quaternion, Vec2, Vec3, Vec4,
    Viewport,
};
pub use stub::{
    d3dx9_31_stub, stub_export, wine_spec_unimplemented_stub, StubException, D3DX9_31_DLL_NAME,
    D3DX_SDK_VERSION, D3D_SDK_VERSION, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB, STUB_EXPORTS,
};

/// `D3DXCheckVersion` from `dlls/d3dx9_36/main.c` for this DLL's SDK versions.
pub const fn d3dx_check_version(d3d_sdk_ver: u32, d3dx_sdk_ver: u32) -> bool {
    d3d_sdk_ver == D3D_SDK_VERSION && d3dx_sdk_ver == D3DX_SDK_VERSION
}

#[cfg(test)]
mod export_checks;
