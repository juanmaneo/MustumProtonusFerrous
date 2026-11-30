//! Partial `msvcrt` byte-string and UTF-16 routines based on Wine's
//! `dlls/msvcrt/string.c` and `dlls/msvcrt/wcs.c`.
//!
//! The subset includes byte-string comparison, length, search, copy,
//! concatenation, and mutation routines alongside UTF-16 equivalents.
//! Slice-based APIs treat the first NUL as the string end (or the slice end if
//! no NUL is present) and avoid pointer-style out-of-bounds reads.
//! Case-insensitive comparison uses
//! ASCII-only folding; locale-aware behavior and `MSVCRT_CHECK_PMT`
//! invalid-parameter handling are not ported.

pub mod ctype;
pub mod math;
pub mod misc;

/// Replaces all bytes before the first NUL and returns the count changed.
///
/// This slice-based equivalent of Wine's `_strset` reports a count instead of
/// returning the C string pointer.
pub fn strset(s: &mut [u8], replacement: u8) -> usize {
    let length = strnlen(s, s.len());
    s[..length].fill(replacement);
    length
}

/// Replaces at most `count` bytes before the first NUL and returns the count.
///
/// This slice-based equivalent of Wine's `_strnset` reports a count instead of
/// returning the C pointer advanced past the changed prefix.
pub fn strnset(s: &mut [u8], replacement: u8, count: usize) -> usize {
    let length = strnlen(s, count);
    s[..length].fill(replacement);
    length
}

/// Reverses the bytes before the first NUL and returns their count.
///
/// This slice-based equivalent of Wine's `_strrev` reports a count instead of
/// returning the C string pointer.
pub fn strrev(s: &mut [u8]) -> usize {
    let length = strnlen(s, s.len());
    s[..length].reverse();
    length
}

/// Converts ASCII lowercase bytes to uppercase before the first NUL.
pub fn strupr(s: &mut [u8]) -> usize {
    let length = strnlen(s, s.len());
    s[..length].make_ascii_uppercase();
    length
}

/// Converts ASCII uppercase bytes to lowercase before the first NUL.
pub fn strlwr(s: &mut [u8]) -> usize {
    let length = strnlen(s, s.len());
    s[..length].make_ascii_lowercase();
    length
}

/// Replaces all UTF-16 units before the first NUL and returns the count changed.
pub fn wcsset(s: &mut [u16], replacement: u16) -> usize {
    let length = wcslen(s);
    s[..length].fill(replacement);
    length
}

/// Replaces at most `count` UTF-16 units before the first NUL.
pub fn wcsnset(s: &mut [u16], replacement: u16, count: usize) -> usize {
    let length = wcsnlen(s, count);
    s[..length].fill(replacement);
    length
}

/// Reverses the UTF-16 code units before the first NUL and returns their count.
///
/// Like Wine's `_wcsrev`, this reverses code units, not Unicode scalar values.
pub fn wcsrev(s: &mut [u16]) -> usize {
    let length = wcslen(s);
    s[..length].reverse();
    length
}

/// Converts ASCII lowercase UTF-16 units to uppercase before the first NUL.
pub fn wcsupr(s: &mut [u16]) -> usize {
    let length = wcslen(s);
    for unit in &mut s[..length] {
        if (b'a' as u16..=b'z' as u16).contains(unit) {
            *unit -= 32;
        }
    }
    length
}

/// Converts ASCII uppercase UTF-16 units to lowercase before the first NUL.
pub fn wcslwr(s: &mut [u16]) -> usize {
    let length = wcslen(s);
    for unit in &mut s[..length] {
        *unit = to_lower(*unit);
    }
    length
}

/// Duplicates an optional NUL-terminated UTF-16 string.
///
/// `None` models a null pointer. For a bounded, unterminated slice, the result
/// is safely terminated rather than reading beyond the available input.
pub fn wcsdup(source: Option<&[u16]>) -> Option<Vec<u16>> {
    source.map(|source| {
        let length = wcslen(source);
        let mut duplicate = source[..length].to_vec();
        duplicate.push(0);
        duplicate
    })
}

/// Result of parsing a signed 64-bit integer from a bounded byte string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParseI64 {
    /// Parsed value, saturated to the signed 64-bit range on overflow.
    pub value: i64,
    /// Byte offset where parsing stopped; equals zero if no digits were read.
    pub end: usize,
    /// Whether the parsed magnitude exceeded the signed 64-bit range.
    pub overflow: bool,
}

/// Parses a Wine-compatible signed integer from a byte string.
///
/// Supports bases 2 through 36, base autodetection (octal for leading zero,
/// decimal otherwise), optional `0x` prefix for base 0 or 16, ASCII whitespace,
/// and a sign. Invalid bases return `None`. Overflow saturates and is reported;
/// if no digit is present, the value is zero and `end` is zero.
pub fn strtoi64(source: &[u8], base: u32) -> Option<ParseI64> {
    if base != 0 && !(2..=36).contains(&base) {
        return None;
    }

    let source_end = strnlen(source, source.len());
    let mut index = 0;
    while index < source_end && ctype::isspace(i32::from(source[index])) {
        index += 1;
    }
    let negative = if index < source_end && matches!(source[index], b'+' | b'-') {
        let is_negative = source[index] == b'-';
        index += 1;
        is_negative
    } else {
        false
    };

    let mut radix = base;
    if (radix == 0 || radix == 16)
        && index + 1 < source_end
        && source[index] == b'0'
        && matches!(source[index + 1], b'x' | b'X')
    {
        radix = 16;
        index += 2;
    }
    if radix == 0 {
        radix = if index < source_end && source[index] == b'0' {
            8
        } else {
            10
        };
    }

    let digit_start = index;
    let limit = if negative {
        i64::MAX as u64 + 1
    } else {
        i64::MAX as u64
    };
    let mut magnitude = 0_u64;
    let mut overflow = false;
    while index < source_end {
        let Some(digit) = digit_value(source[index]) else {
            break;
        };
        if digit >= radix {
            break;
        }
        if magnitude > limit / u64::from(radix)
            || (magnitude == limit / u64::from(radix)
                && u64::from(digit) > limit % u64::from(radix))
        {
            overflow = true;
            magnitude = limit;
        } else {
            magnitude = magnitude * u64::from(radix) + u64::from(digit);
        }
        index += 1;
    }

    if index == digit_start {
        return Some(ParseI64 {
            value: 0,
            end: 0,
            overflow: false,
        });
    }
    let value = if negative {
        if magnitude == i64::MAX as u64 + 1 {
            i64::MIN
        } else {
            -(magnitude as i64)
        }
    } else {
        magnitude as i64
    };
    Some(ParseI64 {
        value,
        end: index,
        overflow,
    })
}

/// Result of parsing a signed 32-bit integer from a bounded byte string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParseI32 {
    /// Parsed value, saturated to the signed 32-bit range on overflow.
    pub value: i32,
    /// Byte offset where parsing stopped; equals zero if no digits were read.
    pub end: usize,
    /// Whether the parsed value exceeded the signed 32-bit range.
    pub overflow: bool,
}

/// Parses a Wine-compatible 32-bit signed integer.
///
/// This models Windows `long` width and the value/end-pointer behavior of
/// Wine's `strtol`; `errno` is intentionally not modeled in this safe API.
pub fn strtol(source: &[u8], base: u32) -> Option<ParseI32> {
    strtoi64(source, base).map(clamp_i32)
}

/// Parses a Wine-compatible 32-bit signed integer from a UTF-16 string, as `wcstol`
/// does. Non-ASCII code units terminate parsing, as in [`wcstoi64`].
pub fn wcstol(source: &[u16], base: u32) -> Option<ParseI32> {
    wcstoi64(source, base).map(clamp_i32)
}

fn clamp_i32(parsed: ParseI64) -> ParseI32 {
    let overflow =
        parsed.overflow || parsed.value < i64::from(i32::MIN) || parsed.value > i64::from(i32::MAX);
    ParseI32 {
        value: parsed.value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        end: parsed.end,
        overflow,
    }
}

/// Parses a decimal `int` as the msvcrt.dll `atoi` does.
///
/// Leading C-locale whitespace and one optional sign are skipped, then decimal
/// digits are accumulated until the first non-digit. Accumulation wraps modulo
/// 2^32 instead of saturating, so `"4294967296"` yields `0`, matching Wine's
/// `test_atoi`. The newer UCRT `atoi` clamps and sets `ERANGE`; that variant is
/// not modeled here.
pub fn atoi(source: &[u8]) -> i32 {
    let source_end = strnlen(source, source.len());
    let mut index = 0;
    while index < source_end && ctype::isspace(i32::from(source[index])) {
        index += 1;
    }
    let negative = index < source_end && source[index] == b'-';
    if index < source_end && matches!(source[index], b'+' | b'-') {
        index += 1;
    }
    let mut value = 0_i32;
    while index < source_end && source[index].is_ascii_digit() {
        value = value
            .wrapping_mul(10)
            .wrapping_add(i32::from(source[index] - b'0'));
        index += 1;
    }
    if negative {
        value.wrapping_neg()
    } else {
        value
    }
}

/// Parses a decimal `long` as `atol` does.
///
/// `long` is 32 bits on Windows, so this is identical to [`atoi`].
pub fn atol(source: &[u8]) -> i32 {
    atoi(source)
}

/// Parses a decimal 64-bit integer as `_atoi64` does.
///
/// Overflow saturates to the signed 64-bit range, as [`strtoi64`] does.
pub fn atoi64(source: &[u8]) -> i64 {
    strtoi64(source, 10).map_or(0, |parsed| parsed.value)
}

/// Result of parsing an unsigned 32-bit integer from a bounded byte string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParseU32 {
    /// Parsed value following Wine's `strtoul` saturation and sign behavior.
    pub value: u32,
    /// Byte offset where parsing stopped; equals zero if no digits were read.
    pub end: usize,
    /// Whether the parsed value exceeded the unsigned 32-bit range.
    pub overflow: bool,
}

/// Parses a Wine-compatible 32-bit unsigned integer.
///
/// Negative values within the unsigned range wrap modulo 2^32. Values below
/// Wine's negative bound saturate to one; positive overflow saturates to
/// `u32::MAX`. `errno` is intentionally not modeled in this safe API.
pub fn strtoul(source: &[u8], base: u32) -> Option<ParseU32> {
    let signed = strtoi64(source, base)?;
    let upper = i64::from(u32::MAX);
    let lower = -upper;
    let above_unsigned_range = signed.value > upper;
    let below_unsigned_range = signed.value < lower;
    let overflow = signed.overflow | above_unsigned_range | below_unsigned_range;
    let value = if signed.value > upper {
        u32::MAX
    } else if signed.value < lower {
        1
    } else if signed.value < 0 {
        // Wine's strtoul computes the magnitude as a signed value, then casts
        // to unsigned; avoid a false 64-bit underflow for `-2` while retaining
        // the Windows unsigned-long (32-bit) result.
        signed.value as u32
    } else {
        signed.value as u32
    };
    Some(ParseU32 {
        value,
        end: signed.end,
        overflow,
    })
}

/// Result of parsing an unsigned 64-bit integer from a bounded byte string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParseU64 {
    /// Parsed value, saturated before applying a negative sign on overflow.
    pub value: u64,
    /// Byte offset where parsing stopped; equals zero if no digits were read.
    pub end: usize,
    /// Whether the parsed magnitude exceeded the unsigned 64-bit range.
    pub overflow: bool,
}

/// Parses a Wine-compatible unsigned integer from a byte string.
///
/// Supports the same bases, prefixes, whitespace, and sign handling as
/// [`strtoi64`]. A negative sign wraps the parsed value using unsigned
/// arithmetic, matching Wine's `_strtoui64` return behavior.
pub fn strtoui64(source: &[u8], base: u32) -> Option<ParseU64> {
    if base != 0 && !(2..=36).contains(&base) {
        return None;
    }

    let source_end = strnlen(source, source.len());
    let mut index = 0;
    while index < source_end && ctype::isspace(i32::from(source[index])) {
        index += 1;
    }
    let negative = if index < source_end && matches!(source[index], b'+' | b'-') {
        let is_negative = source[index] == b'-';
        index += 1;
        is_negative
    } else {
        false
    };

    let mut radix = base;
    if (radix == 0 || radix == 16)
        && index + 1 < source_end
        && source[index] == b'0'
        && matches!(source[index + 1], b'x' | b'X')
    {
        radix = 16;
        index += 2;
    }
    if radix == 0 {
        radix = if index < source_end && source[index] == b'0' {
            8
        } else {
            10
        };
    }

    let digit_start = index;
    let mut magnitude = 0_u64;
    let mut overflow = false;
    while index < source_end {
        let Some(digit) = digit_value(source[index]) else {
            break;
        };
        if digit >= radix {
            break;
        }
        if magnitude > u64::MAX / u64::from(radix)
            || (magnitude == u64::MAX / u64::from(radix)
                && u64::from(digit) > u64::MAX % u64::from(radix))
        {
            overflow = true;
            magnitude = u64::MAX;
        } else {
            magnitude = magnitude * u64::from(radix) + u64::from(digit);
        }
        index += 1;
    }

    if index == digit_start {
        return Some(ParseU64 {
            value: 0,
            end: 0,
            overflow: false,
        });
    }
    Some(ParseU64 {
        value: if negative {
            magnitude.wrapping_neg()
        } else {
            magnitude
        },
        end: index,
        overflow,
    })
}

fn digit_value(byte: u8) -> Option<u32> {
    match byte {
        b'0'..=b'9' => Some(u32::from(byte - b'0')),
        b'a'..=b'z' => Some(u32::from(byte - b'a') + 10),
        b'A'..=b'Z' => Some(u32::from(byte - b'A') + 10),
        _ => None,
    }
}

/// Parses a Wine-compatible signed 64-bit integer from a UTF-16 string.
///
/// The ASCII-compatible subset follows [`strtoi64`]; a non-ASCII code unit
/// terminates parsing rather than being interpreted as a locale digit.
pub fn wcstoi64(source: &[u16], base: u32) -> Option<ParseI64> {
    let bytes: Vec<u8> = source
        .iter()
        .map(|&unit| if unit <= 0x7f { unit as u8 } else { 0 })
        .collect();
    strtoi64(&bytes, base)
}

/// Parses a Wine-compatible unsigned 64-bit integer from a UTF-16 string.
pub fn wcstoui64(source: &[u16], base: u32) -> Option<ParseU64> {
    let bytes: Vec<u8> = source
        .iter()
        .map(|&unit| if unit <= 0x7f { unit as u8 } else { 0 })
        .collect();
    strtoui64(&bytes, base)
}

/// Formats an unsigned integer in radix 2 through 36 using lowercase digits.
pub fn format_u64(value: u64, radix: u32) -> Option<Vec<u8>> {
    if !(2..=36).contains(&radix) {
        return None;
    }
    Some(format_u64_radix(value, radix))
}

fn format_u64_radix(mut value: u64, radix: u32) -> Vec<u8> {
    let mut digits = Vec::new();
    loop {
        let digit = (value % u64::from(radix)) as u8;
        digits.push(if digit < 10 {
            b'0' + digit
        } else {
            b'a' + digit - 10
        });
        value /= u64::from(radix);
        if value == 0 {
            break;
        }
    }
    digits.reverse();
    digits
}

/// Formats a signed integer using a leading minus only for radix 10.
///
/// In other radices, negative values are formatted as their two's-complement
/// unsigned representation, matching Wine's `_i64toa` behavior.
pub fn format_i64(value: i64, radix: u32) -> Option<Vec<u8>> {
    if !(2..=36).contains(&radix) {
        return None;
    }
    let negative = value < 0 && radix == 10;
    let magnitude = if negative {
        value.unsigned_abs()
    } else {
        value as u64
    };
    let mut formatted = format_u64_radix(magnitude, radix);
    if negative {
        formatted.insert(0, b'-');
    }
    Some(formatted)
}

/// Formats an unsigned integer as UTF-16 using lowercase digits in radix 2–36.
pub fn format_u64_wide(value: u64, radix: u32) -> Option<Vec<u16>> {
    format_u64(value, radix).map(|digits| digits.into_iter().map(u16::from).collect())
}

/// Formats a signed integer as UTF-16 using Wine's `_i64tow` sign rules.
pub fn format_i64_wide(value: i64, radix: u32) -> Option<Vec<u16>> {
    format_i64(value, radix).map(|digits| digits.into_iter().map(u16::from).collect())
}

/// Caller-owned UTF-16 tokenizer state, preserving the source's original end
/// after separators are replaced with NUL units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WcstokCursor {
    next: usize,
    end: usize,
}

impl WcstokCursor {
    /// Starts tokenization at the beginning of the bounded UTF-16 string.
    pub fn new(source: &[u16]) -> Self {
        Self {
            next: 0,
            end: wcslen(source),
        }
    }

    /// Returns the next token range, replacing its separator with NUL.
    pub fn next_token(
        &mut self,
        source: &mut [u16],
        delimiters: &[u16],
    ) -> Option<std::ops::Range<usize>> {
        let delimiter_end = wcslen(delimiters);
        let delimiter_set = &delimiters[..delimiter_end];
        let mut start = self.next.min(self.end);
        while start < self.end && delimiter_set.contains(&source[start]) {
            start += 1;
        }
        if start == self.end {
            self.next = self.end;
            return None;
        }
        let mut end = start;
        while end < self.end && !delimiter_set.contains(&source[end]) {
            end += 1;
        }
        self.next = if end < self.end { end + 1 } else { self.end };
        if end < source.len() {
            source[end] = 0;
        }
        Some(start..end)
    }
}

/// Caller-owned tokenizer state, preserving the source's original end after
/// delimiters are replaced with NUL bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrtokCursor {
    next: usize,
    end: usize,
}

impl StrtokCursor {
    /// Starts tokenization at the beginning of the bounded NUL-terminated slice.
    pub fn new(source: &[u8]) -> Self {
        Self {
            next: 0,
            end: strnlen(source, source.len()),
        }
    }

    /// Returns the next token range, replacing its separator with NUL.
    /// Delimiters are interpreted up to their NUL.
    pub fn next_token(
        &mut self,
        source: &mut [u8],
        delimiters: &[u8],
    ) -> Option<std::ops::Range<usize>> {
        let delimiter_end = strnlen(delimiters, delimiters.len());
        let delimiter_set = &delimiters[..delimiter_end];
        let mut start = self.next.min(self.end);
        while start < self.end && delimiter_set.contains(&source[start]) {
            start += 1;
        }
        if start == self.end {
            self.next = self.end;
            return None;
        }

        let mut end = start;
        while end < self.end && !delimiter_set.contains(&source[end]) {
            end += 1;
        }
        if end < self.end {
            source[end] = 0;
            self.next = end + 1;
        } else {
            self.next = self.end;
        }
        Some(start..end)
    }
}

/// Swaps adjacent bytes from `source` into `destination` for the first
/// `count` bytes, ignoring any odd trailing byte.
///
/// Returns the number of bytes written, or `None` if either slice is too short.
/// Unlike C `_swab`, the safe-slice API does not allow overlapping buffers.
pub fn swab(source: &[u8], destination: &mut [u8], count: usize) -> Option<usize> {
    let written = count & !1;
    let source = source.get(..written)?;
    let destination = destination.get_mut(..written)?;
    for index in (0..written).step_by(2) {
        destination[index] = source[index + 1];
        destination[index + 1] = source[index];
    }
    Some(written)
}

/// Duplicates an optional NUL-terminated byte string.
///
/// `None` models a null pointer. A bounded, unterminated slice is copied in
/// full and explicitly terminated, avoiding an out-of-bounds pointer read.
pub fn strdup(source: Option<&[u8]>) -> Option<Vec<u8>> {
    source.map(|source| {
        let length = strnlen(source, source.len());
        let mut duplicate = source[..length].to_vec();
        duplicate.push(0);
        duplicate
    })
}

/// Length of a byte string before its first NUL, bounded by `max_len`.
///
/// This slice-based equivalent of Wine's `strnlen` cannot read past the
/// supplied slice, so an unterminated slice ends at its available length.
pub fn strnlen(s: &[u8], max_len: usize) -> usize {
    s.iter()
        .take(max_len)
        .position(|&byte| byte == 0)
        .unwrap_or(s.len().min(max_len))
}

/// Length of a UTF-16 string before its first NUL, bounded by `max_len`.
///
/// This slice-based equivalent of Wine's `wcsnlen` cannot read beyond the
/// supplied slice, so an unterminated slice ends at its available length.
pub fn wcsnlen(s: &[u16], max_len: usize) -> usize {
    s.iter()
        .take(max_len)
        .position(|&unit| unit == 0)
        .unwrap_or(s.len().min(max_len))
}

/// First code-unit offset containing `needle`, including the terminating NUL.
///
/// Returns `None` when the character is absent from the NUL-terminated string.
pub fn wcschr(s: &[u16], needle: u16) -> Option<usize> {
    if s.is_empty() {
        return None;
    }
    let end = wcslen(s);
    s[..=end.min(s.len().saturating_sub(1))]
        .iter()
        .position(|&unit| unit == needle)
}

/// Copies a byte string, including its terminator, into the destination.
///
/// Returns `None` without modifying the destination if it is too small. An
/// unterminated source slice is copied in full and explicitly terminated.
pub fn strcpy(destination: &mut [u8], source: &[u8]) -> Option<()> {
    let length = strnlen(source, source.len());
    let required = length + 1;
    let destination = destination.get_mut(..required)?;
    destination[..length].copy_from_slice(&source[..length]);
    destination[length] = 0;
    Some(())
}

/// Appends a byte string, including its terminator, to the destination.
///
/// Returns `None` without modifying the destination if it lacks a terminator or
/// capacity. An unterminated source slice is copied in full.
pub fn strcat(destination: &mut [u8], source: &[u8]) -> Option<()> {
    let end = destination.iter().position(|&byte| byte == 0)?;
    let source_len = strnlen(source, source.len());
    let terminator = end + source_len;
    let required = terminator + 1;
    let destination = destination.get_mut(end..required)?;
    destination[..source_len].copy_from_slice(&source[..source_len]);
    destination[source_len] = 0;
    Some(())
}

/// Appends at most `count` bytes and NUL-terminates the destination.
///
/// Returns `None` without modifying the destination when it is unterminated or
/// lacks capacity for the appended bytes and terminator.
pub fn strncat(destination: &mut [u8], source: &[u8], count: usize) -> Option<()> {
    let end = destination.iter().position(|&byte| byte == 0)?;
    let append_len = strnlen(source, count);
    let required = end + append_len + 1;
    let destination = destination.get_mut(end..required)?;
    destination[..append_len].copy_from_slice(&source[..append_len]);
    destination[append_len] = 0;
    Some(())
}

/// Copies at most `count` bytes and NUL-pads the remaining destination.
///
/// Returns `None` without modifying the destination if it has fewer than
/// `count` bytes. Like Wine's `strncpy`, exactly `count` bytes are written.
pub fn strncpy(destination: &mut [u8], source: &[u8], count: usize) -> Option<()> {
    let destination = destination.get_mut(..count)?;
    let mut copied = 0;
    while copied < count {
        let byte = source.get(copied).copied().unwrap_or(0);
        destination[copied] = byte;
        copied += 1;
        if byte == 0 {
            break;
        }
    }
    destination[copied..].fill(0);
    Some(())
}

/// Copies a UTF-16 string, including its terminator, into the destination.
///
/// Returns `None` without modifying the destination if it is too small. An
/// unterminated source slice is copied in full and explicitly terminated.
pub fn wcscpy(destination: &mut [u16], source: &[u16]) -> Option<()> {
    let length = wcslen(source);
    let required = length + 1;
    let destination = destination.get_mut(..required)?;
    destination[..length].copy_from_slice(&source[..length]);
    destination[length] = 0;
    Some(())
}

/// Appends a UTF-16 string, including its terminator, to the destination.
///
/// Returns `None` without modifying the destination when either slice lacks
/// the required terminator/capacity. An unterminated source is copied in full.
pub fn wcscat(destination: &mut [u16], source: &[u16]) -> Option<()> {
    let end = destination.iter().position(|&unit| unit == 0)?;
    let source_len = wcslen(source);
    let terminator = end + source_len;
    let required = terminator + 1;
    let destination = destination.get_mut(end..required)?;
    destination[..source_len].copy_from_slice(&source[..source_len]);
    destination[source_len] = 0;
    Some(())
}

/// Appends at most `count` UTF-16 units and NUL-terminates the destination.
///
/// Returns `None` without modifying the destination when it is unterminated or
/// lacks capacity for the appended text and terminator.
pub fn wcsncat(destination: &mut [u16], source: &[u16], count: usize) -> Option<()> {
    let end = destination.iter().position(|&unit| unit == 0)?;
    let append_len = wcsnlen(source, count);
    let required = end + append_len + 1;
    let destination = destination.get_mut(end..required)?;
    destination[..append_len].copy_from_slice(&source[..append_len]);
    destination[append_len] = 0;
    Some(())
}

/// Copies at most `count` UTF-16 units and NUL-pads the remaining destination.
///
/// Returns `None` without modifying the destination if it has fewer than
/// `count` code units. Like Wine's `wcsncpy`, exactly `count` units are written.
pub fn wcsncpy(destination: &mut [u16], source: &[u16], count: usize) -> Option<()> {
    let destination = destination.get_mut(..count)?;
    let mut copied = 0;
    while copied < count {
        let unit = source.get(copied).copied().unwrap_or(0);
        destination[copied] = unit;
        copied += 1;
        if unit == 0 {
            break;
        }
    }
    destination[copied..].fill(0);
    Some(())
}

/// Finds a UTF-16 substring and returns its first code-unit offset.
///
/// Matches Wine's `wcsstr`: an empty needle matches any non-empty haystack,
/// while an empty haystack returns `None`.
pub fn wcsstr(haystack: &[u16], needle: &[u16]) -> Option<usize> {
    let haystack_len = wcslen(haystack);
    let needle_len = wcslen(needle);
    (0..haystack_len).find(|&start| {
        start + needle_len <= haystack_len
            && haystack[start..start + needle_len] == needle[..needle_len]
    })
}

/// Counts the initial bytes that are not in `reject`.
///
/// Stops at the first NUL in `s`, matching Wine's `strcspn`.
pub fn strcspn(s: &[u8], reject: &[u8]) -> usize {
    let length = strnlen(s, s.len());
    let reject_len = strnlen(reject, reject.len());
    s[..length]
        .iter()
        .position(|byte| reject[..reject_len].contains(byte))
        .unwrap_or(length)
}

/// Counts the initial bytes that are in `accept`.
///
/// Stops at the first NUL in `s`, matching Wine's `strspn`.
pub fn strspn(s: &[u8], accept: &[u8]) -> usize {
    let length = strnlen(s, s.len());
    let accept_len = strnlen(accept, accept.len());
    s[..length]
        .iter()
        .position(|byte| !accept[..accept_len].contains(byte))
        .unwrap_or(length)
}

/// Returns the offset after the accepted prefix, or `None` if that reaches NUL.
///
/// This is the bounded-slice equivalent of Wine's CRTDLL `_strspnp`, which
/// returns a pointer to the first non-accepted byte or a null pointer at NUL.
pub fn strspnp(s: &[u8], accept: &[u8]) -> Option<usize> {
    let offset = strspn(s, accept);
    (offset < strnlen(s, s.len())).then_some(offset)
}

/// Fills the first `count` destination bytes with `byte`.
///
/// Returns `None` without mutation if the destination is too short.
pub fn memset(destination: &mut [u8], byte: i32, count: usize) -> Option<()> {
    destination.get_mut(..count)?.fill(byte as u8);
    Some(())
}

/// Copies exactly `count` bytes from `source` into `destination`.
///
/// Returns `None` without mutation if either slice is too short. Rust's borrow
/// rules prevent the overlapping source/destination aliasing that Wine's
/// `memcpy` supports through its `memmove` implementation.
pub fn memcpy(destination: &mut [u8], source: &[u8], count: usize) -> Option<()> {
    let source = source.get(..count)?;
    let destination = destination.get_mut(..count)?;
    destination.copy_from_slice(source);
    Some(())
}

/// Moves `count` bytes within one buffer, preserving correctness for overlap.
///
/// Returns `None` without mutation if either range is outside the buffer.
/// This single-buffer slice API models Wine's `memmove` without exposing raw
/// pointers or permitting aliased Rust references.
pub fn memmove(
    buffer: &mut [u8],
    source_start: usize,
    destination_start: usize,
    count: usize,
) -> Option<()> {
    let source_end = source_start.checked_add(count)?;
    let destination_end = destination_start.checked_add(count)?;
    if source_end > buffer.len() || destination_end > buffer.len() {
        return None;
    }
    buffer.copy_within(source_start..source_end, destination_start);
    Some(())
}

/// Copies up to `count` bytes until `byte` is copied, returning the offset just
/// past the match. Returns `None` if no match is copied or either slice is short.
pub fn memccpy(destination: &mut [u8], source: &[u8], byte: i32, count: usize) -> Option<usize> {
    let source = source.get(..count)?;
    let destination = destination.get_mut(..count)?;
    let byte = byte as u8;
    for (index, (&value, output)) in source.iter().zip(destination.iter_mut()).enumerate() {
        *output = value;
        if value == byte {
            return Some(index + 1);
        }
    }
    None
}

/// Compares exactly `count` bytes as unsigned binary data.
///
/// Returns `None` if either bounded slice is shorter than `count`; like Wine's
/// `memcmp`, the comparison itself does not stop at NUL and returns -1, 0, or 1.
pub fn memcmp(a: &[u8], b: &[u8], count: usize) -> Option<i32> {
    let a = a.get(..count)?;
    let b = b.get(..count)?;
    Some(
        a.iter()
            .zip(b)
            .find_map(|(&left, &right)| {
                (left != right).then_some(i32::from(left > right) - i32::from(left < right))
            })
            .unwrap_or(0),
    )
}

/// Compares the first `count` bytes after ASCII case folding, returning the
/// first folded difference as Wine's `_memicmp` does.
///
/// Unlike [`stricmp`], the comparison does not stop at NUL. Returns `None` if
/// either bounded slice is shorter than `count`.
pub fn memicmp(a: &[u8], b: &[u8], count: usize) -> Option<i32> {
    let a = a.get(..count)?;
    let b = b.get(..count)?;
    Some(
        a.iter()
            .zip(b)
            .map(|(&left, &right)| (lower_byte(left), lower_byte(right)))
            .find_map(|(left, right)| {
                (left != right).then_some(i32::from(left) - i32::from(right))
            })
            .unwrap_or(0),
    )
}

/// Finds `needle` in the first `count` bytes, including NUL as ordinary data.
///
/// `needle` is narrowed to one byte, matching Wine's `memchr` conversion.
pub fn memchr(s: &[u8], needle: i32, count: usize) -> Option<usize> {
    s.get(..count)?
        .iter()
        .position(|&byte| byte == needle as u8)
}

/// Finds the first occurrence of `needle`, including the NUL terminator.
///
/// `needle` is narrowed to one byte, matching Wine's C `char` comparison.
pub fn strchr(s: &[u8], needle: i32) -> Option<usize> {
    if s.is_empty() {
        return None;
    }
    let end = strnlen(s, s.len());
    s[..=end.min(s.len().saturating_sub(1))]
        .iter()
        .position(|&byte| byte == needle as u8)
}

/// Finds the last occurrence of `needle`, including the NUL terminator.
///
/// `needle` is narrowed to one byte, matching Wine's C `char` comparison.
pub fn strrchr(s: &[u8], needle: i32) -> Option<usize> {
    if s.is_empty() {
        return None;
    }
    let end = strnlen(s, s.len());
    s[..=end.min(s.len().saturating_sub(1))]
        .iter()
        .rposition(|&byte| byte == needle as u8)
}

/// Finds a byte substring and returns its first offset.
///
/// Like Wine's `strstr`, an empty needle matches at offset zero, even for an
/// empty haystack.
pub fn strstr(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    let haystack_len = strnlen(haystack, haystack.len());
    let needle_len = strnlen(needle, needle.len());
    if needle_len == 0 {
        return Some(0);
    }
    (0..haystack_len).find(|&start| {
        start + needle_len <= haystack_len
            && haystack[start..start + needle_len] == needle[..needle_len]
    })
}

/// Finds the first byte in `s` that is also in `accept`.
///
/// Returns the byte offset, analogous to Wine's pointer-returning `strpbrk`.
pub fn strpbrk(s: &[u8], accept: &[u8]) -> Option<usize> {
    let length = strnlen(s, s.len());
    let accept_len = strnlen(accept, accept.len());
    s[..length]
        .iter()
        .position(|byte| accept[..accept_len].contains(byte))
}

/// Finds the first UTF-16 unit in `s` that is also in `accept`.
///
/// Returns the code-unit offset, analogous to Wine's pointer-returning
/// `wcspbrk`.
pub fn wcspbrk(s: &[u16], accept: &[u16]) -> Option<usize> {
    let length = wcslen(s);
    let accept_len = wcslen(accept);
    s[..length]
        .iter()
        .position(|unit| accept[..accept_len].contains(unit))
}

/// Counts the initial UTF-16 units that are not in `reject`.
///
/// Stops at the first NUL in `s`, matching Wine's `wcscspn`.
pub fn wcscspn(s: &[u16], reject: &[u16]) -> usize {
    let length = wcslen(s);
    let reject_len = wcslen(reject);
    s[..length]
        .iter()
        .position(|unit| reject[..reject_len].contains(unit))
        .unwrap_or(length)
}

/// Counts the initial UTF-16 units that are in `accept`.
///
/// Stops at the first NUL in `s`, matching Wine's `wcsspn`.
pub fn wcsspn(s: &[u16], accept: &[u16]) -> usize {
    let length = wcslen(s);
    let accept_len = wcslen(accept);
    s[..length]
        .iter()
        .position(|unit| !accept[..accept_len].contains(unit))
        .unwrap_or(length)
}

/// Last code-unit offset containing `needle`, including the terminating NUL.
///
/// Returns `None` when the character is absent from the NUL-terminated string.
pub fn wcsrchr(s: &[u16], needle: u16) -> Option<usize> {
    if s.is_empty() {
        return None;
    }
    let end = wcslen(s);
    s[..=end.min(s.len().saturating_sub(1))]
        .iter()
        .rposition(|&unit| unit == needle)
}

/// Length of the string before its first NUL, or the slice length.
pub fn wcslen(s: &[u16]) -> usize {
    s.iter().position(|&c| c == 0).unwrap_or(s.len())
}

fn at(s: &[u16], i: usize) -> u16 {
    s.get(i).copied().unwrap_or(0)
}

fn byte_at(s: &[u8], i: usize) -> u8 {
    s.get(i).copied().unwrap_or(0)
}

fn lower_byte(byte: u8) -> u8 {
    if byte.is_ascii_uppercase() {
        byte + (b'a' - b'A')
    } else {
        byte
    }
}

fn compare_bytes(a: &[u8], b: &[u8], count: usize, fold: fn(u8) -> u8) -> i32 {
    for i in 0..count {
        let left = fold(byte_at(a, i));
        let right = fold(byte_at(b, i));
        if left != right || left == 0 {
            return i32::from(left) - i32::from(right);
        }
    }
    0
}

/// Compares NUL-terminated byte strings, returning -1, 0, or 1 like Wine's
/// Win64/UCRT `strcmp` implementation.
pub fn strcmp(a: &[u8], b: &[u8]) -> i32 {
    compare_bytes(a, b, usize::MAX, |byte| byte).signum()
}

/// Compares at most `count` bytes, returning -1, 0, or 1 like Wine's
/// Win64/UCRT `strncmp` implementation.
pub fn strncmp(a: &[u8], b: &[u8], count: usize) -> i32 {
    compare_bytes(a, b, count, |byte| byte).signum()
}

/// Case-insensitive byte-string comparison using Wine's C-locale ASCII fold.
pub fn stricmp(a: &[u8], b: &[u8]) -> i32 {
    compare_bytes(a, b, usize::MAX, lower_byte)
}

/// Case-insensitive comparison of at most `count` bytes.
pub fn strnicmp(a: &[u8], b: &[u8], count: usize) -> i32 {
    compare_bytes(a, b, count, lower_byte)
}

fn to_lower(c: u16) -> u16 {
    if (b'A' as u16..=b'Z' as u16).contains(&c) {
        c + 32
    } else {
        c
    }
}

/// `wcscmp`: compares two NUL-terminated strings.
pub fn wcscmp(a: &[u16], b: &[u16]) -> i32 {
    wcsncmp(a, b, usize::MAX)
}

/// `wcsncmp`: compares at most `n` code units.
pub fn wcsncmp(a: &[u16], b: &[u16], n: usize) -> i32 {
    compare(a, b, n, |c| c)
}

/// `_wcsicmp`: case-insensitive `wcscmp`.
pub fn wcsicmp(a: &[u16], b: &[u16]) -> i32 {
    wcsnicmp(a, b, usize::MAX)
}

/// `_wcsnicmp`: case-insensitive `wcsncmp`.
pub fn wcsnicmp(a: &[u16], b: &[u16], n: usize) -> i32 {
    compare(a, b, n, to_lower)
}

fn compare(a: &[u16], b: &[u16], n: usize, fold: fn(u16) -> u16) -> i32 {
    if n == 0 {
        return 0;
    }
    let mut i = 0;
    let (mut c1, mut c2);
    loop {
        c1 = fold(at(a, i));
        c2 = fold(at(b, i));
        i += 1;
        if i == n || c1 == 0 || c1 != c2 {
            break;
        }
    }
    i32::from(c1) - i32::from(c2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    #[test]
    fn binary_memory_mutation_copies_fills_and_stops_after_match() {
        let mut filled = [0xff; 5];
        assert_eq!(memset(&mut filled, 0x1ff, 3), Some(()));
        assert_eq!(filled, [0xff, 0xff, 0xff, 0xff, 0xff]);
        assert_eq!(memset(&mut filled, 0x123, 2), Some(()));
        assert_eq!(filled, [0x23, 0x23, 0xff, 0xff, 0xff]);
        assert_eq!(memset(&mut filled, 0, 6), None);
        assert_eq!(filled, [0x23, 0x23, 0xff, 0xff, 0xff]);
        assert_eq!(memset(&mut filled, 7, 0), Some(()));

        let mut copied = [0xff; 5];
        assert_eq!(memcpy(&mut copied, b"a\0bc", 4), Some(()));
        assert_eq!(&copied, &[b'a', 0, b'b', b'c', 0xff]);
        assert_eq!(memcpy(&mut copied, b"x", 2), None);
        assert_eq!(memcpy(&mut [0; 1], b"xx", 2), None);
        assert_eq!(memcpy(&mut copied, b"", 0), Some(()));

        let mut moved = *b"abcdef";
        assert_eq!(memmove(&mut moved, 0, 2, 4), Some(()));
        assert_eq!(&moved, b"ababcd");
        assert_eq!(memmove(&mut moved, 2, 0, 4), Some(()));
        assert_eq!(&moved, b"abcdcd");
        assert_eq!(memmove(&mut moved, 1, 3, 0), Some(()));
        assert_eq!(memmove(&mut moved, usize::MAX, 0, 2), None);
        assert_eq!(memmove(&mut moved, 0, usize::MAX, 2), None);
        assert_eq!(memmove(&mut moved, 0, 5, 2), None);
        assert_eq!(&moved, b"abcdcd");

        let mut through_match = [0xff; 5];
        assert_eq!(memccpy(&mut through_match, b"ab\0cd", 0, 5), Some(3));
        assert_eq!(through_match, [b'a', b'b', 0, 0xff, 0xff]);
        assert_eq!(memccpy(&mut through_match, b"abc", b'z' as i32, 3), None);
        assert_eq!(memccpy(&mut through_match, b"abc", b'a' as i32, 4), None);
        assert_eq!(memccpy(&mut [0; 1], b"ab", b'a' as i32, 2), None);
        assert_eq!(memccpy(&mut [0; 1], b"a", b'a' as i32, 0), None);
        let mut high_byte = [0; 2];
        assert_eq!(memccpy(&mut high_byte, &[0xff, 0], 0x1ff, 2), Some(1));
        assert_eq!(high_byte, [0xff, 0]);
    }

    #[test]
    fn binary_memory_search_and_comparison_are_count_bounded() {
        assert_eq!(memcmp(b"a\0b", b"a\0b", 3), Some(0));
        assert_eq!(memcmp(b"a\0b", b"a\0c", 3), Some(-1));
        assert_eq!(memcmp(b"a\0c", b"a\0b", 3), Some(1));
        assert_eq!(memcmp(&[0x80], &[0x7f], 1), Some(1));
        assert_eq!(memcmp(b"x", b"y", 0), Some(0));
        assert_eq!(memcmp(b"x", b"y", 2), None);
        assert_eq!(memcmp(b"xy", b"x", 2), None);
        assert_eq!(memcmp(b"xy", b"xz", 2), Some(-1));

        assert_eq!(memchr(b"a\0b", 0, 3), Some(1));
        assert_eq!(memchr(&[0x80, 0xff], 0x1ff, 2), Some(1));
        assert_eq!(memchr(b"abc", b'b' as i32, 1), None);
        assert_eq!(memchr(b"abc", b'a' as i32, 0), None);
        assert_eq!(memchr(b"a", b'a' as i32, 2), None);
        assert_eq!(memchr(b"", 0, 0), None);
    }

    #[test]
    fn byte_character_and_substring_searches_match_wine_boundaries() {
        let text = b"banana\0ignored";
        assert_eq!(strchr(text, b'a' as i32), Some(1));
        assert_eq!(strrchr(text, b'a' as i32), Some(5));
        assert_eq!(strchr(text, b'z' as i32), None);
        assert_eq!(strrchr(text, b'z' as i32), None);
        assert_eq!(strchr(text, 0), Some(6));
        assert_eq!(strrchr(text, 0), Some(6));
        assert_eq!(strchr(text, 0x161), Some(1));
        assert_eq!(strchr(b"", 0), None);
        assert_eq!(strrchr(b"", 0), None);
        assert_eq!(strchr(&[0], 0), Some(0));
        assert_eq!(strrchr(&[0], 0), Some(0));
        assert_eq!(strchr(b"x", b'x' as i32), Some(0));
        assert_eq!(strchr(b"x", 0), None);

        assert_eq!(strstr(b"the quick brown fox", b"quick"), Some(4));
        assert_eq!(strstr(b"the quick brown fox", b"fox"), Some(16));
        assert_eq!(strstr(b"the quick", b"missing"), None);
        assert_eq!(strstr(b"text", b""), Some(0));
        assert_eq!(strstr(b"", b""), Some(0));
        assert_eq!(strstr(b"", b"x"), None);
        assert_eq!(strstr(b"abababc", b"ababc"), Some(2));
        assert_eq!(strstr(b"ab", b"b"), Some(1));
    }

    #[test]
    fn byte_comparisons_match_wine_ordering_and_c_locale_folding() {
        assert_eq!(strcmp(b"same\0tail", b"same"), 0);
        assert_eq!(strcmp(b"a", b"z"), -1);
        assert_eq!(strcmp(b"z", b"a"), 1);
        assert_eq!(strcmp(&[0x80, 0], &[0x7f, 0]), 1);
        assert_eq!(strcmp(b"a", b"ab"), -1);
        assert_eq!(strcmp(b"ab", b"a"), 1);

        assert_eq!(strncmp(b"abc", b"abd", 2), 0);
        assert_eq!(strncmp(b"abc", b"abd", 3), -1);
        assert_eq!(strncmp(b"abd", b"abc", 3), 1);
        assert_eq!(strncmp(b"a", b"b", 0), 0);
        assert_eq!(strncmp(&[0xff], &[0], 1), 1);

        assert_eq!(stricmp(b"HeLLo", b"hello"), 0);
        assert_eq!(stricmp(b"A", b"b"), i32::from(b'a') - i32::from(b'b'));
        assert_eq!(strnicmp(b"ABcd", b"abXY", 2), 0);
        assert_eq!(
            strnicmp(b"ABcd", b"abXY", 3),
            i32::from(b'c') - i32::from(b'x')
        );
        assert_eq!(strnicmp(b"A", b"a", 0), 0);
        assert_eq!(stricmp(&[0xc0, 0], &[0xe0, 0]), -32);
    }

    #[test]
    fn ascii_case_conversion_mutates_only_string_prefix() {
        let mut lower = *b"HeLLo\0tail";
        assert_eq!(strlwr(&mut lower), 5);
        assert_eq!(&lower, b"hello\0tail");
        let mut upper = *b"HeLLo\0tail";
        assert_eq!(strupr(&mut upper), 5);
        assert_eq!(&upper, b"HELLO\0tail");
        let mut non_ascii = [0xc0, b'A', 0];
        assert_eq!(strlwr(&mut non_ascii), 2);
        assert_eq!(non_ascii, [0xc0, b'a', 0]);
        let mut empty = [0, b'x'];
        assert_eq!(strupr(&mut empty), 0);
        assert_eq!(empty, [0, b'x']);
        let mut unterminated = *b"abc";
        assert_eq!(strlwr(&mut unterminated), 3);
        assert_eq!(unterminated, *b"abc");

        let mut wide_lower = w("HeLLo");
        assert_eq!(wcslwr(&mut wide_lower), 5);
        assert_eq!(wide_lower, w("hello"));
        let mut wide_upper = w("HeLLo");
        assert_eq!(wcsupr(&mut wide_upper), 5);
        assert_eq!(wide_upper, w("HELLO"));
        let mut wide_non_ascii = [0x00c9, b'A' as u16, 0];
        assert_eq!(wcslwr(&mut wide_non_ascii), 2);
        assert_eq!(wide_non_ascii, [0x00c9, b'a' as u16, 0]);
        let mut wide_unterminated = [b'a' as u16, b'B' as u16];
        assert_eq!(wcsupr(&mut wide_unterminated), 2);
        assert_eq!(wide_unterminated, [b'A' as u16, b'B' as u16]);
    }

    #[test]
    fn byte_set_and_reverse_mutate_only_the_nul_terminated_prefix() {
        let mut value = *b"wine\0tail";
        assert_eq!(strset(&mut value, b'x'), 4);
        assert_eq!(&value, b"xxxx\0tail");

        let mut bounded = *b"wine\0";
        assert_eq!(strnset(&mut bounded, b'y', 2), 2);
        assert_eq!(&bounded, b"yyne\0");
        assert_eq!(strnset(&mut bounded, b'z', 8), 4);
        assert_eq!(&bounded, b"zzzz\0");

        let mut empty = [0, b'a'];
        assert_eq!(strset(&mut empty, b'q'), 0);
        assert_eq!(strnset(&mut empty, b'q', 2), 0);
        assert_eq!(empty, [0, b'a']);
        let mut no_nul = *b"abc";
        assert_eq!(strset(&mut no_nul, b'd'), 3);
        assert_eq!(no_nul, *b"ddd");
        assert_eq!(strnset(&mut no_nul, b'e', 0), 0);

        let mut reversed = *b"wine\0tail";
        assert_eq!(strrev(&mut reversed), 4);
        assert_eq!(&reversed, b"eniw\0tail");
        let mut single = *b"x\0";
        assert_eq!(strrev(&mut single), 1);
        assert_eq!(&single, b"x\0");
        let mut empty = [0, b'x'];
        assert_eq!(strrev(&mut empty), 0);
        assert_eq!(empty, [0, b'x']);
        let mut unterminated = *b"abc";
        assert_eq!(strrev(&mut unterminated), 3);
        assert_eq!(unterminated, *b"cba");
    }

    #[test]
    fn wcsset_and_wcsnset_replace_only_bounded_non_nul_units() {
        let mut value = w("wine");
        assert_eq!(wcsset(&mut value, b'x' as u16), 4);
        assert_eq!(
            value,
            [b'x' as u16, b'x' as u16, b'x' as u16, b'x' as u16, 0]
        );

        let mut bounded = w("wine");
        assert_eq!(wcsnset(&mut bounded, b'y' as u16, 2), 2);
        assert_eq!(
            bounded,
            [b'y' as u16, b'y' as u16, b'n' as u16, b'e' as u16, 0]
        );
        assert_eq!(wcsnset(&mut bounded, b'z' as u16, 8), 4);
        assert_eq!(
            bounded,
            [b'z' as u16, b'z' as u16, b'z' as u16, b'z' as u16, 0]
        );

        let mut empty = [0, b'a' as u16];
        assert_eq!(wcsset(&mut empty, b'q' as u16), 0);
        assert_eq!(wcsnset(&mut empty, b'q' as u16, 2), 0);
        assert_eq!(empty, [0, b'a' as u16]);
        let mut no_nul = [b'a' as u16, b'b' as u16];
        assert_eq!(wcsset(&mut no_nul, b'c' as u16), 2);
        assert_eq!(no_nul, [b'c' as u16, b'c' as u16]);
        assert_eq!(wcsnset(&mut no_nul, b'd' as u16, 0), 0);
    }

    #[test]
    fn wcsrev_reverses_only_the_string_prefix() {
        let mut value = w("wine");
        assert_eq!(wcsrev(&mut value), 4);
        assert_eq!(value, w("eniw"));

        let mut empty = [0, b'x' as u16];
        assert_eq!(wcsrev(&mut empty), 0);
        assert_eq!(empty, [0, b'x' as u16]);

        let mut unterminated = [b'a' as u16, b'b' as u16, b'c' as u16];
        assert_eq!(wcsrev(&mut unterminated), 3);
        assert_eq!(unterminated, [b'c' as u16, b'b' as u16, b'a' as u16]);
    }

    #[test]
    fn wcsdup_copies_through_the_terminator_and_handles_null() {
        assert_eq!(wcsdup(None), None);
        assert_eq!(wcsdup(Some(&w("wine"))), Some(w("wine")));
        assert_eq!(wcsdup(Some(&[b'a' as u16, b'b' as u16])), Some(w("ab")));
        assert_eq!(wcsdup(Some(&[])), Some(vec![0]));
    }

    #[test]
    fn signed_integer_parser_handles_radix_sign_offsets_and_overflow() {
        let parsed = strtoi64(b"  -42tail", 10).unwrap();
        assert_eq!(parsed.value, -42);
        assert_eq!(parsed.end, 5);
        assert!(!parsed.overflow);
        assert_eq!(strtoi64(b"123", 0).unwrap().value, 123);
        assert_eq!(strtoi64(b"0x7f!", 0).unwrap().value, 127);
        assert_eq!(strtoi64(b"0779", 0).unwrap().value, 63);
        assert_eq!(strtoi64(b"0xFF", 16).unwrap().value, 255);
        assert_eq!(strtoi64(b"12aa", 16).unwrap().value, 0x12aa);
        assert_eq!(strtoi64(b"zZ", 36).unwrap().value, 1295);
        assert_eq!(strtoi64(b"0x123", 10).unwrap().end, 1);
        assert_eq!(strtoi64(b"0x", 0).unwrap().end, 0);
        assert_eq!(strtoi64(b"abc12", 10).unwrap().end, 0);
        assert_eq!(strtoi64(b"        12 212.31", 10).unwrap().end, 10);
        assert_eq!(strtoi64(b"-0x8000000000000000", 0).unwrap().value, i64::MIN);
        assert_eq!(
            strtoi64(b"9223372036854775807", 10).unwrap(),
            ParseI64 {
                value: i64::MAX,
                end: 19,
                overflow: false
            }
        );
        assert_eq!(
            strtoi64(b"9223372036854775808!", 10).unwrap(),
            ParseI64 {
                value: i64::MAX,
                end: 19,
                overflow: true
            }
        );
        assert_eq!(
            strtoi64(b"-9223372036854775809", 10).unwrap(),
            ParseI64 {
                value: i64::MIN,
                end: 20,
                overflow: true
            }
        );
        let overflow_with_more_digits = strtoi64(b"922337203685477580899", 10).unwrap();
        assert_eq!(overflow_with_more_digits.value, i64::MAX);
        assert_eq!(overflow_with_more_digits.end, 21);
        assert!(overflow_with_more_digits.overflow);
        assert_eq!(
            strtoi64(b"  +x", 10).unwrap(),
            ParseI64 {
                value: 0,
                end: 0,
                overflow: false
            }
        );
        assert_eq!(strtoi64(b"12\0not digits", 10).unwrap().end, 2);
        assert_eq!(strtoi64(b"12", 1), None);
        assert_eq!(strtoi64(b"12", 37), None);

        assert_eq!(strtoui64(b"31923", 0).unwrap().value, 31923);
        assert_eq!(strtoui64(b"0779", 0).unwrap().value, 63);
        assert_eq!(
            strtoui64(b"-213312", 0).unwrap().value,
            (-213312_i64) as u64
        );
        assert_eq!(strtoui64(b"12aa", 10).unwrap().value, 12);
        assert_eq!(strtoui64(b"abc12", 10).unwrap().end, 0);
        assert_eq!(strtoui64(b"0x123", 10).unwrap().end, 1);
        assert_eq!(strtoui64(b"0x123", 16).unwrap().value, 0x123);
        assert_eq!(strtoui64(b"        12 212.31", 10).unwrap().end, 10);
        assert_eq!(
            strtoui64(b"18446744073709551615", 10).unwrap().value,
            u64::MAX
        );
        assert_eq!(
            strtoui64(b"18446744073709551616", 10).unwrap(),
            ParseU64 {
                value: u64::MAX,
                end: 20,
                overflow: true
            }
        );
        assert_eq!(
            strtoui64(b"-18446744073709551616", 10).unwrap(),
            ParseU64 {
                value: 1,
                end: 21,
                overflow: true
            }
        );
        assert_eq!(strtoui64(b"12", 1), None);
        assert_eq!(strtoui64(b"12", 37), None);

        assert_eq!(strtol(b"-1234", 0).unwrap().value, -1234);
        assert_eq!(strtol(b"abc", 10).unwrap().value, 0);
        assert_eq!(strtol(b"2147483647L", 0).unwrap().value, i32::MAX);
        assert_eq!(strtol(b"-2147483648L", 0).unwrap().value, i32::MIN);
        assert_eq!(strtol(b"2147483648", 10).unwrap().value, i32::MAX);
        assert_eq!(strtol(b"-2147483649", 10).unwrap().value, i32::MIN);
        assert_eq!(strtol(b"9223372036854775808", 10).unwrap().value, i32::MAX);
        assert_eq!(strtol(b"-9223372036854775809", 10).unwrap().value, i32::MIN);
        assert_eq!(
            strtol(b"9223372036854775807L", 0).unwrap(),
            ParseI32 {
                value: i32::MAX,
                end: 19,
                overflow: true
            }
        );
        assert_eq!(
            strtol(b"-9223372036854775808L", 0).unwrap(),
            ParseI32 {
                value: i32::MIN,
                end: 20,
                overflow: true
            }
        );
        assert_eq!(strtol(b"-0x", 0).unwrap().end, 0);
        assert_eq!(strtol(b"12", 1), None);

        assert_eq!(strtoul(b"1234", 0).unwrap().value, 1234);
        assert_eq!(strtoul(b"-9223372036854775808", 10).unwrap().value, 1);
        assert_eq!(strtoul(b"4294967295UL", 0).unwrap().value, u32::MAX);
        assert_eq!(
            strtoul(b"4294967296", 10).unwrap(),
            ParseU32 {
                value: u32::MAX,
                end: 10,
                overflow: true
            }
        );
        assert_eq!(
            strtoul(b"9223372036854775808", 10).unwrap(),
            ParseU32 {
                value: u32::MAX,
                end: 19,
                overflow: true
            }
        );
        assert_eq!(
            strtoul(b"-9223372036854775809", 10).unwrap(),
            ParseU32 {
                value: 1,
                end: 20,
                overflow: true
            }
        );
        assert_eq!(
            strtoul(b"9223372036854775807L", 0).unwrap(),
            ParseU32 {
                value: u32::MAX,
                end: 19,
                overflow: true
            }
        );
        assert_eq!(strtoul(b"-2", 0).unwrap().value, u32::MAX - 1);
        assert_eq!(strtoul(b"-4294967294", 0).unwrap().value, 2);
        assert_eq!(strtoul(b"-4294967295", 0).unwrap().value, 1);
        assert_eq!(
            strtoul(b"-4294967296", 0).unwrap(),
            ParseU32 {
                value: 1,
                end: 11,
                overflow: true
            }
        );
        assert_eq!(strtoul(b"-0x", 0).unwrap().end, 0);
        assert_eq!(strtoul(b"12", 1), None);
        assert_eq!(strtoul(b"12", 37), None);
    }

    #[test]
    fn atoi_family_matches_msvcrt_wrapping_and_saturating_rules() {
        assert_eq!(atoi(b"0"), 0);
        assert_eq!(atoi(b"-1"), -1);
        assert_eq!(atoi(b"1"), 1);
        assert_eq!(atoi(b"4294967296"), 0);
        assert_eq!(atoi(b"  \t\x0b-42abc"), -42);
        assert_eq!(atoi(b"+17"), 17);
        assert_eq!(atoi(b""), 0);
        assert_eq!(atoi(b"-"), 0);
        assert_eq!(atoi(b"0x10"), 0);
        assert_eq!(atoi(b"12 34"), 12);
        assert_eq!(atoi(b"12\0 34"), 12);
        assert_eq!(atoi(b"2147483647"), i32::MAX);
        assert_eq!(atoi(b"-2147483648"), i32::MIN);
        assert_eq!(atoi(b"2147483648"), i32::MIN);

        assert_eq!(atol(b"-1"), -1);
        assert_eq!(atol(b"  7"), 7);
        assert_eq!(atol(b"4294967296"), 0);

        assert_eq!(atoi64(b"9223372036854775807"), i64::MAX);
        assert_eq!(atoi64(b"-9223372036854775808"), i64::MIN);
        assert_eq!(atoi64(b"9223372036854775808"), i64::MAX);
        assert_eq!(atoi64(b"-9223372036854775809"), i64::MIN);
        assert_eq!(atoi64(b"  -5 apples"), -5);
        assert_eq!(atoi64(b"4294967296"), 4_294_967_296);
        assert_eq!(atoi64(b"0x1f"), 0);
        assert_eq!(atoi64(b""), 0);
    }

    #[test]
    fn integer_formatting_matches_wine_radix_and_sign_rules() {
        assert_eq!(
            wcstoi64(&w("  -42tail"), 10).unwrap(),
            strtoi64(b"  -42tail", 10).unwrap()
        );
        assert_eq!(wcstoi64(&w("0x7f"), 0).unwrap().value, 127);
        assert_eq!(
            wcstoi64(&w("9223372036854775808"), 10).unwrap().value,
            i64::MAX
        );
        assert_eq!(wcstoi64(&w("abc"), 10).unwrap().end, 0);
        assert_eq!(wcstoi64(&w("42"), 1), None);
        assert_eq!(
            wcstoi64(&[b'4' as u16, 0x263a, b'2' as u16, 0], 10)
                .unwrap()
                .end,
            1
        );
        assert_eq!(
            wcstoui64(&w("-213312"), 0).unwrap().value,
            (-213312_i64) as u64
        );
        assert_eq!(
            wcstoui64(&w("18446744073709551616"), 10).unwrap().value,
            u64::MAX
        );
        assert_eq!(wcstoui64(&w("abc"), 10).unwrap().end, 0);
        assert_eq!(
            wcstoui64(&[b'4' as u16, 0x263a, b'2' as u16, 0], 10)
                .unwrap()
                .end,
            1
        );
        assert_eq!(wcstoui64(&w("12"), 37), None);

        assert_eq!(format_u64(0, 10), Some(b"0".to_vec()));
        assert_eq!(format_u64(1234, 10), Some(b"1234".to_vec()));
        assert_eq!(format_u64(u64::MAX, 36), Some(b"3w5e11264sgsf".to_vec()));
        assert_eq!(format_u64(255, 16), Some(b"ff".to_vec()));
        assert_eq!(format_u64(1, 2), Some(b"1".to_vec()));
        assert_eq!(format_u64(1, 1), None);
        assert_eq!(format_u64(1, 37), None);
        assert_eq!(format_i64(-1234, 10), Some(b"-1234".to_vec()));
        assert_eq!(format_i64(1234, 10), Some(b"1234".to_vec()));
        assert_eq!(
            format_i64(i64::MIN, 10),
            Some(b"-9223372036854775808".to_vec())
        );
        assert_eq!(format_i64(-255, 16), Some(b"ffffffffffffff01".to_vec()));
        assert_eq!(format_i64(255, 16), Some(b"ff".to_vec()));
        assert_eq!(format_i64(-1, 2), Some(vec![b'1'; 64]));
        assert_eq!(format_i64(1, 1), None);
        assert_eq!(format_u64_wide(1234, 10), Some(w("1234")[..4].to_vec()));
        assert_eq!(
            format_u64_wide(u64::MAX, 36),
            Some(w("3w5e11264sgsf")[..13].to_vec())
        );
        assert_eq!(format_u64_wide(1, 1), None);
        assert_eq!(format_i64_wide(-1234, 10), Some(w("-1234")[..5].to_vec()));
        assert_eq!(
            format_i64_wide(-255, 16),
            Some(w("ffffffffffffff01")[..16].to_vec())
        );
        assert_eq!(format_i64_wide(1, 1), None);
    }

    #[test]
    fn wcstok_s_skips_delimiters_mutates_separators_and_advances_context() {
        let mut source = w(",,one,,two,three");
        let mut cursor = WcstokCursor::new(&source);
        assert_eq!(cursor.next_token(&mut source, &w(",")), Some(2..5));
        assert_eq!(&source[2..6], &[b'o' as u16, b'n' as u16, b'e' as u16, 0]);
        assert_eq!(cursor.next_token(&mut source, &w(",")), Some(7..10));
        assert_eq!(&source[7..11], &[b't' as u16, b'w' as u16, b'o' as u16, 0]);
        assert_eq!(cursor.next_token(&mut source, &w(",")), Some(11..16));
        assert_eq!(cursor.next_token(&mut source, &w(",")), None);

        let mut empty = w(",,,");
        let mut cursor = WcstokCursor::new(&empty);
        assert_eq!(cursor.next_token(&mut empty, &w(",")), None);

        let mut no_nul = [b'a' as u16, b'b' as u16];
        let mut cursor = WcstokCursor::new(&no_nul);
        assert_eq!(cursor.next_token(&mut no_nul, &w(",")), Some(0..2));
        assert_eq!(no_nul, [b'a' as u16, b'b' as u16]);
        assert_eq!(cursor.next_token(&mut no_nul, &w(",")), None);
    }

    #[test]
    fn strtok_r_skips_delimiters_mutates_separators_and_advances_context() {
        let mut source = *b",,one,,two,three\0tail";
        let mut cursor = StrtokCursor::new(&source);
        assert_eq!(cursor.next_token(&mut source, b","), Some(2..5));
        assert_eq!(&source[2..6], b"one\0");
        assert_eq!(cursor.next_token(&mut source, b","), Some(7..10));
        assert_eq!(&source[7..11], b"two\0");
        assert_eq!(cursor.next_token(&mut source, b","), Some(11..16));
        assert_eq!(cursor.next_token(&mut source, b","), None);
        assert_eq!(cursor.next, 16);
        assert_eq!(cursor.next_token(&mut source, b","), None);

        let mut no_delimiters = *b"token\0";
        let mut cursor = StrtokCursor::new(&no_delimiters);
        assert_eq!(cursor.next_token(&mut no_delimiters, b","), Some(0..5));
        assert_eq!(cursor.next_token(&mut no_delimiters, b","), None);

        let mut empty = *b",,,\0";
        let mut cursor = StrtokCursor::new(&empty);
        assert_eq!(cursor.next_token(&mut empty, b","), None);
        assert_eq!(cursor.next, 3);

        let mut unterminated = *b"a,b";
        let mut cursor = StrtokCursor::new(&unterminated);
        assert_eq!(cursor.next_token(&mut unterminated, b","), Some(0..1));
        assert_eq!(cursor.next_token(&mut unterminated, b","), Some(2..3));
        assert_eq!(cursor.next_token(&mut unterminated, b","), None);

        let mut no_source = [];
        let mut cursor = StrtokCursor::new(&no_source);
        assert_eq!(cursor.next_token(&mut no_source, b","), None);
        let mut empty_delimiters = *b"a,b\0";
        let mut cursor = StrtokCursor::new(&empty_delimiters);
        assert_eq!(cursor.next_token(&mut empty_delimiters, b""), Some(0..3));
    }

    #[test]
    fn swab_swaps_complete_pairs_and_ignores_odd_tail() {
        let source = *b"abcdef";
        let mut destination = [b'$'; 7];
        assert_eq!(swab(&source, &mut destination, 6), Some(6));
        assert_eq!(&destination, b"badcfe$");

        let mut odd_destination = [b'$'; 6];
        assert_eq!(swab(b"abcde", &mut odd_destination, 5), Some(4));
        assert_eq!(&odd_destination, b"badc$$");
        assert_eq!(swab(b"a", &mut odd_destination, 1), Some(0));
        assert_eq!(swab(b"", &mut [], 0), Some(0));
        assert_eq!(swab(b"a", &mut [], 2), None);
        assert_eq!(swab(b"ab", &mut [0; 1], 2), None);
    }

    #[test]
    fn strdup_copies_through_terminator_and_handles_null() {
        assert_eq!(strdup(None), None);
        assert_eq!(strdup(Some(b"wine\0ignored")), Some(b"wine\0".to_vec()));
        assert_eq!(strdup(Some(b"ab")), Some(b"ab\0".to_vec()));
        assert_eq!(strdup(Some(b"")), Some(vec![0]));
    }

    #[test]
    fn strnlen_stops_at_nul_or_limit() {
        assert_eq!(strnlen(b"string\0ignored", 20), 6);
        assert_eq!(strnlen(b"string\0", 3), 3);
        assert_eq!(strnlen(b"string", 20), 6);
        assert_eq!(strnlen(b"string\0", 0), 0);
        assert_eq!(strnlen(b"", 4), 0);
    }

    #[test]
    fn wcsnlen_stops_at_nul_or_limit() {
        assert_eq!(wcsnlen(&w("string"), 20), 6);
        assert_eq!(wcsnlen(&w("string"), 3), 3);
        assert_eq!(wcsnlen(&[b'a' as u16, b'b' as u16], 20), 2);
        assert_eq!(wcsnlen(&w("string"), 0), 0);
        assert_eq!(wcsnlen(&[], 4), 0);
    }

    #[test]
    fn byte_copy_and_concat_match_bounded_c_string_semantics() {
        let mut copied = [0xff; 6];
        assert_eq!(strcpy(&mut copied, b"wine\0ignored"), Some(()));
        assert_eq!(&copied, &[b'w', b'i', b'n', b'e', 0, 0xff]);
        let mut exact = [0xff; 2];
        assert_eq!(strcpy(&mut exact, b"x"), Some(()));
        assert_eq!(&exact, b"x\0");
        let mut too_small = [0xff; 1];
        assert_eq!(strcpy(&mut too_small, b"x"), None);
        assert_eq!(too_small, [0xff]);
        assert_eq!(strcpy(&mut [], b""), None);

        let mut destination = [0xff; 8];
        destination[..3].copy_from_slice(b"ab\0");
        assert_eq!(strcat(&mut destination, b"cd\0ignored"), Some(()));
        assert_eq!(&destination[..5], b"abcd\0");
        assert_eq!(strcat(&mut destination, b""), Some(()));
        assert_eq!(&destination[..5], b"abcd\0");
        assert_eq!(strcat(&mut [], b"x"), None);
        let mut unterminated = *b"ab";
        assert_eq!(strcat(&mut unterminated, b"c"), None);
        assert_eq!(unterminated, *b"ab");
        let mut no_space = *b"a\0";
        assert_eq!(strcat(&mut no_space, b"b"), None);
        assert_eq!(no_space, *b"a\0");

        let mut appended = [0xff; 8];
        appended[..3].copy_from_slice(b"ab\0");
        assert_eq!(strncat(&mut appended, b"cdef", 2), Some(()));
        assert_eq!(&appended[..5], b"abcd\0");
        assert_eq!(strncat(&mut appended, b"ef", 8), Some(()));
        assert_eq!(&appended[..7], b"abcdef\0");
        let mut exact_append = *b"x\0";
        assert_eq!(strncat(&mut exact_append, b"", 0), Some(()));
        assert_eq!(exact_append, *b"x\0");
        assert_eq!(strncat(&mut [], b"x", 1), None);
        let mut unterminated_destination = *b"x";
        assert_eq!(strncat(&mut unterminated_destination, b"y", 1), None);
        let mut too_small = *b"x\0";
        assert_eq!(strncat(&mut too_small, b"y", 1), None);
        assert_eq!(too_small, *b"x\0");

        let mut buffer = [0xff; 6];
        assert_eq!(strncpy(&mut buffer, b"1234567", 6), Some(()));
        assert_eq!(&buffer, b"123456");
        let mut padded = [0xff; 6];
        assert_eq!(strncpy(&mut padded, b"abc", 6), Some(()));
        assert_eq!(&padded, b"abc\0\0\0");
        let mut unchanged = [0xff; 2];
        assert_eq!(strncpy(&mut unchanged, b"x", 3), None);
        assert_eq!(unchanged, [0xff; 2]);
        assert_eq!(strncpy(&mut unchanged, b"x", 0), Some(()));
        assert_eq!(strncpy(&mut unchanged, b"x", 2), Some(()));
        assert_eq!(&unchanged, b"x\0");
        assert_eq!(strncpy(&mut [0xff; 3], b"x\0y", 3), Some(()));
    }

    #[test]
    fn wcscpy_copies_strings_and_rejects_small_buffers() {
        let mut destination = [0xffff; 6];
        assert_eq!(wcscpy(&mut destination, &w("wine")), Some(()));
        assert_eq!(&destination[..5], &w("wine"));
        assert_eq!(&destination[5..], &[0xffff]);

        let mut exact = [0xffff; 2];
        assert_eq!(wcscpy(&mut exact, &[b'x' as u16]), Some(()));
        assert_eq!(exact, [b'x' as u16, 0]);
        let mut too_small = [0xffff; 1];
        assert_eq!(wcscpy(&mut too_small, &w("x")), None);
        assert_eq!(too_small, [0xffff]);
        assert_eq!(wcscpy(&mut [], &[]), None);
    }

    #[test]
    fn wcscat_appends_strings_and_rejects_invalid_destination() {
        let mut destination = [0xffff; 8];
        destination[..3].copy_from_slice(&w("ab"));
        assert_eq!(wcscat(&mut destination, &w("cd")), Some(()));
        assert_eq!(&destination[..5], &w("abcd"));

        assert_eq!(wcscat(&mut destination, &[]), Some(()));
        assert_eq!(&destination[..5], &w("abcd"));
        assert_eq!(wcscat(&mut [], &w("x")), None);
        let mut unterminated = [b'a' as u16, b'b' as u16];
        assert_eq!(wcscat(&mut unterminated, &w("c")), None);
        assert_eq!(unterminated, [b'a' as u16, b'b' as u16]);
        let mut too_small = [b'a' as u16, 0];
        assert_eq!(wcscat(&mut too_small, &w("b")), None);
        assert_eq!(too_small, [b'a' as u16, 0]);
    }

    #[test]
    fn wcsncat_appends_with_a_terminator_and_checks_capacity() {
        let mut destination = [0xffff; 12];
        destination[..5].copy_from_slice(&w("base"));
        assert_eq!(wcsncat(&mut destination, &w("tail"), 2), Some(()));
        assert_eq!(&destination[..7], &w("baseta"));

        assert_eq!(wcsncat(&mut destination, &w("il"), 8), Some(()));
        assert_eq!(&destination[..9], &w("basetail"));

        let mut exact = w("x");
        assert_eq!(wcsncat(&mut exact, &w(""), 0), Some(()));
        assert_eq!(exact, w("x"));
        assert_eq!(wcsncat(&mut [], &w("x"), 1), None);
        assert_eq!(wcsncat(&mut [b'x' as u16], &w("y"), 1), None);
        let mut too_small = [b'x' as u16, 0];
        assert_eq!(wcsncat(&mut too_small, &w("y"), 1), None);
        assert_eq!(too_small, [b'x' as u16, 0]);
    }

    #[test]
    fn wcsncpy_copies_truncates_pads_and_checks_capacity() {
        let mut buffer = [0xffff; 6];
        assert_eq!(wcsncpy(&mut buffer, &w("1234567"), 6), Some(()));
        assert_eq!(
            buffer,
            [
                b'1' as u16,
                b'2' as u16,
                b'3' as u16,
                b'4' as u16,
                b'5' as u16,
                b'6' as u16
            ]
        );

        let mut padded = [0xffff; 6];
        assert_eq!(wcsncpy(&mut padded, &w("abc"), 6), Some(()));
        assert_eq!(padded, [b'a' as u16, b'b' as u16, b'c' as u16, 0, 0, 0]);

        let mut unchanged = [0xffff; 2];
        assert_eq!(wcsncpy(&mut unchanged, &w("x"), 3), None);
        assert_eq!(unchanged, [0xffff; 2]);
        assert_eq!(wcsncpy(&mut unchanged, &w("x"), 0), Some(()));
        assert_eq!(wcsncpy(&mut unchanged, &[b'x' as u16], 2), Some(()));
        assert_eq!(unchanged, [b'x' as u16, 0]);
    }

    #[test]
    fn substring_search_matches_wine_edges_and_offsets() {
        let text = w("the quick brown fox");
        assert_eq!(wcsstr(&text, &w("quick")), Some(4));
        assert_eq!(wcsstr(&text, &w("fox")), Some(16));
        assert_eq!(wcsstr(&text, &w("missing")), None);
        assert_eq!(wcsstr(&text, &w("")), Some(0));
        assert_eq!(wcsstr(&w(""), &w("")), None);
        assert_eq!(wcsstr(&w(""), &w("x")), None);
        assert_eq!(wcsstr(&[b'a' as u16, b'b' as u16], &[b'b' as u16]), Some(1));
    }

    #[test]
    fn character_searches_find_first_last_and_terminator() {
        let text = w("banana");
        assert_eq!(wcschr(&text, b'a' as u16), Some(1));
        assert_eq!(wcsrchr(&text, b'a' as u16), Some(5));
        assert_eq!(wcschr(&text, b'z' as u16), None);
        assert_eq!(wcsrchr(&text, b'z' as u16), None);
        assert_eq!(wcschr(&text, 0), Some(6));
        assert_eq!(wcsrchr(&text, 0), Some(6));
        assert_eq!(wcschr(&[], 0), None);
        assert_eq!(wcsrchr(&[], 0), None);
        assert_eq!(wcschr(&[0], 0), Some(0));
        assert_eq!(wcsrchr(&[0], 0), Some(0));
        assert_eq!(wcschr(&[b'x' as u16], b'x' as u16), Some(0));
        assert_eq!(wcschr(&[b'x' as u16], 0), None);
    }

    #[test]
    fn byte_spans_and_search_use_unsigned_byte_membership() {
        let text = b"abcde\0ignored";
        assert_eq!(strcspn(text, b"xyz"), 5);
        assert_eq!(strcspn(text, b"xd"), 3);
        assert_eq!(strcspn(text, b""), 5);
        assert_eq!(strcspn(b"", b"a"), 0);
        assert_eq!(strcspn(&[0x80, 0xff, 0], &[0xff, 0]), 1);
        assert_eq!(strcspn(b"abc", b"b\0c"), 1);

        assert_eq!(strspn(text, b"abc"), 3);
        assert_eq!(strspn(text, b"abcde"), 5);
        assert_eq!(strspn(text, b""), 0);
        assert_eq!(strspn(b"", b"abc"), 0);
        assert_eq!(strspn(&[0x80, 0xff, 0], &[0x80, 0xff, 0]), 2);
        assert_eq!(strspn(b"abc", b"a\0bc"), 1);
        assert_eq!(strspnp(b"abc", b"ab"), Some(2));
        assert_eq!(strspnp(b"abc", b"abc"), None);
        assert_eq!(strspnp(b"abc", b""), Some(0));
        assert_eq!(strspnp(b"", b"abc"), None);

        assert_eq!(strpbrk(text, b"xd"), Some(3));
        assert_eq!(strpbrk(text, b""), None);
        assert_eq!(strpbrk(b"", b"a"), None);
        assert_eq!(strpbrk(b"abc", b"z"), None);
        assert_eq!(strpbrk(&[0x80, 0xff, 0], &[0xff]), Some(1));
        assert_eq!(strpbrk(b"ab", b"b"), Some(1));
    }

    #[test]
    fn spans_count_prefixes_using_wine_string_boundaries() {
        let text = w("abcde");
        assert_eq!(wcscspn(&text, &w("xyz")), 5);
        assert_eq!(wcscspn(&text, &w("xd")), 3);
        assert_eq!(wcscspn(&text, &w("")), 5);
        assert_eq!(wcscspn(&w(""), &w("a")), 0);
        assert_eq!(wcscspn(&[b'a' as u16, b'b' as u16], &[b'b' as u16]), 1);

        assert_eq!(wcsspn(&text, &w("abc")), 3);
        assert_eq!(wcsspn(&text, &w("abcde")), 5);
        assert_eq!(wcsspn(&text, &w("")), 0);
        assert_eq!(wcsspn(&w(""), &w("abc")), 0);
        assert_eq!(wcsspn(&[b'a' as u16, b'b' as u16], &[b'a' as u16]), 1);

        assert_eq!(wcspbrk(&text, &w("xz")), None);
        assert_eq!(wcspbrk(&text, &w("xd")), Some(3));
        assert_eq!(wcspbrk(&w(""), &w("a")), None);
        assert_eq!(wcspbrk(&text, &w("")), None);
        assert_eq!(wcspbrk(&[0x80, 0xff, 0], &[0xff]), Some(1));
        assert_eq!(
            wcspbrk(&[b'a' as u16, b'b' as u16], &[b'b' as u16]),
            Some(1)
        );
    }

    #[test]
    fn length_stops_at_nul() {
        assert_eq!(wcslen(&w("hello")), 5);
        assert_eq!(wcslen(&[0]), 0);
        assert_eq!(wcslen(&[b'a' as u16, b'b' as u16]), 2);
    }

    #[test]
    fn cmp_orders_and_equal() {
        assert_eq!(wcscmp(&w("a"), &w("z")), -(b'z' as i32 - b'a' as i32));
        assert_eq!(wcscmp(&w("z"), &w("a")), b'z' as i32 - b'a' as i32);
        assert_eq!(wcscmp(&w("f"), &w("f")), 0);
    }

    #[test]
    fn cmp_prefix_is_shorter_first() {
        assert!(wcscmp(&w("ab"), &w("abc")) < 0);
        assert!(wcscmp(&w("abc"), &w("ab")) > 0);
    }

    #[test]
    fn ncmp_limits_compared_units() {
        assert_eq!(wcsncmp(&w("abc"), &w("abd"), 2), 0);
        assert!(wcsncmp(&w("abc"), &w("abd"), 3) < 0);
        assert_eq!(wcsncmp(&w("abc"), &w("xyz"), 0), 0);
    }

    #[test]
    fn icmp_folds_ascii_case() {
        assert_eq!(wcsicmp(&w("HeLLo"), &w("hello")), 0);
        assert!(wcsicmp(&w("A"), &w("b")) < 0);
        assert!(wcsicmp(&w("b"), &w("A")) > 0);
    }

    #[test]
    fn nicmp_folds_and_limits() {
        assert_eq!(wcsnicmp(&w("ABcd"), &w("abXY"), 2), 0);
        assert!(wcsnicmp(&w("ABcd"), &w("abXY"), 3) < 0);
        assert_eq!(wcsnicmp(&w("A"), &w("a"), 0), 0);
    }

    #[test]
    fn fold_leaves_non_ascii_alone() {
        assert_eq!(to_lower(b'@' as u16), b'@' as u16);
        assert_eq!(to_lower(b'[' as u16), b'[' as u16);
        assert_eq!(to_lower(b'Z' as u16), b'z' as u16);
        assert_eq!(to_lower(0x00C9), 0x00C9);
    }

    #[test]
    fn wcstol_matches_wine_ascii_vectors() {
        // ASCII subset of Wine's test__wcstol; non-ASCII digits are outside the
        // documented policy and are not tested.
        for (text, base, value, overflow) in [
            ("9", 10, 9, false),
            (" ", 0, 0, false),
            ("-1234", 0, -1234, false),
            ("\t\n\u{b}\u{c}\r -123", 0, -123, false),
            ("2147483647", 0, i32::MAX, false),
            ("2147483648", 0, i32::MAX, true),
            ("4294967295", 0, i32::MAX, true),
            ("4294967296", 0, i32::MAX, true),
            ("9223372036854775807", 0, i32::MAX, true),
            ("-2147483647", 0, -2_147_483_647, false),
            ("-2147483648", 0, i32::MIN, false),
            ("-4294967295", 0, i32::MIN, true),
            ("-4294967296", 0, i32::MIN, true),
            ("-9223372036854775807", 0, i32::MIN, true),
            ("-0x91", 0, -0x91, false),
            ("071", 0, 0o71, false),
            ("9f9", 16, 0x9f9, false),
            ("abc", 10, 0, false),
        ] {
            let parsed = wcstol(&w(text), base).unwrap();
            assert_eq!(
                (parsed.value, parsed.overflow),
                (value, overflow),
                "{text:?} base {base}"
            );
        }
        assert_eq!(wcstol(&w("42"), 1), None);
    }

    #[test]
    fn short_slice_without_nul_is_treated_as_nul_terminated() {
        assert_eq!(wcscmp(&[b'a' as u16], &[b'a' as u16, 0]), 0);
    }

    #[test]
    fn memicmp_folds_ascii_and_returns_first_folded_difference() {
        assert_eq!(memicmp(b"WiNe", b"wine", 4), Some(0));
        assert_eq!(memicmp(b"a", b"c", 1), Some(-2));
        assert_eq!(memicmp(b"Z", b"a", 1), Some(25));
        assert_eq!(memicmp(b"abX", b"ABy", 3), Some(-1));
        assert_eq!(memicmp(b"x", b"y", 0), Some(0));
    }

    #[test]
    fn memicmp_does_not_stop_at_nul_and_checks_bounds() {
        assert_eq!(memicmp(b"a\0b", b"A\0c", 3), Some(-1));
        assert_eq!(memicmp(b"a\0b", b"A\0b", 3), Some(0));
        assert_eq!(memicmp(b"x", b"x", 2), None);
        assert_eq!(memicmp(b"xy", b"x", 2), None);
    }
}
