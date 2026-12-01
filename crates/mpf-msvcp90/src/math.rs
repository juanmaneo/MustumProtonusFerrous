//! Scalar helpers from `math.c`: `_Dtest`, `_Dscale`, `_Exp`, `_Cosh`, `_Sinh`
//! and `_XLgamma`, with the C `float`/`double` pointer arguments as values.
use core::f64::consts::{LN_2, PI};
use core::num::FpCategory;

pub const FP_INFINITE: i16 = 1;
pub const FP_NAN: i16 = 2;
pub const FP_NORMAL: i16 = -1;
pub const FP_SUBNORMAL: i16 = -2;
pub const FP_ZERO: i16 = 0;

/// `dclass`, with msvcrt's `FP_*` values from `include/msvcrt/math.h`.
pub fn dtest(x: f64) -> i16 {
    match x.classify() {
        FpCategory::Nan => FP_NAN,
        FpCategory::Infinite => FP_INFINITE,
        FpCategory::Subnormal => FP_SUBNORMAL,
        FpCategory::Normal => FP_NORMAL,
        FpCategory::Zero => FP_ZERO,
    }
}

/// `_FDtest`. The C code widens to `double` first, so a subnormal `float`
/// is classified as `FP_NORMAL`.
pub fn fdtest(x: f32) -> i16 {
    dtest(f64::from(x))
}

/// `_Dscale`: multiplies by `pow(2, exp)` and classifies the result.
pub fn dscale(x: &mut f64, exp: i32) -> i16 {
    *x *= 2f64.powf(f64::from(exp));
    dtest(*x)
}

/// `_FDscale`: the multiplication is done in `double`, then stored as `float`.
pub fn fdscale(x: &mut f32, exp: i32) -> i16 {
    *x = (f64::from(*x) * 2f64.powf(f64::from(exp))) as f32;
    fdtest(*x)
}

/// `_Exp`: `*x = y * 2^(*x / ln 2) * 2^scale`.
///
/// Out-of-range integral parts saturate the scale, matching the intent of
/// the C overflow checks (C's `double` to `int` conversion is otherwise UB).
pub fn exp(x: &mut f64, y: f64, scale: i32) -> i16 {
    if y == 0.0 {
        *x = 0.0;
        return FP_ZERO;
    }
    *x /= LN_2;
    let ed = x.floor();
    *x -= ed;
    let e = ed as i32;
    let scale = if ed != f64::from(e) && ed > 0.0 {
        i32::MAX
    } else if ed != f64::from(e) && ed < 0.0 {
        i32::MIN
    } else if scale > 0 && e > 0 && scale.wrapping_add(e) <= 0 {
        i32::MAX
    } else if scale < 0 && e < 0 && scale.wrapping_add(e) >= 0 {
        i32::MIN
    } else {
        scale.wrapping_add(e)
    };
    *x = y * 2f64.powf(*x);
    dscale(x, scale)
}

/// `_FExp`: the exponent is computed in `double`, then stored as `float`.
pub fn fexp(x: &mut f32, y: f32, scale: i16) -> i16 {
    let mut d = f64::from(*x);
    exp(&mut d, f64::from(y), i32::from(scale));
    *x = d as f32;
    fdtest(*x)
}

pub fn cosh(x: f64, y: f64) -> f64 {
    y * x.cosh()
}
pub fn sinh(x: f64, y: f64) -> f64 {
    y * x.sinh()
}
pub fn fcosh(x: f32, y: f32) -> f32 {
    (f64::from(y) * f64::from(x).cosh()) as f32
}
pub fn fsinh(x: f32, y: f32) -> f32 {
    (f64::from(y) * f64::from(x).sinh()) as f32
}

/// `std::_XLgamma`: Lanczos approximation (g = 5, n = 6) of `ln |Gamma(z)|`,
/// with the reflection formula below 0.5.
pub fn xlgamma(z: f64) -> f64 {
    const LC: [f64; 7] = [
        1.000000000190015,
        76.18009172947146,
        -86.50532032941677,
        24.01409824083091,
        -1.231739572450155,
        0.1208650973866179e-2,
        -0.5395239384953e-5,
    ];
    const LOG_SQRT_2PI: f64 = 0.918_938_533_204_672_7;
    let base = z + 4.5;
    if z < 0.5 {
        return (PI / (PI * z).sin()).ln() - xlgamma(1.0 - z);
    }
    let z = z - 1.0;
    let mut sum = 0.0;
    for i in (1..LC.len()).rev() {
        sum += LC[i] / (z + i as f64);
    }
    sum += LC[0];
    LOG_SQRT_2PI + sum.ln() - base + base.ln() * (z + 0.5)
}

pub fn xlgamma_f32(z: f32) -> f32 {
    xlgamma(f64::from(z)) as f32
}
