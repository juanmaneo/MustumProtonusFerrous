//! The value-returning core of the `_vcomp_atomic_*` entry points in Wine's `dlls/vcomp/main.c`.
//!
//! Each C function reads `*dest`, applies one operation and stores the result through a
//! compare-exchange loop. The functions below take the value that loop read (`old`) and the
//! operand (`val`), and return the value the loop stores.
//!
//! Integer arithmetic wraps, as the compiled code does. Shift counts follow the x86 encoding the
//! Wine tests run on: C promotes 8 and 16-bit operands to `int`, so the count is masked to 5 bits
//! for every width except 64, which is masked to 6. A count at or past the operand width shifts
//! every bit out, leaving 0, or the sign fill for an arithmetic right shift.

use thiserror::Error;

/// A `_vcomp_atomic_div_*` call that the C code traps on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum AtomicError {
    /// The divisor is zero. The C division raises an exception on it.
    #[error("division by zero")]
    DivideByZero,
    /// `MIN / -1` for a 32 or 64-bit signed operand. The quotient does not fit, and the C
    /// division raises an exception on it.
    #[error("signed division overflow")]
    DivideOverflow,
}

// `None` means the count is at or past the width, so every bit has shifted out.
macro_rules! shl_fn {
    ($name:ident, $t:ty, $mask:literal) => {
        /// The value stored by a `_vcomp_atomic_shl_*` call with `old` and `count`.
        pub fn $name(old: $t, count: u32) -> $t {
            old.checked_shl(count & $mask).unwrap_or(0)
        }
    };
}

macro_rules! shr_unsigned_fn {
    ($name:ident, $t:ty, $mask:literal) => {
        /// The value stored by a `_vcomp_atomic_shr_ui*` call with `old` and `count`.
        pub fn $name(old: $t, count: u32) -> $t {
            old.checked_shr(count & $mask).unwrap_or(0)
        }
    };
}

// The count is clamped to the sign bit: a right shift past the width leaves only the sign fill.
macro_rules! shr_signed_fn {
    ($name:ident, $t:ty, $mask:literal) => {
        /// The value stored by a `_vcomp_atomic_shr_i*` call with `old` and `count`.
        pub fn $name(old: $t, count: u32) -> $t {
            old.wrapping_shr((count & $mask).min(<$t>::BITS - 1))
        }
    };
}

// C division of a narrow signed operand promotes to `int` and truncates, so `MIN / -1` wraps.
macro_rules! div_narrow_signed_fn {
    ($name:ident, $t:ty) => {
        /// The value stored by a `_vcomp_atomic_div_i*` call of a narrow operand.
        ///
        /// # Errors
        /// Returns [`AtomicError::DivideByZero`] when `val` is zero.
        pub fn $name(old: $t, val: $t) -> Result<$t, AtomicError> {
            if val == 0 {
                Err(AtomicError::DivideByZero)
            } else {
                Ok(old.wrapping_div(val))
            }
        }
    };
}

macro_rules! div_signed_fn {
    ($name:ident, $t:ty) => {
        /// The value stored by a `_vcomp_atomic_div_i*` call of a 32 or 64-bit operand.
        ///
        /// # Errors
        /// Returns [`AtomicError::DivideByZero`] when `val` is zero and
        /// [`AtomicError::DivideOverflow`] for `MIN / -1`.
        pub fn $name(old: $t, val: $t) -> Result<$t, AtomicError> {
            if val == 0 {
                Err(AtomicError::DivideByZero)
            } else {
                old.checked_div(val).ok_or(AtomicError::DivideOverflow)
            }
        }
    };
}

macro_rules! div_unsigned_fn {
    ($name:ident, $t:ty) => {
        /// The value stored by a `_vcomp_atomic_div_ui*` call.
        ///
        /// # Errors
        /// Returns [`AtomicError::DivideByZero`] when `val` is zero.
        pub fn $name(old: $t, val: $t) -> Result<$t, AtomicError> {
            if val == 0 {
                Err(AtomicError::DivideByZero)
            } else {
                Ok(old / val)
            }
        }
    };
}

/// `_vcomp_atomic_add_i1`: the wrapped sum.
pub fn add_i1(old: i8, val: i8) -> i8 {
    old.wrapping_add(val)
}

/// `_vcomp_atomic_sub_i1`: the wrapped difference.
pub fn sub_i1(old: i8, val: i8) -> i8 {
    old.wrapping_sub(val)
}

/// `_vcomp_atomic_mul_i1`: the wrapped product.
pub fn mul_i1(old: i8, val: i8) -> i8 {
    old.wrapping_mul(val)
}

/// `_vcomp_atomic_and_i1`: the bitwise and.
pub fn and_i1(old: i8, val: i8) -> i8 {
    old & val
}

/// `_vcomp_atomic_or_i1`: the bitwise or.
pub fn or_i1(old: i8, val: i8) -> i8 {
    old | val
}

/// `_vcomp_atomic_xor_i1`: the bitwise exclusive or.
pub fn xor_i1(old: i8, val: i8) -> i8 {
    old ^ val
}

div_narrow_signed_fn!(div_i1, i8);
shl_fn!(shl_i1, i8, 31);
shr_signed_fn!(shr_i1, i8, 31);
div_unsigned_fn!(div_ui1, u8);
shr_unsigned_fn!(shr_ui1, u8, 31);

/// `_vcomp_atomic_add_i2`: the wrapped sum.
pub fn add_i2(old: i16, val: i16) -> i16 {
    old.wrapping_add(val)
}

/// `_vcomp_atomic_sub_i2`: the wrapped difference.
pub fn sub_i2(old: i16, val: i16) -> i16 {
    old.wrapping_sub(val)
}

/// `_vcomp_atomic_mul_i2`: the wrapped product.
pub fn mul_i2(old: i16, val: i16) -> i16 {
    old.wrapping_mul(val)
}

/// `_vcomp_atomic_and_i2`: the bitwise and.
pub fn and_i2(old: i16, val: i16) -> i16 {
    old & val
}

/// `_vcomp_atomic_or_i2`: the bitwise or.
pub fn or_i2(old: i16, val: i16) -> i16 {
    old | val
}

/// `_vcomp_atomic_xor_i2`: the bitwise exclusive or.
pub fn xor_i2(old: i16, val: i16) -> i16 {
    old ^ val
}

div_narrow_signed_fn!(div_i2, i16);
shl_fn!(shl_i2, i16, 31);
shr_signed_fn!(shr_i2, i16, 31);
div_unsigned_fn!(div_ui2, u16);
shr_unsigned_fn!(shr_ui2, u16, 31);

/// `_vcomp_atomic_add_i4`: the wrapped sum.
pub fn add_i4(old: i32, val: i32) -> i32 {
    old.wrapping_add(val)
}

/// `_vcomp_atomic_sub_i4`: the wrapped difference.
pub fn sub_i4(old: i32, val: i32) -> i32 {
    old.wrapping_sub(val)
}

/// `_vcomp_atomic_mul_i4`: the wrapped product.
pub fn mul_i4(old: i32, val: i32) -> i32 {
    old.wrapping_mul(val)
}

/// `_vcomp_atomic_and_i4`: the bitwise and.
pub fn and_i4(old: i32, val: i32) -> i32 {
    old & val
}

/// `_vcomp_atomic_or_i4`: the bitwise or.
pub fn or_i4(old: i32, val: i32) -> i32 {
    old | val
}

/// `_vcomp_atomic_xor_i4`: the bitwise exclusive or.
pub fn xor_i4(old: i32, val: i32) -> i32 {
    old ^ val
}

div_signed_fn!(div_i4, i32);
shl_fn!(shl_i4, i32, 31);
shr_signed_fn!(shr_i4, i32, 31);
div_unsigned_fn!(div_ui4, u32);
shr_unsigned_fn!(shr_ui4, u32, 31);

/// `_vcomp_atomic_add_i8`: the wrapped sum.
pub fn add_i8(old: i64, val: i64) -> i64 {
    old.wrapping_add(val)
}

/// `_vcomp_atomic_sub_i8`: the wrapped difference.
pub fn sub_i8(old: i64, val: i64) -> i64 {
    old.wrapping_sub(val)
}

/// `_vcomp_atomic_mul_i8`: the wrapped product.
pub fn mul_i8(old: i64, val: i64) -> i64 {
    old.wrapping_mul(val)
}

/// `_vcomp_atomic_and_i8`: the bitwise and.
pub fn and_i8(old: i64, val: i64) -> i64 {
    old & val
}

/// `_vcomp_atomic_or_i8`: the bitwise or.
pub fn or_i8(old: i64, val: i64) -> i64 {
    old | val
}

/// `_vcomp_atomic_xor_i8`: the bitwise exclusive or.
pub fn xor_i8(old: i64, val: i64) -> i64 {
    old ^ val
}

div_signed_fn!(div_i8, i64);
shl_fn!(shl_i8, i64, 63);
shr_signed_fn!(shr_i8, i64, 63);
div_unsigned_fn!(div_ui8, u64);
shr_unsigned_fn!(shr_ui8, u64, 63);

/// `_vcomp_atomic_add_r4`: the single-precision sum.
pub fn add_r4(old: f32, val: f32) -> f32 {
    old + val
}

/// `_vcomp_atomic_sub_r4`: the single-precision difference.
pub fn sub_r4(old: f32, val: f32) -> f32 {
    old - val
}

/// `_vcomp_atomic_mul_r4`: the single-precision product.
pub fn mul_r4(old: f32, val: f32) -> f32 {
    old * val
}

/// `_vcomp_atomic_div_r4`: the single-precision quotient. Division by zero gives an infinity, as
/// it does in the C code, and does not trap.
pub fn div_r4(old: f32, val: f32) -> f32 {
    old / val
}

/// `_vcomp_atomic_add_r8`: the double-precision sum.
pub fn add_r8(old: f64, val: f64) -> f64 {
    old + val
}

/// `_vcomp_atomic_sub_r8`: the double-precision difference.
pub fn sub_r8(old: f64, val: f64) -> f64 {
    old - val
}

/// `_vcomp_atomic_mul_r8`: the double-precision product.
pub fn mul_r8(old: f64, val: f64) -> f64 {
    old * val
}

/// `_vcomp_atomic_div_r8`: the double-precision quotient. Division by zero gives an infinity, as
/// it does in the C code, and does not trap.
pub fn div_r8(old: f64, val: f64) -> f64 {
    old / val
}
