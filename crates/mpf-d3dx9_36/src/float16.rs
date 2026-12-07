//! `D3DXFloat32To16Array` and `D3DXFloat16To32Array` of Wine's `dlls/d3dx9_36/math.c`, with the
//! `float_32_to_16` and `float_16_to_32` helpers of `dlls/d3dx9_36/d3dx_helpers.c`.

/// `D3DXFloat32To16Array`: stores each `f32` of `input` as an IEEE half float in `out`. The C
/// `D3DXFLOAT16` is a struct around a `WORD`; here that `WORD` is a `u16`. The element count is
/// the length of `input`.
///
/// # Panics
///
/// Panics if `out` is shorter than `input`.
pub fn float32_to_16_array(out: &mut [u16], input: &[f32]) {
    assert!(out.len() >= input.len(), "output buffer too short");
    for (dst, &src) in out.iter_mut().zip(input) {
        *dst = float_32_to_16(src);
    }
}

/// `D3DXFloat16To32Array`: widens each half float of `input` to an `f32` in `out`. The element
/// count is the length of `input`.
///
/// # Panics
///
/// Panics if `out` is shorter than `input`.
pub fn float16_to_32_array(out: &mut [f32], input: &[u16]) {
    assert!(out.len() >= input.len(), "output buffer too short");
    for (dst, &src) in out.iter_mut().zip(input) {
        *dst = float_16_to_32(src);
    }
}

// The C code narrows through `int` and `WORD`. The float to integer casts only see values
// normalized into [1024, 2048) and the result is at most 0xffff by construction, so the
// truncation and the sign conversion are exact.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn float_32_to_16(value: f32) -> u16 {
    let negative = value.is_sign_negative();
    let sign: u32 = if negative { 0x8000 } else { 0 };
    let mut tmp = value.abs();
    if !tmp.is_finite() {
        return if negative { 0xffff } else { 0x7fff };
    }
    if tmp == 0.0 {
        return sign as u16;
    }

    let mut exp: i32 = 0;
    if tmp < 1024.0 {
        while tmp < 1024.0 {
            tmp *= 2.0;
            exp -= 1;
        }
    } else {
        while tmp >= 2048.0 {
            tmp /= 2.0;
            exp += 1;
        }
    }
    // 10 mantissa bits plus the 15 bias of the half format.
    exp += 25;
    let origexp = exp;

    let mut mantissa = tmp as u32;
    // The integer part is below 2048, so it converts to f32 exactly.
    let fraction = tmp - mantissa as f32;
    if (fraction == 0.5 && mantissa % 2 == 1) || fraction > 0.5 {
        mantissa += 1;
    }
    if mantissa == 2048 {
        mantissa = 1024;
        exp += 1;
    }

    let ret: u32 = if exp > 31 {
        0x7fff
    } else if exp <= 0 {
        if exp < -11 {
            0
        } else {
            // A subnormal half: the mantissa is shifted right by the distance below the
            // normal range, and rounded to nearest even from the bits shifted out.
            let shift = 1 - origexp;
            let mut sub = (tmp * 8192.0) as u32;
            sub >>= shift;
            sub -= !(sub >> 13) & 1;
            sub >>= 12;
            let rounding = sub & 1;
            sub >>= 1;
            sub + rounding
        }
    } else {
        ((exp as u32) << 10) | (mantissa & 0x3ff)
    };
    (ret | sign) as u16
}

fn float_16_to_32(value: u16) -> f32 {
    let sign = value & 0x8000;
    let exponent = (value & 0x7c00) >> 10;
    let mantissa = value & 0x3ff;
    let sgn = if sign != 0 { -1.0f32 } else { 1.0 };
    if exponent == 0 {
        if mantissa == 0 {
            sgn * 0.0
        } else {
            sgn * 2f32.powf(-14.0) * (f32::from(mantissa) / 1024.0)
        }
    } else {
        sgn * 2f32.powf(f32::from(exponent) - 15.0) * (1.0 + f32::from(mantissa) / 1024.0)
    }
}
