//! Port of the stub records of Wine's `dlls/d3dx9_28/d3dx9_28.spec`.
//!
//! `dlls/d3dx9_28` has no C sources of its own. `Makefile.in` sets `PARENTSRC = ../d3dx9_36`,
//! so the bodies of the 264 `@ stdcall` exports live in `dlls/d3dx9_36`. Only the spec table
//! and the stub records are local to this directory.
//!
//! Ported:
//! - The 68 `@ stub` exports of `d3dx9_28.spec`, listed in [`STUB_EXPORTS`]. winebuild points
//!   them at `__wine_spec_unimplemented_stub`, which is modelled by
//!   [`wine_spec_unimplemented_stub`], with [`d3dx9_28_stub`] for the `d3dx9_28.dll` module and
//!   [`StubException`] as the record (`stub.rs`).
//!
//! Ported through `PARENTSRC = ../d3dx9_36` (the bodies come from `mpf-d3dx9_36`, not copied):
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
//! - The 68 `@ stub` exports of `d3dx9_28.spec`, listed in [`STUB_EXPORTS`]. winebuild points
//!   them at `__wine_spec_unimplemented_stub`, which is modelled by
//!   [`wine_spec_unimplemented_stub`], with [`d3dx9_28_stub`] for the `d3dx9_28.dll` module and
//!   [`StubException`] as the record (`stub.rs`).
//!
//! Stub-only (no ported body in `mpf-d3dx9_36`):
//! - 171 `@ stdcall` exports, including `D3DXCheckVersion` (defined in `dlls/d3dx9_36/main.c`,
//!   which is not ported yet), `D3DXCpuOptimizations`, the file, shader, effect, mesh, texture
//!   and font APIs, `D3DXPlaneTransformArray`, `D3DXFloat16To32Array`, `D3DXFloat32To16Array`,
//!   `D3DXMatrixAffineTransformation*`, `D3DXMatrixReflect`, `D3DXMatrixShadow` and
//!   `D3DXSHProjectCubeMap`.
//! - `TRACE` output and the other diagnostics of `dlls/d3dx9_36`.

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
    d3dx9_28_stub, wine_spec_unimplemented_stub, StubException, D3DX9_28_DLL_NAME,
    EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB, STUB_EXPORTS,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
