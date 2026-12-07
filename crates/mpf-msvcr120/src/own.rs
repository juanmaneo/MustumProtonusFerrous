//! Functions that Wine's versioned CRT implements itself instead of forwarding to `mpf-msvcrt`.

use mpf_msvcrt::{wcstoi64, ParseU32};

/// Offset between an ASCII lower-case letter and its upper-case form.
const CASE_OFFSET: i32 = 0x20;

/// Distance between `'A'` and `'a'` in the `u16` code units that `towctrans` maps.
const ASCII_CASE_BIT: u16 = 0x20;

// Wine's `wctype` masks. They differ from `mpf-msvcrt`'s ctype flags (`_ALPHA` here is 0x103,
// the ctype table keeps 0x03), so the wide-character class table is local.
const CTYPE_UPPER: u16 = 0x001;
const CTYPE_LOWER: u16 = 0x002;
const CTYPE_DIGIT: u16 = 0x004;
const CTYPE_SPACE: u16 = 0x008;
const CTYPE_PUNCT: u16 = 0x010;
const CTYPE_CONTROL: u16 = 0x020;
const CTYPE_BLANK: u16 = 0x040;
const CTYPE_HEX: u16 = 0x080;
const CTYPE_ALPHA: u16 = 0x103;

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

/// Wine's `_wtoll`, the `long long` spelling of `_wtoi64`.
pub fn _wtoll(source: &[u16]) -> i64 {
    _wtoi64(source)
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

/// Wine's `imaxdiv`: the same quotient and remainder contract as [`lldiv`].
pub fn imaxdiv(numerator: i64, denominator: i64) -> Option<(i64, i64)> {
    lldiv(numerator, denominator)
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

/// The bytes before the first NUL, which is where Wine's C class and mapping names end.
fn nul_terminated(bytes: &[u8]) -> &[u8] {
    let end = bytes
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(bytes.len());
    &bytes[..end]
}

/// Wine's `wctype`: the character-class mask for a NUL-terminated class name, or 0 when the name
/// is not one of the eleven classes.
///
/// Names match case-sensitively, so `"ALNUM"` and the empty name both return 0.
pub fn wctype(property: &[u8]) -> u16 {
    match nul_terminated(property) {
        b"alnum" => CTYPE_DIGIT | CTYPE_ALPHA,
        b"alpha" => CTYPE_ALPHA,
        b"cntrl" => CTYPE_CONTROL,
        b"digit" => CTYPE_DIGIT,
        b"graph" => CTYPE_DIGIT | CTYPE_PUNCT | CTYPE_ALPHA,
        b"lower" => CTYPE_LOWER,
        b"print" => CTYPE_DIGIT | CTYPE_PUNCT | CTYPE_BLANK | CTYPE_ALPHA,
        b"punct" => CTYPE_PUNCT,
        b"space" => CTYPE_SPACE,
        b"upper" => CTYPE_UPPER,
        b"xdigit" => CTYPE_HEX,
        _ => 0,
    }
}

/// Wine's `wctrans`: the category id for `"tolower"` (2) or `"toupper"` (1), and 0 for any other
/// name. Names match case-sensitively.
pub fn wctrans(property: &[u8]) -> i32 {
    match nul_terminated(property) {
        b"tolower" => 2,
        b"toupper" => 1,
        _ => 0,
    }
}

/// Wine's `towctrans` in the C locale: category 1 maps to upper case, any other category to lower
/// case.
///
/// Only ASCII letters change, because the C locale maps no other code unit.
pub fn towctrans(c: u16, category: i32) -> u16 {
    if category == 1 {
        if matches!(c, 0x61..=0x7a) {
            c - ASCII_CASE_BIT
        } else {
            c
        }
    } else if matches!(c, 0x41..=0x5a) {
        c + ASCII_CASE_BIT
    } else {
        c
    }
}
