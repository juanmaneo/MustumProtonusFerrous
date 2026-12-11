//! Counted and NUL-terminated string routines from Wine `dlls/ntdll/string.c` and `dlls/ntdll/wcstring.c`.
//!
//! Port notes:
//! - A C string is a byte slice, and a wide string is a UTF-16 slice, ending
//!   at its first NUL unit. A slice with no NUL behaves as if NUL-terminated at
//!   its end. Reads past the end of a slice yield NUL.
//! - Bytes are unsigned. C `char` is signed, so high bytes in the `[` scan
//!   sets of `sscanf` are ordered differently from Wine.
//! - C pointers become slices. A write that would run past the end of a
//!   destination returns [`StringError::OutOfBounds`]. C leaves this undefined.
//! - Functions with an `_s` suffix return [`StringError`] for the C error
//!   codes: `EINVAL` maps to `InvalidParameter`, `ERANGE` to `Range` and
//!   `STRUNCATE` to `Truncated`. Their buffers are optional byte or UTF-16
//!   slices, which model the C NULL checks; the slice length is the C capacity.
//! - A count of [`TRUNCATE`] (`_TRUNCATE`) asks for as much output as fits.
//! - A radix below 2 is rejected with `InvalidParameter`. C divides by zero.
//! - Wide integer parsing uses Wine's fixed whitespace and digit tables, not the host locale.
//! - `%p` and `%P` in `sscanf` are 64-bit, as in the 64-bit build.
//! - `memcpy` cannot overlap in safe Rust, so it takes two slices. `memmove`
//!   takes one buffer and two offsets.
//! - `strupr`, `strlwr`, `wcsupr`, `wcslwr`, and case-insensitive string
//!   comparisons map ASCII letters only. The C `_strupr` computes `'A' + 'a'`
//!   in its loop, which is a typo. The port uses the intended ASCII mapping.
//!
//! # Out of scope
//! - Wide checked case conversion, the stateful `wcstok` routine, and codepage-conversion routines.
//! - `_snprintf`, `_snwprintf` and `printf` formatting. They belong to
//!   `sprintf.c`.
//! - `qsort` and `bsearch`. They take comparison callbacks and are ported with
//!   the callback-driven code.
//! - Codepage and DBCS handling. `toupper` and `tolower` change only ASCII
//!   letters. Non-ASCII low bytes pass through unchanged.
//! - `towlower` and `towupper` need OS case tables.
//! - The `memset_aligned_32` fast path. It is observably equivalent to
//!   `memset`.
//! - The `size` counter of the `sscanf` `[` case. It starts at `UINT_MAX` and
//!   bounds only an internal loop, so a valid format cannot reach it.

use std::fmt;

/// Count value meaning `_TRUNCATE` in the `_s` routines: copy as much as fits.
pub const TRUNCATE: usize = usize::MAX;

const C1_ALPHA: u16 = 0x0100;
const C1_UPPER: u16 = 0x01;
const C1_LOWER: u16 = 0x02;
const C1_DIGIT: u16 = 0x04;
const C1_SPACE: u16 = 0x08;
const C1_PUNCT: u16 = 0x10;
const C1_CNTRL: u16 = 0x20;
const C1_BLANK: u16 = 0x40;
const C1_XDIGIT: u16 = 0x80;

const LONG_MAX: i64 = 0x7fff_ffff;
const LONG_MIN: i64 = -0x8000_0000;
const ULONG_MAX: u64 = 0xffff_ffff;
const WIDE_ZEROES: [u32; 17] = [
    0x0660, 0x06f0, 0x0966, 0x09e6, 0x0a66, 0x0ae6, 0x0b66, 0x0c66, 0x0ce6, 0x0d66, 0x0e50, 0x0ed0,
    0x0f20, 0x1040, 0x17e0, 0x1810, 0xff10,
];

/// Failure of a bounds-checked or `_s` string routine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StringError {
    /// A required buffer is NULL or empty, or a radix is invalid (`EINVAL`).
    InvalidParameter,
    /// The output does not fit in the destination buffer (`ERANGE`).
    Range,
    /// The output was cut short but the destination holds a valid string (`STRUNCATE`).
    Truncated,
    /// A write or read would pass the end of a slice. C leaves this undefined.
    OutOfBounds,
    /// `sscanf` has fewer arguments than conversions.
    MissingArgument,
    /// An `sscanf` argument has a type that does not match its conversion.
    ArgumentMismatch,
    /// A count does not fit in the `i32` result.
    TooLarge,
}

impl fmt::Display for StringError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameter => f.write_str("invalid parameter"),
            Self::Range => f.write_str("destination buffer too small"),
            Self::Truncated => f.write_str("output truncated"),
            Self::OutOfBounds => f.write_str("access past the end of the buffer"),
            Self::MissingArgument => f.write_str("missing conversion argument"),
            Self::ArgumentMismatch => f.write_str("argument type does not match conversion"),
            Self::TooLarge => f.write_str("count does not fit in the result"),
        }
    }
}

impl std::error::Error for StringError {}

/// Character classes for codes 0..128, from the `ctypes` table in Wine's `string.c` tests.
///
/// Codes 128..256 have no classes in that table, so they read as zero.
const CTYPE: [u16; 128] = [
    0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x28, 0x28, 0x28, 0x28, 0x28, 0x20, 0x20,
    0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20,
    0x48, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10,
    0x84, 0x84, 0x84, 0x84, 0x84, 0x84, 0x84, 0x84, 0x84, 0x84, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10,
    0x10, 0x181, 0x181, 0x181, 0x181, 0x181, 0x181, 0x101, 0x101, 0x101, 0x101, 0x101, 0x101,
    0x101, 0x101, 0x101, 0x101, 0x101, 0x101, 0x101, 0x101, 0x101, 0x101, 0x101, 0x101, 0x101,
    0x101, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x182, 0x182, 0x182, 0x182, 0x182, 0x182, 0x102,
    0x102, 0x102, 0x102, 0x102, 0x102, 0x102, 0x102, 0x102, 0x102, 0x102, 0x102, 0x102, 0x102,
    0x102, 0x102, 0x102, 0x102, 0x102, 0x102, 0x10, 0x10, 0x10, 0x10, 0x20,
];

/// Wine's `wctypes` table. UTF-16 values above `0x00ff` have no classes.
const WCTYPES: [u16; 256] = [
    // 0x00
    0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0068, 0x0028, 0x0028,
    0x0028, 0x0028, 0x0020, 0x0020, // 0x10
    0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020,
    0x0020, 0x0020, 0x0020, 0x0020, // 0x20
    0x0048, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010,
    0x0010, 0x0010, 0x0010, 0x0010, // 0x30
    0x0084, 0x0084, 0x0084, 0x0084, 0x0084, 0x0084, 0x0084, 0x0084, 0x0084, 0x0084, 0x0010, 0x0010,
    0x0010, 0x0010, 0x0010, 0x0010, // 0x40
    0x0010, 0x0181, 0x0181, 0x0181, 0x0181, 0x0181, 0x0181, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101,
    0x0101, 0x0101, 0x0101, 0x0101, // 0x50
    0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0010,
    0x0010, 0x0010, 0x0010, 0x0010, // 0x60
    0x0010, 0x0182, 0x0182, 0x0182, 0x0182, 0x0182, 0x0182, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102,
    0x0102, 0x0102, 0x0102, 0x0102, // 0x70
    0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0010,
    0x0010, 0x0010, 0x0010, 0x0020, // 0x80
    0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020,
    0x0020, 0x0020, 0x0020, 0x0020, // 0x90
    0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020, 0x0020,
    0x0020, 0x0020, 0x0020, 0x0020, // 0xa0
    0x0048, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010,
    0x0010, 0x0010, 0x0010, 0x0010, // 0xb0
    0x0010, 0x0010, 0x0014, 0x0014, 0x0010, 0x0010, 0x0010, 0x0010, 0x0010, 0x0014, 0x0010, 0x0010,
    0x0010, 0x0010, 0x0010, 0x0010, // 0xc0
    0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101,
    0x0101, 0x0101, 0x0101, 0x0101, // 0xd0
    0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0101, 0x0010, 0x0101, 0x0101, 0x0101, 0x0101,
    0x0101, 0x0101, 0x0101, 0x0102, // 0xe0
    0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102,
    0x0102, 0x0102, 0x0102, 0x0102, // 0xf0
    0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0102, 0x0010, 0x0102, 0x0102, 0x0102, 0x0102,
    0x0102, 0x0102, 0x0102, 0x0102,
];

trait Unit: Copy + Default + Eq + From<u8> + Into<u32> {
    fn to_i32(self) -> i32;
}

impl Unit for u8 {
    fn to_i32(self) -> i32 {
        i32::from(self)
    }
}

impl Unit for u16 {
    fn to_i32(self) -> i32 {
        i32::from(self)
    }
}

/// Returns the units before the first NUL, or the whole slice if there is none.
fn c_str<T: Unit>(s: &[T]) -> &[T] {
    let end = s
        .iter()
        .position(|unit| *unit == T::default())
        .unwrap_or(s.len());
    s.get(..end).unwrap_or(s)
}

/// Returns the unit at `i`, or NUL past the end of the slice.
fn at<T: Unit>(s: &[T], i: usize) -> T {
    s.get(i).copied().unwrap_or(T::default())
}

/// Returns the low byte of `c`, as the C routines convert their `int` argument.
fn low_byte(c: i32) -> u8 {
    let [low, ..] = c.to_le_bytes();
    low
}

/// Writes `text` and a NUL terminator into `dst`. Nothing is written if it does not fit.
fn write_cstr<T: Unit>(dst: &mut [T], text: &[T]) -> Result<(), StringError> {
    let needed = text.len().checked_add(1).ok_or(StringError::OutOfBounds)?;
    let out = dst.get_mut(..needed).ok_or(StringError::OutOfBounds)?;
    for (slot, unit) in out
        .iter_mut()
        .zip(text.iter().copied().chain([T::default()]))
    {
        *slot = unit;
    }
    Ok(())
}

/// Sets the first unit of a buffer to NUL, as the `_s` routines do on error.
fn clear_first<T: Unit>(out: &mut [T]) {
    if let Some(first) = out.first_mut() {
        *first = T::default();
    }
}

fn class(c: i32) -> u16 {
    match usize::try_from(c) {
        Ok(i) => CTYPE.get(i).copied().unwrap_or(0),
        Err(_) => 0,
    }
}

fn ctype(c: i32, mask: u16) -> i32 {
    i32::from(class(c) & mask)
}

fn is_space(b: u8) -> bool {
    (class(i32::from(b)) & C1_SPACE) != 0
}

fn wide_is_space(unit: u16) -> bool {
    matches!(unit, 0x0009..=0x000d | 0x0020 | 0x00a0)
}

fn digit_value<T: Unit>(unit: T) -> Option<u32> {
    let code: u32 = unit.into();
    match code {
        0x30..=0x39 => Some(code - 0x30),
        0x61..=0x7a => Some(code - 0x61 + 10),
        0x41..=0x5a => Some(code - 0x41 + 10),
        _ => WIDE_ZEROES.iter().find_map(|&zero| {
            let digit = code.checked_sub(zero)?;
            (digit <= 9).then_some(digit)
        }),
    }
}

fn ascii_decimal<T: Unit>(unit: T) -> Option<u32> {
    let code: u32 = unit.into();
    if (0x30..=0x39).contains(&code) {
        Some(code - 0x30)
    } else {
        None
    }
}

/// Keeps the low 32 bits of `v`, as C converts a wide value to `int`.
fn truncate_i32(v: u64) -> i32 {
    let [a, b, c, d, ..] = v.to_le_bytes();
    i32::from_le_bytes([a, b, c, d])
}

/// Keeps the low 16 bits of `v`, as C converts a wide value to `short`.
fn truncate_i16(v: u64) -> i16 {
    let [a, b, ..] = v.to_le_bytes();
    i16::from_le_bytes([a, b])
}

fn convert_until_nul<T: Unit>(s: &mut [T], f: impl Fn(T) -> T) {
    for unit in s.iter_mut().take_while(|unit| **unit != T::default()) {
        *unit = f(*unit);
    }
}

/// Returns the index of the first byte equal to the low byte of `c`.
pub fn memchr(buf: &[u8], c: i32) -> Option<usize> {
    let target = low_byte(c);
    buf.iter().position(|&b| b == target)
}

/// Compares the first `n` bytes of `a` and `b`. Returns -1, 0 or 1.
///
/// # Errors
///
/// Returns [`StringError::OutOfBounds`] if `n` exceeds the length of either slice and the common prefix is equal.
pub fn memcmp(a: &[u8], b: &[u8], n: usize) -> Result<i32, StringError> {
    let scan = n.min(a.len()).min(b.len());
    for (&x, &y) in a.iter().zip(b).take(scan) {
        if x < y {
            return Ok(-1);
        }
        if x > y {
            return Ok(1);
        }
    }
    if scan == n {
        Ok(0)
    } else {
        Err(StringError::OutOfBounds)
    }
}

/// Copies the first `n` bytes of `src` to `dst`.
///
/// # Errors
///
/// Returns [`StringError::OutOfBounds`] if either slice is shorter than `n`.
pub fn memcpy(dst: &mut [u8], src: &[u8], n: usize) -> Result<(), StringError> {
    let from = src.get(..n).ok_or(StringError::OutOfBounds)?;
    let to = dst.get_mut(..n).ok_or(StringError::OutOfBounds)?;
    to.copy_from_slice(from);
    Ok(())
}

/// Copies `count` bytes from `src` to `dst` with overlap checks, as `memmove_s`.
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] if `dst` or `src` is NULL. Returns [`StringError::Range`] if `count` exceeds the length of `dst`. Nothing is written on error.
pub fn memmove_s(
    dst: Option<&mut [u8]>,
    src: Option<&[u8]>,
    count: usize,
) -> Result<(), StringError> {
    if count == 0 {
        return Ok(());
    }
    let Some(out) = dst else {
        return Err(StringError::InvalidParameter);
    };
    let Some(from) = src else {
        return Err(StringError::InvalidParameter);
    };
    if count > out.len() {
        return Err(StringError::Range);
    }
    memcpy(out, from, count)
}

/// Copies `count` bytes from `src` to `dst`, zeroing `dst` on most errors, as `memcpy_s`.
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] if `dst` is NULL, or if `src` is NULL and `dst` is zeroed. Returns [`StringError::Range`] if `count` exceeds the length of `dst`, and zeroes `dst`.
pub fn memcpy_s(
    dst: Option<&mut [u8]>,
    src: Option<&[u8]>,
    count: usize,
) -> Result<(), StringError> {
    if count == 0 {
        return Ok(());
    }
    let Some(out) = dst else {
        return Err(StringError::InvalidParameter);
    };
    let Some(from) = src else {
        out.fill(0);
        return Err(StringError::InvalidParameter);
    };
    if count > out.len() {
        out.fill(0);
        return Err(StringError::Range);
    }
    memcpy(out, from, count)
}

/// Copies `n` bytes within `buf` from offset `src` to offset `dst`. Overlapping ranges are handled.
///
/// # Errors
///
/// Returns [`StringError::OutOfBounds`] if either range extends past the end of `buf`.
pub fn memmove(buf: &mut [u8], dst: usize, src: usize, n: usize) -> Result<(), StringError> {
    let src_end = src.checked_add(n).ok_or(StringError::OutOfBounds)?;
    let dst_end = dst.checked_add(n).ok_or(StringError::OutOfBounds)?;
    if src_end > buf.len() || dst_end > buf.len() {
        return Err(StringError::OutOfBounds);
    }
    buf.copy_within(src..src_end, dst);
    Ok(())
}

/// Sets the first `n` bytes of `dst` to the low byte of `c`.
///
/// # Errors
///
/// Returns [`StringError::OutOfBounds`] if `n` exceeds the length of `dst`.
pub fn memset(dst: &mut [u8], c: i32, n: usize) -> Result<(), StringError> {
    dst.get_mut(..n)
        .ok_or(StringError::OutOfBounds)?
        .fill(low_byte(c));
    Ok(())
}

/// `RtlCopyMemory`: copies `n` bytes from `src` to `dst`.
///
/// # Errors
///
/// Returns [`StringError::OutOfBounds`] if either slice is shorter than `n`.
pub fn rtl_copy_memory(dst: &mut [u8], src: &[u8], n: usize) -> Result<(), StringError> {
    memcpy(dst, src, n)
}

/// `RtlMoveMemory`: moves `n` bytes within `buf` from offset `src` to offset `dst`.
///
/// # Errors
///
/// Returns [`StringError::OutOfBounds`] if either range extends past the end of `buf`.
pub fn rtl_move_memory(
    buf: &mut [u8],
    dst: usize,
    src: usize,
    n: usize,
) -> Result<(), StringError> {
    memmove(buf, dst, src, n)
}

/// `RtlFillMemory`: sets the first `len` bytes of `dst` to `fill`.
///
/// # Errors
///
/// Returns [`StringError::OutOfBounds`] if `len` exceeds the length of `dst`.
pub fn rtl_fill_memory(dst: &mut [u8], len: usize, fill: u8) -> Result<(), StringError> {
    memset(dst, i32::from(fill), len)
}

/// `RtlZeroMemory`: sets the first `len` bytes of `dst` to zero.
///
/// # Errors
///
/// Returns [`StringError::OutOfBounds`] if `len` exceeds the length of `dst`.
pub fn rtl_zero_memory(dst: &mut [u8], len: usize) -> Result<(), StringError> {
    memset(dst, 0, len)
}

/// `RtlCompareMemory`: returns the number of leading bytes of `a` and `b` that match, up to `len`.
///
/// # Errors
///
/// Returns [`StringError::OutOfBounds`] if every compared byte matches but `len` exceeds the length of either slice.
pub fn rtl_compare_memory(a: &[u8], b: &[u8], len: usize) -> Result<usize, StringError> {
    let scan = len.min(a.len()).min(b.len());
    let equal = a
        .iter()
        .zip(b)
        .take(scan)
        .take_while(|&(x, y)| x == y)
        .count();
    if equal < scan || scan == len {
        Ok(equal)
    } else {
        Err(StringError::OutOfBounds)
    }
}

/// `RtlCompareMemoryUlong`: returns the number of matching bytes at the start of `words`, where `len_bytes` is the byte length and `val` is repeated.
///
/// # Errors
///
/// Returns [`StringError::OutOfBounds`] if every compared word matches but `len_bytes` covers more words than `words` holds.
pub fn rtl_compare_memory_ulong(
    words: &[u32],
    len_bytes: usize,
    val: u32,
) -> Result<usize, StringError> {
    let count = len_bytes / 4;
    let scan = count.min(words.len());
    let equal = words.iter().take(scan).take_while(|&&w| w == val).count();
    if equal < scan || scan == count {
        Ok(equal * 4)
    } else {
        Err(StringError::OutOfBounds)
    }
}

/// `RtlFillMemoryUlong`: fills the first `len_bytes / 4` words of `dest` with `val`.
///
/// # Errors
///
/// Returns [`StringError::OutOfBounds`] if `len_bytes / 4` words exceed the length of `dest`.
pub fn rtl_fill_memory_ulong(
    dest: &mut [u32],
    len_bytes: usize,
    val: u32,
) -> Result<(), StringError> {
    let count = len_bytes / 4;
    dest.get_mut(..count)
        .ok_or(StringError::OutOfBounds)?
        .fill(val);
    Ok(())
}

/// Copies up to and including the first byte equal to `c`, or `n` bytes if none, as `_memccpy`.
///
/// Returns the offset one past the copied `c` byte, or `None` if `c` was not found in the first `n` bytes.
///
/// # Errors
///
/// Returns [`StringError::OutOfBounds`] if either slice is shorter than `n`.
pub fn memccpy(dst: &mut [u8], src: &[u8], c: i32, n: usize) -> Result<Option<usize>, StringError> {
    let target = low_byte(c);
    let from = src.get(..n).ok_or(StringError::OutOfBounds)?;
    let to = dst.get_mut(..n).ok_or(StringError::OutOfBounds)?;
    for (i, (slot, &byte)) in to.iter_mut().zip(from).enumerate() {
        *slot = byte;
        if byte == target {
            return Ok(Some(i + 1));
        }
    }
    Ok(None)
}

/// Compares the first `len` bytes of `a` and `b` ignoring ASCII case, as `_memicmp`.
///
/// # Errors
///
/// Returns [`StringError::OutOfBounds`] if every compared byte matches but `len` exceeds the length of either slice.
pub fn memicmp(a: &[u8], b: &[u8], len: usize) -> Result<i32, StringError> {
    let scan = len.min(a.len()).min(b.len());
    for (&x, &y) in a.iter().zip(b).take(scan) {
        let diff = i32::from(x.to_ascii_lowercase()) - i32::from(y.to_ascii_lowercase());
        if diff != 0 {
            return Ok(diff);
        }
    }
    if scan == len {
        Ok(0)
    } else {
        Err(StringError::OutOfBounds)
    }
}

/// Returns the length of the string in `s`, not counting the NUL.
pub fn strlen(s: &[u8]) -> usize {
    c_str(s).len()
}

/// Returns the length of `s` but no more than `len`, as `strnlen`.
pub fn strnlen(s: &[u8], len: usize) -> usize {
    c_str(s).len().min(len)
}

/// Returns the number of UTF-16 code units before the first NUL, as Wine's `wcslen`.
///
/// A slice without NUL ends at its length; an empty slice has length zero.
/// Units are not decoded, so surrogate pairs count as two and unpaired surrogates are accepted.
#[must_use]
pub fn wcslen(s: &[u16]) -> usize {
    c_str(s).len()
}

/// Returns the number of UTF-16 code units before NUL, at most `len`, as Wine's `wcsnlen`.
///
/// Examines at most `min(len, s.len())` units. A slice end is an implicit NUL;
/// a zero limit returns zero without examining any units. No UTF-16 decoding is performed.
#[must_use]
pub fn wcsnlen(s: &[u16], len: usize) -> usize {
    s.iter().take(len).take_while(|&&unit| unit != 0).count()
}

/// Appends the string in `src` to the string in `dst`.
///
/// # Errors
///
/// Returns [`StringError::OutOfBounds`] if the result does not fit in `dst` (including its NUL).
pub fn strcat(dst: &mut [u8], src: &[u8]) -> Result<(), StringError> {
    let end = c_str(dst).len();
    let tail = dst.get_mut(end..).ok_or(StringError::OutOfBounds)?;
    write_cstr(tail, c_str(src))
}

/// Appends `src` to `dst` with a size check, as `strcat_s`.
///
/// On an error after `dst` has been found, the first byte of `dst` is set to NUL.
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] if `dst` is NULL or empty, or if `src` is NULL. Returns [`StringError::Range`] if `dst` has no NUL terminator or the result does not fit.
pub fn strcat_s(dst: Option<&mut [u8]>, src: Option<&[u8]>) -> Result<(), StringError> {
    let Some(out) = dst.filter(|d| !d.is_empty()) else {
        return Err(StringError::InvalidParameter);
    };
    let Some(from) = src else {
        clear_first(out);
        return Err(StringError::InvalidParameter);
    };
    let start = c_str(out).len();
    if start == out.len() {
        clear_first(out);
        return Err(StringError::Range);
    }
    for (pos, slot) in out.iter_mut().enumerate().skip(start) {
        let ch = at(from, pos - start);
        *slot = ch;
        if ch == 0 {
            return Ok(());
        }
    }
    clear_first(out);
    Err(StringError::Range)
}

/// Appends `src` and a NUL to `dst`, as Wine 11.22's `wcscat` (`wcstring.c:226-230`).
///
/// Strings end at the first NUL or slice end. Units are copied without UTF-16
/// decoding; units after the appended NUL are unchanged.
///
/// # Errors
///
/// Returns [`StringError::OutOfBounds`] without writing if `dst` cannot hold
/// the result and its NUL, including when `dst` has no NUL within the slice.
pub fn wcscat(dst: &mut [u16], src: &[u16]) -> Result<(), StringError> {
    let start = wcslen(dst);
    write_cstr(&mut dst[start..], c_str(src))
}

/// Appends a wide string with Wine 11.22's `wcscat_s` checks (`wcstring.c:236-250`).
///
/// The destination slice length is the capacity in code units. A source slice
/// end is an implicit NUL. On success, units after the copied NUL are unchanged.
/// On failure with a nonempty destination, its first unit is cleared; units
/// already appended before running out of space are otherwise retained.
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] for a missing or empty destination
/// or missing source. Returns [`StringError::Range`] for an unterminated
/// destination or insufficient space, even when the source is empty.
pub fn wcscat_s(dst: Option<&mut [u16]>, src: Option<&[u16]>) -> Result<(), StringError> {
    let Some(out) = dst.filter(|buffer| !buffer.is_empty()) else {
        return Err(StringError::InvalidParameter);
    };
    let Some(from) = src else {
        clear_first(out);
        return Err(StringError::InvalidParameter);
    };
    let start = wcslen(out);
    for (pos, slot) in out.iter_mut().enumerate().skip(start) {
        let unit = at(from, pos - start);
        *slot = unit;
        if unit == 0 {
            return Ok(());
        }
    }
    clear_first(out);
    Err(StringError::Range)
}

/// Appends at most `len` source units and a NUL, as Wine 11.22's `wcsncat`
/// (`wcstring.c:287-294`).
///
/// The source ends at its first NUL or slice end. The limit counts raw UTF-16
/// units, not characters, and excludes the appended NUL. A zero limit still
/// requires an existing destination terminator. The destination tail is unchanged.
///
/// # Errors
///
/// Returns [`StringError::OutOfBounds`] without writing if the result and its
/// NUL do not fit, including when `dst` is empty or unterminated.
pub fn wcsncat(dst: &mut [u16], src: &[u16], len: usize) -> Result<(), StringError> {
    let start = wcslen(dst);
    let copied = wcsnlen(src, len);
    write_cstr(&mut dst[start..], &src[..copied])
}

/// Appends a bounded wide string with Wine 11.22's `wcsncat_s` checks
/// (`wcstring.c:300-335`).
///
/// The destination length is its capacity in code units; source slice end is
/// an implicit NUL. A zero `count` leaves a nonempty destination unchanged,
/// without checking its terminator or source. With [`TRUNCATE`], reaching the
/// last slot writes NUL and reports truncation *before* checking the source,
/// even if the source NUL would fit there. No padding follows the copied NUL.
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] for a missing or empty destination,
/// or, with nonzero count, a missing source or unterminated destination.
/// Returns [`StringError::Range`] if a finite-count result does not fit, or
/// [`StringError::Truncated`] on reaching the last slot with [`TRUNCATE`].
/// Invalid source/termination and range errors clear the first destination
/// unit but retain other partial writes. Truncation retains the appended prefix.
pub fn wcsncat_s(
    dst: Option<&mut [u16]>,
    src: Option<&[u16]>,
    count: usize,
) -> Result<(), StringError> {
    let Some(out) = dst.filter(|buffer| !buffer.is_empty()) else {
        return Err(StringError::InvalidParameter);
    };
    if count == 0 {
        return Ok(());
    }
    let Some(from) = src else {
        clear_first(out);
        return Err(StringError::InvalidParameter);
    };
    let start = wcslen(out);
    if start == out.len() {
        clear_first(out);
        return Err(StringError::InvalidParameter);
    }
    let last = out.len() - 1;
    for (pos, slot) in out.iter_mut().enumerate().skip(start) {
        if count == TRUNCATE && pos == last {
            *slot = 0;
            return Err(StringError::Truncated);
        }
        let source_pos = pos - start;
        let unit = if source_pos == count {
            0
        } else {
            at(from, source_pos)
        };
        *slot = unit;
        if unit == 0 {
            return Ok(());
        }
    }
    clear_first(out);
    Err(StringError::Range)
}

fn find_first<T: Unit>(s: &[T], target: T) -> Option<usize> {
    let text = c_str(s);
    if target == T::default() {
        return Some(text.len());
    }
    text.iter().position(|&unit| unit == target)
}

fn find_last<T: Unit>(s: &[T], target: T) -> Option<usize> {
    let text = c_str(s);
    if target == T::default() {
        return Some(text.len());
    }
    text.iter().rposition(|&unit| unit == target)
}

/// Returns the index of the first occurrence of `c` in `s`, where the index of the terminator counts as an occurrence when `c` is 0.
pub fn strchr(s: &[u8], c: i32) -> Option<usize> {
    find_first(s, low_byte(c))
}

/// Returns the index of the last occurrence of `c` in `s`, where the index of the terminator counts as an occurrence when `c` is 0.
pub fn strrchr(s: &[u8], c: i32) -> Option<usize> {
    find_last(s, low_byte(c))
}

/// Returns the index of the first occurrence of UTF-16 unit `c` in `s`. The index of the terminator counts when `c` is 0.
pub fn wcschr(s: &[u16], c: u16) -> Option<usize> {
    find_first(s, c)
}

/// Returns the index of the last occurrence of UTF-16 unit `c` in `s`. The index of the terminator counts when `c` is 0.
pub fn wcsrchr(s: &[u16], c: u16) -> Option<usize> {
    find_last(s, c)
}

/// Compares two NUL-terminated strings. Returns the sign of the first difference: -1, 0 or 1.
pub fn strcmp(a: &[u8], b: &[u8]) -> i32 {
    strncmp(a, b, usize::MAX).signum()
}

/// Compares at most `n` bytes of two NUL-terminated strings. Returns the difference of the first differing bytes.
pub fn strncmp(a: &[u8], b: &[u8], n: usize) -> i32 {
    for k in 0..n {
        let x = at(a, k);
        let diff = i32::from(x) - i32::from(at(b, k));
        if diff != 0 || x == 0 {
            return diff;
        }
    }
    0
}

/// Compares two NUL-terminated wide strings, as Wine's `wcscmp`.
///
/// Returns the exact difference of the first differing unsigned `u16` units, not
/// merely its sign. Comparison is case-sensitive and does not decode UTF-16.
/// The first NUL or slice end terminates each string; equal strings return zero.
#[must_use]
pub fn wcscmp(a: &[u16], b: &[u16]) -> i32 {
    wcsncmp(a, b, usize::MAX)
}

/// Compares at most `n` UTF-16 code units, as Wine's `wcsncmp`.
///
/// Returns the exact difference of the first differing unsigned `u16` units, or
/// zero if the prefixes are equal. The first NUL or slice end terminates each
/// string. Comparison is case-sensitive, without decoding; a zero count reads nothing.
#[must_use]
pub fn wcsncmp(a: &[u16], b: &[u16], n: usize) -> i32 {
    compare_folded(a, b, n, std::convert::identity)
}

/// Copies the NUL-terminated string in `src` to `dst`.
///
/// # Errors
///
/// Returns [`StringError::OutOfBounds`] if `dst` is too small for the string and its NUL.
pub fn strcpy(dst: &mut [u8], src: &[u8]) -> Result<(), StringError> {
    write_cstr(dst, c_str(src))
}

/// Copies `src` to `dst` with a size check, as `strcpy_s`.
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] if `dst` is NULL or empty, or if `src` is NULL (in which case `dst` is cleared). Returns [`StringError::Range`] if the string does not fit (in which case `dst` is cleared).
pub fn strcpy_s(dst: Option<&mut [u8]>, src: Option<&[u8]>) -> Result<(), StringError> {
    let Some(out) = dst.filter(|d| !d.is_empty()) else {
        return Err(StringError::InvalidParameter);
    };
    let Some(from) = src else {
        clear_first(out);
        return Err(StringError::InvalidParameter);
    };
    for (i, slot) in out.iter_mut().enumerate() {
        let ch = at(from, i);
        *slot = ch;
        if ch == 0 {
            return Ok(());
        }
    }
    clear_first(out);
    Err(StringError::Range)
}

/// Copies a wide string and its NUL, as Wine 11.22's `wcscpy` (`wcstring.c:184-189`).
///
/// The first NUL or source slice end terminates the string. Raw code units,
/// including unpaired surrogates, are preserved; the destination tail is unchanged.
///
/// # Errors
///
/// Returns [`StringError::OutOfBounds`] without writing if the string and its
/// NUL do not fit in `dst`.
pub fn wcscpy(dst: &mut [u16], src: &[u16]) -> Result<(), StringError> {
    write_cstr(dst, c_str(src))
}

/// Copies a wide string with Wine 11.22's `wcscpy_s` checks (`wcstring.c:195-209`).
///
/// The slice length is the destination capacity in code units. Source slice end
/// is an implicit NUL. On success, units after the copied NUL are unchanged.
/// On failure with a nonempty destination, its first unit is cleared; other
/// units copied before space ran out are retained.
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] for a missing or empty destination
/// or missing source. Returns [`StringError::Range`] if the string and its NUL
/// do not fit in the destination.
pub fn wcscpy_s(dst: Option<&mut [u16]>, src: Option<&[u16]>) -> Result<(), StringError> {
    let Some(out) = dst.filter(|buffer| !buffer.is_empty()) else {
        return Err(StringError::InvalidParameter);
    };
    let Some(from) = src else {
        clear_first(out);
        return Err(StringError::InvalidParameter);
    };
    for (pos, slot) in out.iter_mut().enumerate() {
        let unit = at(from, pos);
        *slot = unit;
        if unit == 0 {
            return Ok(());
        }
    }
    clear_first(out);
    Err(StringError::Range)
}

/// Returns the length of the initial part of `s` that has no bytes from `reject`.
pub fn strcspn(s: &[u8], reject: &[u8]) -> usize {
    let text = c_str(s);
    let set = c_str(reject);
    text.iter()
        .position(|b| set.contains(b))
        .unwrap_or(text.len())
}

/// Returns the length of the initial part of `s` made only of bytes from `accept`.
pub fn strspn(s: &[u8], accept: &[u8]) -> usize {
    let text = c_str(s);
    let set = c_str(accept);
    text.iter()
        .position(|b| !set.contains(b))
        .unwrap_or(text.len())
}

/// Returns the index of the first byte of `s` that is in `accept`.
pub fn strpbrk(s: &[u8], accept: &[u8]) -> Option<usize> {
    let text = c_str(s);
    let set = c_str(accept);
    text.iter().position(|b| set.contains(b))
}

/// Returns the length of the initial wide-string prefix containing no unit from `reject`.
///
/// As in Wine's `wcscspn`, both slices end at their first NUL or slice end. Units
/// are compared literally, without UTF-16 decoding; NUL is not a set member.
/// An empty reject set returns the whole string length, and an empty string returns zero.
#[must_use]
pub fn wcscspn(s: &[u16], reject: &[u16]) -> usize {
    let text = c_str(s);
    let set = c_str(reject);
    text.iter()
        .position(|unit| set.contains(unit))
        .unwrap_or(text.len())
}

/// Returns the length of the initial wide-string prefix made only of units from `accept`.
///
/// As in Wine's `wcsspn`, both slices end at their first NUL or slice end. Units
/// are compared literally, without UTF-16 decoding; NUL is not a set member.
/// An empty string or accept set returns zero.
#[must_use]
pub fn wcsspn(s: &[u16], accept: &[u16]) -> usize {
    let text = c_str(s);
    let set = c_str(accept);
    text.iter()
        .position(|unit| !set.contains(unit))
        .unwrap_or(text.len())
}

/// Returns the first code-unit index in `s` belonging to `accept`, as Wine's `wcspbrk`.
///
/// Both slices end at their first NUL or slice end. Units are compared literally,
/// without UTF-16 decoding; NUL never matches. Returns `None` if either string
/// is empty or no accepted unit occurs.
#[must_use]
pub fn wcspbrk(s: &[u16], accept: &[u16]) -> Option<usize> {
    let text = c_str(s);
    let set = c_str(accept);
    text.iter().position(|unit| set.contains(unit))
}

/// Appends at most `len` bytes of `src` to `dst` and a NUL terminator.
///
/// # Errors
///
/// Returns [`StringError::OutOfBounds`] if the result does not fit in `dst`.
pub fn strncat(dst: &mut [u8], src: &[u8], len: usize) -> Result<(), StringError> {
    let end = c_str(dst).len();
    let text = c_str(src);
    let clipped = text.get(..len).unwrap_or(text);
    let tail = dst.get_mut(end..).ok_or(StringError::OutOfBounds)?;
    write_cstr(tail, clipped)
}

/// Appends at most `count` bytes of `src` to `dst` with a size check, as `strncat_s`.
///
/// `count` may be [`TRUNCATE`] to append as much as fits.
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] if `dst` is NULL or empty, if `src` is NULL, or if `dst` has no NUL terminator. Returns [`StringError::Range`] if the result does not fit. Returns [`StringError::Truncated`] if `count` is [`TRUNCATE`] and the result was cut to fit.
pub fn strncat_s(
    dst: Option<&mut [u8]>,
    src: Option<&[u8]>,
    count: usize,
) -> Result<(), StringError> {
    let Some(out) = dst.filter(|d| !d.is_empty()) else {
        return Err(StringError::InvalidParameter);
    };
    if count == 0 {
        return Ok(());
    }
    let Some(from) = src else {
        clear_first(out);
        return Err(StringError::InvalidParameter);
    };
    let start = c_str(out).len();
    if start == out.len() {
        clear_first(out);
        return Err(StringError::InvalidParameter);
    }
    let last = out.len() - 1;
    for (pos, slot) in out.iter_mut().enumerate().skip(start) {
        if count == TRUNCATE && pos == last {
            *slot = 0;
            return Err(StringError::Truncated);
        }
        let j = pos - start;
        let ch = if j == count { 0 } else { at(from, j) };
        *slot = ch;
        if ch == 0 {
            return Ok(());
        }
    }
    clear_first(out);
    Err(StringError::Range)
}

/// Returns the index of the first occurrence of `sub` in `s`.
///
/// An empty `sub` matches at index 0 of a non-empty `s`. An empty `s` never matches, as in C.
pub fn strstr(s: &[u8], sub: &[u8]) -> Option<usize> {
    let hay = c_str(s);
    let needle = c_str(sub);
    (0..hay.len()).find(|&i| hay.get(i..).is_some_and(|rest| rest.starts_with(needle)))
}

/// Returns the first code-unit index of wide substring `sub` in `s`, as Wine's `wcsstr`.
///
/// Both slices end at their first NUL or slice end. Matching is case-sensitive
/// and compares literal `u16` units, including unpaired surrogates, without decoding.
/// An empty `sub` matches at index zero only if `s` is nonempty. An empty `s`
/// returns `None` even for an empty `sub`, matching Wine 11.22's outer `while (*str)`
/// loop rather than the standard C empty-needle rule. Missing substrings return `None`.
#[must_use]
pub fn wcsstr(s: &[u16], sub: &[u16]) -> Option<usize> {
    let hay = c_str(s);
    let needle = c_str(sub);
    (0..hay.len()).find(|&i| hay.get(i..).is_some_and(|rest| rest.starts_with(needle)))
}

fn wide_lower(c: u16) -> u16 {
    if (u16::from(b'A')..=u16::from(b'Z')).contains(&c) {
        c + 0x20
    } else {
        c
    }
}

fn wide_upper(c: u16) -> u16 {
    if (u16::from(b'a')..=u16::from(b'z')).contains(&c) {
        c - 0x20
    } else {
        c
    }
}

/// Converts the ASCII lowercase letters of a NUL-terminated string to uppercase, in place.
pub fn strupr(s: &mut [u8]) {
    convert_until_nul(s, |b| b.to_ascii_uppercase());
}

/// Converts the ASCII lowercase letters of a NUL-terminated UTF-16 string to uppercase, in place.
pub fn wcsupr(s: &mut [u16]) {
    convert_until_nul(s, wide_upper);
}

/// Converts a NUL-terminated string to uppercase in place, with a size check, as `_strupr_s`.
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] if `s` is NULL or empty, or if it has no NUL terminator (in which case its first byte is cleared).
pub fn strupr_s(s: Option<&mut [u8]>) -> Result<(), StringError> {
    let Some(out) = s.filter(|b| !b.is_empty()) else {
        return Err(StringError::InvalidParameter);
    };
    if !out.contains(&0) {
        clear_first(out);
        return Err(StringError::InvalidParameter);
    }
    strupr(out);
    Ok(())
}

/// Converts the ASCII uppercase letters of a NUL-terminated string to lowercase, in place.
pub fn strlwr(s: &mut [u8]) {
    convert_until_nul(s, |b| b.to_ascii_lowercase());
}

/// Converts the ASCII uppercase letters of a NUL-terminated UTF-16 string to lowercase, in place.
pub fn wcslwr(s: &mut [u16]) {
    convert_until_nul(s, wide_lower);
}

/// Converts a NUL-terminated string to lowercase in place, with a size check, as `_strlwr_s`.
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] if `s` is NULL or empty, or if it has no NUL terminator (in which case its first byte is cleared).
pub fn strlwr_s(s: Option<&mut [u8]>) -> Result<(), StringError> {
    let Some(out) = s.filter(|b| !b.is_empty()) else {
        return Err(StringError::InvalidParameter);
    };
    if !out.contains(&0) {
        clear_first(out);
        return Err(StringError::InvalidParameter);
    }
    strlwr(out);
    Ok(())
}

fn copy_padded<T: Unit>(dst: &mut [T], src: &[T], len: usize) -> Result<(), StringError> {
    let head = dst.get_mut(..len).ok_or(StringError::OutOfBounds)?;
    let text = c_str(src);
    for (i, slot) in head.iter_mut().enumerate() {
        *slot = at(text, i);
    }
    Ok(())
}

/// Copies at most `len` bytes of `src` to `dst`, padding with NUL bytes, as `strncpy`.
///
/// # Errors
///
/// Returns [`StringError::OutOfBounds`] if `dst` is shorter than `len`.
pub fn strncpy(dst: &mut [u8], src: &[u8], len: usize) -> Result<(), StringError> {
    copy_padded(dst, src, len)
}

/// Copies at most `len` UTF-16 units of `src` to `dst`, padding with NUL units,
/// as Wine 11.22's `wcsncpy` (`wcstring.c:353-360`).
///
/// A source slice end acts as NUL. Exactly `len` units are written, without
/// decoding UTF-16; if the source has at least `len` nonzero units, no NUL is
/// added. Units beyond `len` are unchanged; a zero limit writes nothing.
///
/// # Errors
///
/// Returns [`StringError::OutOfBounds`] without writing if `dst` is shorter than `len`.
pub fn wcsncpy(dst: &mut [u16], src: &[u16], len: usize) -> Result<(), StringError> {
    copy_padded(dst, src, len)
}

/// Copies at most `count` bytes of `src` to `dst` with a size check, as `strncpy_s`.
///
/// `count` may be [`TRUNCATE`] to copy as much as fits. A zero `count` clears `dst`.
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] if `dst` is NULL or empty, or if `src` is NULL (in which case `dst` is cleared). Returns [`StringError::Range`] if `count` does not fit (in which case `dst` is cleared). Returns [`StringError::Truncated`] if `count` is [`TRUNCATE`] and the copy was cut to fit.
pub fn strncpy_s(
    dst: Option<&mut [u8]>,
    src: Option<&[u8]>,
    count: usize,
) -> Result<(), StringError> {
    if count == 0 {
        if let Some(first) = dst.and_then(|d| d.first_mut()) {
            *first = 0;
        }
        return Ok(());
    }
    let Some(out) = dst.filter(|d| !d.is_empty()) else {
        return Err(StringError::InvalidParameter);
    };
    let Some(from) = src else {
        clear_first(out);
        return Err(StringError::InvalidParameter);
    };
    let end = if count < out.len() {
        count
    } else {
        out.len() - 1
    };
    for (i, slot) in out.iter_mut().take(end).enumerate() {
        let ch = at(from, i);
        *slot = ch;
        if ch == 0 {
            return Ok(());
        }
    }
    if count < out.len() || count == TRUNCATE {
        let terminator = out.get_mut(end).ok_or(StringError::OutOfBounds)?;
        *terminator = 0;
        return if count == TRUNCATE {
            Err(StringError::Truncated)
        } else {
            Ok(())
        };
    }
    clear_first(out);
    Err(StringError::Range)
}

/// Copies a bounded wide string with Wine 11.22's `wcsncpy_s` checks
/// (`wcstring.c:366-402`).
///
/// The destination length is its capacity in code units; source slice end is
/// an implicit NUL. A zero `count` succeeds even for a missing destination or
/// source and clears the first destination unit when present. Otherwise, at
/// most `min(count, capacity - 1)` units are read, without UTF-16 decoding or
/// NUL padding. A finite count below capacity appends NUL and succeeds.
///
/// # Errors
///
/// With nonzero count, returns [`StringError::InvalidParameter`] for a missing
/// or empty destination or missing source. Unless a source NUL is encountered
/// before the copy limit, returns [`StringError::Truncated`] for [`TRUNCATE`],
/// even on an exact fit, or [`StringError::Range`] for a finite count at least
/// capacity. The latter does not inspect the source at `capacity - 1`.
/// Invalid-source and range errors clear the first unit, retaining other partial
/// writes. Truncation instead retains the copied prefix and appends NUL.
pub fn wcsncpy_s(
    dst: Option<&mut [u16]>,
    src: Option<&[u16]>,
    count: usize,
) -> Result<(), StringError> {
    if count == 0 {
        if let Some(first) = dst.and_then(|buffer| buffer.first_mut()) {
            *first = 0;
        }
        return Ok(());
    }
    let Some(out) = dst.filter(|buffer| !buffer.is_empty()) else {
        return Err(StringError::InvalidParameter);
    };
    let Some(from) = src else {
        clear_first(out);
        return Err(StringError::InvalidParameter);
    };
    let end = count.min(out.len() - 1);
    for (pos, slot) in out.iter_mut().take(end).enumerate() {
        let unit = at(from, pos);
        *slot = unit;
        if unit == 0 {
            return Ok(());
        }
    }
    if count == TRUNCATE {
        out[end] = 0;
        return Err(StringError::Truncated);
    }
    if end == count {
        out[end] = 0;
        return Ok(());
    }
    clear_first(out);
    Err(StringError::Range)
}

/// Converts the low byte of `c` to lowercase if it is an ASCII uppercase letter, as `tolower`.
///
/// The other bytes of `c` are returned unchanged.
pub fn tolower(c: i32) -> i32 {
    if low_byte(c).is_ascii_uppercase() {
        c.wrapping_add(32)
    } else {
        c
    }
}

/// Converts the low byte of `c` to uppercase if it is ASCII, as `toupper`.
///
/// The high bytes of `c` are dropped for ASCII input, as in C. A non-ASCII low byte is a codepage character, so `c` is returned unchanged.
pub fn toupper(c: i32) -> i32 {
    let low = low_byte(c);
    if low < 0x80 {
        i32::from(low.to_ascii_uppercase())
    } else {
        c
    }
}

/// Converts `c` to uppercase by subtracting 32, as the CRT `_toupper` macro, without checking the class.
pub fn crt_toupper(c: i32) -> i32 {
    c.wrapping_sub(0x20)
}

/// Converts `c` to lowercase by adding 32, as the CRT `_tolower` macro, without checking the class.
pub fn crt_tolower(c: i32) -> i32 {
    c.wrapping_add(0x20)
}

fn compare_folded<T: Unit>(a: &[T], b: &[T], n: usize, fold: impl Fn(T) -> T) -> i32 {
    for index in 0..n {
        let left = fold(at(a, index)).to_i32();
        let right = fold(at(b, index)).to_i32();
        if left != right {
            return left - right;
        }
        if left == 0 {
            return 0;
        }
    }
    0
}

/// Compares at most `n` bytes of two NUL-terminated strings ignoring ASCII case, as `_strnicmp`.
pub fn strnicmp(a: &[u8], b: &[u8], n: usize) -> i32 {
    compare_folded(a, b, n, |c| c.to_ascii_lowercase())
}

/// Compares at most `n` UTF-16 units of two NUL-terminated strings ignoring ASCII case, as `_wcsnicmp`.
pub fn wcsnicmp(a: &[u16], b: &[u16], n: usize) -> i32 {
    compare_folded(a, b, n, wide_lower)
}

/// Compares two NUL-terminated UTF-16 strings ignoring ASCII case, as `_wcsicmp`.
pub fn wcsicmp(a: &[u16], b: &[u16]) -> i32 {
    compare_folded(a, b, usize::MAX, wide_lower)
}

/// Compares two NUL-terminated strings ignoring ASCII case, as `_stricmp`.
pub fn stricmp(a: &[u8], b: &[u8]) -> i32 {
    strnicmp(a, b, usize::MAX)
}

/// Returns the alphanumeric class bits of `c`, or 0 if it is not alphanumeric.
pub fn isalnum(c: i32) -> i32 {
    ctype(c, C1_UPPER | C1_LOWER | C1_DIGIT)
}

/// Returns the alphabetic class bits of `c`, or 0 if it is not alphabetic.
pub fn isalpha(c: i32) -> i32 {
    ctype(c, C1_UPPER | C1_LOWER)
}

/// Returns the control class bit of `c`, or 0 if it is not a control character.
pub fn iscntrl(c: i32) -> i32 {
    ctype(c, C1_CNTRL)
}

/// Returns the digit class bit of `c`, or 0 if it is not a decimal digit.
pub fn isdigit(c: i32) -> i32 {
    ctype(c, C1_DIGIT)
}

/// Returns the graphic class bits of `c`, or 0 if it is not printable without its space.
pub fn isgraph(c: i32) -> i32 {
    ctype(c, C1_UPPER | C1_LOWER | C1_DIGIT | C1_PUNCT)
}

/// Returns the lowercase class bit of `c`, or 0 if it is not a lowercase letter.
pub fn islower(c: i32) -> i32 {
    ctype(c, C1_LOWER)
}

/// Returns the printable class bits of `c`, or 0 if it is not printable.
pub fn isprint(c: i32) -> i32 {
    ctype(c, C1_UPPER | C1_LOWER | C1_DIGIT | C1_PUNCT | C1_BLANK)
}

/// Returns the punctuation class bit of `c`, or 0 if it is not punctuation.
pub fn ispunct(c: i32) -> i32 {
    ctype(c, C1_PUNCT)
}

/// Returns the whitespace class bit of `c`, or 0 if it is not whitespace.
pub fn isspace(c: i32) -> i32 {
    ctype(c, C1_SPACE)
}

/// Returns the uppercase class bit of `c`, or 0 if it is not an uppercase letter.
pub fn isupper(c: i32) -> i32 {
    ctype(c, C1_UPPER)
}

/// Returns the hexadecimal digit class bit of `c`, or 0 if it is not a hex digit.
pub fn isxdigit(c: i32) -> i32 {
    ctype(c, C1_XDIGIT)
}

/// Returns the Wine wide-character class bits for `wc` intersected with `mask`.
/// Values above `0x00ff` have no class bits.
pub fn iswctype(wc: u16, mask: u16) -> i32 {
    if wc < 256 {
        i32::from(WCTYPES[usize::from(wc)] & mask)
    } else {
        0
    }
}

/// Returns the alphanumeric class bits of `wc`, including Wine's `C1_ALPHA` bit.
pub fn iswalnum(wc: u16) -> i32 {
    iswctype(wc, C1_ALPHA | C1_UPPER | C1_LOWER | C1_DIGIT)
}

/// Returns the alphabetic class bits of `wc`, including Wine's `C1_ALPHA` bit.
pub fn iswalpha(wc: u16) -> i32 {
    iswctype(wc, C1_ALPHA | C1_UPPER | C1_LOWER)
}

/// Returns 1 when `wc` is below `0x0080`, otherwise 0.
pub fn iswascii(wc: u16) -> i32 {
    i32::from(wc < 0x80)
}

/// Returns the digit class bit of `wc`, or 0 when Wine does not classify it as a digit.
pub fn iswdigit(wc: u16) -> i32 {
    iswctype(wc, C1_DIGIT)
}

/// Returns the graphic class bits of `wc`, or 0 when it is not graphic.
pub fn iswgraph(wc: u16) -> i32 {
    iswctype(wc, C1_ALPHA | C1_UPPER | C1_LOWER | C1_DIGIT | C1_PUNCT)
}

/// Returns the lowercase class bit of `wc`, or 0 when it is not lowercase.
pub fn iswlower(wc: u16) -> i32 {
    iswctype(wc, C1_LOWER)
}

/// Returns the printable class bits of `wc`, or 0 when it is not printable.
pub fn iswprint(wc: u16) -> i32 {
    iswctype(
        wc,
        C1_ALPHA | C1_UPPER | C1_LOWER | C1_DIGIT | C1_PUNCT | C1_BLANK,
    )
}

/// Returns the whitespace class bit of `wc`, or 0 when it is not whitespace.
pub fn iswspace(wc: u16) -> i32 {
    iswctype(wc, C1_SPACE)
}

/// Returns the hexadecimal digit class bit of `wc`, or 0 when it is not a hex digit.
pub fn iswxdigit(wc: u16) -> i32 {
    iswctype(wc, C1_XDIGIT)
}

/// Returns 1 if `c` is in the 7-bit ASCII range, otherwise 0. Mirrors `__isascii`.
pub fn isascii(c: i32) -> i32 {
    i32::from((0..0x80).contains(&c))
}

/// Keeps the low 7 bits of `c`. Mirrors `__toascii`.
pub fn toascii(c: i32) -> i32 {
    c & 0x7f
}

/// Returns 1 if `c` may appear in a C identifier after its first character, otherwise 0. Mirrors `__iscsym`.
pub fn iscsym(c: i32) -> i32 {
    i32::from(c < 127 && (isalnum(c) != 0 || c == i32::from(b'_')))
}

/// Returns 1 if `c` may start a C identifier, otherwise 0. Mirrors `__iscsymf`.
pub fn iscsymf(c: i32) -> i32 {
    i32::from(c < 127 && (isalpha(c) != 0 || c == i32::from(b'_')))
}

/// Splits a UTF-16 path into optional NUL-terminated output buffers, following
/// Wine 11.22's `_wsplitpath_s` in `dlls/ntdll/wcstring.c`.
///
/// Slice lengths are buffer capacities; input ends at its first NUL or slice end.
/// Wine's check for a NULL buffer with a nonzero size has no equivalent here:
/// an absent output is `None` and is skipped.
///
/// # Errors
/// Returns [`StringError::InvalidParameter`] for a missing input or an empty
/// output buffer, without modifying outputs. Returns [`StringError::Range`]
/// and clears all requested outputs if any component does not fit.
pub fn wsplitpath_s(
    input: Option<&[u16]>,
    drive: Option<&mut [u16]>,
    directory: Option<&mut [u16]>,
    filename: Option<&mut [u16]>,
    extension: Option<&mut [u16]>,
) -> Result<(), StringError> {
    let path = c_str(input.ok_or(StringError::InvalidParameter)?);
    let mut outputs = [drive, directory, filename, extension];
    if outputs.iter().flatten().any(|buffer| buffer.is_empty()) {
        return Err(StringError::InvalidParameter);
    }

    let drive_end = if path.len() >= 2 && path[1] == u16::from(b':') {
        2
    } else {
        0
    };
    let remainder = &path[drive_end..];
    let directory_end = remainder
        .iter()
        .rposition(|&unit| unit == u16::from(b'/') || unit == u16::from(b'\\'))
        .map_or(0, |position| position + 1);
    let basename = &remainder[directory_end..];
    let extension_start = basename
        .iter()
        .rposition(|&unit| unit == u16::from(b'.'))
        .unwrap_or(basename.len());
    let components = [
        &path[..drive_end],
        &remainder[..directory_end],
        &basename[..extension_start],
        &basename[extension_start..],
    ];

    for (index, component) in components.iter().enumerate() {
        if let Some(buffer) = &mut outputs[index] {
            if buffer.len() <= component.len() {
                for output in outputs.iter_mut().flatten() {
                    clear_first(output);
                }
                return Err(StringError::Range);
            }
            buffer[..component.len()].copy_from_slice(component);
            buffer[component.len()] = 0;
        }
    }
    Ok(())
}

/// Returns the next token of `buf` with the separators in `delim`, as `strtok_s`.
///
/// `ctx` holds the scan position between calls. Start a scan with `Some(0)` and pass the same `buf` and `ctx` on each call. Separators are replaced with NUL bytes in `buf`. The result is the start index of the token, or `None` when no token is left.
pub fn strtok_s(buf: &mut [u8], delim: Option<&[u8]>, ctx: &mut Option<usize>) -> Option<usize> {
    let delims = c_str(delim?);
    let mut pos = (*ctx)?;
    while at(buf, pos) != 0 && delims.contains(&at(buf, pos)) {
        pos += 1;
    }
    if at(buf, pos) == 0 {
        *ctx = Some(pos);
        return None;
    }
    let mut next = pos + 1;
    while at(buf, next) != 0 && !delims.contains(&at(buf, next)) {
        next += 1;
    }
    if let Some(slot) = buf.get_mut(next).filter(|b| **b != 0) {
        *slot = 0;
        next += 1;
    }
    *ctx = Some(next);
    Some(pos)
}

/// Returns the next UTF-16 token of `buf` with the separators in `delim`, as Wine 11.22's `wcstok_s` (`wcstring.c`).
///
/// `ctx` holds the scan position between calls. Start a scan with `Some(0)` and pass the same `buf` and `ctx` on each call. Separators are replaced with NUL code units in `buf`. The result is the start index of the token, or `None` when no token is left. Missing delimiters or context leave the buffer and context unchanged.
pub fn wcstok_s(buf: &mut [u16], delim: Option<&[u16]>, ctx: &mut Option<usize>) -> Option<usize> {
    let delims = c_str(delim?);
    let mut pos = (*ctx)?;
    while at(buf, pos) != 0 && delims.contains(&at(buf, pos)) {
        pos += 1;
    }
    if at(buf, pos) == 0 {
        *ctx = Some(pos);
        return None;
    }
    let mut next = pos + 1;
    while at(buf, next) != 0 && !delims.contains(&at(buf, next)) {
        next += 1;
    }
    if let Some(slot) = buf.get_mut(next).filter(|unit| **unit != 0) {
        *slot = 0;
        next += 1;
    }
    *ctx = Some(next);
    Some(pos)
}

/// Parsed sign, radix and start position of a `strtol`-family number.
struct Digits {
    negative: bool,
    radix: u32,
    pos: usize,
}

/// Reads leading whitespace, the sign and the radix prefix. Returns `None` for an invalid base.
fn parse_prefix<T: Unit>(
    s: &[T],
    base: i32,
    space_predicate: impl Fn(T) -> bool,
) -> Option<Digits> {
    if base != 0 && !(2..=36).contains(&base) {
        return None;
    }
    let mut pos = 0;
    while space_predicate(at(s, pos)) {
        pos += 1;
    }
    let sign_code: u32 = at(s, pos).into();
    let negative = sign_code == 0x2d;
    if matches!(sign_code, 0x2b | 0x2d) {
        pos += 1;
    }
    let first_digit = digit_value(at(s, pos));
    let prefix_code: u32 = at(s, pos + 1).into();
    let hex =
        matches!(base, 0 | 16) && first_digit == Some(0) && matches!(prefix_code, 0x58 | 0x78);
    let (radix, start) = if hex {
        (16, pos + 2)
    } else if base == 0 {
        (if first_digit == Some(0) { 8 } else { 10 }, pos)
    } else {
        (base.unsigned_abs(), pos)
    };
    Some(Digits {
        negative,
        radix,
        pos: start,
    })
}

/// Calls `step` for each digit below `radix` from `start`. Returns the index after the last digit.
fn scan_digits<T: Unit>(s: &[T], start: usize, radix: u32, mut step: impl FnMut(u32)) -> usize {
    let mut pos = start;
    while let Some(value) = digit_value(at(s, pos)).filter(|&value| value < radix) {
        step(value);
        pos += 1;
    }
    pos
}

fn strtol_with<T: Unit>(s: &[T], base: i32, space_predicate: impl Fn(T) -> bool) -> (i32, usize) {
    let Some(prefix) = parse_prefix(s, base, space_predicate) else {
        return (0, 0);
    };
    let radix = i64::from(prefix.radix);
    let mut ret: i64 = 0;
    let stop = scan_digits(s, prefix.pos, prefix.radix, |value| {
        let digit = i64::from(value);
        ret = if prefix.negative {
            if ret < LONG_MIN / radix || ret * radix < LONG_MIN + digit {
                LONG_MIN
            } else {
                ret * radix - digit
            }
        } else if ret > LONG_MAX / radix || ret * radix > LONG_MAX - digit {
            LONG_MAX
        } else {
            ret * radix + digit
        };
    });
    let end = if stop > prefix.pos { stop } else { 0 };
    (
        i32::try_from(ret).unwrap_or(if ret < 0 { i32::MIN } else { i32::MAX }),
        end,
    )
}

fn strtoul_with<T: Unit>(s: &[T], base: i32, space_predicate: impl Fn(T) -> bool) -> (u32, usize) {
    let Some(prefix) = parse_prefix(s, base, space_predicate) else {
        return (0, 0);
    };
    let radix = u64::from(prefix.radix);
    let mut ret: u64 = 0;
    let stop = scan_digits(s, prefix.pos, prefix.radix, |value| {
        let digit = u64::from(value);
        ret = if ret > ULONG_MAX / radix || ret * radix > ULONG_MAX - digit {
            ULONG_MAX
        } else {
            ret * radix + digit
        };
    });
    let end = if stop > prefix.pos { stop } else { 0 };
    let result = u32::try_from(ret).unwrap_or(u32::MAX);
    let value = if prefix.negative {
        result.wrapping_neg()
    } else {
        result
    };
    (value, end)
}

/// Parses a signed 32-bit number as C `strtol`. Returns the value and the index one past the last digit.
///
/// The index is 0 when no digits were parsed, as C sets `endptr` to the start of the string. A `base` of 0 selects the radix from the prefix. A `base` outside 0 and 2..=36 gives `(0, 0)`. Out-of-range values clamp to the 32-bit limits.
pub fn strtol(s: &[u8], base: i32) -> (i32, usize) {
    strtol_with(s, base, is_space)
}

/// Parses an unsigned 32-bit number as C `strtoul`. Returns the value and the index one past the last digit.
///
/// A leading `-` negates the value at 32 bits, as in C. The index and `base` rules are those of [`strtol`].
pub fn strtoul(s: &[u8], base: i32) -> (u32, usize) {
    strtoul_with(s, base, is_space)
}

/// Parses a signed 32-bit UTF-16 number as Wine's `wcstol`.
///
/// Returns the value and the UTF-16 index one past the last digit. The index is 0 when no digits are parsed or `base` is invalid. A base of 0 selects the radix from the prefix; out-of-range values clamp to the 32-bit limits. The parser accepts Wine's fixed wide-digit table and whitespace set, independent of the host locale.
pub fn wcstol(s: &[u16], base: i32) -> (i32, usize) {
    strtol_with(s, base, wide_is_space)
}

/// Parses an unsigned 32-bit UTF-16 number as Wine's `wcstoul`.
///
/// Returns the value and the UTF-16 index one past the last digit. A leading `-` negates the value at 32 bits. The base and index rules are those of [`wcstol`].
pub fn wcstoul(s: &[u16], base: i32) -> (u32, usize) {
    strtoul_with(s, base, wide_is_space)
}

/// Returns the ASCII digits of `magnitude` in `base`, with a leading `-` when `negative`.
fn digits<T: Unit>(magnitude: u64, base: u64, negative: bool) -> Vec<T> {
    let mut out = Vec::new();
    let mut value = magnitude;
    loop {
        let [low, ..] = (value % base).to_le_bytes();
        out.push(T::from(if low < 10 {
            b'0'.wrapping_add(low)
        } else {
            b'a'.wrapping_add(low.wrapping_sub(10))
        }));
        value /= base;
        if value == 0 {
            break;
        }
    }
    if negative {
        out.push(T::from(b'-'));
    }
    out.reverse();
    out
}

/// Validates a radix for the non-`_s` routines, which accept any radix of at least 2.
fn radix_base(radix: i32) -> Result<u64, StringError> {
    if radix < 2 {
        return Err(StringError::InvalidParameter);
    }
    Ok(u64::from(radix.unsigned_abs()))
}

/// Text of a signed `_ltoa`-style value. Only radix 10 prints a sign.
fn ltoa_digits<T: Unit>(value: i32, base: u64, radix: i32) -> Vec<T> {
    if radix == 10 && value < 0 {
        digits(u64::from(value.unsigned_abs()), base, true)
    } else {
        digits(u64::from(value.cast_unsigned()), base, false)
    }
}

/// Text of a signed `_i64toa`-style value. Only radix 10 prints a sign.
fn i64toa_digits<T: Unit>(value: i64, base: u64, radix: i32) -> Vec<T> {
    if radix == 10 && value < 0 {
        digits(value.unsigned_abs(), base, true)
    } else {
        digits(value.cast_unsigned(), base, false)
    }
}

/// Checks the buffer and radix for the `_s` number routines, then writes the text from `text`.
///
/// Radix must be 2..=36. Errors clear the first byte of a non-empty buffer, as C does.
fn format_checked(
    out: Option<&mut [u8]>,
    radix: i32,
    text: impl FnOnce(u64) -> Vec<u8>,
) -> Result<(), StringError> {
    let Some(buf) = out.filter(|b| !b.is_empty()) else {
        return Err(StringError::InvalidParameter);
    };
    if !(2..=36).contains(&radix) {
        clear_first(buf);
        return Err(StringError::InvalidParameter);
    }
    let bytes = text(u64::from(radix.unsigned_abs()));
    if bytes.len() >= buf.len() {
        clear_first(buf);
        return Err(StringError::Range);
    }
    write_cstr(buf, &bytes)
}

/// Writes `value` in `radix` to `out`, as `_ultoa`.
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] if `radix` is below 2. Returns [`StringError::OutOfBounds`] if `out` is too small.
pub fn ultoa(value: u32, out: &mut [u8], radix: i32) -> Result<(), StringError> {
    let base = radix_base(radix)?;
    write_cstr(out, &digits(u64::from(value), base, false))
}

/// Writes `value` in `radix` to `out`, as `_ltoa`. Only radix 10 prints a leading `-`.
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] if `radix` is below 2. Returns [`StringError::OutOfBounds`] if `out` is too small.
pub fn ltoa(value: i32, out: &mut [u8], radix: i32) -> Result<(), StringError> {
    let base = radix_base(radix)?;
    write_cstr(out, &ltoa_digits(value, base, radix))
}

/// Writes `value` in `radix` to `out`, as `_itoa`. This is the same as [`ltoa`].
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] if `radix` is below 2. Returns [`StringError::OutOfBounds`] if `out` is too small.
pub fn itoa(value: i32, out: &mut [u8], radix: i32) -> Result<(), StringError> {
    ltoa(value, out, radix)
}

/// Writes `value` in `radix` to `out`, as `_ui64toa`.
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] if `radix` is below 2. Returns [`StringError::OutOfBounds`] if `out` is too small.
pub fn ui64toa(value: u64, out: &mut [u8], radix: i32) -> Result<(), StringError> {
    let base = radix_base(radix)?;
    write_cstr(out, &digits(value, base, false))
}

/// Writes `value` in `radix` to `out`, as `_i64toa`. Only radix 10 prints a leading `-`.
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] if `radix` is below 2. Returns [`StringError::OutOfBounds`] if `out` is too small.
pub fn i64toa(value: i64, out: &mut [u8], radix: i32) -> Result<(), StringError> {
    let base = radix_base(radix)?;
    write_cstr(out, &i64toa_digits(value, base, radix))
}

/// Writes `value` in `radix` to `out`, as `_ultow`.
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] if `radix` is below 2. Returns [`StringError::OutOfBounds`] if `out` is too small.
pub fn ultow(value: u32, out: &mut [u16], radix: i32) -> Result<(), StringError> {
    let base = radix_base(radix)?;
    write_cstr(out, &digits(u64::from(value), base, false))
}

/// Writes `value` in `radix` to `out`, as `_ltow`. Only radix 10 prints a leading `-`.
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] if `radix` is below 2. Returns [`StringError::OutOfBounds`] if `out` is too small.
pub fn ltow(value: i32, out: &mut [u16], radix: i32) -> Result<(), StringError> {
    let base = radix_base(radix)?;
    write_cstr(out, &ltoa_digits(value, base, radix))
}

/// Writes `value` in `radix` to `out`, as `_itow`. This is the same as [`ltow`].
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] if `radix` is below 2. Returns [`StringError::OutOfBounds`] if `out` is too small.
pub fn itow(value: i32, out: &mut [u16], radix: i32) -> Result<(), StringError> {
    ltow(value, out, radix)
}

/// Writes `value` in `radix` to `out`, as `_ui64tow`.
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] if `radix` is below 2. Returns [`StringError::OutOfBounds`] if `out` is too small.
pub fn ui64tow(value: u64, out: &mut [u16], radix: i32) -> Result<(), StringError> {
    let base = radix_base(radix)?;
    write_cstr(out, &digits(value, base, false))
}

/// Writes `value` in `radix` to `out`, as `_i64tow`. Only radix 10 prints a leading `-`.
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] if `radix` is below 2. Returns [`StringError::OutOfBounds`] if `out` is too small.
pub fn i64tow(value: i64, out: &mut [u16], radix: i32) -> Result<(), StringError> {
    let base = radix_base(radix)?;
    write_cstr(out, &i64toa_digits(value, base, radix))
}

/// Writes `value` in `radix` to `out` with a size check, as `_ultoa_s`.
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] if `out` is NULL or empty, or if `radix` is not in 2..=36. Returns [`StringError::Range`] if the text does not fit. Errors clear the first byte of `out`.
pub fn ultoa_s(value: u32, out: Option<&mut [u8]>, radix: i32) -> Result<(), StringError> {
    format_checked(out, radix, |base| digits(u64::from(value), base, false))
}

/// Writes `value` in `radix` to `out` with a size check, as `_ltoa_s`.
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] if `out` is NULL or empty, or if `radix` is not in 2..=36. Returns [`StringError::Range`] if the text does not fit. Errors clear the first byte of `out`.
pub fn ltoa_s(value: i32, out: Option<&mut [u8]>, radix: i32) -> Result<(), StringError> {
    format_checked(out, radix, |base| ltoa_digits(value, base, radix))
}

/// Writes `value` in `radix` to `out` with a size check, as `_itoa_s`. This is the same as [`ltoa_s`].
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] if `out` is NULL or empty, or if `radix` is not in 2..=36. Returns [`StringError::Range`] if the text does not fit. Errors clear the first byte of `out`.
pub fn itoa_s(value: i32, out: Option<&mut [u8]>, radix: i32) -> Result<(), StringError> {
    ltoa_s(value, out, radix)
}

/// Writes `value` in `radix` to `out` with a size check, as `_ui64toa_s`.
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] if `out` is NULL or empty, or if `radix` is not in 2..=36. Returns [`StringError::Range`] if the text does not fit. Errors clear the first byte of `out`.
pub fn ui64toa_s(value: u64, out: Option<&mut [u8]>, radix: i32) -> Result<(), StringError> {
    format_checked(out, radix, |base| digits(value, base, false))
}

/// Writes `value` in `radix` to `out` with a size check, as `_i64toa_s`.
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] if `out` is NULL or empty, or if `radix` is not in 2..=36. Returns [`StringError::Range`] if the text does not fit. Errors clear the first byte of `out`.
pub fn i64toa_s(value: i64, out: Option<&mut [u8]>, radix: i32) -> Result<(), StringError> {
    format_checked(out, radix, |base| i64toa_digits(value, base, radix))
}

fn atoi64_with<T: Unit>(s: &[T], space_predicate: impl Fn(T) -> bool) -> i64 {
    let mut pos = 0;
    while space_predicate(at(s, pos)) {
        pos += 1;
    }
    let sign_code: u32 = at(s, pos).into();
    let negative = sign_code == 0x2d;
    if matches!(sign_code, 0x2b | 0x2d) {
        pos += 1;
    }
    let mut total: u64 = 0;
    while let Some(digit) = ascii_decimal(at(s, pos)) {
        total = total.wrapping_mul(10).wrapping_add(u64::from(digit));
        pos += 1;
    }
    (if negative {
        total.wrapping_neg()
    } else {
        total
    })
    .cast_signed()
}

/// Parses a decimal `i64` as C `_atoi64`. Skips leading whitespace and an optional sign, then reads ASCII digits until one is not a digit. Overflow wraps.
pub fn atoi64(s: &[u8]) -> i64 {
    atoi64_with(s, is_space)
}

/// Parses a decimal `i64` from a UTF-16 string as `_wtoi64`. Skips Wine wide whitespace and an optional sign, then reads ASCII digits. Overflow wraps.
pub fn wtoi64(s: &[u16]) -> i64 {
    atoi64_with(s, wide_is_space)
}

/// Parses a decimal `i32` from a UTF-16 string as `_wtoi`. Overflow keeps the low 32 bits, as in Wine.
pub fn wtoi(s: &[u16]) -> i32 {
    truncate_i32(wtoi64(s).cast_unsigned())
}

/// Parses a decimal `i32` from a UTF-16 string as `_wtol`. This has the same behavior as [`wtoi`].
pub fn wtol(s: &[u16]) -> i32 {
    wtoi(s)
}

/// Parses a decimal `i32` as C `atoi`. Overflow keeps the low 32 bits, as in C.
pub fn atoi(s: &[u8]) -> i32 {
    truncate_i32(atoi64(s).cast_unsigned())
}

/// Parses a decimal `i32` as C `atol`. This is the same as [`atoi`] on 64-bit targets.
pub fn atol(s: &[u8]) -> i32 {
    atoi(s)
}

/// A conversion destination for [`sscanf`]. The variant must match the conversion.
pub enum ScanArg<'a> {
    /// Stores an `int`, for `%d`, `%i`, `%o`, `%u`, `%x` without a size prefix and `%n`.
    Int(&'a mut i32),
    /// Stores a `short`, for `%hd` and the other integer conversions with a single `h`.
    Short(&'a mut i16),
    /// Stores a `long long`, for `%lld`, `%I64d`, `%p` and `%P` in this 64-bit model.
    LongLong(&'a mut i64),
    /// Receives bytes for `%s`, `%c` and `%[`. The conversion writes a NUL after a string.
    Chars(&'a mut [u8]),
    /// Receives UTF-16 code units for `%ws`, `%wc` and `%lc`. The conversion writes a NUL after a string.
    WideChars(&'a mut [u16]),
}

/// Input cursor. `nch` is the current byte, and `pos` is one past it.
struct Input<'a> {
    bytes: &'a [u8],
    pos: usize,
    nch: u8,
}

impl Input<'_> {
    fn advance(&mut self) {
        self.nch = at(self.bytes, self.pos);
        self.pos += 1;
    }

    fn skip_space(&mut self) {
        while self.nch != 0 && is_space(self.nch) {
            self.advance();
        }
    }
}

/// Consumes the current input byte and decrements the field width.
fn consume(input: &mut Input<'_>, left: &mut usize) {
    input.advance();
    *left = left.saturating_sub(1);
}

/// Hands out the destination arguments in order.
struct Args<'b, 'a> {
    items: &'b mut [ScanArg<'a>],
    next: usize,
}

impl<'a> Args<'_, 'a> {
    fn take(&mut self) -> Result<&mut ScanArg<'a>, StringError> {
        let arg = self
            .items
            .get_mut(self.next)
            .ok_or(StringError::MissingArgument)?;
        self.next += 1;
        Ok(arg)
    }
}

struct Scanner<'i, 'b, 'a> {
    input: Input<'i>,
    args: Args<'b, 'a>,
}

/// Outcome of one `%` conversion. `end` is the index of the last format byte it consumed.
struct Step {
    matched: bool,
    suppress: bool,
    end: usize,
}

/// Size and character-width modifiers of a conversion.
#[derive(Default)]
struct Prefix {
    short: u32,
    long: bool,
    long_long: bool,
    wide: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Size {
    Int,
    Short,
    LongLong,
}

impl Prefix {
    fn size(&self) -> Size {
        if self.long_long {
            Size::LongLong
        } else if self.short == 1 && !self.long {
            Size::Short
        } else {
            Size::Int
        }
    }
}

/// Stores one byte of a `%s`, `%c` or `%[` conversion at `index`. `None` discards it.
fn put(
    slot: &mut Option<&mut ScanArg<'_>>,
    index: usize,
    byte: u8,
    wide: bool,
) -> Result<(), StringError> {
    match (slot.as_mut(), wide) {
        (None, _) => Ok(()),
        (Some(ScanArg::Chars(buf)), false) => {
            let byte_cell = buf.get_mut(index).ok_or(StringError::OutOfBounds)?;
            *byte_cell = byte;
            Ok(())
        }
        (Some(ScanArg::WideChars(buf)), true) => {
            let wide_cell = buf.get_mut(index).ok_or(StringError::OutOfBounds)?;
            *wide_cell = u16::from(byte);
            Ok(())
        }
        (Some(_), _) => Err(StringError::ArgumentMismatch),
    }
}

/// Stores a converted integer into `arg`, sized by the conversion's modifiers.
fn store_number(arg: &mut ScanArg<'_>, value: u64, prefix: &Prefix) -> Result<(), StringError> {
    match (arg, prefix.size()) {
        (ScanArg::LongLong(slot), Size::LongLong) => {
            **slot = value.cast_signed();
            Ok(())
        }
        (ScanArg::Int(slot), Size::Int) => {
            **slot = truncate_i32(value);
            Ok(())
        }
        (ScanArg::Short(slot), Size::Short) => {
            **slot = truncate_i16(value);
            Ok(())
        }
        _ => Err(StringError::ArgumentMismatch),
    }
}

/// Marks `start..end` in `set`.
fn mark(set: &mut [bool; 256], start: usize, end: usize) {
    for (index, member) in set.iter_mut().enumerate() {
        if (start..end).contains(&index) {
            *member = true;
        }
    }
}

impl Scanner<'_, '_, '_> {
    fn read_number(
        &mut self,
        base: u32,
        allow_prefix: bool,
        prefix: &Prefix,
        suppress: bool,
        width: usize,
    ) -> Result<bool, StringError> {
        let mut left = width;
        self.input.skip_space();
        let mut negative = false;
        if matches!(self.input.nch, b'-' | b'+') {
            negative = self.input.nch == b'-';
            consume(&mut self.input, &mut left);
        }
        let mut radix = base;
        let mut seen = false;
        if left > 0 && allow_prefix && self.input.nch == b'0' {
            consume(&mut self.input, &mut left);
            seen = true;
            if left > 0 && matches!(self.input.nch, b'x' | b'X') && matches!(base, 0 | 16) {
                radix = 16;
                consume(&mut self.input, &mut left);
                seen = false;
            } else if base == 0 {
                radix = 8;
            }
        } else if base == 0 {
            radix = 10;
        }
        while left > 0 && self.input.nch == b'0' {
            consume(&mut self.input, &mut left);
            seen = true;
        }
        let mut cur: u64 = 0;
        while left > 0 {
            let Some(d) = digit_value(self.input.nch).filter(|&d| d < radix) else {
                break;
            };
            cur = cur
                .wrapping_mul(u64::from(radix))
                .wrapping_add(u64::from(d));
            consume(&mut self.input, &mut left);
            seen = true;
        }
        if !seen {
            return Ok(false);
        }
        let value = if negative { cur.wrapping_neg() } else { cur };
        if !suppress {
            let arg = self.args.take()?;
            store_number(arg, value, prefix)?;
        }
        Ok(true)
    }

    fn read_word(&mut self, suppress: bool, width: usize, wide: bool) -> Result<bool, StringError> {
        let mut slot = if suppress {
            None
        } else {
            Some(self.args.take()?)
        };
        self.input.skip_space();
        let mut left = width;
        let mut count = 0usize;
        while left > 0 && self.input.nch != 0 && !is_space(self.input.nch) {
            put(&mut slot, count, self.input.nch, wide)?;
            count += 1;
            consume(&mut self.input, &mut left);
        }
        if count > 0 {
            put(&mut slot, count, 0, wide)?;
        }
        Ok(count > 0)
    }

    fn read_chars(
        &mut self,
        suppress: bool,
        width: usize,
        wide: bool,
    ) -> Result<bool, StringError> {
        let mut slot = if suppress {
            None
        } else {
            Some(self.args.take()?)
        };
        let mut left = width;
        let mut count = 0usize;
        while left > 0 && self.input.nch != 0 {
            put(&mut slot, count, self.input.nch, wide)?;
            count += 1;
            consume(&mut self.input, &mut left);
        }
        Ok(count > 0)
    }

    fn read_set(
        &mut self,
        fmt: &[u8],
        start: usize,
        suppress: bool,
        width: usize,
    ) -> Result<Step, StringError> {
        let mut set = [false; 256];
        let mut j = start + 1;
        let invert = at(fmt, j) == b'^';
        if invert {
            j += 1;
        }
        if at(fmt, j) == b']' {
            set[usize::from(b']')] = true;
            j += 1;
        }
        while at(fmt, j) != 0 && at(fmt, j) != b']' {
            let cur = at(fmt, j);
            if cur == b'-' && at(fmt, j + 1) != b']' {
                let prev = at(fmt, j - 1);
                let next = at(fmt, j + 1);
                if prev < next {
                    mark(&mut set, usize::from(prev) + 1, usize::from(next) + 1);
                } else {
                    mark(&mut set, usize::from(next), usize::from(prev));
                }
                j += 2;
            } else {
                set[usize::from(cur)] = true;
                j += 1;
            }
        }
        let mut slot = if suppress {
            None
        } else {
            Some(self.args.take()?)
        };
        let mut left = width;
        let mut count = 0usize;
        while left > 0 && self.input.nch != 0 {
            let member = set[usize::from(self.input.nch)];
            if member == invert {
                break;
            }
            put(&mut slot, count, self.input.nch, false)?;
            count += 1;
            consume(&mut self.input, &mut left);
        }
        put(&mut slot, count, 0, false)?;
        Ok(Step {
            matched: count > 0,
            suppress,
            end: j,
        })
    }

    fn conversion(&mut self, fmt: &[u8], start: usize) -> Result<Step, StringError> {
        let mut p = start;
        let suppress = at(fmt, p) == b'*';
        if suppress {
            p += 1;
        }
        let mut width_value: usize = 0;
        while at(fmt, p).is_ascii_digit() {
            width_value = width_value
                .saturating_mul(10)
                .saturating_add(usize::from(at(fmt, p) - b'0'));
            p += 1;
        }
        let width = if width_value == 0 {
            usize::MAX
        } else {
            width_value
        };
        let mut prefix = Prefix::default();
        loop {
            match at(fmt, p) {
                b'h' => {
                    prefix.short = prefix.short.saturating_add(1);
                    p += 1;
                }
                b'l' => {
                    if at(fmt, p + 1) == b'l' {
                        prefix.long_long = true;
                        p += 1;
                    }
                    prefix.long = true;
                    p += 1;
                }
                b'w' => {
                    prefix.wide = true;
                    p += 1;
                }
                b'I' => {
                    if at(fmt, p + 1) == b'6' && at(fmt, p + 2) == b'4' {
                        prefix.long_long = true;
                        p += 3;
                    } else {
                        p += 1;
                    }
                }
                _ => break,
            }
        }
        let t = at(fmt, p);
        let matched = match t {
            b'p' | b'P' => {
                prefix.long_long = true;
                self.read_number(16, false, &prefix, suppress, width)?
            }
            b'x' | b'X' => self.read_number(16, true, &prefix, suppress, width)?,
            b'o' => self.read_number(8, true, &prefix, suppress, width)?,
            b'u' | b'd' => self.read_number(10, true, &prefix, suppress, width)?,
            b'i' => self.read_number(0, true, &prefix, suppress, width)?,
            b's' | b'S' => {
                let word_wide = prefix.wide || prefix.long || (t == b'S' && prefix.short == 0);
                self.read_word(suppress, width, word_wide)?
            }
            b'c' | b'C' => {
                let char_wide = prefix.wide || prefix.long || (t == b'C' && prefix.short == 0);
                let chars = if width_value == 0 { 1 } else { width_value };
                self.read_chars(suppress, chars, char_wide)?
            }
            b'[' => return self.read_set(fmt, p, suppress, width),
            b'n' => {
                if !suppress {
                    let count = i32::try_from(self.input.pos.saturating_sub(1))
                        .map_err(|_| StringError::TooLarge)?;
                    let arg = self.args.take()?;
                    match arg {
                        ScanArg::Int(slot) => **slot = count,
                        _ => return Err(StringError::ArgumentMismatch),
                    }
                }
                return Ok(Step {
                    matched: true,
                    suppress: true,
                    end: p,
                });
            }
            0 => {
                return Ok(Step {
                    matched: false,
                    suppress,
                    end: p,
                });
            }
            _ => {
                self.input.skip_space();
                let hit = self.input.nch == t;
                if hit {
                    self.input.advance();
                }
                return Ok(Step {
                    matched: hit,
                    suppress: true,
                    end: p,
                });
            }
        };
        Ok(Step {
            matched,
            suppress,
            end: p,
        })
    }
}

/// Parses `input` according to `format`, storing results in `args`, as `sscanf`.
///
/// Returns the number of conversions stored. Returns -1 if the input is empty. Returns 0 for an empty format. A conversion this port does not implement, such as `%f`, ends the scan and returns the count so far, as C does with an unmatched format.
///
/// # Errors
///
/// Returns [`StringError::MissingArgument`] if there are fewer arguments than stored conversions. Returns [`StringError::ArgumentMismatch`] if an argument type does not match its conversion. Returns [`StringError::OutOfBounds`] if a destination buffer is too short for the output.
pub fn sscanf(input: &[u8], format: &[u8], args: &mut [ScanArg<'_>]) -> Result<i32, StringError> {
    let fmt = c_str(format);
    if fmt.is_empty() {
        return Ok(0);
    }
    let mut scanner = Scanner {
        input: Input {
            bytes: input,
            pos: 0,
            nch: 0,
        },
        args: Args {
            items: args,
            next: 0,
        },
    };
    scanner.input.advance();
    if scanner.input.nch == 0 {
        return Ok(-1);
    }
    let mut rd: usize = 0;
    let mut fi = 0;
    while at(fmt, fi) != 0 {
        let f = at(fmt, fi);
        if is_space(f) {
            scanner.input.skip_space();
        } else if f == b'%' {
            let step = scanner.conversion(fmt, fi + 1)?;
            if !step.matched {
                break;
            }
            if !step.suppress {
                rd += 1;
            }
            fi = step.end;
        } else if scanner.input.nch == f {
            scanner.input.advance();
        } else {
            break;
        }
        fi += 1;
    }
    i32::try_from(rd).map_err(|_| StringError::TooLarge)
}

/// Copies `part` into an optional buffer with its terminator. `None` discards the part.
fn copy_part(out: Option<&mut [u8]>, part: &[u8]) -> Result<(), StringError> {
    let Some(buf) = out else {
        return Ok(());
    };
    if part.len() >= buf.len() {
        return Err(StringError::Range);
    }
    write_cstr(buf, part)
}

/// Splits `inpath` into the four optional outputs. Parts that are absent are written as empty strings.
fn split_into(inpath: &[u8], outputs: &mut [Option<&mut [u8]>; 4]) -> Result<(), StringError> {
    let text = c_str(inpath);
    let [drive, dir, fname, ext] = outputs;
    let (drive_text, after_drive): (&[u8], &[u8]) = if at(text, 1) == b':' {
        text.split_at_checked(2).unwrap_or((text, &[]))
    } else {
        (&[], text)
    };
    let (dir_text, after_dir): (&[u8], &[u8]) =
        match after_drive.iter().rposition(|&b| b == b'/' || b == b'\\') {
            Some(i) => after_drive
                .split_at_checked(i + 1)
                .unwrap_or((after_drive, &[])),
            None => (&[], after_drive),
        };
    let fend = after_dir
        .iter()
        .rposition(|&b| b == b'.')
        .unwrap_or(after_dir.len());
    let (fname_text, ext_text): (&[u8], &[u8]) =
        after_dir.split_at_checked(fend).unwrap_or((after_dir, &[]));
    copy_part(drive.as_deref_mut(), drive_text)?;
    copy_part(dir.as_deref_mut(), dir_text)?;
    copy_part(fname.as_deref_mut(), fname_text)?;
    copy_part(ext.as_deref_mut(), ext_text)
}

/// Splits a path into drive, directory, file name and extension, as `_splitpath_s`.
///
/// A `None` output is skipped. Each output is written as a NUL-terminated string.
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] if any provided output is empty. Returns [`StringError::Range`] if a part does not fit, in which case every provided output is cleared.
pub fn splitpath_s(
    inpath: &[u8],
    drive: Option<&mut [u8]>,
    dir: Option<&mut [u8]>,
    fname: Option<&mut [u8]>,
    ext: Option<&mut [u8]>,
) -> Result<(), StringError> {
    let mut outputs = [drive, dir, fname, ext];
    if outputs.iter().flatten().any(|out| out.is_empty()) {
        return Err(StringError::InvalidParameter);
    }
    let result = split_into(inpath, &mut outputs);
    if result.is_err() {
        for out in outputs.iter_mut().flatten() {
            clear_first(out);
        }
    }
    result
}

/// Limits an optional output to its first `len` bytes. Used for the fixed-size `_splitpath` buffers.
fn sized(out: Option<&mut [u8]>, len: usize) -> Result<Option<&mut [u8]>, StringError> {
    out.map(|buf| buf.get_mut(..len).ok_or(StringError::OutOfBounds))
        .transpose()
}

/// Splits a path into its parts with the fixed buffer sizes of `_splitpath`: 3 bytes for the drive and 256 for the other parts.
///
/// # Errors
///
/// Returns [`StringError::OutOfBounds`] if a buffer is shorter than its fixed size. Returns the errors of [`splitpath_s`] otherwise.
pub fn splitpath(
    inpath: &[u8],
    drive: Option<&mut [u8]>,
    dir: Option<&mut [u8]>,
    fname: Option<&mut [u8]>,
    ext: Option<&mut [u8]>,
) -> Result<(), StringError> {
    splitpath_s(
        inpath,
        sized(drive, 3)?,
        sized(dir, 256)?,
        sized(fname, 256)?,
        sized(ext, 256)?,
    )
}

/// Returns `s` as a string, or an empty string when it is NULL.
fn text_or_empty(s: Option<&[u8]>) -> &[u8] {
    match s {
        Some(text) => c_str(text),
        None => &[],
    }
}

/// Joins the parts of a path as `_makepath_s` does.
fn makepath_text(drive: &[u8], dir: &[u8], fname: &[u8], ext: &[u8]) -> Vec<u8> {
    let mut text = Vec::new();
    if let Some(&letter) = drive.first() {
        text.push(letter);
        text.push(b':');
    }
    if let Some(&last) = dir.last() {
        text.extend_from_slice(dir);
        if last != b'/' && last != b'\\' {
            text.push(b'\\');
        }
    }
    text.extend_from_slice(fname);
    if let Some(&first) = ext.first() {
        if first != b'.' {
            text.push(b'.');
        }
        text.extend_from_slice(ext);
    }
    text
}

/// Joins a drive, directory, file name and extension into `path`, as `_makepath_s`.
///
/// A NULL part is treated as empty. If the result does not fit, `path` is cleared to an empty string.
///
/// # Errors
///
/// Returns [`StringError::InvalidParameter`] if `path` is NULL or empty. Returns [`StringError::Range`] if the joined path does not fit.
pub fn makepath_s(
    path: Option<&mut [u8]>,
    drive: Option<&[u8]>,
    dir: Option<&[u8]>,
    fname: Option<&[u8]>,
    ext: Option<&[u8]>,
) -> Result<(), StringError> {
    let Some(out) = path.filter(|p| !p.is_empty()) else {
        return Err(StringError::InvalidParameter);
    };
    let text = makepath_text(
        text_or_empty(drive),
        text_or_empty(dir),
        text_or_empty(fname),
        text_or_empty(ext),
    );
    if text.len() >= out.len() {
        clear_first(out);
        return Err(StringError::Range);
    }
    write_cstr(out, &text)
}
