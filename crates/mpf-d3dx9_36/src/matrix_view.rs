//! Projection, view, transformation and decomposition functions of `D3DXMATRIX` from Wine's
//! `dlls/d3dx9_36/math.c`. Each C function writes into `pout` and returns it; here the result is
//! returned by value. The expression order follows the C source, since the results are compared
//! bit for bit.

use crate::{Matrix, Quaternion, Vec2, Vec3};

/// The `D3DXVECTOR3` of a `D3DXVECTOR2`, with `z = 0`, as `vec3_from_vec2` in `math.c`.
fn vec3_from_vec2(v: Vec2) -> Vec3 {
    Vec3 {
        x: v.x,
        y: v.y,
        z: 0.0,
    }
}

/// The rotation about the z axis by `angle`, as `D3DXMatrixTransformation2D` builds it.
fn rotation_z_quaternion(angle: f32) -> Quaternion {
    Quaternion {
        x: 0.0,
        y: 0.0,
        z: (angle / 2.0).sin(),
        w: (angle / 2.0).cos(),
    }
}

/// The normalized `right` and `upn` axes and the normalized `vec` of `D3DXMatrixLookAtLH`.
fn look_at_basis(eye: Vec3, at: Vec3, up: Vec3) -> (Vec3, Vec3, Vec3) {
    let vec = at.subtract(eye).normalize();
    let right = up.cross(vec);
    let upn = vec.cross(right);
    (right.normalize(), upn.normalize(), vec)
}

impl Matrix {
    /// `D3DXMatrixOrthoLH`.
    pub fn ortho_lh(w: f32, h: f32, zn: f32, zf: f32) -> Self {
        let mut out = Self::identity();
        out.m[0][0] = 2.0 / w;
        out.m[1][1] = 2.0 / h;
        out.m[2][2] = 1.0 / (zf - zn);
        out.m[3][2] = zn / (zn - zf);
        out
    }

    /// `D3DXMatrixOrthoRH`.
    pub fn ortho_rh(w: f32, h: f32, zn: f32, zf: f32) -> Self {
        let mut out = Self::identity();
        out.m[0][0] = 2.0 / w;
        out.m[1][1] = 2.0 / h;
        out.m[2][2] = 1.0 / (zn - zf);
        out.m[3][2] = zn / (zn - zf);
        out
    }

    /// `D3DXMatrixOrthoOffCenterLH`.
    pub fn ortho_off_center_lh(l: f32, r: f32, b: f32, t: f32, zn: f32, zf: f32) -> Self {
        let mut out = Self::identity();
        out.m[0][0] = 2.0 / (r - l);
        out.m[1][1] = 2.0 / (t - b);
        out.m[2][2] = 1.0 / (zf - zn);
        out.m[3][0] = -1.0 - 2.0 * l / (r - l);
        out.m[3][1] = 1.0 + 2.0 * t / (b - t);
        out.m[3][2] = zn / (zn - zf);
        out
    }

    /// `D3DXMatrixOrthoOffCenterRH`.
    pub fn ortho_off_center_rh(l: f32, r: f32, b: f32, t: f32, zn: f32, zf: f32) -> Self {
        let mut out = Self::identity();
        out.m[0][0] = 2.0 / (r - l);
        out.m[1][1] = 2.0 / (t - b);
        out.m[2][2] = 1.0 / (zn - zf);
        out.m[3][0] = -1.0 - 2.0 * l / (r - l);
        out.m[3][1] = 1.0 + 2.0 * t / (b - t);
        out.m[3][2] = zn / (zn - zf);
        out
    }

    /// `D3DXMatrixPerspectiveFovLH`. `fovy` is the vertical field of view in radians.
    pub fn perspective_fov_lh(fovy: f32, aspect: f32, zn: f32, zf: f32) -> Self {
        let mut out = Self::identity();
        out.m[0][0] = 1.0 / (aspect * (fovy / 2.0).tan());
        out.m[1][1] = 1.0 / (fovy / 2.0).tan();
        out.m[2][2] = zf / (zf - zn);
        out.m[2][3] = 1.0;
        out.m[3][2] = (zf * zn) / (zn - zf);
        out.m[3][3] = 0.0;
        out
    }

    /// `D3DXMatrixPerspectiveFovRH`. `fovy` is the vertical field of view in radians.
    pub fn perspective_fov_rh(fovy: f32, aspect: f32, zn: f32, zf: f32) -> Self {
        let mut out = Self::identity();
        out.m[0][0] = 1.0 / (aspect * (fovy / 2.0).tan());
        out.m[1][1] = 1.0 / (fovy / 2.0).tan();
        out.m[2][2] = zf / (zn - zf);
        out.m[2][3] = -1.0;
        out.m[3][2] = (zf * zn) / (zn - zf);
        out.m[3][3] = 0.0;
        out
    }

    /// `D3DXMatrixPerspectiveLH`.
    pub fn perspective_lh(w: f32, h: f32, zn: f32, zf: f32) -> Self {
        let mut out = Self::identity();
        out.m[0][0] = 2.0 * zn / w;
        out.m[1][1] = 2.0 * zn / h;
        out.m[2][2] = zf / (zf - zn);
        out.m[3][2] = (zn * zf) / (zn - zf);
        out.m[2][3] = 1.0;
        out.m[3][3] = 0.0;
        out
    }

    /// `D3DXMatrixPerspectiveRH`.
    pub fn perspective_rh(w: f32, h: f32, zn: f32, zf: f32) -> Self {
        let mut out = Self::identity();
        out.m[0][0] = 2.0 * zn / w;
        out.m[1][1] = 2.0 * zn / h;
        out.m[2][2] = zf / (zn - zf);
        out.m[3][2] = (zn * zf) / (zn - zf);
        out.m[2][3] = -1.0;
        out.m[3][3] = 0.0;
        out
    }

    /// `D3DXMatrixPerspectiveOffCenterLH`.
    pub fn perspective_off_center_lh(l: f32, r: f32, b: f32, t: f32, zn: f32, zf: f32) -> Self {
        let mut out = Self::identity();
        out.m[0][0] = 2.0 * zn / (r - l);
        out.m[1][1] = -2.0 * zn / (b - t);
        out.m[2][0] = -1.0 - 2.0 * l / (r - l);
        out.m[2][1] = 1.0 + 2.0 * t / (b - t);
        out.m[2][2] = -zf / (zn - zf);
        out.m[3][2] = (zn * zf) / (zn - zf);
        out.m[2][3] = 1.0;
        out.m[3][3] = 0.0;
        out
    }

    /// `D3DXMatrixPerspectiveOffCenterRH`.
    pub fn perspective_off_center_rh(l: f32, r: f32, b: f32, t: f32, zn: f32, zf: f32) -> Self {
        let mut out = Self::identity();
        out.m[0][0] = 2.0 * zn / (r - l);
        out.m[1][1] = -2.0 * zn / (b - t);
        out.m[2][0] = 1.0 + 2.0 * l / (r - l);
        out.m[2][1] = -1.0 - 2.0 * t / (b - t);
        out.m[2][2] = zf / (zn - zf);
        out.m[3][2] = (zn * zf) / (zn - zf);
        out.m[2][3] = -1.0;
        out.m[3][3] = 0.0;
        out
    }

    /// `D3DXMatrixLookAtLH`.
    pub fn look_at_lh(eye: Vec3, at: Vec3, up: Vec3) -> Self {
        let (right, upn, vec) = look_at_basis(eye, at, up);
        let mut out = Self::identity();
        out.m[0][0] = right.x;
        out.m[1][0] = right.y;
        out.m[2][0] = right.z;
        out.m[3][0] = -right.dot(eye);
        out.m[0][1] = upn.x;
        out.m[1][1] = upn.y;
        out.m[2][1] = upn.z;
        out.m[3][1] = -upn.dot(eye);
        out.m[0][2] = vec.x;
        out.m[1][2] = vec.y;
        out.m[2][2] = vec.z;
        out.m[3][2] = -vec.dot(eye);
        out.m[0][3] = 0.0;
        out.m[1][3] = 0.0;
        out.m[2][3] = 0.0;
        out.m[3][3] = 1.0;
        out
    }

    /// `D3DXMatrixLookAtRH`.
    pub fn look_at_rh(eye: Vec3, at: Vec3, up: Vec3) -> Self {
        let (right, upn, vec) = look_at_basis(eye, at, up);
        let mut out = Self::identity();
        out.m[0][0] = -right.x;
        out.m[1][0] = -right.y;
        out.m[2][0] = -right.z;
        out.m[3][0] = right.dot(eye);
        out.m[0][1] = upn.x;
        out.m[1][1] = upn.y;
        out.m[2][1] = upn.z;
        out.m[3][1] = -upn.dot(eye);
        out.m[0][2] = -vec.x;
        out.m[1][2] = -vec.y;
        out.m[2][2] = -vec.z;
        out.m[3][2] = vec.dot(eye);
        out.m[0][3] = 0.0;
        out.m[1][3] = 0.0;
        out.m[2][3] = 0.0;
        out.m[3][3] = 1.0;
        out
    }

    /// `D3DXMatrixTransformation`. `None` stands for a NULL argument: an absent scaling or
    /// rotation makes its center and quaternion unused, and an absent translation is skipped.
    pub fn transformation(
        scaling_center: Option<Vec3>,
        scaling_rotation: Option<Quaternion>,
        scaling: Option<Vec3>,
        rotation_center: Option<Vec3>,
        rotation: Option<Quaternion>,
        translation: Option<Vec3>,
    ) -> Self {
        let zero = Vec3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        let mut m1 = Self::identity();
        if let Some(s) = scaling {
            let sc = scaling_center.unwrap_or(zero);
            m1 = Self::translation(-sc.x, -sc.y, -sc.z);
            if let Some(sr) = scaling_rotation {
                let q = Quaternion {
                    x: -sr.x,
                    y: -sr.y,
                    z: -sr.z,
                    w: sr.w,
                };
                m1 = m1.multiply(Self::rotation_quaternion(q));
            }
            m1 = m1.multiply(Self::scaling(s.x, s.y, s.z));
            if let Some(sr) = scaling_rotation {
                m1 = m1.multiply(Self::rotation_quaternion(sr));
            }
            m1 = m1.multiply(Self::translation(sc.x, sc.y, sc.z));
        }
        if let Some(r) = rotation {
            let rc = rotation_center.unwrap_or(zero);
            m1 = m1.multiply(Self::translation(-rc.x, -rc.y, -rc.z));
            m1 = m1.multiply(Self::rotation_quaternion(r));
            m1 = m1.multiply(Self::translation(rc.x, rc.y, rc.z));
        }
        match translation {
            Some(t) => m1.multiply(Self::translation(t.x, t.y, t.z)),
            None => m1,
        }
    }

    /// `D3DXMatrixTransformation2D`. A zero `scaling_rotation` or `rotation` is absent, as in C
    /// where `0.0` is false. The rotations are in radians.
    pub fn transformation_2d(
        scaling_center: Option<Vec2>,
        scaling_rotation: f32,
        scaling: Option<Vec2>,
        rotation_center: Option<Vec2>,
        rotation: f32,
        translation: Option<Vec2>,
    ) -> Self {
        let s_r = (scaling_rotation != 0.0).then(|| rotation_z_quaternion(scaling_rotation));
        let r = (rotation != 0.0).then(|| rotation_z_quaternion(rotation));
        Self::transformation(
            scaling_center.map(vec3_from_vec2),
            s_r,
            scaling.map(|s| Vec3 {
                x: s.x,
                y: s.y,
                z: 1.0,
            }),
            rotation_center.map(vec3_from_vec2),
            r,
            translation.map(vec3_from_vec2),
        )
    }

    /// `D3DXMatrixDecompose`, returning the scale, the rotation and the translation in the
    /// order of the C out parameters. The rotation is `None` when a scale component is zero,
    /// where C returns `D3DERR_INVALIDCALL` after writing the scale and the translation.
    pub fn decompose(self) -> (Vec3, Option<Quaternion>, Vec3) {
        let m = self.m;
        let row_length = |i: usize| {
            let row = Vec3 {
                x: m[i][0],
                y: m[i][1],
                z: m[i][2],
            };
            row.length()
        };
        let scale = Vec3 {
            x: row_length(0),
            y: row_length(1),
            z: row_length(2),
        };
        let translation = Vec3 {
            x: m[3][0],
            y: m[3][1],
            z: m[3][2],
        };
        if scale.x == 0.0 || scale.y == 0.0 || scale.z == 0.0 {
            return (scale, None, translation);
        }
        let s = [scale.x, scale.y, scale.z];
        let mut normalized = Self::identity();
        for (i, row) in normalized.m.iter_mut().enumerate().take(3) {
            for (j, entry) in row.iter_mut().enumerate().take(3) {
                *entry = m[i][j] / s[i];
            }
        }
        (
            scale,
            Some(Quaternion::rotation_matrix(normalized)),
            translation,
        )
    }
}
