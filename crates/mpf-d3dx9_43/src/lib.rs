//! Partial port of Wine's `dlls/d3dx9_43`.
//!
//! The DLL's `Makefile.in` sets `PARENTSRC = ../d3dx9_36` and
//! `D3DX_SDK_VERSION = 43`, so Wine compiles the d3dx9_36 sources into this DLL. The d3dx9_36
//! port is re-exported here rather than reimplemented.
//!
//! Ported:
//! - The d3dx9_36 port, re-exported from `mpf_d3dx9_36` at the crate root. It implements 96 of
//!   the 266 `@ stdcall` exports of `d3dx9_43.spec`: the color, vector, matrix, matrix stack,
//!   plane, quaternion, spherical harmonic and bound probe functions. The export list and the
//!   divergences from the C bodies are in the `mpf-d3dx9_36` crate docs.
//! - All 63 `@ stub` exports from `d3dx9_43.spec`, in spec order: [`STUB_EXPORTS`].
//! - The exception record produced for these exports by
//!   [`wine_spec_unimplemented_stub`], [`stub_export`] for looking up a record by export, and
//!   [`wine_spec_export_target`] for resolving supported exports to their Wine target.
//! - The inherited `D3DXCheckVersion` implementation from `d3dx9_36/main.c` as
//!   [`d3dx_check_version`]. Wine's `D3D_SDK_VERSION` is 32 and this DLL's D3DX SDK version is
//!   43, so both arguments must match those values.
//!
//! Stub-only or unimplemented:
//! - The 63 `@ stub` exports above are modelled only as exception records. Wine has no
//!   implementation for them.
//! - The other 169 `@ stdcall` exports are neither re-exported from d3dx9_36 nor modelled as
//!   stubs. They are not ported, and this crate does not claim to implement D3DX9 generally.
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
    d3dx_check_version, stub_export, wine_spec_export_target, wine_spec_unimplemented_stub,
    StubException, D3DX9_43_DLL_NAME, D3DX_SDK_VERSION, D3D_SDK_VERSION, EXCEPTION_NONCONTINUABLE,
    EXCEPTION_WINE_STUB, STUB_EXPORTS, WINE_SPEC_STUB_TARGET,
};

#[cfg(test)]
mod checks;
