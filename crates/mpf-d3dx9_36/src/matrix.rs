//! `D3DXMATRIX` functions of Wine's `dlls/d3dx9_36/math.c`. Matrices are row-major: `m[row][column]`.

use crate::{Plane, Quaternion, Vec2, Vec3, Vec4};

/// A `D3DXMATRIX`, indexed as `m[row][column]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matrix {
    /// The row-major matrix entries.
    pub m: [[f32; 4]; 4],
}

impl Matrix {
    /// `D3DXMatrixIdentity`.
    pub fn identity() -> Self {
        Self {
            m: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    /// `D3DXMatrixMultiply`: `self * other`.
    pub fn multiply(self, other: Self) -> Self {
        Self {
            m: std::array::from_fn(|i| {
                std::array::from_fn(|j| {
                    self.m[i][0] * other.m[0][j]
                        + self.m[i][1] * other.m[1][j]
                        + self.m[i][2] * other.m[2][j]
                        + self.m[i][3] * other.m[3][j]
                })
            }),
        }
    }

    /// `D3DXMatrixMultiplyTranspose`: the transpose of `self * other`.
    pub fn multiply_transpose(self, other: Self) -> Self {
        self.multiply(other).transpose()
    }

    /// `D3DXMatrixTranspose`.
    pub fn transpose(self) -> Self {
        Self {
            m: std::array::from_fn(|i| std::array::from_fn(|j| self.m[j][i])),
        }
    }

    /// `D3DXMatrixDeterminant`.
    pub fn determinant(self) -> f32 {
        let m = self.m;
        let mut t = [0.0f32; 3];
        let mut v = [0.0f32; 4];

        t[0] = m[2][2] * m[3][3] - m[2][3] * m[3][2];
        t[1] = m[1][2] * m[3][3] - m[1][3] * m[3][2];
        t[2] = m[1][2] * m[2][3] - m[1][3] * m[2][2];
        v[0] = m[1][1] * t[0] - m[2][1] * t[1] + m[3][1] * t[2];
        v[1] = -m[1][0] * t[0] + m[2][0] * t[1] - m[3][0] * t[2];

        t[0] = m[1][0] * m[2][1] - m[2][0] * m[1][1];
        t[1] = m[1][0] * m[3][1] - m[3][0] * m[1][1];
        t[2] = m[2][0] * m[3][1] - m[3][0] * m[2][1];
        v[2] = m[3][3] * t[0] - m[2][3] * t[1] + m[1][3] * t[2];
        v[3] = -m[3][2] * t[0] + m[2][2] * t[1] - m[1][2] * t[2];

        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2] + m[0][3] * v[3]
    }

    /// `D3DXMatrixInverse`. Returns the inverse and the determinant, or `None` when the
    /// determinant is zero.
    pub fn inverse(self) -> Option<(Self, f32)> {
        let m = self.m;
        let mut t = [0.0f32; 3];
        let mut v = [0.0f32; 16];

        t[0] = m[2][2] * m[3][3] - m[2][3] * m[3][2];
        t[1] = m[1][2] * m[3][3] - m[1][3] * m[3][2];
        t[2] = m[1][2] * m[2][3] - m[1][3] * m[2][2];
        v[0] = m[1][1] * t[0] - m[2][1] * t[1] + m[3][1] * t[2];
        v[4] = -m[1][0] * t[0] + m[2][0] * t[1] - m[3][0] * t[2];

        t[0] = m[1][0] * m[2][1] - m[2][0] * m[1][1];
        t[1] = m[1][0] * m[3][1] - m[3][0] * m[1][1];
        t[2] = m[2][0] * m[3][1] - m[3][0] * m[2][1];
        v[8] = m[3][3] * t[0] - m[2][3] * t[1] + m[1][3] * t[2];
        v[12] = -m[3][2] * t[0] + m[2][2] * t[1] - m[1][2] * t[2];

        let det = m[0][0] * v[0] + m[0][1] * v[4] + m[0][2] * v[8] + m[0][3] * v[12];
        if det == 0.0 {
            return None;
        }

        t[0] = m[2][2] * m[3][3] - m[2][3] * m[3][2];
        t[1] = m[0][2] * m[3][3] - m[0][3] * m[3][2];
        t[2] = m[0][2] * m[2][3] - m[0][3] * m[2][2];
        v[1] = -m[0][1] * t[0] + m[2][1] * t[1] - m[3][1] * t[2];
        v[5] = m[0][0] * t[0] - m[2][0] * t[1] + m[3][0] * t[2];

        t[0] = m[0][0] * m[2][1] - m[2][0] * m[0][1];
        t[1] = m[3][0] * m[0][1] - m[0][0] * m[3][1];
        t[2] = m[2][0] * m[3][1] - m[3][0] * m[2][1];
        v[9] = -m[3][3] * t[0] - m[2][3] * t[1] - m[0][3] * t[2];
        v[13] = m[3][2] * t[0] + m[2][2] * t[1] + m[0][2] * t[2];

        t[0] = m[1][2] * m[3][3] - m[1][3] * m[3][2];
        t[1] = m[0][2] * m[3][3] - m[0][3] * m[3][2];
        t[2] = m[0][2] * m[1][3] - m[0][3] * m[1][2];
        v[2] = m[0][1] * t[0] - m[1][1] * t[1] + m[3][1] * t[2];
        v[6] = -m[0][0] * t[0] + m[1][0] * t[1] - m[3][0] * t[2];

        t[0] = m[0][0] * m[1][1] - m[1][0] * m[0][1];
        t[1] = m[3][0] * m[0][1] - m[0][0] * m[3][1];
        t[2] = m[1][0] * m[3][1] - m[3][0] * m[1][1];
        v[10] = m[3][3] * t[0] + m[1][3] * t[1] + m[0][3] * t[2];
        v[14] = -m[3][2] * t[0] - m[1][2] * t[1] - m[0][2] * t[2];

        t[0] = m[1][2] * m[2][3] - m[1][3] * m[2][2];
        t[1] = m[0][2] * m[2][3] - m[0][3] * m[2][2];
        t[2] = m[0][2] * m[1][3] - m[0][3] * m[1][2];
        v[3] = -m[0][1] * t[0] + m[1][1] * t[1] - m[2][1] * t[2];
        v[7] = m[0][0] * t[0] - m[1][0] * t[1] + m[2][0] * t[2];

        v[11] = -m[0][0] * (m[1][1] * m[2][3] - m[1][3] * m[2][1])
            + m[1][0] * (m[0][1] * m[2][3] - m[0][3] * m[2][1])
            - m[2][0] * (m[0][1] * m[1][3] - m[0][3] * m[1][1]);

        v[15] = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[1][0] * (m[0][1] * m[2][2] - m[0][2] * m[2][1])
            + m[2][0] * (m[0][1] * m[1][2] - m[0][2] * m[1][1]);

        let inv_det = 1.0 / det;
        let out = std::array::from_fn(|i| std::array::from_fn(|j| v[4 * i + j] * inv_det));
        Some((Self { m: out }, det))
    }

    /// `D3DXMatrixTranslation`.
    pub fn translation(x: f32, y: f32, z: f32) -> Self {
        let mut out = Self::identity();
        out.m[3][0] = x;
        out.m[3][1] = y;
        out.m[3][2] = z;
        out
    }

    /// `D3DXMatrixScaling`.
    pub fn scaling(sx: f32, sy: f32, sz: f32) -> Self {
        let mut out = Self::identity();
        out.m[0][0] = sx;
        out.m[1][1] = sy;
        out.m[2][2] = sz;
        out
    }

    /// `D3DXMatrixRotationX`.
    pub fn rotation_x(angle: f32) -> Self {
        let mut out = Self::identity();
        out.m[1][1] = angle.cos();
        out.m[2][2] = angle.cos();
        out.m[1][2] = angle.sin();
        out.m[2][1] = -angle.sin();
        out
    }

    /// `D3DXMatrixRotationY`.
    pub fn rotation_y(angle: f32) -> Self {
        let mut out = Self::identity();
        out.m[0][0] = angle.cos();
        out.m[2][2] = angle.cos();
        out.m[0][2] = -angle.sin();
        out.m[2][0] = angle.sin();
        out
    }

    /// `D3DXMatrixRotationZ`.
    pub fn rotation_z(angle: f32) -> Self {
        let mut out = Self::identity();
        out.m[0][0] = angle.cos();
        out.m[1][1] = angle.cos();
        out.m[0][1] = angle.sin();
        out.m[1][0] = -angle.sin();
        out
    }

    /// `D3DXMatrixRotationAxis`: `v` is normalized first, and `angle` is the full rotation angle.
    pub fn rotation_axis(v: Vec3, angle: f32) -> Self {
        let nv = v.normalize();
        let sangle = angle.sin();
        let cangle = angle.cos();
        let cdiff = 1.0 - cangle;
        let mut out = Self::identity();
        out.m[0][0] = cdiff * nv.x * nv.x + cangle;
        out.m[1][0] = cdiff * nv.x * nv.y - sangle * nv.z;
        out.m[2][0] = cdiff * nv.x * nv.z + sangle * nv.y;
        out.m[0][1] = cdiff * nv.y * nv.x + sangle * nv.z;
        out.m[1][1] = cdiff * nv.y * nv.y + cangle;
        out.m[2][1] = cdiff * nv.y * nv.z - sangle * nv.x;
        out.m[0][2] = cdiff * nv.z * nv.x - sangle * nv.y;
        out.m[1][2] = cdiff * nv.z * nv.y + sangle * nv.x;
        out.m[2][2] = cdiff * nv.z * nv.z + cangle;
        out
    }

    /// `D3DXMatrixRotationQuaternion`. The quaternion is used as given, without normalizing it.
    pub fn rotation_quaternion(q: Quaternion) -> Self {
        let mut out = Self::identity();
        out.m[0][0] = 1.0 - 2.0 * (q.y * q.y + q.z * q.z);
        out.m[0][1] = 2.0 * (q.x * q.y + q.z * q.w);
        out.m[0][2] = 2.0 * (q.x * q.z - q.y * q.w);
        out.m[1][0] = 2.0 * (q.x * q.y - q.z * q.w);
        out.m[1][1] = 1.0 - 2.0 * (q.x * q.x + q.z * q.z);
        out.m[1][2] = 2.0 * (q.y * q.z + q.x * q.w);
        out.m[2][0] = 2.0 * (q.x * q.z + q.y * q.w);
        out.m[2][1] = 2.0 * (q.y * q.z - q.x * q.w);
        out.m[2][2] = 1.0 - 2.0 * (q.x * q.x + q.y * q.y);
        out
    }

    /// `D3DXMatrixRotationYawPitchRoll`.
    pub fn rotation_yaw_pitch_roll(yaw: f32, pitch: f32, roll: f32) -> Self {
        let sroll = roll.sin();
        let croll = roll.cos();
        let spitch = pitch.sin();
        let cpitch = pitch.cos();
        let syaw = yaw.sin();
        let cyaw = yaw.cos();
        let mut out = Self::identity();
        out.m[0][0] = sroll * spitch * syaw + croll * cyaw;
        out.m[0][1] = sroll * cpitch;
        out.m[0][2] = sroll * spitch * cyaw - croll * syaw;
        out.m[1][0] = croll * spitch * syaw - sroll * cyaw;
        out.m[1][1] = croll * cpitch;
        out.m[1][2] = croll * spitch * cyaw + sroll * syaw;
        out.m[2][0] = cpitch * syaw;
        out.m[2][1] = -spitch;
        out.m[2][2] = cpitch * cyaw;
        out
    }

    /// `D3DXMatrixAffineTransformation`. `None` stands for a NULL argument. Without a rotation the
    /// matrix is `scaling` times the identity and the center is unused; without a translation
    /// the offset is left at zero.
    pub fn affine_transformation(
        scaling: f32,
        rotation_center: Option<Vec3>,
        rotation: Option<Quaternion>,
        translation: Option<Vec3>,
    ) -> Self {
        let mut out = Self::identity();
        match rotation {
            Some(q) => {
                let t = Self::rotation_quaternion(q).m;
                for (i, row) in out.m.iter_mut().enumerate().take(3) {
                    for (j, entry) in row.iter_mut().enumerate().take(3) {
                        *entry = scaling * t[i][j];
                    }
                }
                if let Some(c) = rotation_center {
                    out.m[3][0] = c.x * (1.0 - t[0][0]) - c.y * t[1][0] - c.z * t[2][0];
                    out.m[3][1] = c.y * (1.0 - t[1][1]) - c.x * t[0][1] - c.z * t[2][1];
                    out.m[3][2] = c.z * (1.0 - t[2][2]) - c.x * t[0][2] - c.y * t[1][2];
                }
            }
            None => {
                out.m[0][0] = scaling;
                out.m[1][1] = scaling;
                out.m[2][2] = scaling;
            }
        }
        if let Some(t) = translation {
            out.m[3][0] += t.x;
            out.m[3][1] += t.y;
            out.m[3][2] += t.z;
        }
        out
    }

    /// `D3DXMatrixAffineTransformation2D`: scaling, then rotation by `rotation` radians about
    /// `rotation_center`, then translation. `None` stands for a NULL center or translation.
    pub fn affine_transformation_2d(
        scaling: f32,
        rotation_center: Option<Vec2>,
        rotation: f32,
        translation: Option<Vec2>,
    ) -> Self {
        let mut out = Self::identity();
        let s = (rotation / 2.0).sin();
        let tmp1 = 1.0 - 2.0 * s * s;
        let tmp2 = 2.0 * s * (rotation / 2.0).cos();
        out.m[0][0] = scaling * tmp1;
        out.m[0][1] = scaling * tmp2;
        out.m[1][0] = -scaling * tmp2;
        out.m[1][1] = scaling * tmp1;
        if let Some(c) = rotation_center {
            out.m[3][0] = c.y * tmp2 - c.x * tmp1 + c.x;
            out.m[3][1] = -c.x * tmp2 - c.y * tmp1 + c.y;
        }
        if let Some(t) = translation {
            out.m[3][0] += t.x;
            out.m[3][1] += t.y;
        }
        out
    }

    /// `D3DXMatrixReflect`: the reflection through `plane`, which is normalized first.
    pub fn reflect(plane: Plane) -> Self {
        let p = plane.normalize();
        let mut out = Self::identity();
        out.m[0][0] = 1.0 - 2.0 * p.a * p.a;
        out.m[0][1] = -2.0 * p.a * p.b;
        out.m[0][2] = -2.0 * p.a * p.c;
        out.m[1][0] = -2.0 * p.a * p.b;
        out.m[1][1] = 1.0 - 2.0 * p.b * p.b;
        out.m[1][2] = -2.0 * p.b * p.c;
        out.m[2][0] = -2.0 * p.c * p.a;
        out.m[2][1] = -2.0 * p.c * p.b;
        out.m[2][2] = 1.0 - 2.0 * p.c * p.c;
        out.m[3][0] = -2.0 * p.d * p.a;
        out.m[3][1] = -2.0 * p.d * p.b;
        out.m[3][2] = -2.0 * p.d * p.c;
        out
    }

    /// `D3DXMatrixShadow`: the projection of `light` onto `plane`, which is normalized first.
    /// C writes all sixteen entries, so there is no identity base.
    pub fn shadow(light: Vec4, plane: Plane) -> Self {
        let p = plane.normalize();
        let dot = p.a * light.x + p.b * light.y + p.c * light.z + p.d * light.w;
        Self {
            m: [
                [
                    dot - p.a * light.x,
                    -p.a * light.y,
                    -p.a * light.z,
                    -p.a * light.w,
                ],
                [
                    -p.b * light.x,
                    dot - p.b * light.y,
                    -p.b * light.z,
                    -p.b * light.w,
                ],
                [
                    -p.c * light.x,
                    -p.c * light.y,
                    dot - p.c * light.z,
                    -p.c * light.w,
                ],
                [
                    -p.d * light.x,
                    -p.d * light.y,
                    -p.d * light.z,
                    dot - p.d * light.w,
                ],
            ],
        }
    }
}
