//! Value implementation of `complex<float>` and `complex<double>` in `math.c`.
//! Arithmetic and intermediate rounding follow the C expressions, including
//! double-precision libm calls in the single-precision implementation.
use core::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Neg, Sub, SubAssign};

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Complex<T> {
    pub real: T,
    pub imag: T,
}

impl<T> Complex<T> {
    pub const fn new(real: T, imag: T) -> Self {
        Self { real, imag }
    }
}

macro_rules! assignment {
    ($t:ty, $rhs:ty, $trait:ident, $method:ident, $op:tt) => {
        impl $trait<$rhs> for Complex<$t> {
            fn $method(&mut self, rhs: $rhs) { *self = *self $op rhs; }
        }
    };
}

macro_rules! complex_impl {
    ($t:ty) => {
        // The casts are necessary for f32 and intentionally identities for f64.
        #[allow(clippy::unnecessary_cast)]
        impl Complex<$t> {
            pub fn abs(self) -> $t { self.real.hypot(self.imag) }
            pub fn arg(self) -> $t { (self.imag as f64).atan2(self.real as f64) as $t }
            pub fn norm(self) -> $t { self.real * self.real + self.imag * self.imag }
            pub fn conj(self) -> Self { Self::new(self.real, -self.imag) }
            /// `_Fabs` returns the modulus scaled by 2 to the negative exponent.
            pub fn fabs_scaled(self) -> ($t, i32) {
                let value = self.abs();
                if value.is_nan() || value == 0.0 { (value, 0) }
                else if value >= 1.0 { (value / 4.0, 2) }
                else { (value * 4.0, -2) }
            }
            pub fn cos(self) -> Self {
                let (r, i) = (self.real as f64, self.imag as f64);
                Self::new((r.cos() * i.cosh()) as $t, (-r.sin() * i.sinh()) as $t)
            }
            pub fn sin(self) -> Self {
                let (r, i) = (self.real as f64, self.imag as f64);
                Self::new((r.sin() * i.cosh()) as $t, (r.cos() * i.sinh()) as $t)
            }
            pub fn tan(self) -> Self {
                let (r, i) = ((2.0 * self.real) as f64, (2.0 * self.imag) as f64);
                let denom = r.cos() + i.cosh();
                Self::new((r.sin() / denom) as $t, (i.sinh() / denom) as $t)
            }
            pub fn cosh(self) -> Self {
                let (r, i) = (self.real as f64, self.imag as f64);
                Self::new((r.cosh() * i.cos()) as $t, (r.sinh() * i.sin()) as $t)
            }
            pub fn sinh(self) -> Self {
                let (r, i) = (self.real as f64, self.imag as f64);
                Self::new((r.sinh() * i.cos()) as $t, (r.cosh() * i.sin()) as $t)
            }
            pub fn tanh(self) -> Self {
                let tmp = Self::new(-self.imag, self.real).tan();
                Self::new(tmp.imag, -tmp.real)
            }
            pub fn exp(self) -> Self {
                let radius = (self.real as f64).exp() as $t;
                Self::new((radius as f64 * (self.imag as f64).cos()) as $t,
                    (radius as f64 * (self.imag as f64).sin()) as $t)
            }
            pub fn log(self) -> Self { Self::new((self.abs() as f64).ln() as $t, self.arg()) }
            pub fn log10(self) -> Self {
                let log = self.log();
                Self::new((log.real as f64 * core::f64::consts::LOG10_E) as $t,
                    (log.imag as f64 * core::f64::consts::LOG10_E) as $t)
            }
            pub fn polar(radius: $t, theta: $t) -> Self {
                Self::new((radius as f64 * (theta as f64).cos()) as $t,
                    (radius as f64 * (theta as f64).sin()) as $t)
            }
            pub fn pow(self, exponent: Self) -> Self {
                let abs = self.abs();
                let arg = self.arg();
                let mut radius = (abs as f64).powf(exponent.real as f64) as $t;
                let mut theta = exponent.real * arg;
                if exponent.imag != 0.0 {
                    radius = (radius as f64 * ((-exponent.imag * arg) as f64).exp()) as $t;
                    theta = (theta as f64 + exponent.imag as f64 * (abs as f64).ln()) as $t;
                }
                Self::polar(radius, theta)
            }
            pub fn powf(self, exponent: $t) -> Self { self.pow(Self::from(exponent)) }
            /// Integer exponentiation by squaring, including negative exponents.
            /// Unlike C's signed negation, `i32::MIN` is well-defined here.
            pub fn powi(self, exponent: i32) -> Self {
                let mut result = Self::from(1.0);
                let mut base = if exponent < 0 { result / self } else { self };
                let mut n = exponent.unsigned_abs();
                while n > 0 {
                    if n & 1 != 0 { result *= base; }
                    if n != 1 { base *= base; }
                    n >>= 1;
                }
                result
            }
            pub fn sqrt(self) -> Self { self.powf(0.5) }
        }
        impl From<$t> for Complex<$t> {
            fn from(real: $t) -> Self { Self::new(real, 0.0) }
        }
        impl PartialEq<$t> for Complex<$t> {
            fn eq(&self, rhs: &$t) -> bool { self.real == *rhs && self.imag == 0.0 }
        }
        impl PartialEq<Complex<$t>> for $t {
            fn eq(&self, rhs: &Complex<$t>) -> bool { rhs == self }
        }
        impl Neg for Complex<$t> {
            type Output = Self;
            fn neg(self) -> Self { Self::new(-self.real, -self.imag) }
        }
        impl Add for Complex<$t> {
            type Output = Self;
            fn add(self, rhs: Self) -> Self { Self::new(self.real + rhs.real, self.imag + rhs.imag) }
        }
        impl Sub for Complex<$t> {
            type Output = Self;
            fn sub(self, rhs: Self) -> Self { Self::new(self.real - rhs.real, self.imag - rhs.imag) }
        }
        impl Mul for Complex<$t> {
            type Output = Self;
            fn mul(self, rhs: Self) -> Self {
                Self::new(self.real * rhs.real - self.imag * rhs.imag,
                    self.imag * rhs.real + self.real * rhs.imag)
            }
        }
        impl Div for Complex<$t> {
            type Output = Self;
            fn div(self, rhs: Self) -> Self {
                if (rhs.real == 0.0 && rhs.imag == 0.0) || self.real.is_nan()
                    || self.imag.is_nan() || rhs.real.is_nan() || rhs.imag.is_nan() {
                    return Self::new(<$t>::NAN, <$t>::NAN);
                }
                if rhs.real.abs() >= rhs.imag.abs() {
                    let tmp = rhs.imag / rhs.real;
                    let den = rhs.real + rhs.imag * tmp;
                    Self::new((self.real + self.imag * tmp) / den,
                        (self.imag - self.real * tmp) / den)
                } else {
                    let tmp = rhs.real / rhs.imag;
                    let den = rhs.real * tmp + rhs.imag;
                    Self::new((self.real * tmp + self.imag) / den,
                        (self.imag * tmp - self.real) / den)
                }
            }
        }
        impl Add<$t> for Complex<$t> {
            type Output = Self;
            fn add(self, rhs: $t) -> Self { Self::new(self.real + rhs, self.imag) }
        }
        impl Sub<$t> for Complex<$t> {
            type Output = Self;
            fn sub(self, rhs: $t) -> Self { Self::new(self.real - rhs, self.imag) }
        }
        impl Mul<$t> for Complex<$t> {
            type Output = Self;
            fn mul(self, rhs: $t) -> Self { Self::new(self.real * rhs, self.imag * rhs) }
        }
        impl Div<$t> for Complex<$t> {
            type Output = Self;
            fn div(self, rhs: $t) -> Self { Self::new(self.real / rhs, self.imag / rhs) }
        }
        impl Add<Complex<$t>> for $t {
            type Output = Complex<$t>;
            fn add(self, rhs: Complex<$t>) -> Self::Output { Complex::new(self + rhs.real, rhs.imag) }
        }
        impl Sub<Complex<$t>> for $t {
            type Output = Complex<$t>;
            fn sub(self, rhs: Complex<$t>) -> Self::Output { Complex::new(self - rhs.real, -rhs.imag) }
        }
        impl Mul<Complex<$t>> for $t {
            type Output = Complex<$t>;
            fn mul(self, rhs: Complex<$t>) -> Self::Output { Complex::new(self * rhs.real, self * rhs.imag) }
        }
        impl Div<Complex<$t>> for $t {
            type Output = Complex<$t>;
            fn div(self, rhs: Complex<$t>) -> Self::Output { Complex::from(self) / rhs }
        }
        assignment!($t, Self, AddAssign, add_assign, +);
        assignment!($t, Self, SubAssign, sub_assign, -);
        assignment!($t, Self, MulAssign, mul_assign, *);
        assignment!($t, Self, DivAssign, div_assign, /);
        assignment!($t, $t, AddAssign, add_assign, +);
        assignment!($t, $t, SubAssign, sub_assign, -);
        assignment!($t, $t, MulAssign, mul_assign, *);
        assignment!($t, $t, DivAssign, div_assign, /);
    };
}
complex_impl!(f32);
complex_impl!(f64);

impl From<Complex<f32>> for Complex<f64> {
    fn from(value: Complex<f32>) -> Self {
        Self::new(value.real as f64, value.imag as f64)
    }
}
impl From<Complex<f64>> for Complex<f32> {
    fn from(value: Complex<f64>) -> Self {
        Self::new(value.real as f32, value.imag as f32)
    }
}
