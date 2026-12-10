//! Safe model of `dlls/ntdll/large_int.c`: 64-bit integer arithmetic, shifts,
//! divisions and the `RtlLargeIntegerToChar` / `RtlInt64ToUnicodeString`
//! converters, plus the MSVC runtime helpers (`_alldiv`, `_aulldiv`, ...).
//!
//! Port notes:
//! - `LONGLONG` and `ULONGLONG` map to `i64` and `u64`. C pointer
//!   out-parameters become return values or `&mut` parameters. The
//!   `RtlLargeIntegerToChar` input pointer becomes a `u64` value.
//! - NTSTATUS results use [`crate::ntstatus::NtStatus`]. Native hardware faults
//!   (division by zero, `divl` quotient overflow) use [`LargeIntError`].
//! - The `asm(__ASM_NAME(...))` symbol names and the `__stdcall` convention are
//!   native ABI details and are not modelled. The MSVC helpers are plain
//!   functions named without the leading underscore.
//! - The i386 trampolines `_allshl`, `_allshr` and `_aullshr` only move stack
//!   arguments into registers for the `__regs__*` helpers, so they have no
//!   separate port. The `__regs__*` helpers are `regs_allshl`, `regs_allshr`
//!   and `regs_aullshr`. The `_alldvrm` and `_aulldvrm` trampolines are
//!   ported as `alldvrm` and `aulldvrm`.
//! - The Wine code is 32-bit only (`#ifndef _WIN64` / `__i386__`). The
//!   algorithms are ported target-independently, so they are available on all
//!   platforms.
//! - Shift counts of the width or more are undefined in C. The port masks
//!   them to the width, as the x86 shift instructions do.

use std::fmt;
use std::sync::atomic::{AtomicI64, Ordering};

use crate::ntstatus::{
    NtStatus, STATUS_ACCESS_VIOLATION, STATUS_BUFFER_OVERFLOW, STATUS_INVALID_PARAMETER,
    STATUS_SUCCESS,
};

const LOWER_32_MASK: u64 = 0xffff_ffff;

/// Failure of a native operation that raises a hardware fault in Wine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LargeIntError {
    /// The divisor is zero. Native code raises a divide fault.
    DivideByZero,
    /// The quotient does not fit in 32 bits. `divl` raises `#DE` on i386.
    QuotientOverflow,
}

impl fmt::Display for LargeIntError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DivideByZero => f.write_str("division by zero"),
            Self::QuotientOverflow => f.write_str("quotient does not fit in 32 bits"),
        }
    }
}

impl std::error::Error for LargeIntError {}

/// Adds two 64-bit integers. Overflow wraps.
pub fn rtl_large_integer_add(a: i64, b: i64) -> i64 {
    a.wrapping_add(b)
}

/// Subtracts `b` from `a`. Overflow wraps.
pub fn rtl_large_integer_subtract(a: i64, b: i64) -> i64 {
    a.wrapping_sub(b)
}

/// Negates `a`. `i64::MIN` maps to itself, as two's-complement negation does.
pub fn rtl_large_integer_negate(a: i64) -> i64 {
    a.wrapping_neg()
}

/// Shifts `a` left by `count` bits. The count is taken modulo 64.
pub fn rtl_large_integer_shift_left(a: i64, count: i32) -> i64 {
    a.wrapping_shl(count.cast_unsigned())
}

/// Logically shifts `a` right by `count` bits, filling with zeros. The count
/// is taken modulo 64.
pub fn rtl_large_integer_shift_right(a: i64, count: i32) -> i64 {
    a.cast_unsigned()
        .wrapping_shr(count.cast_unsigned())
        .cast_signed()
}

/// Arithmetically shifts `a` right by `count` bits, filling with the sign bit.
/// The count is taken modulo 64.
pub fn rtl_large_integer_arithmetic_shift(a: i64, count: i32) -> i64 {
    a.wrapping_shr(count.cast_unsigned())
}

/// Divides `a` by `b` as unsigned 64-bit integers.
///
/// If `rem` is given, it receives the remainder.
///
/// # Errors
///
/// Returns [`LargeIntError::DivideByZero`] if `b` is zero. `rem` is not written.
pub fn rtl_large_integer_divide(
    a: u64,
    b: u64,
    rem: Option<&mut u64>,
) -> Result<u64, LargeIntError> {
    let quotient = a.checked_div(b).ok_or(LargeIntError::DivideByZero)?;
    if let Some(out) = rem {
        *out = a - quotient * b;
    }
    Ok(quotient)
}

/// Widens a signed 32-bit integer to 64 bits.
pub fn rtl_convert_long_to_large_integer(a: i32) -> i64 {
    i64::from(a)
}

/// Widens an unsigned 32-bit integer to 64 bits.
pub fn rtl_convert_ulong_to_large_integer(a: u32) -> u64 {
    u64::from(a)
}

/// Multiplies two signed 32-bit integers into a 64-bit product.
pub fn rtl_enlarged_integer_multiply(a: i32, b: i32) -> i64 {
    i64::from(a) * i64::from(b)
}

/// Multiplies two unsigned 32-bit integers into a 64-bit product.
pub fn rtl_enlarged_unsigned_multiply(a: u32, b: u32) -> u64 {
    u64::from(a) * u64::from(b)
}

/// Divides a 64-bit unsigned integer by a 32-bit unsigned integer.
///
/// If `remptr` is given, it receives the remainder.
///
/// # Errors
///
/// Returns [`LargeIntError::DivideByZero`] if `b` is zero, and
/// [`LargeIntError::QuotientOverflow`] if the quotient does not fit in 32
/// bits. On 32-bit non-x86 targets, the quotient is truncated to 32 bits
/// instead. On i386, quotient overflow raises a fault in the `divl` operation.
pub fn rtl_enlarged_unsigned_divide(
    a: u64,
    b: u32,
    remptr: Option<&mut u32>,
) -> Result<u32, LargeIntError> {
    let divisor = u64::from(b);
    let quotient = a.checked_div(divisor).ok_or(LargeIntError::DivideByZero)?;
    let ret = {
        #[cfg(all(target_pointer_width = "32", not(target_arch = "x86")))]
        {
            quotient as u32
        }
        #[cfg(not(all(target_pointer_width = "32", not(target_arch = "x86"))))]
        {
            u32::try_from(quotient).map_err(|_| LargeIntError::QuotientOverflow)?
        }
    };
    if let Some(out) = remptr {
        *out = low_word(a % divisor);
    }
    Ok(ret)
}

/// Divides a signed 64-bit integer by a signed 32-bit integer.
///
/// If `rem` is given, it receives the remainder.
///
/// The `i64::MIN / -1` case wraps to `i64::MIN` with remainder zero instead of
/// trapping.
///
/// # Errors
///
/// Returns [`LargeIntError::DivideByZero`] if `b` is zero. `rem` is not written.
pub fn rtl_extended_large_integer_divide(
    a: i64,
    b: i32,
    rem: Option<&mut i32>,
) -> Result<i64, LargeIntError> {
    if b == 0 {
        return Err(LargeIntError::DivideByZero);
    }
    let divisor = i64::from(b);
    let quotient = a.wrapping_div(divisor);
    if let Some(out) = rem {
        *out = low_i32(a.wrapping_rem(divisor));
    }
    Ok(quotient)
}

/// Multiplies a 64-bit integer by a 32-bit integer. Overflow wraps.
pub fn rtl_extended_integer_multiply(a: i64, b: i32) -> i64 {
    a.wrapping_mul(i64::from(b))
}

/// Divides `dividend` by a constant using its precomputed inverse.
///
/// The result is `(|dividend| * inverse_divisor) >> (64 + shift)`, with the
/// sign of `dividend`. `inverse_divisor` is read as unsigned, and `shift` is
/// taken modulo 64.
pub fn rtl_extended_magic_divide(dividend: i64, inverse_divisor: i64, shift: i32) -> i64 {
    let positive = dividend >= 0;
    let magnitude = dividend.unsigned_abs();
    let dividend_high = magnitude >> 32;
    let dividend_low = magnitude & LOWER_32_MASK;
    let inverse = inverse_divisor.cast_unsigned();
    let inverse_high = inverse >> 32;
    let inverse_low = inverse & LOWER_32_MASK;

    let ah_bl = dividend_high * inverse_low;
    let al_bh = dividend_low * inverse_high;
    // High 64-bit word of the 128-bit product. `|dividend|` is at most 2^63 and
    // the inverse is below 2^64, so the product is below 2^127, and the plain
    // additions below cannot overflow.
    let product_high = dividend_high * inverse_high
        + (ah_bl >> 32)
        + (al_bh >> 32)
        + (((ah_bl & LOWER_32_MASK)
            + (al_bh & LOWER_32_MASK)
            + ((dividend_low * inverse_low) >> 32))
            >> 32);

    let result = product_high
        .wrapping_shr(shift.cast_unsigned())
        .cast_signed();
    if positive {
        result
    } else {
        result.wrapping_neg()
    }
}

/// Atomically replaces `dest` with `exchange` if it currently equals
/// `compare`. Returns the previous value in both cases.
pub fn rtl_interlocked_compare_exchange64(dest: &AtomicI64, exchange: i64, compare: i64) -> i64 {
    match dest.compare_exchange(compare, exchange, Ordering::SeqCst, Ordering::SeqCst) {
        Ok(previous) | Err(previous) => previous,
    }
}

/// Converts `value` to ASCII digits in `base` and writes them into `buffer`.
///
/// Base 0 means base 10. The buffer receives a NUL terminator when `length`
/// allows it. When the digits fill `length` exactly, the NUL is omitted.
///
/// The value is passed by value. The native function reads it through a
/// pointer, which has no safe equivalent.
///
/// # Errors
///
/// Returns `STATUS_INVALID_PARAMETER` if `base` is not 0, 2, 8, 10 or 16.
/// Returns `STATUS_BUFFER_OVERFLOW` if the digits do not fit in `length`, or
/// if `buffer` is shorter than the bytes that would be written. Returns
/// `STATUS_ACCESS_VIOLATION` if `buffer` is `None`. Nothing is written on
/// error.
pub fn rtl_large_integer_to_char(
    value: u64,
    base: u32,
    length: usize,
    buffer: Option<&mut [u8]>,
) -> NtStatus {
    let Some(radix) = radix_for_base(base) else {
        return STATUS_INVALID_PARAMETER;
    };
    let Some(mut digits) = digits_of(value, radix) else {
        return STATUS_INVALID_PARAMETER;
    };
    let len = digits.len();
    if len > length {
        return STATUS_BUFFER_OVERFLOW;
    }
    let Some(dest) = buffer else {
        return STATUS_ACCESS_VIOLATION;
    };
    let needs_nul = len < length;
    let written = if needs_nul { len + 1 } else { len };
    if dest.len() < written {
        return STATUS_BUFFER_OVERFLOW;
    }
    if needs_nul {
        digits.push(0);
    }
    for (slot, byte) in dest.iter_mut().zip(digits) {
        *slot = byte;
    }
    STATUS_SUCCESS
}

/// Converts `value` to a NUL-terminated UTF-16 string in `base`.
///
/// Base 0 means base 10. `length` receives the length of the text in bytes,
/// as the native `UNICODE_STRING::Length` does, and is set even on overflow.
/// `buffer` holds `MaximumLength` in UTF-16 units, so its byte capacity is
/// twice its length. A NUL is written only when it fits.
///
/// # Errors
///
/// Returns `STATUS_INVALID_PARAMETER` if `base` is not 0, 2, 8, 10 or 16, and
/// leaves `length` and `buffer` untouched. Returns `STATUS_BUFFER_OVERFLOW` if
/// the text in bytes is at least the capacity of `buffer` in bytes. That
/// includes an exact fit, because the NUL would not fit. `buffer` is not
/// written in that case.
pub fn rtl_int64_to_unicode_string(
    value: u64,
    base: u32,
    length: &mut u16,
    buffer: &mut [u16],
) -> NtStatus {
    let Some(radix) = radix_for_base(base) else {
        return STATUS_INVALID_PARAMETER;
    };
    let Some(digits) = digits_of(value, radix) else {
        return STATUS_INVALID_PARAMETER;
    };
    // At most 64 binary digits, so the byte count is at most 128.
    let text_bytes = digits.len() * 2;
    let Ok(text_length) = u16::try_from(text_bytes) else {
        return STATUS_INVALID_PARAMETER;
    };
    *length = text_length;
    if text_bytes >= buffer.len() * 2 {
        return STATUS_BUFFER_OVERFLOW;
    }
    let mut units: Vec<u16> = digits.into_iter().map(u16::from).collect();
    units.push(0);
    for (slot, unit) in buffer.iter_mut().zip(units) {
        *slot = unit;
    }
    STATUS_SUCCESS
}

/// Signed 64-bit division with the sign rules of the MSVC `_alldiv` helper:
/// the quotient is negative when the signs differ.
///
/// # Errors
///
/// Returns [`LargeIntError::DivideByZero`] if `b` is zero.
pub fn alldiv(a: i64, b: i64) -> Result<i64, LargeIntError> {
    let (quotient, _) = signed_divmod(a, b)?;
    Ok(quotient)
}

/// Multiplies two 64-bit integers. The low 64 bits of the product are the
/// result, which equals the wrapping product. Wine computes the same value
/// from 16-bit partial products.
pub fn allmul(a: i64, b: i64) -> i64 {
    a.wrapping_mul(b)
}

/// Signed 64-bit remainder with the sign rules of the MSVC `_allrem` helper:
/// the remainder takes the sign of `a`.
///
/// # Errors
///
/// Returns [`LargeIntError::DivideByZero`] if `b` is zero.
pub fn allrem(a: i64, b: i64) -> Result<i64, LargeIntError> {
    let (_, remainder) = signed_divmod(a, b)?;
    Ok(remainder)
}

/// Unsigned 64-bit division (MSVC `_aulldiv`).
///
/// # Errors
///
/// Returns [`LargeIntError::DivideByZero`] if `b` is zero.
pub fn aulldiv(a: u64, b: u64) -> Result<u64, LargeIntError> {
    let (quotient, _) = udivmod(a, b)?;
    Ok(quotient)
}

/// Unsigned 64-bit remainder (MSVC `_aullrem`).
///
/// # Errors
///
/// Returns [`LargeIntError::DivideByZero`] if `b` is zero.
pub fn aullrem(a: u64, b: u64) -> Result<u64, LargeIntError> {
    let (_, remainder) = udivmod(a, b)?;
    Ok(remainder)
}

/// Signed division returning `(quotient, remainder)`. This is the result pair
/// of the MSVC `_alldvrm` helper, which returns the quotient in `edx:eax` and
/// the remainder in `ebx:ecx`.
///
/// # Errors
///
/// Returns [`LargeIntError::DivideByZero`] if `b` is zero.
pub fn alldvrm(a: i64, b: i64) -> Result<(i64, i64), LargeIntError> {
    signed_divmod(a, b)
}

/// Unsigned division returning `(quotient, remainder)`. This is the result
/// pair of the MSVC `_aulldvrm` helper.
///
/// # Errors
///
/// Returns [`LargeIntError::DivideByZero`] if `b` is zero.
pub fn aulldvrm(a: u64, b: u64) -> Result<(u64, u64), LargeIntError> {
    udivmod(a, b)
}

/// Shifts `a` left by `b` bits, the `__regs__allshl` helper. Counts of 64 or
/// more give zero.
///
/// The native helper takes its count as `unsigned char`, so a 32-bit count
/// such as `0x108` arrives as `0x08`. A count of zero leaves `a` unchanged.
/// The native code reads the count past the 32-bit width there, which is
/// undefined.
pub fn regs_allshl(a: i64, b: u8) -> i64 {
    if b >= 64 {
        0
    } else {
        a.wrapping_shl(u32::from(b))
    }
}

/// Arithmetically shifts `a` right by `b` bits, the `__regs__allshr` helper.
/// Counts of 64 or more fill with the sign bit. A count of zero leaves `a`
/// unchanged, as in [`regs_allshl`].
pub fn regs_allshr(a: i64, b: u8) -> i64 {
    // A shift by 63 fills with the sign bit, the same as a larger count.
    a.wrapping_shr(u32::from(b.min(63)))
}

/// Logically shifts `a` right by `b` bits, the `__regs__aullshr` helper.
/// Counts of 64 or more give zero. A count of zero leaves `a` unchanged, as in
/// [`regs_allshl`].
pub fn regs_aullshr(a: u64, b: u8) -> u64 {
    if b >= 64 {
        0
    } else {
        a.wrapping_shr(u32::from(b))
    }
}

fn radix_for_base(base: u32) -> Option<u64> {
    match base {
        0 => Some(10),
        2 | 8 | 10 | 16 => Some(u64::from(base)),
        _ => None,
    }
}

/// Renders `value` in `radix` with the most significant digit first. Zero
/// gives a single `'0'`.
///
/// Returns `None` only if a digit does not fit in a byte, which cannot happen
/// for the radices accepted by `radix_for_base`.
fn digits_of(value: u64, radix: u64) -> Option<Vec<u8>> {
    let mut digits = Vec::new();
    let mut rest = value;
    loop {
        let Ok(digit) = u8::try_from(rest % radix) else {
            return None;
        };
        digits.push(if digit < 10 {
            b'0' + digit
        } else {
            b'A' + (digit - 10)
        });
        rest /= radix;
        if rest == 0 {
            break;
        }
    }
    digits.reverse();
    Some(digits)
}

fn signed_divmod(a: i64, b: i64) -> Result<(i64, i64), LargeIntError> {
    let (quotient, remainder) = udivmod(a.unsigned_abs(), b.unsigned_abs())?;
    Ok((
        signed_from_magnitude(quotient, (a < 0) != (b < 0)),
        signed_from_magnitude(remainder, a < 0),
    ))
}

/// Applies a sign to a magnitude with two's-complement negation, as the C
/// code does with `(x ^ s) - s`. Magnitudes of `2^63` wrap to `i64::MIN`.
fn signed_from_magnitude(magnitude: u64, negative: bool) -> i64 {
    let value = magnitude.cast_signed();
    if negative {
        value.wrapping_neg()
    } else {
        value
    }
}

/// Bit index of the highest set bit (`BitScanReverse`). Callers pass a
/// nonzero value. For zero the saturating subtraction returns 0 instead of
/// the undefined native result.
fn bit_scan_reverse(x: u32) -> u32 {
    (u32::BITS - 1).saturating_sub(x.leading_zeros())
}

/// High 32-bit half of `x`.
fn high_word(x: u64) -> u32 {
    let [_, _, _, _, b4, b5, b6, b7] = x.to_le_bytes();
    u32::from_le_bytes([b4, b5, b6, b7])
}

/// Low 32-bit half of `x`.
fn low_word(x: u64) -> u32 {
    let [b0, b1, b2, b3, ..] = x.to_le_bytes();
    u32::from_le_bytes([b0, b1, b2, b3])
}

/// Low 32 bits of `x` as a signed value. The caller guarantees `x` fits in `i32`.
fn low_i32(x: i64) -> i32 {
    let [b0, b1, b2, b3, ..] = x.to_le_bytes();
    i32::from_le_bytes([b0, b1, b2, b3])
}

/// Unsigned division returning `(quotient, remainder)`. This is Wine's
/// `udivmod`, which implements 64-bit division on 32-bit halves.
///
/// Each special case of the C code returns the exact quotient and remainder
/// for its operands. The general case runs the restoring division loop. The C
/// code builds `q = n << (64 - shift)` and `r = n >> shift` from its 32-bit
/// halves, and this port uses the same 64-bit forms.
///
/// The loop decides "r >= d" from the sign of `d - r - 1`. As in Wine, this is
/// only exact while `d` is below 2^63.
///
/// # Errors
///
/// Returns [`LargeIntError::DivideByZero`] if `divisor` is zero.
fn udivmod(dividend: u64, divisor: u64) -> Result<(u64, u64), LargeIntError> {
    if divisor == 0 {
        return Err(LargeIntError::DivideByZero);
    }
    // Wine has separate branches for powers of two. A mask and a shift give
    // the same quotient and remainder.
    if divisor.is_power_of_two() {
        return Ok((
            dividend >> divisor.trailing_zeros(),
            dividend & (divisor - 1),
        ));
    }

    let n_hi = high_word(dividend);
    let n_lo = low_word(dividend);
    let d_hi = high_word(divisor);
    let d_lo = low_word(divisor);

    if n_hi == 0 {
        if d_hi == 0 {
            return Ok((dividend / divisor, dividend % divisor));
        }
        return Ok((0, dividend));
    }

    // Here `n_hi != 0`, and the divisor is not zero or a power of two.
    let shift = if d_lo == 0 {
        if n_lo == 0 {
            // Both operands are multiples of 2^32, so divide the high halves.
            // `d_hi` is nonzero because the divisor is nonzero.
            return Ok((u64::from(n_hi / d_hi), u64::from(n_hi % d_hi) << 32));
        }
        let diff = bit_scan_reverse(n_hi).wrapping_sub(bit_scan_reverse(d_hi));
        if diff > 30 {
            return Ok((0, dividend));
        }
        diff + 1
    } else if d_hi == 0 {
        33 + bit_scan_reverse(n_hi) - bit_scan_reverse(d_lo)
    } else {
        let diff = bit_scan_reverse(n_hi).wrapping_sub(bit_scan_reverse(d_hi));
        if diff > 31 {
            return Ok((0, dividend));
        }
        diff + 1
    };

    // `shift` is in 1..=63 on every path above.
    let mut q = dividend << (64 - shift);
    let mut r = dividend >> shift;
    let mut carry = 0u64;
    for _ in 0..shift {
        r = (r << 1) | (q >> 63);
        q = (q << 1) | carry;
        // All ones when `r >= divisor`, else zero.
        let s = (divisor.wrapping_sub(r).wrapping_sub(1)).cast_signed() >> 63;
        carry = s.cast_unsigned() & 1;
        r = r.wrapping_sub(divisor & s.cast_unsigned());
    }
    Ok(((q << 1) | carry, r))
}
