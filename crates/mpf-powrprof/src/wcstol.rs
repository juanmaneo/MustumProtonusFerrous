/// Parses a NUL-terminated UTF-16LE string the way `wcstol(s, NULL, 10)` does
/// with a 32-bit `long`: leading ASCII whitespace, an optional sign, then digits
/// from Wine's decimal digit ranges up to the first other unit. No digits gives
/// 0, and out-of-range
/// values saturate to `i32::MIN` or `i32::MAX`.
///
/// Parsing stops at the first NUL or at the end of `data`, and an odd trailing
/// byte is ignored. The C call reads until NUL, so a value without a NUL inside
/// its 40-byte buffer reads past it. This port stops at the slice end instead.
pub fn wcstol_decimal(data: &[u8]) -> i32 {
    let (pairs, _) = data.as_chunks::<2>();
    let mut units = pairs
        .iter()
        .map(|&pair| u16::from_le_bytes(pair))
        .take_while(|&unit| unit != 0)
        .peekable();
    while units.next_if(|&unit| is_c_space(unit)).is_some() {}
    let negative = match units.peek() {
        Some(&unit) if unit == u16::from(b'-') => {
            units.next();
            true
        }
        Some(&unit) if unit == u16::from(b'+') => {
            units.next();
            false
        }
        _ => false,
    };
    let mut magnitude: i64 = 0;
    for digit in units.map_while(decimal_digit_value) {
        magnitude = (magnitude * 10 + i64::from(digit)).min(MAGNITUDE_CAP);
    }
    let value = if negative { -magnitude } else { magnitude };
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// Caps the accumulator so it cannot overflow. Anything above `i32::MAX`
/// saturates anyway, so the cap does not change the result.
const MAGNITUDE_CAP: i64 = 1 << 32;

fn is_c_space(unit: u16) -> bool {
    matches!(unit, 0x09..=0x0d | 0x20)
}

/// Code points of the digit zero in Wine's `wctoint` table (msvcrt `wcs.c`), sorted.
const DIGIT_ZEROS: [u16; 17] = [
    0x0660, 0x06f0, 0x0966, 0x09e6, 0x0a66, 0x0ae6, 0x0b66, 0x0c66, 0x0ce6, 0x0d66, 0x0e50, 0x0ed0,
    0x0f20, 0x1040, 0x17e0, 0x1810, 0xff10,
];

/// Value of a decimal digit as Wine's `wctoint` sees it: ASCII or one of the listed Unicode ranges.
fn decimal_digit_value(unit: u16) -> Option<u16> {
    let ascii_zero = u16::from(b'0');
    if (ascii_zero..=u16::from(b'9')).contains(&unit) {
        return Some(unit - ascii_zero);
    }
    DIGIT_ZEROS
        .iter()
        .find(|&&zero| (zero..=zero + 9).contains(&unit))
        .map(|&zero| unit - zero)
}
