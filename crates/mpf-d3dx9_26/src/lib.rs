//! Port of the portable logic in Wine's `dlls/d3dx9_26/d3dx9_26.spec`, the `@ stub` exports it
//! declares, and the ported math that its `@ stdcall` exports resolve to.
//!
//! `dlls/d3dx9_26/Makefile.in` sets `PARENTSRC = ../d3dx9_36`. This DLL has no `.c` or `.h` files
//! of its own, so its `@ stdcall` exports are compiled from `dlls/d3dx9_36`. That source is ported
//! by `mpf-d3dx9_36`, and this crate re-exports the items below instead of reimplementing them.
//!
//! Ported:
//! - The export table of `d3dx9_26.spec`: [`EXPORTS`], [`ExportKind`] and [`export_kind`]. It
//!   has 327 entries: 259 `@ stdcall` and 68 `@ stub`.
//! - The 68 `@ stub` exports, which winebuild points at `__wine_spec_unimplemented_stub`:
//!   [`stub_exception`] returns the [`StubException`] record for each of them, with
//!   [`wine_spec_unimplemented_stub`] and the `EXCEPTION_*` constants (`stub.rs`).
//! - 93 of the 259 `@ stdcall` exports resolve to `mpf-d3dx9_36`:
//!   - `D3DXColorAdjustContrast` and `D3DXColorAdjustSaturation`: [`Color`] methods.
//!   - `D3DXFresnelTerm`: [`fresnel_term`].
//!   - `D3DXVec2BaryCentric`, `D3DXVec2CatmullRom`, `D3DXVec2Hermite`, `D3DXVec2Normalize`,
//!     `D3DXVec2Transform`, `D3DXVec2TransformCoord` and `D3DXVec2TransformNormal`: [`Vec2`]
//!     methods.
//!   - `D3DXVec3BaryCentric`, `D3DXVec3CatmullRom`, `D3DXVec3Hermite`, `D3DXVec3Normalize`,
//!     `D3DXVec3Project`, `D3DXVec3Transform`, `D3DXVec3TransformCoord`,
//!     `D3DXVec3TransformNormal` and `D3DXVec3Unproject`: [`Vec3`] methods, with [`Viewport`] for
//!     the project functions.
//!   - `D3DXVec4BaryCentric`, `D3DXVec4CatmullRom`, `D3DXVec4Cross`, `D3DXVec4Hermite`,
//!     `D3DXVec4Normalize` and `D3DXVec4Transform`: [`Vec4`] methods.
//!   - `D3DXVec2TransformArray`, `D3DXVec2TransformCoordArray`, `D3DXVec2TransformNormalArray`,
//!     `D3DXVec3ProjectArray`, `D3DXVec3TransformArray`, `D3DXVec3TransformCoordArray`,
//!     `D3DXVec3TransformNormalArray`, `D3DXVec3UnprojectArray` and `D3DXVec4TransformArray`:
//!     [`vec2_transform_array`] and the other `*_array` functions.
//!   - `D3DXMatrixDecompose`, `D3DXMatrixDeterminant`, `D3DXMatrixInverse`, `D3DXMatrixLookAtLH`,
//!     `D3DXMatrixLookAtRH`, `D3DXMatrixMultiply`, `D3DXMatrixMultiplyTranspose`,
//!     `D3DXMatrixOrthoLH`, `D3DXMatrixOrthoRH`, `D3DXMatrixOrthoOffCenterLH`,
//!     `D3DXMatrixOrthoOffCenterRH`, `D3DXMatrixPerspectiveFovLH`, `D3DXMatrixPerspectiveFovRH`,
//!     `D3DXMatrixPerspectiveLH`, `D3DXMatrixPerspectiveRH`, `D3DXMatrixPerspectiveOffCenterLH`,
//!     `D3DXMatrixPerspectiveOffCenterRH`, `D3DXMatrixRotationAxis`,
//!     `D3DXMatrixRotationQuaternion`, `D3DXMatrixRotationX`, `D3DXMatrixRotationY`,
//!     `D3DXMatrixRotationZ`, `D3DXMatrixRotationYawPitchRoll`, `D3DXMatrixScaling`,
//!     `D3DXMatrixTransformation`, `D3DXMatrixTransformation2D`, `D3DXMatrixTranslation` and
//!     `D3DXMatrixTranspose`: [`Matrix`] constructors and methods.
//!   - `D3DXCreateMatrixStack`: [`MatrixStack`].
//!   - `D3DXPlaneFromPointNormal`, `D3DXPlaneFromPoints`, `D3DXPlaneIntersectLine`,
//!     `D3DXPlaneNormalize` and `D3DXPlaneTransform`: [`Plane`] constructors and methods.
//!   - `D3DXQuaternionBaryCentric`, `D3DXQuaternionExp`, `D3DXQuaternionInverse`,
//!     `D3DXQuaternionLn`, `D3DXQuaternionMultiply`, `D3DXQuaternionNormalize`,
//!     `D3DXQuaternionRotationAxis`, `D3DXQuaternionRotationMatrix`,
//!     `D3DXQuaternionRotationYawPitchRoll`, `D3DXQuaternionSlerp`, `D3DXQuaternionSquad`,
//!     `D3DXQuaternionSquadSetup` and `D3DXQuaternionToAxisAngle`: [`Quaternion`] constructors
//!     and methods.
//!   - `D3DXSHAdd`, `D3DXSHDot`, `D3DXSHEvalConeLight`, `D3DXSHEvalDirection`,
//!     `D3DXSHEvalDirectionalLight`, `D3DXSHEvalHemisphereLight`, `D3DXSHEvalSphericalLight`,
//!     `D3DXSHRotate`, `D3DXSHRotateZ` and `D3DXSHScale`: [`sh_add`] and the other `sh_*`
//!     functions.
//!   - `D3DXBoxBoundProbe` and `D3DXSphereBoundProbe`: [`box_bound_probe`] and
//!     [`sphere_bound_probe`].
//!
//! Not re-exported: `D3DXSHMultiply2/3/4` are in `mpf-d3dx9_36`, but `d3dx9_26.spec` does not
//! export them.
//!
//! Still stub-only:
//! - The other 166 `@ stdcall` exports of `d3dx9_26.spec`, which have no port in `mpf-d3dx9_36`.
//!   They cover meshes, textures, surfaces and volumes, shaders and effects, fonts, animation,
//!   skins, file loading, intersection and miscellaneous helpers. This includes
//!   `D3DXCpuOptimizations`, `D3DXMatrixAffineTransformation`, `D3DXMatrixAffineTransformation2D`,
//!   `D3DXMatrixReflect`, `D3DXMatrixShadow`, `D3DXPlaneTransformArray`, `D3DXSHProjectCubeMap`,
//!   `D3DXFloat16To32Array` and `D3DXFloat32To16Array`.
//! - The 68 `@ stub` exports, which are modelled by the records in `stub.rs` as before.
//!
//! Skipped:
//! - The argument lists of the spec lines, which depend on the target ABI for the stack size.
//! - The ordinals, which winebuild assigns, and the `ExceptionRecord` and `ExceptionAddress`
//!   fields of the stub record. The stub record is modelled by its code, flags, parameter count
//!   and the two name parameters.

mod exports;
mod stub;

pub use exports::{export_kind, ExportKind, EXPORTS};
pub use mpf_d3dx9_36::{
    box_bound_probe, fresnel_term, sh_add, sh_dot, sh_eval_cone_light, sh_eval_direction,
    sh_eval_directional_light, sh_eval_hemisphere_light, sh_eval_spherical_light, sh_rotate,
    sh_rotate_z, sh_scale, sphere_bound_probe, vec2_transform_array, vec2_transform_coord_array,
    vec2_transform_normal_array, vec3_project_array, vec3_transform_array,
    vec3_transform_coord_array, vec3_transform_normal_array, vec3_unproject_array,
    vec4_transform_array, Color, Matrix, MatrixStack, Plane, Quaternion, Vec2, Vec3, Vec4,
    Viewport,
};
pub use stub::{
    stub_exception, wine_spec_unimplemented_stub, StubException, EXCEPTION_NONCONTINUABLE,
    EXCEPTION_WINE_STUB,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
