//! Port of the portable logic in Wine's `dlls/d3dx9_25/d3dx9_25.spec`.
//!
//! `dlls/d3dx9_25/Makefile.in` sets `PARENTSRC = ../d3dx9_36`. This DLL has no `.c` or `.h` files
//! of its own, so its `@ stdcall` exports are compiled from `dlls/d3dx9_36`. That source is ported
//! by `mpf-d3dx9_36`, and this crate re-exports the items below instead of reimplementing them.
//!
//! Ported (93 of the 259 `@ stdcall` exports resolve to `mpf-d3dx9_36`):
//! - `D3DXColorAdjustContrast` and `D3DXColorAdjustSaturation`: [`Color`] methods.
//! - `D3DXFresnelTerm`: [`fresnel_term`].
//! - `D3DXVec2BaryCentric`, `D3DXVec2CatmullRom`, `D3DXVec2Hermite`, `D3DXVec2Normalize`,
//!   `D3DXVec2Transform`, `D3DXVec2TransformCoord` and `D3DXVec2TransformNormal`: [`Vec2`]
//!   methods.
//! - `D3DXVec3BaryCentric`, `D3DXVec3CatmullRom`, `D3DXVec3Hermite`, `D3DXVec3Normalize`,
//!   `D3DXVec3Project`, `D3DXVec3Transform`, `D3DXVec3TransformCoord`,
//!   `D3DXVec3TransformNormal` and `D3DXVec3Unproject`: [`Vec3`] methods, with [`Viewport`] for
//!   the project functions.
//! - `D3DXVec4BaryCentric`, `D3DXVec4CatmullRom`, `D3DXVec4Cross`, `D3DXVec4Hermite`,
//!   `D3DXVec4Normalize` and `D3DXVec4Transform`: [`Vec4`] methods.
//! - `D3DXVec2TransformArray`, `D3DXVec2TransformCoordArray`, `D3DXVec2TransformNormalArray`,
//!   `D3DXVec3ProjectArray`, `D3DXVec3TransformArray`, `D3DXVec3TransformCoordArray`,
//!   `D3DXVec3TransformNormalArray`, `D3DXVec3UnprojectArray` and `D3DXVec4TransformArray`:
//!   [`vec2_transform_array`] and the other `*_array` functions.
//! - `D3DXMatrixDecompose`, `D3DXMatrixDeterminant`, `D3DXMatrixInverse`, `D3DXMatrixLookAtLH`,
//!   `D3DXMatrixLookAtRH`, `D3DXMatrixMultiply`, `D3DXMatrixMultiplyTranspose`,
//!   `D3DXMatrixOrthoLH`, `D3DXMatrixOrthoRH`, `D3DXMatrixOrthoOffCenterLH`,
//!   `D3DXMatrixOrthoOffCenterRH`, `D3DXMatrixPerspectiveFovLH`, `D3DXMatrixPerspectiveFovRH`,
//!   `D3DXMatrixPerspectiveLH`, `D3DXMatrixPerspectiveRH`, `D3DXMatrixPerspectiveOffCenterLH`,
//!   `D3DXMatrixPerspectiveOffCenterRH`, `D3DXMatrixRotationAxis`,
//!   `D3DXMatrixRotationQuaternion`, `D3DXMatrixRotationX`, `D3DXMatrixRotationY`,
//!   `D3DXMatrixRotationZ`, `D3DXMatrixRotationYawPitchRoll`, `D3DXMatrixScaling`,
//!   `D3DXMatrixTransformation`, `D3DXMatrixTransformation2D`, `D3DXMatrixTranslation` and
//!   `D3DXMatrixTranspose`: [`Matrix`] constructors and methods.
//! - `D3DXCreateMatrixStack`: [`MatrixStack`].
//! - `D3DXPlaneFromPointNormal`, `D3DXPlaneFromPoints`, `D3DXPlaneIntersectLine`,
//!   `D3DXPlaneNormalize` and `D3DXPlaneTransform`: [`Plane`] constructors and methods.
//! - `D3DXQuaternionBaryCentric`, `D3DXQuaternionExp`, `D3DXQuaternionInverse`,
//!   `D3DXQuaternionLn`, `D3DXQuaternionMultiply`, `D3DXQuaternionNormalize`,
//!   `D3DXQuaternionRotationAxis`, `D3DXQuaternionRotationMatrix`,
//!   `D3DXQuaternionRotationYawPitchRoll`, `D3DXQuaternionSlerp`, `D3DXQuaternionSquad`,
//!   `D3DXQuaternionSquadSetup` and `D3DXQuaternionToAxisAngle`: [`Quaternion`] constructors and
//!   methods.
//! - `D3DXSHAdd`, `D3DXSHDot`, `D3DXSHEvalConeLight`, `D3DXSHEvalDirection`,
//!   `D3DXSHEvalDirectionalLight`, `D3DXSHEvalHemisphereLight`, `D3DXSHEvalSphericalLight`,
//!   `D3DXSHRotate`, `D3DXSHRotateZ` and `D3DXSHScale`: [`sh_add`] and the other `sh_*`
//!   functions.
//! - `D3DXBoxBoundProbe` and `D3DXSphereBoundProbe`: [`box_bound_probe`] and
//!   [`sphere_bound_probe`].
//!
//! Not re-exported: `D3DXSHMultiply2/3/4` are in `mpf-d3dx9_36`, but `d3dx9_25.spec` does not
//! export them.
//!
//! Still stub-only:
//! - The other 166 `@ stdcall` exports of `d3dx9_25.spec`, which have no port in `mpf-d3dx9_36`.
//!   They cover meshes, textures, surfaces and volumes, shaders and effects, fonts, animation,
//!   skins, file loading, intersection and miscellaneous helpers. This includes
//!   `D3DXCpuOptimizations`, `D3DXMatrixAffineTransformation`, `D3DXMatrixAffineTransformation2D`,
//!   `D3DXMatrixReflect`, `D3DXMatrixShadow`, `D3DXPlaneTransformArray`, `D3DXSHProjectCubeMap`,
//!   `D3DXFloat16To32Array` and `D3DXFloat32To16Array`.
//! - All 64 `@ stub` exports, which winebuild routes through
//!   `__wine_spec_unimplemented_stub`: [`wine_spec_unimplemented_stub`], [`StubException`],
//!   and the per-export functions in [`stub`].
//!
//! Skipped:
//! - The stub's exception address is not represented as a process-specific function pointer;
//!   the record's code, flags, parameter count, module and export name are modelled instead.

mod stub;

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
    d3dx_compute_tangent, d3dx_compute_tangent_frame, d3dx_concatenate_meshes,
    d3dx_convert_mesh_subset_to_strips, d3dx_create_compressed_animation_set,
    d3dx_create_cube_texture_from_resource_a, d3dx_create_cube_texture_from_resource_ex_a,
    d3dx_create_cube_texture_from_resource_ex_w, d3dx_create_cube_texture_from_resource_w,
    d3dx_create_npatch_mesh, d3dx_create_patch_mesh, d3dx_create_pmesh_from_stream,
    d3dx_create_prtbuffer, d3dx_create_prtbuffer_tex, d3dx_create_prtcomp_buffer,
    d3dx_create_prtengine, d3dx_create_skin_info_from_blended_mesh, d3dx_create_spmesh,
    d3dx_create_texture_gutter_helper, d3dx_create_volume_texture_from_resource_a,
    d3dx_create_volume_texture_from_resource_ex_a, d3dx_create_volume_texture_from_resource_ex_w,
    d3dx_create_volume_texture_from_resource_w, d3dx_frame_append_child,
    d3dx_frame_calculate_bounding_sphere, d3dx_frame_num_named_matrices,
    d3dx_frame_register_named_matrices, d3dx_gather_fragments, d3dx_gather_fragments_from_file_a,
    d3dx_gather_fragments_from_file_w, d3dx_gather_fragments_from_resource_a,
    d3dx_gather_fragments_from_resource_w, d3dx_generate_output_decl, d3dx_generate_pmesh,
    d3dx_get_target_desc_by_name, d3dx_get_target_desc_by_version, d3dx_load_mesh_from_xof,
    d3dx_load_patch_mesh_from_xof, d3dx_load_prtbuffer_from_file_a,
    d3dx_load_prtbuffer_from_file_w, d3dx_load_prtcomp_buffer_from_file_a,
    d3dx_load_prtcomp_buffer_from_file_w, d3dx_load_volume_from_resource_a,
    d3dx_load_volume_from_resource_w, d3dx_rect_patch_size, d3dx_save_mesh_hierarchy_to_file_a,
    d3dx_save_mesh_hierarchy_to_file_w, d3dx_save_mesh_to_xa, d3dx_save_mesh_to_xw,
    d3dx_save_prtbuffer_to_file_a, d3dx_save_prtbuffer_to_file_w,
    d3dx_save_prtcomp_buffer_to_file_a, d3dx_save_prtcomp_buffer_to_file_w,
    d3dx_shprtcomp_split_mesh_sc, d3dx_shprtcomp_super_cluster, d3dx_simplify_mesh,
    d3dx_split_mesh, d3dx_tessellate_rect_patch, d3dx_tessellate_tri_patch, d3dx_tri_patch_size,
    d3dx_uvatlas_create, d3dx_uvatlas_pack, d3dx_uvatlas_partition, d3dx_valid_patch_mesh,
    wine_spec_unimplemented_stub, StubException, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
};

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;
