//! `D3DXCOLOR` functions: the inline helpers of Wine's `include/d3dx9math.inl` and the exported
//! `D3DXColorAdjust*` functions of `dlls/d3dx9_36/math.c`. `self` is the first color operand of
//! each C function, and the result is returned by value.

use std::ops::Add;

/// `D3DXColorAdd`, as the `+` operator.
impl Add for Color {
    type Output = Self;

    fn add(self, pc2: Self) -> Self {
        Self {
            r: self.r + pc2.r,
            g: self.g + pc2.g,
            b: self.b + pc2.b,
            a: self.a + pc2.a,
        }
    }
}

/// A `D3DXCOLOR`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    /// The red channel.
    pub r: f32,
    /// The green channel.
    pub g: f32,
    /// The blue channel.
    pub b: f32,
    /// The alpha channel.
    pub a: f32,
}

/// One channel of the `D3DXCOLOR` to `DWORD` conversion, saturated to `0..=255`.
// The cast truncates toward zero as C's does. `c * 255 + 0.5` lies in (0.5, 255.5) on this
// branch, so the truncated value is always in `0..=255`.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn channel_to_byte(c: f32) -> u32 {
    if c >= 1.0 {
        0xff
    } else if c <= 0.0 {
        0x00
    } else {
        (c * 255.0 + 0.5) as u32
    }
}

impl Color {
    /// The `D3DXCOLOR(DWORD)` constructor: `0xAARRGGBB`, each byte scaled by `1 / 255`.
    pub fn from_argb(col: u32) -> Self {
        let f = 1.0f32 / 255.0;
        // Each shifted value is masked to one byte first, so the u32 to f32 conversion is exact.
        Self {
            r: f * ((col >> 16) & 0xff) as f32,
            g: f * ((col >> 8) & 0xff) as f32,
            b: f * (col & 0xff) as f32,
            a: f * ((col >> 24) & 0xff) as f32,
        }
    }

    /// The `D3DXCOLOR` to `DWORD` operator: each channel saturated and rounded to a byte, packed
    /// as `0xAARRGGBB`.
    pub fn to_argb(self) -> u32 {
        (channel_to_byte(self.a) << 24)
            | (channel_to_byte(self.r) << 16)
            | (channel_to_byte(self.g) << 8)
            | channel_to_byte(self.b)
    }

    /// `D3DXColorAdjustContrast`: the RGB channels are scaled around 0.5; alpha is kept.
    pub fn adjust_contrast(self, s: f32) -> Self {
        Self {
            r: 0.5 + s * (self.r - 0.5),
            g: 0.5 + s * (self.g - 0.5),
            b: 0.5 + s * (self.b - 0.5),
            a: self.a,
        }
    }

    /// `D3DXColorAdjustSaturation`: the RGB channels are scaled around the grey level; alpha is
    /// kept.
    pub fn adjust_saturation(self, s: f32) -> Self {
        let grey = self.r * 0.2125 + self.g * 0.7154 + self.b * 0.0721;
        Self {
            r: grey + s * (self.r - grey),
            g: grey + s * (self.g - grey),
            b: grey + s * (self.b - grey),
            a: self.a,
        }
    }

    /// `D3DXColorLerp`: `self` at `s = 0` and `pc2` at `s = 1`.
    pub fn lerp(self, pc2: Self, s: f32) -> Self {
        Self {
            r: (1.0 - s) * self.r + s * pc2.r,
            g: (1.0 - s) * self.g + s * pc2.g,
            b: (1.0 - s) * self.b + s * pc2.b,
            a: (1.0 - s) * self.a + s * pc2.a,
        }
    }

    /// `D3DXColorModulate`: the component-wise product.
    pub fn modulate(self, pc2: Self) -> Self {
        Self {
            r: self.r * pc2.r,
            g: self.g * pc2.g,
            b: self.b * pc2.b,
            a: self.a * pc2.a,
        }
    }

    /// `D3DXColorNegative`: `1 - c` for the RGB channels, with no clamping; alpha is kept.
    pub fn negative(self) -> Self {
        Self {
            r: 1.0 - self.r,
            g: 1.0 - self.g,
            b: 1.0 - self.b,
            a: self.a,
        }
    }

    /// `D3DXColorScale`: every channel, alpha included, times `s`.
    pub fn scale(self, s: f32) -> Self {
        Self {
            r: s * self.r,
            g: s * self.g,
            b: s * self.b,
            a: s * self.a,
        }
    }

    /// `D3DXColorSubtract`.
    pub fn subtract(self, pc2: Self) -> Self {
        Self {
            r: self.r - pc2.r,
            g: self.g - pc2.g,
            b: self.b - pc2.b,
            a: self.a - pc2.a,
        }
    }
}

/// `D3DXFresnelTerm`: the Fresnel reflectance for unpolarized light.
pub fn fresnel_term(costheta: f32, refractionindex: f32) -> f32 {
    let g = (refractionindex * refractionindex + costheta * costheta - 1.0).sqrt();
    let a = g + costheta;
    let d = g - costheta;
    let mut result = (costheta * a - 1.0) * (costheta * a - 1.0)
        / ((costheta * d + 1.0) * (costheta * d + 1.0))
        + 1.0;
    result *= 0.5 * d * d / (a * a);
    result
}
