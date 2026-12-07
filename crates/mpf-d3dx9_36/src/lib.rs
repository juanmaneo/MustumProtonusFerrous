//! d3dx9_36 subset for MPF: the deterministic color, vector, matrix, plane and quaternion math
//! of Wine's `dlls/d3dx9_36/math.c`.
//!
//! Ported (names in `dlls/d3dx9_36/math.c`; oracle rows in the `oracle_checks` tests):
//! - `D3DXColorAdd`, `D3DXColorAdjustContrast`, `D3DXColorAdjustSaturation`, `D3DXColorLerp`,
//!   `D3DXColorModulate`, `D3DXColorNegative`, `D3DXColorScale` and `D3DXColorSubtract`, plus
//!   the `D3DXCOLOR` DWORD constructor and conversion operator: [`Color`]. The non-adjust
//!   functions are inline helpers of `include/d3dx9math.inl`. Checked against Wine's
//!   `D3DXColorTest` in the `color_checks` tests.
//! - `D3DXFresnelTerm`: [`fresnel_term`], checked against Wine's `D3DXFresnelTest`.
//! - `D3DXVec3Dot`, `D3DXVec3Length`, `D3DXVec3LengthSq`, `D3DXVec3Add`, `D3DXVec3Cross`,
//!   `D3DXVec3Subtract`, `D3DXVec3Scale`, `D3DXVec3Lerp`, `D3DXVec3Maximize`,
//!   `D3DXVec3Minimize`, `D3DXVec3Normalize`, `D3DXVec3BaryCentric`, `D3DXVec3CatmullRom`,
//!   `D3DXVec3Hermite`, `D3DXVec3Transform`, `D3DXVec3TransformCoord`,
//!   `D3DXVec3TransformNormal`, `D3DXVec3Project` and `D3DXVec3Unproject`: [`Vec3`] methods.
//!   The project functions take a [`Viewport`].
//! - The stride-based `*Array` functions of `D3DXVec2`, `D3DXVec3` and `D3DXVec4` that apply
//!   the transforms, projections and unprojections above: the free functions of the `array`
//!   module, re-exported at the crate root.
//! - `D3DXVec2BaryCentric`, `D3DXVec2CatmullRom`, `D3DXVec2Hermite`, `D3DXVec2Normalize`,
//!   `D3DXVec2Transform`, `D3DXVec2TransformCoord` and `D3DXVec2TransformNormal`: [`Vec2`]
//!   methods. `D3DXVec2Transform` returns a [`Vec4`].
//! - `D3DXVec4BaryCentric`, `D3DXVec4CatmullRom`, `D3DXVec4Cross`, `D3DXVec4Hermite`,
//!   `D3DXVec4Normalize` and `D3DXVec4Transform`: [`Vec4`] methods.
//! - `D3DXMatrixIdentity`, `D3DXMatrixMultiply`, `D3DXMatrixMultiplyTranspose`,
//!   `D3DXMatrixTranspose`, `D3DXMatrixDeterminant`, `D3DXMatrixInverse`,
//!   `D3DXMatrixTranslation`, `D3DXMatrixScaling` and `D3DXMatrixRotationX/Y/Z`: [`Matrix`].
//! - `D3DXMatrixPerspectiveFovLH/RH`, `D3DXMatrixPerspectiveLH/RH`,
//!   `D3DXMatrixPerspectiveOffCenterLH/RH`, `D3DXMatrixOrthoLH/RH`,
//!   `D3DXMatrixOrthoOffCenterLH/RH`, `D3DXMatrixLookAtLH/RH`, `D3DXMatrixTransformation`,
//!   `D3DXMatrixTransformation2D`, `D3DXMatrixDecompose`, `D3DXMatrixRotationAxis`,
//!   `D3DXMatrixRotationQuaternion` and `D3DXMatrixRotationYawPitchRoll`: [`Matrix`] methods.
//!   Checked against Wine's `D3DXMatrixTest`, `test_Matrix_Transformation2D` and
//!   `test_Matrix_Decompose` in the `matrix_*_checks` tests.
//! - `D3DXMatrixAffineTransformation`, `D3DXMatrixAffineTransformation2D`, `D3DXMatrixReflect`
//!   and `D3DXMatrixShadow`: [`Matrix`] methods. Checked against Wine's
//!   `test_Matrix_AffineTransformation2D` and the affine, reflect and shadow cases of
//!   `D3DXMatrixTest`, in the `affine_checks` and `reflect_shadow_checks` tests.
//! - `D3DXCreateMatrixStack` and the `ID3DXMatrixStack` methods: [`MatrixStack`]. Checked
//!   against Wine's `test_matrix_stack` in the `matrix_stack_checks` tests.
//! - `D3DXPlaneFromPointNormal`, `D3DXPlaneFromPoints`, `D3DXPlaneIntersectLine`,
//!   `D3DXPlaneNormalize` and `D3DXPlaneTransform`: [`Plane`]. `D3DXPlaneTransformArray` is the
//!   stride-based function of the `array` module, re-exported at the crate root.
//! - `D3DXFloat32To16Array` and `D3DXFloat16To32Array`, with the `float_32_to_16` and
//!   `float_16_to_32` helpers of `d3dx_helpers.c`: free functions re-exported at the crate root
//!   from `float16.rs`. Checked against Wine's `test_D3DXFloat_Array`.
//! - `D3DXSHAdd`, `D3DXSHDot`, `D3DXSHEvalConeLight`, `D3DXSHEvalDirection`,
//!   `D3DXSHEvalDirectionalLight`, `D3DXSHEvalHemisphereLight`, `D3DXSHEvalSphericalLight`,
//!   `D3DXSHMultiply2/3/4`, `D3DXSHRotate`, `D3DXSHRotateZ` and `D3DXSHScale`: free functions
//!   re-exported at the crate root from `sh.rs`.
//! - `D3DXSphereBoundProbe` and `D3DXBoxBoundProbe`: free functions re-exported at the crate root
//!   from `bound.rs`.
//! - `D3DXQuaternionBaryCentric`, `D3DXQuaternionExp`, `D3DXQuaternionInverse`,
//!   `D3DXQuaternionLn`, `D3DXQuaternionMultiply`, `D3DXQuaternionNormalize`,
//!   `D3DXQuaternionRotationAxis`, `D3DXQuaternionRotationMatrix`,
//!   `D3DXQuaternionRotationYawPitchRoll`, `D3DXQuaternionSlerp`, `D3DXQuaternionSquad`,
//!   `D3DXQuaternionSquadSetup` and `D3DXQuaternionToAxisAngle`: [`Quaternion`].
//!
//! Divergences from the C bodies:
//! - The C functions write through an output pointer and return it. The port returns the value,
//!   or a tuple where C writes several outputs. The NULL checks on the pointers cannot be
//!   expressed with references, so they are not modelled. The `d3dx9math.inl` helpers used by
//!   the quaternion and vector functions (`D3DXQuaternionDot`, `Length` and `LengthSq`,
//!   `D3DXVec2Length` and `D3DXVec4Length`) and the `D3DXColor*` inline helpers have the same
//!   omission.
//! - The `D3DXCOLOR` to `DWORD` operator casts `c * 255 + 0.5` to `DWORD` for a channel strictly
//!   between 0 and 1. A NaN channel fails both range checks, and that cast is undefined in C;
//!   the port's saturating cast gives 0.
//! - C returns NULL where the port returns `None`: `D3DXMatrixInverse` for a zero determinant,
//!   and `D3DXPlaneIntersectLine` for a zero dot product.
//! - `D3DXMatrixInverse` writes `*pdeterminant` only for an invertible matrix. The port returns
//!   the determinant next to the inverse in that case.
//! - `D3DXMatrixTransformation`, `D3DXMatrixTransformation2D`, `D3DXMatrixAffineTransformation`
//!   and `D3DXMatrixAffineTransformation2D` take `Option` for the arguments that C may pass as
//!   NULL. `D3DXMatrixTransformation2D` also treats a zero rotation as
//!   absent, as C's `if (angle)` does.
//! - `D3DXMatrixDecompose` returns `None` for the rotation when a scale component is zero, where
//!   C returns `D3DERR_INVALIDCALL`. The scale and the translation are still returned.
//! - `ID3DXMatrixStack` is a value type with the same push, pop and load semantics. Capacity,
//!   reallocation, `E_OUTOFMEMORY`, COM reference counting and the aliasing of `GetTop` are not
//!   modelled. `top()` returns a copy.
//! - The float16 functions take `u16` slices in place of `D3DXFLOAT16` structs. The element count
//!   is the slice length, and nothing is returned, where C returns `pout`.
//! - The `*Array` functions take byte slices and byte strides. A slice too short for its last
//!   element panics, where C would read or write past the end. Input and output cannot alias,
//!   which C allows and a `&mut` and `&` pair does not.
//!
//! Skipped, outside this subset:
//! - `D3DXSHProjectCubeMap`, which needs a device/texture.

mod array;
mod bound;
mod color;
mod float16;
mod matrix;
mod matrix_stack;
mod matrix_view;
mod plane;
mod quaternion;
mod sh;
mod vec2;
mod vec3;
mod vec4;

pub use array::{
    plane_transform_array, vec2_transform_array, vec2_transform_coord_array,
    vec2_transform_normal_array, vec3_project_array, vec3_transform_array,
    vec3_transform_coord_array, vec3_transform_normal_array, vec3_unproject_array,
    vec4_transform_array,
};
pub use bound::{box_bound_probe, sphere_bound_probe};
pub use color::{fresnel_term, Color};
pub use float16::{float16_to_32_array, float32_to_16_array};
pub use matrix::Matrix;
pub use matrix_stack::MatrixStack;
pub use plane::Plane;
pub use quaternion::Quaternion;
pub use sh::{
    sh_add, sh_dot, sh_eval_cone_light, sh_eval_direction, sh_eval_directional_light,
    sh_eval_hemisphere_light, sh_eval_spherical_light, sh_multiply2, sh_multiply3, sh_multiply4,
    sh_rotate, sh_rotate_z, sh_scale,
};
pub use vec2::Vec2;
pub use vec3::{Vec3, Viewport};
pub use vec4::Vec4;
