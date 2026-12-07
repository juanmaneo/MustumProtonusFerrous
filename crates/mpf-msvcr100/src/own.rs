//! Functions that Wine's versioned CRT implements itself instead of forwarding to `mpf-msvcrt`.

use mpf_msvcrt::{wcstoi64, ParseU32};

/// Offset between an ASCII lower-case letter and its upper-case form.
const CASE_OFFSET: i32 = 0x20;

/// Wine's `_tolower`, which adds `0x20` to its argument without checking the range (`/* sic */`).
///
/// Wrapping keeps out-of-range inputs defined, where the C addition would be undefined.
pub fn _tolower(c: i32) -> i32 {
    c.wrapping_add(CASE_OFFSET)
}

/// Wine's `_toupper`, which subtracts `0x20` from its argument without checking the range (`/* sic */`).
///
/// Wrapping keeps out-of-range inputs defined, where the C subtraction would be undefined.
pub fn _toupper(c: i32) -> i32 {
    c.wrapping_sub(CASE_OFFSET)
}

/// Wine's `_wtoi64`: base-10 `_wcstoi64_l` with no end pointer, saturated to the `i64` range.
pub fn _wtoi64(source: &[u16]) -> i64 {
    // Base 10 is always valid, so `wcstoi64` cannot return `None` here.
    wcstoi64(source, 10).map_or(0, |parsed| parsed.value)
}

/// Wine's `lldiv`: the quotient and remainder of `numerator / denominator`.
///
/// Returns `None` when the divisor is zero or the quotient overflows (`i64::MIN / -1`), where C
/// leaves the operation undefined.
pub fn lldiv(numerator: i64, denominator: i64) -> Option<(i64, i64)> {
    numerator
        .checked_div(denominator)
        .zip(numerator.checked_rem(denominator))
}

/// Wine's `_wcstoul_l` for the versioned CRTs: `_wcstoi64_l` clamped to the unsigned long range.
///
/// A value above `u32::MAX` clamps to `u32::MAX` and a value below `-u32::MAX` clamps to `1`;
/// both set `overflow`. An in-range negative value wraps, as the C conversion does. Returns
/// `None` for a base outside `0` and `2..=36`, where Wine returns 0 and sets `EINVAL`.
pub fn wcstoul(source: &[u16], base: u32) -> Option<ParseU32> {
    let parsed = wcstoi64(source, base)?;
    let limit = i64::from(u32::MAX);
    let (value, overflow) = if parsed.value > limit {
        (u32::MAX, true)
    } else if parsed.value < -limit {
        (1, true)
    } else {
        let [low0, low1, low2, low3, ..] = parsed.value.to_le_bytes();
        (u32::from_le_bytes([low0, low1, low2, low3]), false)
    };
    Some(ParseU32 {
        value,
        end: parsed.end,
        overflow,
    })
}
