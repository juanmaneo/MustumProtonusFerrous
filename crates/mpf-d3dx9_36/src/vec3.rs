//! `D3DXVECTOR3` functions of Wine's `dlls/d3dx9_36/math.c`, and the `D3DXVec3` inline helpers of
//! `include/d3dx9math.inl`. `self` is the first operand of each C function, and the result is
//! returned by value.

use crate::vec2::{bary_centric_term, catmull_rom_term, hermite_weights};
use crate::{Matrix, Vec4};
use std::ops::Add;

/// `D3DXVec3Add`, an inline helper of `d3dx9math.inl`, as the `+` operator.
impl Add for Vec3 {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
            z: self.z + other.z,
        }
    }
}

/// A `D3DXVECTOR3`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3 {
    /// The X component.
    pub x: f32,
    /// The Y component.
    pub y: f32,
    /// The Z component.
    pub z: f32,
}

/// A `D3DVIEWPORT9`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// Horizontal origin in pixels.
    pub x: u32,
    /// Vertical origin in pixels.
    pub y: u32,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Minimum depth value.
    pub min_z: f32,
    /// Maximum depth value.
    pub max_z: f32,
}

/// The matrix that `D3DXVec3Project` and `D3DXVec3Unproject` build: the identity multiplied by
/// each matrix that is present, in the order world, view, projection.
fn world_view_projection(
    projection: Option<Matrix>,
    view: Option<Matrix>,
    world: Option<Matrix>,
) -> Matrix {
    let mut m = Matrix::identity();
    if let Some(world_matrix) = world {
        m = m.multiply(world_matrix);
    }
    if let Some(view_matrix) = view {
        m = m.multiply(view_matrix);
    }
    if let Some(projection_matrix) = projection {
        m = m.multiply(projection_matrix);
    }
    m
}

impl Vec3 {
    /// `D3DXVec3Dot`.
    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    /// `D3DXVec3LengthSq`, an inline helper of `d3dx9math.inl`.
    pub fn length_sq(self) -> f32 {
        self.x * self.x + self.y * self.y + self.z * self.z
    }

    /// `D3DXVec3Length`, an inline helper of `d3dx9math.inl`.
    pub fn length(self) -> f32 {
        self.length_sq().sqrt()
    }

    /// `D3DXVec3Cross`: `self x other`.
    pub fn cross(self, other: Self) -> Self {
        Self {
            x: self.y * other.z - self.z * other.y,
            y: self.z * other.x - self.x * other.z,
            z: self.x * other.y - self.y * other.x,
        }
    }

    /// `D3DXVec3Subtract`: `self - other`.
    pub fn subtract(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
            z: self.z - other.z,
        }
    }

    /// `D3DXVec3Scale`, an inline helper of `d3dx9math.inl`: `s * self`.
    pub fn scale(self, s: f32) -> Self {
        Self {
            x: s * self.x,
            y: s * self.y,
            z: s * self.z,
        }
    }

    /// `D3DXVec3Lerp`, an inline helper of `d3dx9math.inl`: `self` is `pv1`.
    pub fn lerp(self, pv2: Self, s: f32) -> Self {
        Self {
            x: (1.0 - s) * self.x + s * pv2.x,
            y: (1.0 - s) * self.y + s * pv2.y,
            z: (1.0 - s) * self.z + s * pv2.z,
        }
    }

    /// `D3DXVec3Maximize`, an inline helper of `d3dx9math.inl`. Ties and NaN take the second
    /// operand, as the C ternaries do.
    pub fn maximize(self, pv2: Self) -> Self {
        Self {
            x: if self.x > pv2.x { self.x } else { pv2.x },
            y: if self.y > pv2.y { self.y } else { pv2.y },
            z: if self.z > pv2.z { self.z } else { pv2.z },
        }
    }

    /// `D3DXVec3Minimize`, an inline helper of `d3dx9math.inl`. Ties and NaN take the second
    /// operand, as the C ternaries do.
    pub fn minimize(self, pv2: Self) -> Self {
        Self {
            x: if self.x < pv2.x { self.x } else { pv2.x },
            y: if self.y < pv2.y { self.y } else { pv2.y },
            z: if self.z < pv2.z { self.z } else { pv2.z },
        }
    }

    /// `D3DXVec3Normalize`. A zero length gives the zero vector, as in C.
    pub fn normalize(self) -> Self {
        let norm = self.length();
        if norm == 0.0 {
            Self {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            }
        } else {
            Self {
                x: self.x / norm,
                y: self.y / norm,
                z: self.z / norm,
            }
        }
    }

    /// `D3DXVec3BaryCentric`: `self` is `pv1`.
    pub fn bary_centric(self, pv2: Self, pv3: Self, f: f32, g: f32) -> Self {
        Self {
            x: bary_centric_term(self.x, pv2.x, pv3.x, f, g),
            y: bary_centric_term(self.y, pv2.y, pv3.y, f, g),
            z: bary_centric_term(self.z, pv2.z, pv3.z, f, g),
        }
    }

    /// `D3DXVec3CatmullRom`: `self` is `pv0`.
    pub fn catmull_rom(self, pv1: Self, pv2: Self, pv3: Self, s: f32) -> Self {
        Self {
            x: catmull_rom_term(self.x, pv1.x, pv2.x, pv3.x, s),
            y: catmull_rom_term(self.y, pv1.y, pv2.y, pv3.y, s),
            z: catmull_rom_term(self.z, pv1.z, pv2.z, pv3.z, s),
        }
    }

    /// `D3DXVec3Hermite`: `self` is `pv1`.
    pub fn hermite(self, pt1: Self, pv2: Self, pt2: Self, s: f32) -> Self {
        let [h1, h2, h3, h4] = hermite_weights(s);
        Self {
            x: h1 * self.x + h2 * pt1.x + h3 * pv2.x + h4 * pt2.x,
            y: h1 * self.y + h2 * pt1.y + h3 * pv2.y + h4 * pt2.y,
            z: h1 * self.z + h2 * pt1.z + h3 * pv2.z + h4 * pt2.z,
        }
    }

    /// `D3DXVec3Transform`: the row vector `(x, y, z, 1)` times `pm`, with the `w` column of
    /// `pm` applied to the point as in C.
    pub fn transform(self, pm: Matrix) -> Vec4 {
        let m = pm.m;
        Vec4 {
            x: m[0][0] * self.x + m[1][0] * self.y + m[2][0] * self.z + m[3][0],
            y: m[0][1] * self.x + m[1][1] * self.y + m[2][1] * self.z + m[3][1],
            z: m[0][2] * self.x + m[1][2] * self.y + m[2][2] * self.z + m[3][2],
            w: m[0][3] * self.x + m[1][3] * self.y + m[2][3] * self.z + m[3][3],
        }
    }

    /// `D3DXVec3TransformCoord`: the transformed point divided by its `w`. A zero `w` gives
    /// infinities or NaN, as in C.
    pub fn transform_coord(self, pm: Matrix) -> Self {
        let m = pm.m;
        let norm = m[0][3] * self.x + m[1][3] * self.y + m[2][3] * self.z + m[3][3];
        Self {
            x: (m[0][0] * self.x + m[1][0] * self.y + m[2][0] * self.z + m[3][0]) / norm,
            y: (m[0][1] * self.x + m[1][1] * self.y + m[2][1] * self.z + m[3][1]) / norm,
            z: (m[0][2] * self.x + m[1][2] * self.y + m[2][2] * self.z + m[3][2]) / norm,
        }
    }

    /// `D3DXVec3TransformNormal`: the linear part of `pm` only, with no translation.
    pub fn transform_normal(self, pm: Matrix) -> Self {
        let m = pm.m;
        Self {
            x: m[0][0] * self.x + m[1][0] * self.y + m[2][0] * self.z,
            y: m[0][1] * self.x + m[1][1] * self.y + m[2][1] * self.z,
            z: m[0][2] * self.x + m[1][2] * self.y + m[2][2] * self.z,
        }
    }

    /// `D3DXVec3Project`: the point mapped through world, view and projection, then into the
    /// viewport when one is given.
    pub fn project(
        self,
        viewport: Option<Viewport>,
        projection: Option<Matrix>,
        view: Option<Matrix>,
        world: Option<Matrix>,
    ) -> Self {
        let out = self.transform_coord(world_view_projection(projection, view, world));
        match viewport {
            Some(vp) => Self {
                x: vp.x as f32 + (1.0 + out.x) * vp.width as f32 / 2.0,
                y: vp.y as f32 + (1.0 - out.y) * vp.height as f32 / 2.0,
                z: vp.min_z + out.z * (vp.max_z - vp.min_z),
            },
            None => out,
        }
    }

    /// `D3DXVec3Unproject`: the point mapped out of the viewport when one is given, then through
    /// the inverse of world, view and projection. C leaves the matrix unchanged when it has no
    /// inverse, so the unmodified product is used in that case.
    pub fn unproject(
        self,
        viewport: Option<Viewport>,
        projection: Option<Matrix>,
        view: Option<Matrix>,
        world: Option<Matrix>,
    ) -> Self {
        let m = world_view_projection(projection, view, world);
        let inverse = m.inverse().map_or(m, |(inverse, _)| inverse);
        let point = match viewport {
            Some(vp) => Self {
                x: 2.0 * (self.x - vp.x as f32) / vp.width as f32 - 1.0,
                y: 1.0 - 2.0 * (self.y - vp.y as f32) / vp.height as f32,
                z: (self.z - vp.min_z) / (vp.max_z - vp.min_z),
            },
            None => self,
        };
        point.transform_coord(inverse)
    }
}
