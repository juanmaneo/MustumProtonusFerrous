//! Safe model of `dlls/ntdll/rtlstr.c`: RTL routines over counted ANSI and
//! Unicode strings, UTF-8 conversion, ASCII case conversion, comparison,
//! hashing, integer and string conversion, GUID text, `RtlIsTextUnicode`, and
//! IP text.
//!
//! Port notes:
//! - `ANSI_STRING` and `UNICODE_STRING` become [`AnsiString`] and
//!   [`UnicodeString`]. `Length` and `MaximumLength` stay byte counts, as in C.
//!   `Buffer` becomes `Option<Vec<_>>`, where `None` is a NULL buffer. The
//!   buffer normally spans `MaximumLength`; duplication retains its larger
//!   backing allocation when the 16-bit field wraps.
//! - Unicode units are little-endian `u16` values. Byte-level inputs are read
//!   as LE pairs, and odd byte lengths floor to whole units.
//! - C out-parameters become return values. Input strings are slices. C-string
//!   inputs are read up to their first NUL, except where the C code uses the
//!   counted length.
//! - NTSTATUS failures are [`RtlStrError`] values. [`RtlStrError::status`]
//!   maps them back to the Wine code.
//! - IP parsers return a typed [`AddressParseError`] that carries the unit
//!   index where C would have set `*terminator`.
//! - `rtl_duplicate_unicode_string` wraps the 16-bit `MaximumLength` when an
//!   added NUL grows a 65,534-byte string to a 65,536-byte allocation, as C does.
//!
//! # Deviations
//! - Initializers copy source data into owned buffers. `RtlInitAnsiString` and
//!   `RtlInitString` keep full C strings and wrap their 16-bit length fields
//!   like Wine. Extended initializers report `NameTooLong` past their safe
//!   limits.
//! - A NULL buffer where C would dereference it returns `AccessViolation`.
//!   A NULL struct pointer has no equivalent in the typed API.
//! - Case folding is ASCII-only, including `rtl_equal_computer_name` and
//!   `rtl_equal_domain_name`. C upcases through the OEM table, where
//!   non-ASCII characters can collide.
//! - Comparisons and prefix checks stop at the shorter of `Length` and the
//!   buffer. The length tie-break uses `Length` in units.
//! - The formatters take a slice whose length is the capacity, NUL included.
//!   They do not update a `*size` out-parameter. A short capacity returns
//!   `InvalidParameter`.
//! - IP ports are host-order `u16` values. C stores them with `htons`.
//!   Ex parsers return port 0 when no port is given.
//! - `rtl_equal_computer_name` and `rtl_equal_domain_name` return `bool`. C
//!   returns NTSTATUS, where zero means equal.
//! - `rtl_find_char_in_unicode_string` returns `Err(NotFound)` where C sets
//!   `pos` to 0 and returns `STATUS_NOT_FOUND`.
//! - Nonzero `Length` with no buffer returns `AccessViolation`.
//! - Byte comparisons use signed-char arithmetic, as C `char` does.
//!   `rtl_char_to_integer` treats bytes of 0x80 and above as whitespace.
//! - UTF-8 APIs use typed slices. A missing destination means a size query;
//!   NULL source/result pointers, invalid addresses, and odd UTF-16 source byte
//!   lengths have no safe-slice representation.
//! - `rtl_guid_from_string` reads the counted units, not NUL-terminated
//!   memory. It writes no partial output on failure.
//! - Base arguments are `u32`. Negative bases in C become huge values here
//!   and fail with `InvalidParameter`.
//! - `rtl_copy_unicode_string` writes its NUL only when `Length + 2` fits in
//!   `MaximumLength`. `rtl_erase_unicode_string` zeroes `ceil(MaximumLength / 2)`
//!   units, clamped to the buffer.
//! - `rtl_integer_to_unicode_string` uses the C overflow rule
//!   (`Length >= MaximumLength`), and sets `Length` before the check, as C does.
//! - IPv6 component parsing emulates the `wcstoul` value clamp to `0x7FFFFFFF`
//!   without a libc call. Internal guards that C leaves unchecked return
//!   parse errors instead, which C never reaches.
//! - Early IP `too_big` errors report the scan position. C leaves
//!   `*terminator` untouched there.
//! - Case-insensitive Unicode comparison, hashing and prefix checks use
//!   `rtl_upcase_unicode_char`, whose mapping covers ASCII and a Latin-1 subset
//!   rather than Wine's full locale tables.
//!
//! # Out of scope
//! - ANSI, OEM and Unicode codepage conversions, and the `*Size` helpers
//!   (`RtlMultiByteToUnicodeN`, `RtlUnicodeToMultiByteSize`, ...). These need
//!   the OS codepage tables.
//! - `RtlUpcaseUnicodeStringTo*`, `RtlUpcaseUnicodeChar`, and
//!   `RtlUpcaseUnicodeString` need locale case tables, which are not in the tree.
//! - `RtlCreateUnicodeStringFromAsciiz` needs the OS codepage tables. The safe
//!   `RtlCreateUnicodeString`, `RtlFreeAnsiString`, `RtlFreeOemString`, and
//!   `RtlFreeUnicodeString` use owned storage instead of the process heap.

//! - `RtlFormatMessage*`. It is varargs and allocates on the process heap.
//! - ANSI IP wrappers widen ASCII bytes directly; locale-specific code-page
//!   conversion remains out of scope.
//! - Full locale-aware case folding for `RtlCompareUnicodeStrings`. The
//!   case-sensitive path and an ASCII/Latin-1 upcase subset are modeled.
//! - `rtl_downcase_unicode_string` uses Rust's Unicode lowercase mapping for
//!   each UTF-16 unit, taking the first mapped scalar when lowercase expands.
//!   This is not Wine's locale-table mapping.

use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr};

use crate::ntstatus::{
    NtStatus, STATUS_ACCESS_VIOLATION, STATUS_BUFFER_OVERFLOW, STATUS_BUFFER_TOO_SMALL,
    STATUS_INVALID_PARAMETER, STATUS_NAME_TOO_LONG, STATUS_NOT_FOUND, STATUS_SOME_NOT_MAPPED,
    STATUS_SUCCESS,
};
use crate::string::wcstoul;
use crate::unicode::rtl_upcase_unicode_char;

/// Failure of an RTL string routine. Each variant maps to one NTSTATUS code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RtlStrError {
    /// `STATUS_INVALID_PARAMETER`.
    InvalidParameter,
    /// `STATUS_NAME_TOO_LONG`.
    NameTooLong,
    /// `STATUS_BUFFER_OVERFLOW`.
    BufferOverflow,
    /// `STATUS_BUFFER_TOO_SMALL`.
    BufferTooSmall,
    /// `STATUS_NOT_FOUND`.
    NotFound,
    /// `STATUS_ACCESS_VIOLATION`. The C code would dereference a NULL buffer.
    AccessViolation,
}

impl RtlStrError {
    /// Returns the NTSTATUS code that Wine returns for this error.
    pub fn status(self) -> NtStatus {
        match self {
            Self::InvalidParameter => STATUS_INVALID_PARAMETER,
            Self::NameTooLong => STATUS_NAME_TOO_LONG,
            Self::BufferOverflow => STATUS_BUFFER_OVERFLOW,
            Self::BufferTooSmall => STATUS_BUFFER_TOO_SMALL,
            Self::NotFound => STATUS_NOT_FOUND,
            Self::AccessViolation => STATUS_ACCESS_VIOLATION,
        }
    }
}

impl fmt::Display for RtlStrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameter => f.write_str("invalid parameter"),
            Self::NameTooLong => f.write_str("name too long"),
            Self::BufferOverflow => f.write_str("buffer overflow"),
            Self::BufferTooSmall => f.write_str("buffer too small"),
            Self::NotFound => f.write_str("not found"),
            Self::AccessViolation => f.write_str("access violation"),
        }
    }
}

impl std::error::Error for RtlStrError {}

/// Result of an RTL string routine.
pub type RtlResult<T> = Result<T, RtlStrError>;

/// Status returned by `RtlUnicodeToUTF8N` and `RtlUTF8ToUnicodeN`.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RtlUtf8Status {
    /// `STATUS_SUCCESS`.
    Success,
    /// `STATUS_SOME_NOT_MAPPED`: malformed input was replaced with U+FFFD.
    SomeNotMapped,
    /// `STATUS_BUFFER_TOO_SMALL`: the output buffer accepted only a prefix.
    BufferTooSmall,
}

impl RtlUtf8Status {
    /// Returns the NTSTATUS code corresponding to this conversion status.
    #[must_use]
    pub const fn status(self) -> NtStatus {
        match self {
            Self::Success => STATUS_SUCCESS,
            Self::SomeNotMapped => STATUS_SOME_NOT_MAPPED,
            Self::BufferTooSmall => STATUS_BUFFER_TOO_SMALL,
        }
    }
}

/// Byte count and status produced by a counted UTF-8 conversion.
#[must_use = "inspect the conversion status and output byte count"]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RtlUtf8Conversion {
    /// Bytes written, or the required byte count when the destination is absent.
    /// UTF-16 output counts two bytes per code unit.
    pub bytes_out: usize,
    /// NTSTATUS result, including warning and partial-buffer outcomes.
    pub status: RtlUtf8Status,
}

/// An address text failed to parse. `position` is an index into the input:
/// UTF-16 code units for wide APIs and bytes for ANSI APIs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AddressParseError {
    /// Code-unit or byte index into the input where parsing stopped.
    pub position: usize,
}

impl fmt::Display for AddressParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid address at position {}", self.position)
    }
}

impl std::error::Error for AddressParseError {}

/// Counted 8-bit string, the model of `ANSI_STRING`. `length` and
/// `maximum_length` are byte counts. `buffer` is `None` for a NULL buffer.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct AnsiString {
    /// Number of valid bytes.
    pub length: u16,
    /// Capacity of the buffer in bytes.
    pub maximum_length: u16,
    /// Storage, or `None` for a NULL buffer.
    pub buffer: Option<Vec<u8>>,
}

impl AnsiString {
    fn bytes(&self) -> &[u8] {
        match &self.buffer {
            Some(buf) => clamp_slice(buf, usize::from(self.length)),
            None => &[],
        }
    }
}

/// Counted UTF-16 string, the model of `UNICODE_STRING`. `length` and
/// `maximum_length` are byte counts. `buffer` is `None` for a NULL buffer.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct UnicodeString {
    /// Number of valid bytes, which is twice the number of valid units.
    pub length: u16,
    /// Capacity of the buffer in bytes.
    pub maximum_length: u16,
    /// Storage in UTF-16 units, or `None` for a NULL buffer.
    pub buffer: Option<Vec<u16>>,
}

impl UnicodeString {
    fn units(&self) -> &[u16] {
        match &self.buffer {
            Some(buf) => clamp_slice(buf, usize::from(self.length) / 2),
            None => &[],
        }
    }
}

/// Algorithm selector accepted by `RtlHashUnicodeString`. Both values use
/// Wine's X65599 hash recurrence.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RtlHashAlgorithm {
    /// `HASH_STRING_ALGORITHM_DEFAULT` (`0`).
    Default,
    /// `HASH_STRING_ALGORITHM_X65599` (`1`).
    X65599,
}

impl TryFrom<u32> for RtlHashAlgorithm {
    type Error = RtlStrError;

    /// Converts a Wine hash algorithm constant to its typed representation.
    ///
    /// # Errors
    /// Returns `InvalidParameter` for unsupported algorithm values.
    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Default),
            1 => Ok(Self::X65599),
            _ => Err(RtlStrError::InvalidParameter),
        }
    }
}

impl RtlHashAlgorithm {
    const fn multiplier(self) -> u32 {
        match self {
            Self::Default | Self::X65599 => 65_599,
        }
    }
}

/// Case handling mode for RTL operations on counted UTF-16 strings.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RtlUnicodeCaseSensitivity {
    /// Uses each counted UTF-16 unit without case conversion.
    CaseSensitive,
    /// Upcases each counted UTF-16 unit before comparing or hashing.
    CaseInsensitive,
}

/// Case handling name used by [`rtl_hash_unicode_string`].
pub type RtlHashCaseSensitivity = RtlUnicodeCaseSensitivity;

/// A 128-bit GUID, the model of `GUID`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Guid {
    /// First group, four bytes.
    pub data1: u32,
    /// Second group, two bytes.
    pub data2: u16,
    /// Third group, two bytes.
    pub data3: u16,
    /// Final eight bytes.
    pub data4: [u8; 8],
}

/// Length of a GUID string in bytes: 38 characters, including braces.
const GUID_STRING_LENGTH: u16 = 76;

/// Units that `RtlIsTextUnicode` treats as control characters.
const CONTROL_UNITS: [u16; 6] = [0x0d, 0x0a, 0x09, 0x20, 0x3000, 0];

/// Units that `RtlIsTextUnicode` treats as byte-swapped control characters.
const REVERSE_CONTROL_UNITS: [u16; 5] = [0x0d00, 0x0a00, 0x0900, 0x2000, 0];

/// `RtlIsTextUnicode` only inspects this many units.
const IS_TEXT_UNICODE_SAMPLE_UNITS: usize = 256;

/// Text has at least one ASCII-range character.
pub const IS_TEXT_UNICODE_ASCII16: u32 = 0x0001;
/// Most sampled units are in the Latin-1 range.
pub const IS_TEXT_UNICODE_STATISTICS: u32 = 0x0002;
/// Sampled units include a control character or NUL. A NUL unit always
/// matches, as C `wcschr` on the terminator does.
pub const IS_TEXT_UNICODE_CONTROLS: u32 = 0x0004;
/// Buffer starts with the little-endian byte-order mark `0xFEFF`.
pub const IS_TEXT_UNICODE_SIGNATURE: u32 = 0x0008;
/// Mask of the forward tests.
pub const IS_TEXT_UNICODE_UNICODE_MASK: u32 = 0x000F;
/// Text has at least one byte-swapped ASCII-range character.
pub const IS_TEXT_UNICODE_REVERSE_ASCII16: u32 = 0x0010;
/// Most sampled units are byte-swapped Latin-1 characters.
pub const IS_TEXT_UNICODE_REVERSE_STATISTICS: u32 = 0x0020;
/// Sampled units include a byte-swapped control character.
pub const IS_TEXT_UNICODE_REVERSE_CONTROLS: u32 = 0x0040;
/// Buffer starts with the byte-swapped byte-order mark `0xFFFE`.
pub const IS_TEXT_UNICODE_REVERSE_SIGNATURE: u32 = 0x0080;
/// Mask of the byte-swapped tests.
pub const IS_TEXT_UNICODE_REVERSE_MASK: u32 = 0x00F0;
/// Sampled units include an illegal character. Reported but not tested.
pub const IS_TEXT_UNICODE_ILLEGAL_CHARS: u32 = 0x0100;
/// Byte count is odd.
pub const IS_TEXT_UNICODE_ODD_LENGTH: u32 = 0x0200;
/// Sampled bytes include a DBCS lead byte. Reported but not tested.
pub const IS_TEXT_UNICODE_DBCS_LEADBYTE: u32 = 0x0400;
/// Mask of the flags that rule out Unicode.
pub const IS_TEXT_UNICODE_NOT_UNICODE_MASK: u32 = 0x0F00;
/// Sampled units include a zero byte in either half.
pub const IS_TEXT_UNICODE_NULL_BYTES: u32 = 0x1000;
/// Mask of the flags that rule out ASCII.
pub const IS_TEXT_UNICODE_NOT_ASCII_MASK: u32 = 0xF000;

/// Returns the first `n` elements of `buf`, or all of `buf` if it is shorter.
fn clamp_slice<T>(buf: &[T], n: usize) -> &[T] {
    buf.get(..n).unwrap_or(buf)
}

/// Returns the prefix of `buf` before its first zero element, as C reads a
/// NUL-terminated string.
fn c_len<T: Default + PartialEq>(buf: &[T]) -> &[T] {
    let end = buf
        .iter()
        .position(|unit| *unit == T::default())
        .unwrap_or(buf.len());
    clamp_slice(buf, end)
}

/// Returns the unit at `i`, or 0 past the end, as an unterminated C string does.
fn unit_at(text: &[u16], i: usize) -> u16 {
    text.get(i).copied().unwrap_or(0)
}

/// Returns the unit at `i` as a `char`, or NUL past the end. Surrogates map
/// to NUL, which matches none of the characters the parsers look for.
fn unit_char(text: &[u16], i: usize) -> char {
    char::from_u32(u32::from(unit_at(text, i))).unwrap_or('\0')
}

/// Writes `src` at `at` in `buffer`. Empty `src` always succeeds. A missing
/// buffer or an out-of-range write returns `AccessViolation`.
fn write_at<T: Copy>(buffer: Option<&mut [T]>, at: usize, src: &[T]) -> RtlResult<()> {
    if src.is_empty() {
        return Ok(());
    }
    let buf = buffer.ok_or(RtlStrError::AccessViolation)?;
    let end = at
        .checked_add(src.len())
        .ok_or(RtlStrError::AccessViolation)?;
    buf.get_mut(at..end)
        .ok_or(RtlStrError::AccessViolation)?
        .copy_from_slice(src);
    Ok(())
}

/// Converts a byte count to the `u16` that `Length` fields hold.
fn byte_count(bytes: usize) -> RtlResult<u16> {
    u16::try_from(bytes).map_err(|_| RtlStrError::InvalidParameter)
}

/// Converts a unit count to a byte count in the `u16` that `Length` fields hold.
fn unit_bytes(units: usize) -> RtlResult<u16> {
    byte_count(units.saturating_mul(2))
}

/// Writes `text` to the front of `dst`. Fails before any write if `dst` is
/// too short.
fn write_text(text: &[u16], dst: &mut [u16]) -> RtlResult<()> {
    let out = dst
        .get_mut(..text.len())
        .ok_or(RtlStrError::InvalidParameter)?;
    out.copy_from_slice(text);
    Ok(())
}

/// Writes `text` as a NUL-terminated UTF-16 string. `dst` needs
/// `text.len() + 1` units.
fn write_ascii(text: &str, dst: &mut [u16]) -> RtlResult<()> {
    let mut units: Vec<u16> = text.encode_utf16().collect();
    units.push(0);
    write_text(&units, dst)
}

fn write_ascii_with_size(text: &str, dst: &mut [u8], buffer_size: &mut usize) -> RtlResult<()> {
    let required_size = text.len() + 1;
    if *buffer_size < required_size {
        *buffer_size = required_size;
        return Err(RtlStrError::InvalidParameter);
    }

    let Some(output) = dst.get_mut(..required_size) else {
        *buffer_size = required_size;
        return Err(RtlStrError::InvalidParameter);
    };
    let (text_output, terminator) = output.split_at_mut(text.len());
    text_output.copy_from_slice(text.as_bytes());
    terminator[0] = 0;
    *buffer_size = required_size;
    Ok(())
}

/// Builds a `UnicodeString` from a C wide string, clamped to the `Length`
/// limit of 0xFFFC bytes. `maximum_length` includes the NUL.
fn init_unicode(input: &[u16]) -> UnicodeString {
    let units = clamp_slice(c_len(input), 0x7FFE);
    // Clamped to 0x7FFE units above, so the byte count always fits in u16.
    let length = u16::try_from(units.len() * 2).unwrap_or(0xFFFC);
    let mut buffer = units.to_vec();
    buffer.push(0);
    UnicodeString {
        length,
        maximum_length: length.saturating_add(2),
        buffer: Some(buffer),
    }
}

/// Builds an `AnsiString` from a C string, clamped to the `Length` limit of
/// 0xFFFE bytes. `maximum_length` includes the NUL.
fn init_ansi(input: &[u8]) -> AnsiString {
    let bytes = clamp_slice(c_len(input), 0xFFFE);
    let length = u16::try_from(bytes.len()).unwrap_or(0xFFFE);
    let mut buffer = bytes.to_vec();
    buffer.push(0);
    AnsiString {
        length,
        maximum_length: length.saturating_add(1),
        buffer: Some(buffer),
    }
}

/// Builds a full copied C ANSI string, preserving its 16-bit field wrap.
fn init_unclamped_ansi(input: &[u8]) -> AnsiString {
    let bytes = c_len(input);
    let length = low_u16(bytes.len());
    let mut buffer = bytes.to_vec();
    buffer.push(0);
    AnsiString {
        length,
        maximum_length: length.wrapping_add(1),
        buffer: Some(buffer),
    }
}

/// Keeps the low 16 bits of a `size_t` value, as assignment to a C `USHORT` does.
fn low_u16(value: usize) -> u16 {
    let bytes = value.to_le_bytes();
    u16::from_le_bytes([bytes[0], bytes[1]])
}

/// Folds a byte to uppercase when `ignore_case` is set. ASCII only.
fn fold_byte(byte: u8, ignore_case: bool) -> u8 {
    if ignore_case {
        byte.to_ascii_uppercase()
    } else {
        byte
    }
}

/// Applies the crate's ASCII/Latin-1 upcase subset when `ignore_case` is set.
fn fold_unit(unit: u16, ignore_case: bool) -> u16 {
    if ignore_case {
        rtl_upcase_unicode_char(unit)
    } else {
        unit
    }
}

/// Subtracts two bytes as signed chars, as C `RtlCompareString` does.
fn byte_diff(a: u8, b: u8) -> i32 {
    i32::from(a.cast_signed()) - i32::from(b.cast_signed())
}

/// Appends `text` to `dest` without a NUL. Fails without changing `dest` if
/// the result would exceed `maximum_length`.
fn append_ansi(dest: &mut AnsiString, text: &[u8]) -> RtlResult<()> {
    let start = usize::from(dest.length);
    let total = start + text.len();
    if total > usize::from(dest.maximum_length) {
        return Err(RtlStrError::BufferTooSmall);
    }
    write_at(dest.buffer.as_deref_mut(), start, text)?;
    dest.length = byte_count(total)?;
    Ok(())
}

/// Appends `text` to `dest`, then writes a NUL if it fits. `Length` changes
/// only after every write succeeds.
fn append_units(dest: &mut UnicodeString, text: &[u16]) -> RtlResult<()> {
    let start = usize::from(dest.length);
    let total = start + 2 * text.len();
    if total > usize::from(dest.maximum_length) {
        return Err(RtlStrError::BufferTooSmall);
    }
    write_at(dest.buffer.as_deref_mut(), start / 2, text)?;
    if total + 2 <= usize::from(dest.maximum_length) {
        write_at(dest.buffer.as_deref_mut(), total / 2, &[0u16])?;
    }
    dest.length = byte_count(total)?;
    Ok(())
}

/// Returns the digit value of `c` in bases up to 36. Callers filter by radix.
fn digit_value(c: char) -> Option<u32> {
    c.to_digit(36)
}

/// Maps a C base argument to a radix. Base 0 means decimal here. Only 2, 8,
/// 10 and 16 are accepted.
fn radix_of(base: u32) -> RtlResult<u32> {
    match base {
        0 => Ok(10),
        2 | 8 | 10 | 16 => Ok(base),
        _ => Err(RtlStrError::InvalidParameter),
    }
}

/// Returns the digits of `value` in `radix`, most significant first, in
/// uppercase. Zero gives `['0']`.
fn digit_chars(value: u32, radix: u32) -> Vec<char> {
    let mut rest = value;
    let mut digits = Vec::new();
    loop {
        let digit = rest % radix;
        digits.push(
            char::from_digit(digit, radix)
                .unwrap_or('0')
                .to_ascii_uppercase(),
        );
        rest /= radix;
        if rest == 0 {
            break;
        }
    }
    digits.reverse();
    digits
}

/// Converts a digit character to its byte. Non-ASCII maps to `'0'`, which
/// `digit_chars` never produces.
fn ascii_byte(c: char) -> u8 {
    u8::try_from(c).unwrap_or(b'0')
}

/// Parses an integer the way `RtlCharToInteger` and
/// `RtlUnicodeStringToInteger` do. Leading units matching `is_space` are
/// skipped. An optional sign follows, and base 0 picks the radix from a
/// `0b`, `0o` or `0x` prefix. The digits are summed with wrapping arithmetic.
/// Stops at the first non-digit, and returns 0 if there are no digits.
fn parse_integer(text: &[u16], base: u32, is_space: impl Fn(u16) -> bool) -> RtlResult<u32> {
    let mut pos = 0usize;
    while pos < text.len() && is_space(unit_at(text, pos)) {
        pos += 1;
    }
    let negative = unit_char(text, pos) == '-';
    if matches!(unit_char(text, pos), '-' | '+') {
        pos += 1;
    }
    let (radix, prefix_len) = if base == 0 {
        match (unit_char(text, pos), unit_char(text, pos + 1)) {
            ('0', 'b') => (2, 2),
            ('0', 'o') => (8, 2),
            ('0', 'x') => (16, 2),
            _ => (10, 0),
        }
    } else {
        (radix_of(base)?, 0)
    };
    pos += prefix_len;
    let mut total: u32 = 0;
    while let Some(d) = digit_value(unit_char(text, pos)).filter(|&d| d < radix) {
        total = total.wrapping_mul(radix).wrapping_add(d);
        pos += 1;
    }
    Ok(if negative {
        total.wrapping_neg()
    } else {
        total
    })
}

/// Writes `src` at `at` in a 16-byte address, or returns `None` if it does
/// not fit.
fn put_bytes(bytes: &mut [u8; 16], at: usize, src: &[u8]) -> Option<()> {
    let end = at.checked_add(src.len())?;
    bytes.get_mut(at..end)?.copy_from_slice(src);
    Some(())
}

/// Returns the low 16 bits of `v` in network byte order.
fn be_low_word(v: u32) -> [u8; 2] {
    let [_, _, hi, lo] = v.to_be_bytes();
    [hi, lo]
}

/// Moves the `n_bytes - gap` bytes at `gap` to the end of the address and
/// zeroes the gap, as C `fill_gap` does for `::`.
fn fill_gap(bytes: &mut [u8; 16], gap: usize, n_bytes: usize) -> Option<()> {
    let moved = bytes.get(gap..n_bytes)?.to_vec();
    let dst = 16usize.checked_sub(moved.len())?;
    bytes.get_mut(dst..)?.copy_from_slice(&moved);
    bytes.get_mut(gap..dst)?.fill(0);
    Some(())
}

/// Builds the error for a parse that stopped at `position`.
fn fail(position: usize) -> AddressParseError {
    AddressParseError { position }
}

/// Returns whether `pos` is at or past the end of `text`.
fn at_end(text: &[u16], pos: usize) -> bool {
    pos >= text.len()
}

/// Converts an IPv4 field to a byte, or fails at `at` if it is above 255.
fn octet(value: u32, at: usize) -> Result<u8, AddressParseError> {
    u8::try_from(value).map_err(|_| fail(at))
}

/// Returns the value of the hex digit at `at`.
fn hex_nibble(text: &[u16], at: usize) -> RtlResult<u8> {
    let digit = unit_char(text, at)
        .to_digit(16)
        .ok_or(RtlStrError::InvalidParameter)?;
    u8::try_from(digit).map_err(|_| RtlStrError::InvalidParameter)
}

/// Returns the byte formed by the two hex digits at `at` and `at + 1`.
fn hex_byte(text: &[u16], at: usize) -> RtlResult<u8> {
    Ok((hex_nibble(text, at)? << 4) | hex_nibble(text, at + 1)?)
}

struct DecodedUtf8 {
    character: char,
    bytes_consumed: usize,
    mapped: bool,
}

fn unmapped_utf8(bytes_consumed: usize) -> DecodedUtf8 {
    DecodedUtf8 {
        character: '\u{FFFD}',
        bytes_consumed,
        mapped: false,
    }
}

fn decode_utf8_character(source: &[u8]) -> DecodedUtf8 {
    let first = source[0];
    if first < 0x80 {
        return DecodedUtf8 {
            character: char::from(first),
            bytes_consumed: 1,
            mapped: true,
        };
    }

    let (following_bytes, mut scalar) = match first {
        0xC2..=0xDF => (1, u32::from(first & 0x1F)),
        0xE0..=0xEF => (2, u32::from(first & 0x0F)),
        0xF0..=0xF4 => (3, u32::from(first & 0x07)),
        _ => return unmapped_utf8(1),
    };
    if source.len() < following_bytes + 1 {
        // Wine treats a truncated sequence and all remaining bytes as one replacement.
        return unmapped_utf8(source.len());
    }

    let mut bytes_consumed = 1;
    if following_bytes == 3 {
        let next = source[bytes_consumed];
        if !(0x80..=0xBF).contains(&next) {
            return unmapped_utf8(bytes_consumed);
        }
        scalar = (scalar << 6) | u32::from(next & 0x3F);
        bytes_consumed += 1;
        if scalar < 0x10 {
            return unmapped_utf8(bytes_consumed);
        }
    }
    if following_bytes >= 2 {
        let next = source[bytes_consumed];
        if !(0x80..=0xBF).contains(&next) {
            return unmapped_utf8(bytes_consumed);
        }
        scalar = (scalar << 6) | u32::from(next & 0x3F);
        if following_bytes == 3 && scalar >= (0x11_0000 >> 6) {
            return unmapped_utf8(bytes_consumed);
        }
        bytes_consumed += 1;
        if scalar < 0x20 || (0x360..=0x37F).contains(&scalar) {
            return unmapped_utf8(bytes_consumed);
        }
    }
    if following_bytes >= 1 {
        let next = source[bytes_consumed];
        if !(0x80..=0xBF).contains(&next) {
            return unmapped_utf8(bytes_consumed);
        }
        scalar = (scalar << 6) | u32::from(next & 0x3F);
        bytes_consumed += 1;
        if scalar < 0x80 {
            return unmapped_utf8(bytes_consumed);
        }
    }

    match char::from_u32(scalar) {
        Some(character) => DecodedUtf8 {
            character,
            bytes_consumed,
            mapped: true,
        },
        None => unmapped_utf8(bytes_consumed),
    }
}

/// Copies `source` into `dst`, clamped to the capacity of `dst`. `None`
/// source sets `dst.length` to 0.
///
/// # Errors
/// `AccessViolation` if `dst` has no buffer and the copy is not empty.
pub fn rtl_copy_string(dst: &mut AnsiString, source: Option<&AnsiString>) -> RtlResult<()> {
    match source {
        None => {
            dst.length = 0;
            Ok(())
        }
        Some(src) => {
            let text = clamp_slice(src.bytes(), usize::from(dst.maximum_length));
            write_at(dst.buffer.as_deref_mut(), 0, text)?;
            dst.length = byte_count(text.len())?;
            Ok(())
        }
    }
}

/// Copies `source` into `dst`, clamped to the capacity of `dst`. A NUL is
/// written when it fits. `None` source sets `dst.length` to 0.
///
/// # Errors
/// `AccessViolation` if `dst` has no buffer large enough for the copy.
pub fn rtl_copy_unicode_string(
    dst: &mut UnicodeString,
    source: Option<&UnicodeString>,
) -> RtlResult<()> {
    match source {
        None => {
            dst.length = 0;
            Ok(())
        }
        Some(src) => {
            let units = clamp_slice(src.units(), usize::from(dst.maximum_length) / 2);
            write_at(dst.buffer.as_deref_mut(), 0, units)?;
            let length = unit_bytes(units.len())?;
            if usize::from(length) + 2 <= usize::from(dst.maximum_length) {
                write_at(dst.buffer.as_deref_mut(), units.len(), &[0u16])?;
            }
            dst.length = length;
            Ok(())
        }
    }
}

/// Returns a new string holding a copy of `source`. `add_nul` is 0 for no
/// NUL, 1 to add a NUL slot, or 3 to always create a copy, even when empty.
/// Other values are rejected. When the NUL-extended allocation reaches 65,536
/// bytes, `MaximumLength` wraps to zero, as in C.
///
/// # Errors
/// - `InvalidParameter` if `source` is missing, `add_nul` is not 0, 1 or 3,
///   `Length` exceeds `MaximumLength`, or the source is empty with a nonzero
///   capacity and no buffer.
/// - `AccessViolation` if `Length` is nonzero and there is no buffer.
pub fn rtl_duplicate_unicode_string(
    add_nul: i32,
    source: Option<&UnicodeString>,
) -> RtlResult<UnicodeString> {
    let src = source.ok_or(RtlStrError::InvalidParameter)?;
    if !matches!(add_nul, 0 | 1 | 3)
        || src.length > src.maximum_length
        || (src.length == 0 && src.maximum_length > 0 && src.buffer.is_none())
    {
        return Err(RtlStrError::InvalidParameter);
    }
    if src.length > 0 && src.buffer.is_none() {
        return Err(RtlStrError::AccessViolation);
    }
    if src.length == 0 && add_nul != 3 {
        return Ok(UnicodeString::default());
    }
    let text = src.units();
    let length = unit_bytes(text.len())?;
    let mut buffer = text.to_vec();
    let maximum_length = if add_nul == 0 {
        length
    } else {
        buffer.push(0);
        length.wrapping_add(2)
    };
    Ok(UnicodeString {
        length,
        maximum_length,
        buffer: Some(buffer),
    })
}

/// Releases the owned buffer in `text` (`RtlFreeAnsiString`).
///
/// When a buffer is present, the buffer is dropped and the string is reset to its default zero
/// state. A missing buffer leaves all fields unchanged, matching Wine.
pub fn rtl_free_ansi_string(text: &mut AnsiString) {
    if text.buffer.is_some() {
        *text = AnsiString::default();
    }
}

/// Releases an owned OEM string buffer (`RtlFreeOemString`). Wine delegates this
/// export to `RtlFreeAnsiString`; the safe model uses the same `AnsiString` shape.
pub fn rtl_free_oem_string(text: &mut AnsiString) {
    rtl_free_ansi_string(text);
}

/// Releases the owned buffer in `text` (`RtlFreeUnicodeString`).
///
/// When a buffer is present, the buffer is dropped and the string is reset to its default zero
/// state. A missing buffer leaves all fields unchanged, matching Wine.
pub fn rtl_free_unicode_string(text: &mut UnicodeString) {
    if text.buffer.is_some() {
        *text = UnicodeString::default();
    }
}

/// Zeroes the buffer up to `MaximumLength` bytes and sets `Length` to 0.
/// Does nothing if there is no buffer.
pub fn rtl_erase_unicode_string(text: &mut UnicodeString) {
    let units = usize::from(text.maximum_length).div_ceil(2);
    if let Some(buffer) = text.buffer.as_mut() {
        for unit in buffer.iter_mut().take(units) {
            *unit = 0;
        }
        text.length = 0;
    }
}

/// Initialises an `AnsiString` as Wine `RtlInitAnsiString` does. `None` gives
/// an empty string with no buffer. The full C string is copied; its 16-bit
/// length fields wrap as they do in the C structure.
pub fn rtl_init_ansi_string(input: Option<&[u8]>) -> AnsiString {
    match input {
        None => AnsiString::default(),
        Some(text) => init_unclamped_ansi(text),
    }
}

/// Initialises an `AnsiString` from a C string, as [`rtl_init_ansi_string`],
/// but rejects inputs that do not fit.
///
/// # Errors
/// `NameTooLong` if the string is longer than 0xFFFE bytes.
pub fn rtl_init_ansi_string_ex(input: Option<&[u8]>) -> RtlResult<AnsiString> {
    match input {
        None => Ok(AnsiString::default()),
        Some(text) if c_len(text).len() > 0xFFFE => Err(RtlStrError::NameTooLong),
        Some(text) => Ok(init_ansi(text)),
    }
}

/// Initialises an `AnsiString` as Wine `RtlInitString` does. `None` gives an
/// empty string with no buffer. The full input is copied, and its 16-bit length
/// fields wrap as the C structure fields do.
pub fn rtl_init_string(input: Option<&[u8]>) -> AnsiString {
    match input {
        None => AnsiString::default(),
        Some(text) => init_unclamped_ansi(text),
    }
}

/// Initialises a `UnicodeString` from a C wide string. `None` gives an empty
/// string with no buffer. The input is copied, clamped to 0xFFFC bytes, and
/// gets one NUL slot.
pub fn rtl_init_unicode_string(input: Option<&[u16]>) -> UnicodeString {
    match input {
        None => UnicodeString::default(),
        Some(units) => init_unicode(units),
    }
}

/// Initialises a `UnicodeString` from a C wide string, as
/// [`rtl_init_unicode_string`], but rejects inputs that do not fit.
///
/// # Errors
/// `NameTooLong` if the string is longer than 0xFFFC bytes.
pub fn rtl_init_unicode_string_ex(input: Option<&[u16]>) -> RtlResult<UnicodeString> {
    match input {
        None => Ok(UnicodeString::default()),
        Some(units) if c_len(units).len() > 0x7FFE => Err(RtlStrError::NameTooLong),
        Some(units) => Ok(init_unicode(units)),
    }
}

/// Creates an owned `UnicodeString` from a NUL-terminated UTF-16 slice
/// (`RtlCreateUnicodeString`). The returned buffer can be released with
/// [`rtl_free_unicode_string`].
///
/// # Errors
/// Returns [`RtlStrError::NameTooLong`] if the string exceeds 0x7FFE UTF-16
/// units, the largest length that fits the 16-bit byte counts in `UNICODE_STRING`.
pub fn rtl_create_unicode_string(source: &[u16]) -> RtlResult<UnicodeString> {
    rtl_init_unicode_string_ex(Some(source))
}

/// Compares two `AnsiString`s byte by byte, folding ASCII case when
/// `ignore_case` is set. Returns the first nonzero byte difference, or the
/// length difference if one is a prefix of the other. The comparison covers
/// `Length` bytes, not the full buffer.
pub fn rtl_compare_string(s1: &AnsiString, s2: &AnsiString, ignore_case: bool) -> i32 {
    s1.bytes()
        .iter()
        .zip(s2.bytes())
        .map(|(&a, &b)| byte_diff(fold_byte(a, ignore_case), fold_byte(b, ignore_case)))
        .find(|&d| d != 0)
        .unwrap_or_else(|| i32::from(s1.length) - i32::from(s2.length))
}

/// Compares two `UnicodeString`s unit by unit, applying the ASCII/Latin-1
/// upcase subset when `ignore_case` is set. Returns the first nonzero
/// difference, or the difference in unit lengths if one is a prefix.
pub fn rtl_compare_unicode_string(
    s1: &UnicodeString,
    s2: &UnicodeString,
    ignore_case: bool,
) -> i32 {
    s1.units()
        .iter()
        .zip(s2.units())
        .map(|(&a, &b)| i32::from(fold_unit(a, ignore_case)) - i32::from(fold_unit(b, ignore_case)))
        .find(|&d| d != 0)
        .unwrap_or_else(|| i32::from(s1.length / 2) - i32::from(s2.length / 2))
}

/// Compares the full UTF-16 slices, including embedded NULs, as
/// `RtlCompareUnicodeStrings` does. Returns the first unit difference, or the
/// `LONG`-sized length difference when one slice is a prefix of the other.
/// Case-insensitive comparison uses the crate's ASCII/Latin-1 upcase subset;
/// Wine uses locale tables that are not available here.
pub fn rtl_compare_unicode_strings(s1: &[u16], s2: &[u16], case_insensitive: bool) -> i32 {
    for (&left, &right) in s1.iter().zip(s2) {
        let left = if case_insensitive {
            rtl_upcase_unicode_char(left)
        } else {
            left
        };
        let right = if case_insensitive {
            rtl_upcase_unicode_char(right)
        } else {
            right
        };
        let difference = i32::from(left) - i32::from(right);
        if difference != 0 {
            return difference;
        }
    }

    s1.len().wrapping_sub(s2.len()) as i32
}

/// Returns whether two `AnsiString`s have the same length and compare equal.
pub fn rtl_equal_string(s1: &AnsiString, s2: &AnsiString, ignore_case: bool) -> bool {
    s1.length == s2.length && rtl_compare_string(s1, s2, ignore_case) == 0
}

/// Returns whether two `UnicodeString`s have the same length and compare equal.
pub fn rtl_equal_unicode_string(s1: &UnicodeString, s2: &UnicodeString, ignore_case: bool) -> bool {
    s1.length == s2.length && rtl_compare_unicode_string(s1, s2, ignore_case) == 0
}

/// Hashes the counted UTF-16 units using wrapping `hash * 65_599 + unit`,
/// starting from zero. Embedded NULs are included; only `Length / 2` units are
/// eligible, and the available buffer also limits readable units.
/// Case-insensitive hashing uses the crate's ASCII and Latin-1 subset upcase
/// mapping rather than the full locale tables used by Wine.
///
/// # Errors
/// Returns `AccessViolation` when at least one counted UTF-16 unit is required
/// but `string.buffer` is `None`.
pub fn rtl_hash_unicode_string(
    string: &UnicodeString,
    case_sensitivity: RtlUnicodeCaseSensitivity,
    algorithm: RtlHashAlgorithm,
) -> RtlResult<u32> {
    if string.length / 2 != 0 && string.buffer.is_none() {
        return Err(RtlStrError::AccessViolation);
    }

    let multiplier = algorithm.multiplier();
    let mut hash = 0_u32;
    for &unit in string.units() {
        let folded_unit = match case_sensitivity {
            RtlUnicodeCaseSensitivity::CaseSensitive => unit,
            RtlUnicodeCaseSensitivity::CaseInsensitive => {
                crate::unicode::rtl_upcase_unicode_char(unit)
            }
        };
        hash = hash
            .wrapping_mul(multiplier)
            .wrapping_add(u32::from(folded_unit));
    }
    Ok(hash)
}

/// Returns whether `text` starts with `prefix`, folding ASCII case when
/// `ignore_case` is set. Also returns false when `prefix` is longer than
/// `text`.
pub fn rtl_prefix_string(prefix: &AnsiString, text: &AnsiString, ignore_case: bool) -> bool {
    if prefix.length > text.length {
        return false;
    }
    let p = prefix.bytes();
    let t = text.bytes();
    t.len() >= p.len()
        && p.iter()
            .zip(t)
            .all(|(&a, &b)| fold_byte(a, ignore_case) == fold_byte(b, ignore_case))
}

/// Returns whether `text` starts with `prefix`, comparing only its counted
/// UTF-16 units. Embedded NULs are ordinary units; unavailable counted units
/// return false rather than reading beyond safe storage. Case-insensitive mode
/// uses the crate's ASCII and Latin-1 subset upcase mapping, not Wine's full locale
/// table.
pub fn rtl_prefix_unicode_string(
    prefix: &UnicodeString,
    text: &UnicodeString,
    case_sensitivity: RtlUnicodeCaseSensitivity,
) -> bool {
    if prefix.length > text.length {
        return false;
    }

    let prefix_unit_count = usize::from(prefix.length / 2);
    let prefix_units = prefix.units();
    let text_units = text.units();
    if prefix_units.len() < prefix_unit_count || text_units.len() < prefix_unit_count {
        return false;
    }

    prefix_units
        .iter()
        .zip(text_units.iter())
        .take(prefix_unit_count)
        .all(|(&prefix_unit, &text_unit)| {
            let (left_unit, right_unit) = match case_sensitivity {
                RtlUnicodeCaseSensitivity::CaseSensitive => (prefix_unit, text_unit),
                RtlUnicodeCaseSensitivity::CaseInsensitive => (
                    crate::unicode::rtl_upcase_unicode_char(prefix_unit),
                    crate::unicode::rtl_upcase_unicode_char(text_unit),
                ),
            };
            left_unit == right_unit
        })
}

/// Returns whether two computer names match. The comparison is
/// case-insensitive and ASCII only. Returns `bool` where C returns NTSTATUS.
pub fn rtl_equal_computer_name(left: &UnicodeString, right: &UnicodeString) -> bool {
    rtl_equal_unicode_string(left, right, true)
}

/// Returns whether two domain names match. The comparison is
/// case-insensitive and ASCII only. Returns `bool` where C returns NTSTATUS.
pub fn rtl_equal_domain_name(left: &UnicodeString, right: &UnicodeString) -> bool {
    rtl_equal_unicode_string(left, right, true)
}

/// Returns `ch` in uppercase if it is an ASCII lowercase letter, and
/// otherwise unchanged.
pub fn rtl_upper_char(ch: u8) -> u8 {
    ch.to_ascii_uppercase()
}

/// Writes the uppercase of `src` into `dst`, clamped to the capacity of
/// `dst`, and sets `dst.length`. ASCII only.
///
/// # Errors
/// - `AccessViolation` if `dst` has no buffer and the copy is not empty.
/// - `InvalidParameter` if the copied length does not fit in `Length`.
pub fn rtl_upper_string(dst: &mut AnsiString, src: &AnsiString) -> RtlResult<()> {
    let text = clamp_slice(src.bytes(), usize::from(dst.maximum_length));
    let upper: Vec<u8> = text.iter().copied().map(rtl_upper_char).collect();
    write_at(dst.buffer.as_deref_mut(), 0, upper.as_slice())?;
    dst.length = byte_count(upper.len())?;
    Ok(())
}

/// Downcases the counted UTF-16 units in `source` into `destination`, matching
/// `RtlDowncaseUnicodeString`'s allocation and fixed-buffer modes. The source's
/// byte length is retained, including an odd trailing byte count; only complete
/// UTF-16 units are transformed. Unicode lowercase uses Rust's Unicode tables,
/// not Wine's locale-specific case table.
///
/// When `allocate` is true, the destination buffer is replaced with an owned
/// buffer whose `MaximumLength` equals the source `Length`. When false, the
/// existing destination buffer is used and must fit the source byte length.
///
/// # Errors
/// - `BufferOverflow` if a fixed destination's `MaximumLength` is too small.
/// - `AccessViolation` if a counted source or destination unit is not backed by
///   storage, corresponding to a buffer that Wine would dereference out of
///   bounds.
pub fn rtl_downcase_unicode_string(
    destination: &mut UnicodeString,
    source: &UnicodeString,
    allocate: bool,
) -> RtlResult<()> {
    if !allocate && source.length > destination.maximum_length {
        return Err(RtlStrError::BufferOverflow);
    }

    let unit_count = usize::from(source.length / 2);
    let source_units = source
        .buffer
        .as_deref()
        .unwrap_or(&[])
        .get(..unit_count)
        .ok_or(RtlStrError::AccessViolation)?;
    let downcased: Vec<u16> = source_units
        .iter()
        .copied()
        .map(downcase_unicode_unit)
        .collect();

    if allocate {
        destination.buffer = Some(downcased);
        destination.length = source.length;
        destination.maximum_length = source.length;
        return Ok(());
    }

    write_at(destination.buffer.as_deref_mut(), 0, &downcased)?;
    destination.length = source.length;
    Ok(())
}

fn downcase_unicode_unit(unit: u16) -> u16 {
    let Some(character) = char::from_u32(u32::from(unit)) else {
        return unit;
    };
    let mut lowercase = character.to_lowercase();
    let Some(lowercase_character) = lowercase.next() else {
        return unit;
    };
    if lowercase.next().is_some() {
        return unit;
    }

    match u16::try_from(u32::from(lowercase_character)) {
        Ok(lowercase_unit) => lowercase_unit,
        Err(_) => unit,
    }
}

/// Appends a C string to `dest`. `None` does nothing. The NUL is not
/// written.
///
/// # Errors
/// `BufferTooSmall` if the result exceeds `dest.maximum_length`. `dest` is
/// unchanged in that case.
pub fn rtl_append_asciiz_to_string(dest: &mut AnsiString, source: Option<&[u8]>) -> RtlResult<()> {
    match source {
        None => Ok(()),
        Some(text) => append_ansi(dest, c_len(text)),
    }
}

/// Appends the bytes of `source` to `dest`. An empty source does nothing.
/// The NUL is not written.
///
/// # Errors
/// `BufferTooSmall` if the result exceeds `dest.maximum_length`.
pub fn rtl_append_string_to_string(dest: &mut AnsiString, source: &AnsiString) -> RtlResult<()> {
    if source.length == 0 {
        return Ok(());
    }
    append_ansi(dest, source.bytes())
}

/// Appends a C wide string to `dest`. `None` does nothing. A NUL is written
/// when it fits, even if the input is empty.
///
/// # Errors
/// `BufferTooSmall` if the result exceeds `dest.maximum_length`. `dest` is
/// unchanged in that case.
pub fn rtl_append_unicode_to_string(
    dest: &mut UnicodeString,
    source: Option<&[u16]>,
) -> RtlResult<()> {
    match source {
        None => Ok(()),
        Some(text) => append_units(dest, c_len(text)),
    }
}

/// Appends the units of `source` to `dest`. An empty source does nothing. A
/// NUL is written when it fits.
///
/// # Errors
/// `BufferTooSmall` if the result exceeds `dest.maximum_length`.
pub fn rtl_append_unicode_string_to_string(
    dest: &mut UnicodeString,
    source: &UnicodeString,
) -> RtlResult<()> {
    if source.length == 0 {
        return Ok(());
    }
    append_units(dest, source.units())
}

/// Finds a character from `search` in `main`. `flags` selects the mode: 0
/// finds the first unit in `search`, 1 the last, 2 the first unit not in
/// `search`, and 3 the last unit not in `search`. Returns the byte offset of
/// the match, as C returns it in `pos`. For forward searches the offset is
/// past the matched unit, as in C.
///
/// # Errors
/// `NotFound` if there is no match, if `flags` is not 0 to 3, or if either
/// string has no buffer.
pub fn rtl_find_char_in_unicode_string(
    flags: i32,
    main: &UnicodeString,
    search: &UnicodeString,
) -> RtlResult<usize> {
    let text = main.units();
    let set = search.units();
    let found = match flags {
        0 => text
            .iter()
            .position(|unit| set.contains(unit))
            .map(|i| (i + 1) * 2),
        1 => text
            .iter()
            .rposition(|unit| set.contains(unit))
            .map(|i| i * 2),
        2 => text
            .iter()
            .position(|unit| !set.contains(unit))
            .map(|i| (i + 1) * 2),
        3 => text
            .iter()
            .rposition(|unit| !set.contains(unit))
            .map(|i| i * 2),
        _ => None,
    };
    found.ok_or(RtlStrError::NotFound)
}

/// Guesses whether `buf` holds Unicode text, as C `RtlIsTextUnicode` does.
///
/// Units are read as little-endian `u16`. At most 256 units are sampled. If
/// `flags` is `Some`, it selects the tests to run on input and receives the
/// result flags on output, with `IS_TEXT_UNICODE_*` bits. Otherwise every
/// test runs.
pub fn rtl_is_text_unicode(buf: &[u8], flags: Option<&mut i32>) -> bool {
    let Some(first) = buf.first_chunk::<2>().copied().map(u16::from_le_bytes) else {
        if let Some(pf) = flags {
            *pf = 0;
        }
        return false;
    };
    let requested = flags.as_deref().map_or(u32::MAX, |pf| pf.cast_unsigned());
    let mut out: u32 = 0;
    if !buf.len().is_multiple_of(2) {
        out |= IS_TEXT_UNICODE_ODD_LENGTH;
    }
    let byte_len = if buf.last() == Some(&0) {
        buf.len() - 1
    } else {
        buf.len()
    };
    let units: Vec<u16> = clamp_slice(buf, byte_len)
        .as_chunks::<2>()
        .0
        .iter()
        .take(IS_TEXT_UNICODE_SAMPLE_UNITS)
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();

    if first == 0xFEFF {
        out |= IS_TEXT_UNICODE_SIGNATURE;
    }
    if first == 0xFFFE {
        out |= IS_TEXT_UNICODE_REVERSE_SIGNATURE;
    }
    if (requested & IS_TEXT_UNICODE_STATISTICS) != 0
        && units.iter().filter(|&&u| u <= 255).count() > units.len() / 2
    {
        out |= IS_TEXT_UNICODE_STATISTICS;
    }
    if (requested & IS_TEXT_UNICODE_NULL_BYTES) != 0
        && units.iter().any(|&u| (u & 0xff) == 0 || (u >> 8) == 0)
    {
        out |= IS_TEXT_UNICODE_NULL_BYTES;
    }
    if (requested & IS_TEXT_UNICODE_CONTROLS) != 0
        && units.iter().any(|u| CONTROL_UNITS.contains(u))
    {
        out |= IS_TEXT_UNICODE_CONTROLS;
    }
    if (requested & IS_TEXT_UNICODE_REVERSE_CONTROLS) != 0
        && units.iter().any(|u| REVERSE_CONTROL_UNITS.contains(u))
    {
        out |= IS_TEXT_UNICODE_REVERSE_CONTROLS;
    }

    out &= requested;
    if let Some(pf) = flags {
        *pf = out.cast_signed();
    }
    if (out & (IS_TEXT_UNICODE_REVERSE_MASK | IS_TEXT_UNICODE_NOT_UNICODE_MASK)) != 0 {
        return false;
    }
    if (out & IS_TEXT_UNICODE_NOT_ASCII_MASK) != 0 {
        return true;
    }
    (out & IS_TEXT_UNICODE_UNICODE_MASK) != 0
}

/// Converts counted UTF-16 units to UTF-8, as `RtlUnicodeToUTF8N` does.
/// Embedded NULs are converted; no terminator is added. `None` requests the
/// output size without writing. A present destination is filled with the
/// longest complete UTF-8 prefix that fits.
///
/// Unpaired surrogates become U+FFFD and return `SomeNotMapped`. A short
/// destination returns `BufferTooSmall`, which takes precedence if the input
/// also contains an unpaired surrogate.
pub fn rtl_unicode_to_utf8_n(
    source: &[u16],
    mut destination: Option<&mut [u8]>,
) -> RtlUtf8Conversion {
    let mut bytes_out = 0usize;
    let mut status = RtlUtf8Status::Success;
    for decoded in std::char::decode_utf16(source.iter().copied()) {
        let character = match decoded {
            Ok(character) => character,
            Err(_) => {
                status = RtlUtf8Status::SomeNotMapped;
                '\u{FFFD}'
            }
        };
        let mut encoded = [0_u8; 4];
        let utf8 = character.encode_utf8(&mut encoded).as_bytes();
        if let Some(output) = destination.as_deref_mut() {
            let available = output.len() - bytes_out;
            if utf8.len() > available {
                status = RtlUtf8Status::BufferTooSmall;
                break;
            }
            let end = bytes_out + utf8.len();
            output[bytes_out..end].copy_from_slice(utf8);
        }
        bytes_out += utf8.len();
    }

    RtlUtf8Conversion { bytes_out, status }
}

/// Converts counted UTF-8 bytes to UTF-16 units, as `RtlUTF8ToUnicodeN` does.
/// Embedded NULs are converted; no terminator is added. `None` requests the
/// output size without writing. Destination capacity is counted in UTF-16
/// units, matching the whole-unit capacity of the C routine.
///
/// Malformed UTF-8 becomes U+FFFD and returns `SomeNotMapped`. If the output
/// fills first, `BufferTooSmall` takes precedence. If only one UTF-16 unit
/// remains for a supplementary character, its high surrogate is written.
pub fn rtl_utf8_to_unicode_n(
    source: &[u8],
    mut destination: Option<&mut [u16]>,
) -> RtlUtf8Conversion {
    let mut source_offset = 0usize;
    let mut units_out = 0usize;
    let mut status = RtlUtf8Status::Success;

    while source_offset < source.len() {
        if destination
            .as_deref()
            .is_some_and(|output| units_out == output.len())
        {
            status = RtlUtf8Status::BufferTooSmall;
            break;
        }

        let decoded = decode_utf8_character(&source[source_offset..]);
        source_offset += decoded.bytes_consumed;
        if !decoded.mapped {
            status = RtlUtf8Status::SomeNotMapped;
        }

        let mut encoded = [0_u16; 2];
        let utf16 = decoded.character.encode_utf16(&mut encoded);
        if let Some(output) = destination.as_deref_mut() {
            let available = output.len() - units_out;
            if utf16.len() > available {
                if available == 1 && utf16.len() == 2 {
                    // Wine writes the high surrogate even when the low one does not fit.
                    output[units_out] = utf16[0];
                    units_out += 1;
                }
                status = RtlUtf8Status::BufferTooSmall;
                break;
            }
            let end = units_out + utf16.len();
            output[units_out..end].copy_from_slice(utf16);
        }
        units_out += utf16.len();
    }

    RtlUtf8Conversion {
        bytes_out: units_out * 2,
        status,
    }
}

/// Parses a C string as an integer, as `RtlCharToInteger` does. Parsing
/// stops at the first NUL. Bytes of 0x80 and above count as leading
/// whitespace. The base is `0` for auto-detect, or 2, 8, 10 or 16.
///
/// # Errors
/// `InvalidParameter` if `base` is not one of the accepted values.
pub fn rtl_char_to_integer(input: &[u8], base: u32) -> RtlResult<u32> {
    let units: Vec<u16> = c_len(input).iter().copied().map(u16::from).collect();
    parse_integer(&units, base, |u| !(0x21..0x80).contains(&u))
}

/// Parses a counted UTF-16 string as an integer, as
/// `RtlUnicodeStringToInteger` does. Leading units up to and including space
/// are skipped. Parsing does not stop at NUL.
///
/// # Errors
/// `InvalidParameter` if `base` is not one of the accepted values.
pub fn rtl_unicode_string_to_integer(source: &UnicodeString, base: u32) -> RtlResult<u32> {
    parse_integer(source.units(), base, |u| u <= 0x20)
}

/// Writes `value` in `base` as ASCII digits into `dst`, as
/// `RtlIntegerToChar` does. Digits are uppercase. If there is room for more
/// than the digits, a NUL is written after them.
///
/// # Errors
/// - `InvalidParameter` if `base` is not one of the accepted values.
/// - `BufferOverflow` if the digits do not fit in `length`.
/// - `AccessViolation` if `dst` is `None`.
pub fn rtl_integer_to_char(
    value: u32,
    base: u32,
    length: usize,
    dst: Option<&mut [u8]>,
) -> RtlResult<()> {
    let radix = radix_of(base)?;
    let digits: Vec<u8> = digit_chars(value, radix)
        .into_iter()
        .map(ascii_byte)
        .collect();
    if digits.len() > length {
        return Err(RtlStrError::BufferOverflow);
    }
    let out = dst.ok_or(RtlStrError::AccessViolation)?;
    let mut tail = digits;
    if tail.len() < length {
        tail.push(0);
    }
    write_at(Some(out), 0, tail.as_slice())
}

/// Writes `value` in `base` as uppercase units into `dst`, as
/// `RtlIntegerToUnicodeString` does. A NUL is written after the digits when
/// there is room for it. `Length` is set before the overflow check, as in C.
///
/// # Errors
/// - `InvalidParameter` if `base` is not one of the accepted values. `dst` is
///   unchanged.
/// - `BufferOverflow` if `Length` would be at least `MaximumLength`. `Length`
///   is still updated, and the buffer is unchanged.
pub fn rtl_integer_to_unicode_string(
    value: u32,
    base: u32,
    dst: &mut UnicodeString,
) -> RtlResult<()> {
    let radix = radix_of(base)?;
    let digits: Vec<u16> = digit_chars(value, radix)
        .into_iter()
        .map(|c| u16::from(ascii_byte(c)))
        .collect();
    dst.length = unit_bytes(digits.len())?;
    if dst.length >= dst.maximum_length {
        return Err(RtlStrError::BufferOverflow);
    }
    write_at(dst.buffer.as_deref_mut(), 0, digits.as_slice())?;
    write_at(dst.buffer.as_deref_mut(), digits.len(), &[0u16])
}

/// Parses a GUID of the form `{01020304-0506-0708-090A-0B0C0D0E0F0A}`. Text
/// after the closing brace is ignored. Hex digits may be either case.
///
/// # Errors
/// `InvalidParameter` if the braces or hyphens are misplaced, or a digit is
/// not hex.
pub fn rtl_guid_from_string(source: &UnicodeString) -> RtlResult<Guid> {
    let text = source.units();
    let shape_ok = unit_char(text, 0) == '{'
        && unit_char(text, 37) == '}'
        && [9, 14, 19, 24].iter().all(|&at| unit_char(text, at) == '-');
    if !shape_ok {
        return Err(RtlStrError::InvalidParameter);
    }
    const HEX_STARTS: [usize; 16] = [1, 3, 5, 7, 10, 12, 15, 17, 20, 22, 25, 27, 29, 31, 33, 35];
    let mut bytes = [0u8; 16];
    for (slot, &at) in bytes.iter_mut().zip(HEX_STARTS.iter()) {
        *slot = hex_byte(text, at)?;
    }
    let [b0, b1, b2, b3, b4, b5, b6, b7, b8, b9, b10, b11, b12, b13, b14, b15] = bytes;
    Ok(Guid {
        data1: u32::from_be_bytes([b0, b1, b2, b3]),
        data2: u16::from_be_bytes([b4, b5]),
        data3: u16::from_be_bytes([b6, b7]),
        data4: [b8, b9, b10, b11, b12, b13, b14, b15],
    })
}

/// Formats `guid` as `{01020304-0506-0708-090A-0B0C0D0E0F0A}` in uppercase,
/// as `RtlStringFromGUID` does. Returns a string with `Length` 76,
/// `MaximumLength` 78 and a NUL after the 38 characters.
pub fn rtl_string_from_guid(guid: &Guid) -> UnicodeString {
    let [d0, d1, d2, d3, d4, d5, d6, d7] = guid.data4;
    let text = format!(
        "{{{:08X}-{:04X}-{:04X}-{d0:02X}{d1:02X}-{d2:02X}{d3:02X}{d4:02X}{d5:02X}{d6:02X}{d7:02X}}}",
        guid.data1, guid.data2, guid.data3
    );
    let mut buffer: Vec<u16> = text.encode_utf16().collect();
    buffer.push(0);
    UnicodeString {
        length: GUID_STRING_LENGTH,
        maximum_length: GUID_STRING_LENGTH + 2,
        buffer: Some(buffer),
    }
}

/// Parses one IPv4 field at `pos`, as `parse_ipv4_component` does. A leading
/// `.` is consumed and fails. `0x` and a leading zero choose hex and octal
/// unless `strict`. Returns `None` on failure, leaving `pos` where C would.
fn parse_ipv4_component(text: &[u16], pos: &mut usize, strict: bool) -> Option<u32> {
    if unit_char(text, *pos) == '.' {
        *pos += 1;
        return None;
    }
    let mut base: u32 = 10;
    if unit_char(text, *pos) == '0' {
        match unit_char(text, *pos + 1) {
            'x' | 'X' => {
                *pos += 2;
                if strict {
                    return None;
                }
                base = 16;
            }
            '0'..='9' => {
                *pos += 1;
                if strict {
                    return None;
                }
                base = 8;
            }
            _ => {}
        }
    }
    let mut cur: u32 = 0;
    let mut prev: u32 = 0;
    let mut success = false;
    while let Some(d) = digit_value(unit_char(text, *pos)).filter(|&d| d < base) {
        cur = cur.wrapping_mul(base).wrapping_add(d);
        success = true;
        if cur < prev {
            return None;
        }
        prev = cur;
        *pos += 1;
    }
    success.then_some(cur)
}

/// A parsed IPv4 address with its optional port and terminator position.
struct Ipv4Parse {
    addr: Ipv4Addr,
    /// Host-order port, or 0 when there is none.
    port: u16,
    /// Position where the address ends, before any port.
    terminator: usize,
}

const IPV4_ANSI_WCHAR_BUFFER_UNITS: usize = 32;

/// Wine's ANSI wrappers stage input in a 32-unit wide buffer. IPv4 syntax is
/// ASCII, so direct byte widening preserves the grammar without code-page tables.
fn ipv4_ansi_input(input: &[u8]) -> Vec<u16> {
    input
        .iter()
        .take_while(|&&byte| byte != 0)
        .take(IPV4_ANSI_WCHAR_BUFFER_UNITS - 1)
        .map(|&byte| u16::from(byte))
        .collect()
}

/// Parses an IPv4 address with an optional port, as C
/// `ipv4_string_to_address` does. `ex` requires the whole input to be
/// consumed.
fn ipv4_parse(input: &[u16], strict: bool, ex: bool) -> Result<Ipv4Parse, AddressParseError> {
    let text = c_len(input);
    let mut pos = 0usize;
    let mut fields: Vec<u32> = Vec::new();
    loop {
        let component = parse_ipv4_component(text, &mut pos, strict).ok_or_else(|| fail(pos))?;
        fields.push(component);
        if unit_char(text, pos) != '.' {
            break;
        }
        if fields.len() == 4 {
            return Err(fail(pos));
        }
        pos += 1;
    }
    if strict && fields.len() < 4 {
        return Err(fail(pos));
    }
    let addr = match *fields.as_slice() {
        [a, b, c, d] => Ipv4Addr::new(
            octet(a, pos)?,
            octet(b, pos)?,
            octet(c, pos)?,
            octet(d, pos)?,
        ),
        [a, b, c] => {
            let [hi, lo] = u16::try_from(c).map_err(|_| fail(pos))?.to_be_bytes();
            Ipv4Addr::new(octet(a, pos)?, octet(b, pos)?, hi, lo)
        }
        [a, b] => {
            if b > 0xFF_FFFF {
                return Err(fail(pos));
            }
            let [_, hi, mid, lo] = b.to_be_bytes();
            Ipv4Addr::new(octet(a, pos)?, hi, mid, lo)
        }
        [a] => Ipv4Addr::from(a.to_be_bytes()),
        _ => return Err(fail(pos)),
    };
    let terminator = pos;
    let mut port = 0u16;
    if unit_char(text, pos) == ':' {
        pos += 1;
        let port_value = parse_ipv4_component(text, &mut pos, false).ok_or_else(|| fail(pos))?;
        if !(1..=0xFFFF).contains(&port_value) || !at_end(text, pos) {
            return Err(fail(pos));
        }
        port = u16::try_from(port_value).map_err(|_| fail(pos))?;
    }
    if ex && !at_end(text, pos) {
        return Err(fail(pos));
    }
    Ok(Ipv4Parse {
        addr,
        port,
        terminator,
    })
}

/// Parses an IPv4 address with an optional `:port`, as
/// `RtlIpv4StringToAddressExW` does. The whole input must be consumed.
/// Returns the port in host order, or 0 when there is none.
///
/// # Errors
/// [`AddressParseError`] at the unit where parsing failed.
pub fn rtl_ipv4_string_to_address_ex(
    input: &[u16],
    strict: bool,
) -> Result<(Ipv4Addr, u16), AddressParseError> {
    let parsed = ipv4_parse(input, strict, true)?;
    Ok((parsed.addr, parsed.port))
}

/// Parses an IPv4 address, as `RtlIpv4StringToAddressW` does. Trailing text
/// after the address is allowed. The returned position is where the address
/// ends. A `:port` is still validated, but it is not consumed.
///
/// # Errors
/// [`AddressParseError`] at the unit where parsing failed.
pub fn rtl_ipv4_string_to_address(
    input: &[u16],
    strict: bool,
) -> Result<(Ipv4Addr, usize), AddressParseError> {
    let parsed = ipv4_parse(input, strict, false)?;
    Ok((parsed.addr, parsed.terminator))
}

/// Parses an IPv4 address from an ANSI byte string, as
/// `RtlIpv4StringToAddressA` does. Returns the address terminator's byte offset;
/// trailing text is allowed, and a `:port` is validated but not consumed.
/// The parser recognizes ASCII IPv4 syntax without process-code-page conversion.
/// Wine's 32-unit staging buffer limits the parsed prefix to 31 bytes.
///
/// # Errors
/// [`AddressParseError`] at the byte where parsing failed.
pub fn rtl_ipv4_string_to_address_a(
    input: &[u8],
    strict: bool,
) -> Result<(Ipv4Addr, usize), AddressParseError> {
    let units = ipv4_ansi_input(input);
    let parsed = ipv4_parse(&units, strict, false)?;
    Ok((parsed.addr, parsed.terminator))
}

/// Parses an ANSI IPv4 address with an optional `:port`, as
/// `RtlIpv4StringToAddressExA` does. The entire input must be consumed. The
/// returned port is host order, matching the wide Rust API.
///
/// ASCII syntax is widened directly without process-code-page conversion, and
/// the 32-unit staging buffer limits the parsed prefix to 31 bytes.
///
/// # Errors
/// [`AddressParseError`] at the byte where parsing failed.
pub fn rtl_ipv4_string_to_address_ex_a(
    input: &[u8],
    strict: bool,
) -> Result<(Ipv4Addr, u16), AddressParseError> {
    let units = ipv4_ansi_input(input);
    let parsed = ipv4_parse(&units, strict, true)?;
    Ok((parsed.addr, parsed.port))
}

fn format_ipv4_address(addr: Ipv4Addr, port_host_order: u16) -> String {
    if port_host_order == 0 {
        addr.to_string()
    } else {
        format!("{addr}:{port_host_order}")
    }
}

/// Formats an IPv4 address and optional port as UTF-16 into `dst`, as
/// `RtlIpv4AddressToStringExW` does. `port` is host order. A port of 0 is
/// omitted. `dst` needs room for the text and a NUL.
///
/// # Errors
/// `InvalidParameter` if `dst` is too short.
pub fn rtl_ipv4_address_to_string_ex(addr: Ipv4Addr, port: u16, dst: &mut [u16]) -> RtlResult<()> {
    let text = format_ipv4_address(addr, port);
    write_ascii(&text, dst)
}

/// Formats an IPv4 address and optional host-order port as ASCII into `dst`.
/// A port of 0 is omitted. `buffer_size` is the caller's byte capacity and is
/// updated to the required size, including the terminating NUL, on both success
/// and failure.
///
/// # Errors
/// Returns `InvalidParameter` if `buffer_size` or the actual `dst` slice is too
/// small. On failure, `dst` is unchanged and `buffer_size` reports the required
/// byte count.
pub fn rtl_ipv4_address_to_string_ex_a(
    addr: Ipv4Addr,
    port_host_order: u16,
    dst: &mut [u8],
    buffer_size: &mut usize,
) -> RtlResult<()> {
    write_ascii_with_size(
        &format_ipv4_address(addr, port_host_order),
        dst,
        buffer_size,
    )
}

/// Formats an IPv4 address as ASCII and returns the NUL terminator's byte
/// offset in `dst`, corresponding to the pointer returned by
/// `RtlIpv4AddressToStringA`.
///
/// # Errors
/// Returns `InvalidParameter` if `dst` cannot hold the address and NUL. The C
/// function returns a pointer for this case; the safe API reports an error.
pub fn rtl_ipv4_address_to_string_a(addr: Ipv4Addr, dst: &mut [u8]) -> RtlResult<usize> {
    let mut buffer_size = 16;
    rtl_ipv4_address_to_string_ex_a(addr, 0, dst, &mut buffer_size)?;
    Ok(buffer_size - 1)
}

/// Formats an IPv4 address as NUL-terminated UTF-16 and returns the NUL
/// terminator's UTF-16 code-unit offset in `dst`, corresponding to the pointer
/// returned by `RtlIpv4AddressToStringW`.
///
/// # Errors
/// Returns `InvalidParameter` if `dst` cannot hold the address and NUL. The C
/// function returns a pointer for this case; the safe API reports an error.
pub fn rtl_ipv4_address_to_string_w(addr: Ipv4Addr, dst: &mut [u16]) -> RtlResult<usize> {
    let text = format_ipv4_address(addr, 0);
    write_ascii(&text, dst)?;
    Ok(text.len())
}

/// Parses one IPv6 component as Wine's helper does. The first unit must be
/// ASCII hexadecimal; `wcstoul` handles the remaining digits and radix prefix.
/// The value is clamped to `0x7FFFFFFF`, as the C code does.
fn parse_ipv6_component(text: &[u16], pos: &mut usize, base: i32) -> Option<u32> {
    if !unit_char(text, *pos).is_ascii_hexdigit() {
        return None;
    }
    let start = *pos;
    let remaining = text.get(start..)?;
    let (value, mut consumed) = wcstoul(remaining, base);
    if consumed == 0 {
        if unit_char(text, start) != '0' {
            return None;
        }
        // Wine advances past a leading zero when `wcstoul` rejects an empty `0x` prefix.
        consumed = 1;
    }
    *pos = start.checked_add(consumed)?;
    Some(value.min(0x7FFF_FFFF))
}

/// A parsed IPv6 address with its scope, port and terminator position.
struct Ipv6Parse {
    addr: Ipv6Addr,
    /// Zone index, or 0 when there is none.
    scope: u32,
    /// Host-order port, or 0 when there is none.
    port: u16,
    /// Position where the address ends.
    terminator: usize,
}

const IPV6_ANSI_WCHAR_BUFFER_UNITS: usize = 128;

/// Wine's IPv6 ANSI wrappers stage input in a 128-unit wide buffer. IPv6 syntax
/// is ASCII, so direct byte widening preserves the grammar without code pages.
fn ipv6_ansi_input(input: &[u8]) -> Vec<u16> {
    input
        .iter()
        .take_while(|&&byte| byte != 0)
        .take(IPV6_ANSI_WCHAR_BUFFER_UNITS - 1)
        .map(|&byte| u16::from(byte))
        .collect()
}

/// Parses an IPv6 address, as C `ipv6_string_to_address` does. `ex` allows
/// brackets, a `%scope` and a `:port`, and requires the whole input to be
/// consumed.
fn ipv6_parse(input: &[u16], ex: bool) -> Result<Ipv6Parse, AddressParseError> {
    let text = c_len(input);
    let mut bytes = [0u8; 16];
    let mut pos = 0usize;
    let mut n_bytes: usize = 0;
    let mut n_ipv4: usize = 0;
    let mut gap: Option<usize> = None;
    let mut has_0x = false;
    let mut too_big = false;
    let mut expecting_port = false;
    let mut reached_fill = false;
    let mut zero_x_end: usize = 0;

    if unit_char(text, pos) == '[' {
        if !ex {
            return Err(fail(pos));
        }
        expecting_port = true;
        pos += 1;
    }
    if unit_char(text, pos) == ':' {
        if unit_char(text, pos + 1) != ':' {
            return Err(fail(pos));
        }
        pos += 1;
    }

    loop {
        let mut prev = pos;
        if n_ipv4 == 0 && unit_char(text, pos) == ':' {
            if gap.is_some() {
                return Err(fail(pos));
            }
            pos += 1;
            prev = pos;
            gap = Some(n_bytes);
            if n_bytes == 14 || parse_ipv6_component(text, &mut pos, 16).is_none() {
                break;
            }
            pos = prev;
        }

        let ipv4_limit = if gap.is_some() { 10 } else { 12 };
        if n_ipv4 == 0 && n_bytes <= ipv4_limit {
            let mut lookahead = pos;
            if parse_ipv6_component(text, &mut lookahead, 10).is_some()
                && unit_char(text, lookahead) == '.'
            {
                n_ipv4 = 1;
            }
            pos = prev;
        }

        if n_ipv4 > 0 {
            let octet_value = parse_ipv6_component(text, &mut pos, 10).ok_or_else(|| fail(pos))?;
            if pos.saturating_sub(prev) > 3 || octet_value > 255 {
                too_big = true;
            } else {
                if unit_char(text, pos) != '.' && (n_ipv4 < 4 || (n_bytes < 15 && gap.is_none())) {
                    return Err(fail(pos));
                }
                let byte = u8::try_from(octet_value).map_err(|_| fail(pos))?;
                put_bytes(&mut bytes, n_bytes, &[byte]).ok_or_else(|| fail(pos))?;
                n_bytes += 1;
            }
            if n_ipv4 == 4 || unit_char(text, pos) != '.' {
                break;
            }
            n_ipv4 += 1;
        } else {
            let word = parse_ipv6_component(text, &mut pos, 16).ok_or_else(|| fail(pos))?;
            if unit_char(text, prev) == '0' && matches!(unit_char(text, prev + 1), 'x' | 'X') {
                // Windows accepts a final field such as `0x12345` that is longer
                // than four digits. The terminator is the `x`.
                zero_x_end = prev + 1;
                if n_bytes < 14 && gap.is_none() {
                    return Err(fail(zero_x_end));
                }
                put_bytes(&mut bytes, n_bytes, &be_low_word(word)).ok_or_else(|| fail(pos))?;
                n_bytes += 2;
                has_0x = true;
                reached_fill = true;
                break;
            }
            if unit_char(text, pos) != ':' && n_bytes < 14 && gap.is_none() {
                return Err(fail(pos));
            }
            if pos.saturating_sub(prev) > 4 {
                too_big = true;
            } else {
                put_bytes(&mut bytes, n_bytes, &be_low_word(word)).ok_or_else(|| fail(pos))?;
            }
            n_bytes += 2;
            if unit_char(text, pos) != ':' || (gap.is_some() && unit_char(text, pos + 1) == ':') {
                break;
            }
        }

        let full = if gap.is_some() { 14 } else { 16 };
        if n_bytes == full {
            break;
        }
        if too_big {
            return Err(fail(pos));
        }
        pos += 1;
    }

    if !reached_fill && too_big {
        return Err(fail(pos));
    }
    let terminator = if reached_fill { zero_x_end } else { pos };
    if let Some(gap_at) = gap {
        fill_gap(&mut bytes, gap_at, n_bytes).ok_or_else(|| fail(pos))?;
    } else if n_bytes < 16 {
        return Err(fail(pos));
    }

    let mut scope = 0u32;
    let mut port = 0u16;
    if ex {
        if has_0x {
            return Err(fail(pos));
        }
        if unit_char(text, pos) == '%' {
            pos += 1;
            scope = parse_ipv4_component(text, &mut pos, true).ok_or_else(|| fail(pos))?;
        }
        if expecting_port {
            if unit_char(text, pos) != ']' {
                return Err(fail(pos));
            }
            pos += 1;
            if unit_char(text, pos) == ':' {
                pos += 1;
                let port_value =
                    parse_ipv4_component(text, &mut pos, false).ok_or_else(|| fail(pos))?;
                if !(1..=0xFFFF).contains(&port_value) || !at_end(text, pos) {
                    return Err(fail(pos));
                }
                port = u16::try_from(port_value).map_err(|_| fail(pos))?;
            }
        }
    }
    if ex && !at_end(text, pos) {
        return Err(fail(pos));
    }
    Ok(Ipv6Parse {
        addr: Ipv6Addr::from(bytes),
        scope,
        port,
        terminator,
    })
}

/// Parses an IPv6 address with optional `[ ]`, `%scope` and `:port`, as
/// `RtlIpv6StringToAddressExW` does. The whole input must be consumed. The
/// port is host order, or 0 when there is none.
///
/// # Errors
/// [`AddressParseError`] at the unit where parsing failed.
pub fn rtl_ipv6_string_to_address_ex(
    input: &[u16],
) -> Result<(Ipv6Addr, u32, u16), AddressParseError> {
    let parsed = ipv6_parse(input, true)?;
    Ok((parsed.addr, parsed.scope, parsed.port))
}

/// Parses an IPv6 address, as `RtlIpv6StringToAddressW` does. Brackets, a
/// scope and a port are not allowed. Returns the position where the address
/// ends.
///
/// # Errors
/// [`AddressParseError`] at the unit where parsing failed.
pub fn rtl_ipv6_string_to_address(input: &[u16]) -> Result<(Ipv6Addr, usize), AddressParseError> {
    let parsed = ipv6_parse(input, false)?;
    Ok((parsed.addr, parsed.terminator))
}

/// Parses an IPv6 address from an ANSI byte string, as
/// `RtlIpv6StringToAddressA` does. Brackets, a scope and a port are not allowed;
/// trailing text is allowed. Returns the address terminator's byte offset.
/// ASCII syntax is widened directly without process-code-page conversion, and
/// Wine's 128-unit staging buffer limits the parsed prefix to 127 bytes.
///
/// # Errors
/// [`AddressParseError`] at the byte where parsing failed.
pub fn rtl_ipv6_string_to_address_a(input: &[u8]) -> Result<(Ipv6Addr, usize), AddressParseError> {
    let units = ipv6_ansi_input(input);
    let parsed = ipv6_parse(&units, false)?;
    Ok((parsed.addr, parsed.terminator))
}

/// Parses an IPv6 address from an ANSI byte string, as
/// `RtlIpv6StringToAddressExA` does. Brackets, a `%scope` and a `:port` are
/// supported, and the entire input must be consumed. The port is host order.
///
/// ASCII syntax is widened directly without process-code-page conversion, and
/// Wine's 128-unit staging buffer limits the parsed prefix to 127 bytes.
///
/// # Errors
/// [`AddressParseError`] at the byte where parsing failed.
pub fn rtl_ipv6_string_to_address_ex_a(
    input: &[u8],
) -> Result<(Ipv6Addr, u32, u16), AddressParseError> {
    let units = ipv6_ansi_input(input);
    let parsed = ipv6_parse(&units, true)?;
    Ok((parsed.addr, parsed.scope, parsed.port))
}

/// Returns whether the words are an IPv4-mapped or IPv4-compatible address,
/// as C `is_ipv4_in_ipv6` decides. Words are in host order.
fn is_ipv4_in_ipv6(seg: [u16; 8]) -> bool {
    if seg[5] == 0x5efe && (seg[4] & !0x0200) == 0 {
        return true;
    }
    if seg[..4].iter().any(|&w| w != 0) {
        return false;
    }
    if seg[4] != 0 && seg[4] != 0xffff {
        return false;
    }
    if seg[4] == 0 && seg[5] != 0 && seg[5] != 0xffff {
        return false;
    }
    if seg[4] == 0xffff && seg[5] != 0 {
        return false;
    }
    seg[6] != 0
}

const IPV6_ADDRESS_STRING_CAPACITY: usize = 46;

/// Formats an IPv6 address in the compressed form that C
/// `RtlIpv6AddressToStringExA` uses. The longest run of zero words becomes
/// `::`, and the last 32 bits are shown as dotted IPv4 when the address is
/// IPv4-embedded. Brackets, `%scope` and `]:port` are added when given.
fn format_ipv6(addr: &Ipv6Addr, scope: u32, port: u16) -> String {
    let words = addr.segments();
    let octets = addr.octets();
    let ipv6_end = if is_ipv4_in_ipv6(words) { 6 } else { 8 };

    let mut gap: Option<usize> = None;
    let mut gap_len = 1usize;
    let mut scan = 0usize;
    while scan < ipv6_end {
        let start = scan;
        while scan < ipv6_end && words[scan] == 0 {
            scan += 1;
        }
        let len = scan - start;
        if len > gap_len {
            gap = Some(start);
            gap_len = len;
        }
        scan += 1;
    }

    let mut out = String::new();
    if port != 0 {
        out.push('[');
    }
    let mut idx = 0usize;
    while idx < ipv6_end {
        if gap == Some(idx) {
            out.push(':');
            idx += gap_len;
            if idx == ipv6_end {
                out.push(':');
            }
            continue;
        }
        if idx > 0 {
            out.push(':');
        }
        out.push_str(&format!("{:x}", words[idx]));
        idx += 1;
    }

    if ipv6_end == 6 {
        if !out.ends_with(':') {
            out.push(':');
        }
        out.push_str(&Ipv4Addr::new(octets[12], octets[13], octets[14], octets[15]).to_string());
    }
    if scope != 0 {
        out.push_str(&format!("%{scope}"));
    }
    if port != 0 {
        out.push_str(&format!("]:{port}"));
    }
    out
}

/// Formats an IPv6 address, scope and port as UTF-16 into `dst`, as
/// `RtlIpv6AddressToStringExA` does, in its wide form. `port` is host order.
/// A port of 0 is omitted. `dst` needs room for the text and a NUL.
///
/// # Errors
/// `InvalidParameter` if `dst` is too short.
pub fn rtl_ipv6_address_to_string_ex(
    addr: &Ipv6Addr,
    scope: u32,
    port: u16,
    dst: &mut [u16],
) -> RtlResult<()> {
    write_ascii(&format_ipv6(addr, scope, port), dst)
}

/// Formats an IPv6 address, scope and optional host-order port as ASCII into
/// `dst`. A port of 0 is omitted; a nonzero port brackets the address. The
/// required byte size, including NUL, is written to `buffer_size` on success
/// and failure.
///
/// # Errors
/// Returns `InvalidParameter` if `buffer_size` or the actual `dst` slice is too
/// small. On failure, `dst` is unchanged and `buffer_size` reports the required
/// byte count.
pub fn rtl_ipv6_address_to_string_ex_a(
    addr: &Ipv6Addr,
    scope: u32,
    port_host_order: u16,
    dst: &mut [u8],
    buffer_size: &mut usize,
) -> RtlResult<()> {
    write_ascii_with_size(&format_ipv6(addr, scope, port_host_order), dst, buffer_size)
}

/// Formats an IPv6 address as NUL-terminated UTF-16 and returns the NUL
/// terminator's code-unit offset in `dst`, corresponding to the pointer returned
/// by `RtlIpv6AddressToStringW`. Like Wine, this also clears `dst[45]`, so the
/// buffer must contain at least 46 units even when the formatted text is shorter.
///
/// # Errors
/// Returns `InvalidParameter` if `dst` has fewer than 46 units. On this error,
/// the destination is unchanged.
pub fn rtl_ipv6_address_to_string_w(addr: &Ipv6Addr, dst: &mut [u16]) -> RtlResult<usize> {
    if dst.len() < IPV6_ADDRESS_STRING_CAPACITY {
        return Err(RtlStrError::InvalidParameter);
    }

    let text = format_ipv6(addr, 0, 0);
    dst[IPV6_ADDRESS_STRING_CAPACITY - 1] = 0;
    write_ascii(&text, dst)?;
    Ok(text.len())
}

/// Formats an IPv6 address as NUL-terminated ASCII and returns the NUL
/// terminator's byte offset in `dst`, corresponding to the pointer returned by
/// `RtlIpv6AddressToStringA`. Like Wine, this also clears `dst[45]`, so the
/// buffer must contain at least 46 bytes even when the formatted text is shorter.
///
/// # Errors
/// Returns `InvalidParameter` if `dst` has fewer than 46 bytes. On this error,
/// the destination is unchanged.
pub fn rtl_ipv6_address_to_string_a(addr: &Ipv6Addr, dst: &mut [u8]) -> RtlResult<usize> {
    if dst.len() < IPV6_ADDRESS_STRING_CAPACITY {
        return Err(RtlStrError::InvalidParameter);
    }

    dst[IPV6_ADDRESS_STRING_CAPACITY - 1] = 0;
    let mut buffer_size = IPV6_ADDRESS_STRING_CAPACITY;
    rtl_ipv6_address_to_string_ex_a(addr, 0, 0, dst, &mut buffer_size)?;
    Ok(buffer_size - 1)
}
