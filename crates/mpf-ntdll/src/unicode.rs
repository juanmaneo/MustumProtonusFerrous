//! RTL unicode strings, mirroring `dlls/ntdll/rtlstr.c` / `unicode.c`.

use crate::ntstatus::{self, NtStatus};
use std::fmt;

/// Win32 ABI view of a unicode string (`UNICODE_STRING` in winnt.h).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct UnicodeString {
    pub length: u16,
    pub maximum_length: u16,
    pub buffer: *mut u16,
}

/// Safe, owned UTF-16 string backing the FFI view above.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WideString {
    inner: Vec<u16>,
}

impl WideString {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_utf8(s: &str) -> Self {
        Self {
            inner: s.encode_utf16().collect(),
        }
    }

    pub fn from_slice(s: &[u16]) -> Self {
        Self { inner: s.to_vec() }
    }

    pub fn as_slice(&self) -> &[u16] {
        &self.inner
    }

    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }

    /// Byte length, as stored in `UNICODE_STRING.Length` (excludes terminator).
    pub fn byte_len(&self) -> usize {
        self.inner.len() * 2
    }

    /// Mirrors `RtlInitUnicodeString`: Length excludes the NUL terminator.
    pub fn rtl_init(&self) -> UnicodeString {
        let len = self.byte_len() as u16;
        UnicodeString {
            length: len,
            maximum_length: len.saturating_add(2),
            buffer: self.inner.as_ptr() as *mut u16,
        }
    }

    /// Mutable ABI view, for APIs that write into the buffer.
    pub fn as_unicode_string_mut(&mut self) -> UnicodeString {
        let len = self.byte_len() as u16;
        UnicodeString {
            length: len,
            maximum_length: len.saturating_add(2),
            buffer: self.inner.as_mut_ptr(),
        }
    }

    /// Mirrors `RtlCompareUnicodeString`: compares the common prefix, then
    /// falls back to length comparison. Returns <0, 0, >0.
    pub fn compare(&self, other: &Self) -> i32 {
        let n = self.inner.len().min(other.inner.len());
        for i in 0..n {
            let (a, b) = (self.inner[i], other.inner[i]);
            if a != b {
                return a as i32 - b as i32;
            }
        }
        self.inner.len() as i32 - other.inner.len() as i32
    }

    /// Case-insensitive equality (ASCII + Latin-1 fold), like
    /// `RtlEqualUnicodeString` with `IgnoreCase = TRUE` for the BMP subset
    /// we currently support.
    pub fn equals_ignore_case(&self, other: &Self) -> bool {
        if self.inner.len() != other.inner.len() {
            return false;
        }
        self.inner
            .iter()
            .zip(other.inner.iter())
            .all(|(a, b)| fold(*a) == fold(*b))
    }

    pub fn to_string_lossy(&self) -> String {
        self.inner
            .iter()
            .filter_map(|&c| char::from_u32(c as u32))
            .collect()
    }
}

fn fold(c: u16) -> u16 {
    match c {
        0x41..=0x5A => c + 0x20,              // A-Z -> a-z
        0xC0..=0xDE if c != 0xD7 => c + 0x20, // Latin-1 upper (excl. multiplication sign)
        _ => c,
    }
}

pub fn rtl_compare_unicode_strings(a: &WideString, b: &WideString) -> i32 {
    a.compare(b)
}

pub fn rtl_equal_unicode_string_ignore_case(a: &WideString, b: &WideString) -> bool {
    a.equals_ignore_case(b)
}

/// RtlEqualUnicodeString with IgnoreCase = FALSE.
pub fn rtl_equal_unicode_string(a: &WideString, b: &WideString) -> bool {
    a == b
}

/// Searches `main` using `search_chars`, like `RtlFindCharInUnicodeString`.
///
/// Flags 0 and 1 find a character present in `search_chars` from the start
/// and end respectively; flags 2 and 3 find a character absent from it. On
/// success, `position` is a byte offset: forward searches report the position
/// after the match, while reverse searches report the position before it.
/// A not-found result sets `position` to zero. Invalid flags return
/// `STATUS_NOT_FOUND` without changing `position`, matching ntdll.
pub fn rtl_find_char_in_unicode_string(
    flags: i32,
    main: &WideString,
    search_chars: &WideString,
    position: &mut u16,
) -> NtStatus {
    let is_member = |unit: &u16| search_chars.inner.contains(unit);
    let found = match flags {
        0 => main.inner.iter().position(is_member),
        1 => main.inner.iter().rposition(is_member),
        2 => main.inner.iter().position(|unit| !is_member(unit)),
        3 => main.inner.iter().rposition(|unit| !is_member(unit)),
        _ => return ntstatus::STATUS_NOT_FOUND,
    };

    match found {
        Some(index) => {
            let byte_offset = match flags {
                0 | 2 => (index + 1) * 2,
                1 | 3 => index * 2,
                _ => unreachable!(),
            };
            *position = byte_offset as u16;
            ntstatus::STATUS_SUCCESS
        }
        None => {
            *position = 0;
            ntstatus::STATUS_NOT_FOUND
        }
    }
}

/// RtlCopyUnicodeString: copies `src` into `dst` (truncating at dst's
/// current capacity, like copying into a fixed UNICODE_STRING buffer).
/// Returns STATUS_BUFFER_OVERFLOW when truncated, STATUS_SUCCESS otherwise.
pub fn rtl_copy_unicode_string(dst: &mut WideString, src: &WideString) -> NtStatus {
    let cap = dst.inner.capacity();
    let n = src.len().min(cap);
    dst.inner.clear();
    dst.inner.extend_from_slice(&src.inner[..n]);
    if n < src.len() {
        ntstatus::STATUS_BUFFER_OVERFLOW
    } else {
        ntstatus::STATUS_SUCCESS
    }
}

/// RtlAppendUnicodeStringToString: appends `src` to `dst`.
pub fn rtl_append_unicode_string_to_string(dst: &mut WideString, src: &WideString) -> NtStatus {
    dst.inner.extend_from_slice(src.as_slice());
    ntstatus::STATUS_SUCCESS
}

/// RtlAppendUnicodeToString: appends a single char.
pub fn rtl_append_unicode_to_string(dst: &mut WideString, c: u16) -> NtStatus {
    dst.inner.push(c);
    ntstatus::STATUS_SUCCESS
}

/// RtlDuplicateUnicodeString.
pub fn rtl_duplicate_unicode_string(src: &WideString) -> WideString {
    src.clone()
}

/// RtlUpcaseUnicodeChar (ASCII + Latin-1 subset).
pub fn rtl_upcase_unicode_char(c: u16) -> u16 {
    match c {
        0x61..=0x7A => c - 0x20,
        0xE0..=0xFE if c != 0xF7 => c - 0x20,
        _ => c,
    }
}

/// RtlDowncaseUnicodeChar (ASCII + Latin-1 subset).
pub fn rtl_downcase_unicode_char(c: u16) -> u16 {
    fold(c)
}

/// RtlUpcaseUnicodeString: returns an uppercased copy.
pub fn rtl_upcase_unicode_string(src: &WideString) -> WideString {
    WideString::from_slice(
        &src.inner
            .iter()
            .map(|&c| rtl_upcase_unicode_char(c))
            .collect::<Vec<_>>(),
    )
}

/// RtlUnicodeStringToAnsiString: maps each UTF-16 unit to one byte
/// (units above 0xFF become b'?'), like the ANSI code page truncation.
pub fn rtl_unicode_string_to_ansi_string(src: &WideString) -> Vec<u8> {
    src.inner
        .iter()
        .map(|&c| if c <= 0xFF { c as u8 } else { b'?' })
        .collect()
}

/// RtlAnsiStringToUnicodeString.
pub fn rtl_ansi_string_to_unicode_string(bytes: &[u8]) -> WideString {
    WideString::from_slice(&bytes.iter().map(|&b| b as u16).collect::<Vec<_>>())
}

const RADIX_DIGITS: &[u8; 16] = b"0123456789ABCDEF";

/// Errors from the integer conversions; `status` gives the NTSTATUS ntdll returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntegerError {
    InvalidBase(u32),
    BufferOverflow { required: usize },
}

impl IntegerError {
    pub fn status(self) -> NtStatus {
        match self {
            Self::InvalidBase(_) => ntstatus::STATUS_INVALID_PARAMETER,
            Self::BufferOverflow { .. } => ntstatus::STATUS_BUFFER_OVERFLOW,
        }
    }
}

impl fmt::Display for IntegerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBase(base) => write!(f, "invalid conversion base {base}"),
            Self::BufferOverflow { required } => {
                write!(f, "buffer too small: {required} units required")
            }
        }
    }
}

impl std::error::Error for IntegerError {}

fn validate_base(base: u32) -> Result<u32, IntegerError> {
    match base {
        2 | 8 | 10 | 16 => Ok(base),
        _ => Err(IntegerError::InvalidBase(base)),
    }
}

fn split_radix_prefix(digits: &[u16]) -> Option<(u32, &[u16])> {
    let [zero, marker, rest @ ..] = digits else {
        return None;
    };
    if *zero != u16::from(b'0') {
        return None;
    }
    let radix = match u8::try_from(*marker).ok()? {
        b'b' => 2,
        b'o' => 8,
        b'x' => 16,
        _ => return None,
    };
    Some((radix, rest))
}

/// RtlUnicodeStringToInteger: `base` 0 selects 10 unless a `0b`/`0o`/`0x`
/// prefix follows the sign. Parsing stops at the first non-digit, and the
/// result keeps only the low 32 bits.
pub fn rtl_unicode_string_to_integer(s: &WideString, base: u32) -> Result<u32, IntegerError> {
    let units = s.as_slice();
    let start = units.iter().position(|&c| c > 0x20).unwrap_or(units.len());
    let body = &units[start..];
    let (negative, unsigned) = match body.first() {
        Some(&c) if c == u16::from(b'-') => (true, &body[1..]),
        Some(&c) if c == u16::from(b'+') => (false, &body[1..]),
        _ => (false, body),
    };
    let (radix, digits) = if base == 0 {
        split_radix_prefix(unsigned).unwrap_or((10, unsigned))
    } else {
        (validate_base(base)?, unsigned)
    };
    let mut total: u32 = 0;
    for &unit in digits {
        let Some(digit) = char::from_u32(u32::from(unit)).and_then(|c| c.to_digit(radix)) else {
            break;
        };
        total = total.wrapping_mul(radix).wrapping_add(digit);
    }
    Ok(if negative {
        total.wrapping_neg()
    } else {
        total
    })
}

/// RtlIntegerToUnicodeString: base 0 selects 10. `maximum_chars` is the
/// destination's MaximumLength in UTF-16 units; one unit is kept for the
/// terminator, so the result must be shorter than it.
pub fn rtl_integer_to_unicode_string(
    value: u32,
    base: u32,
    maximum_chars: usize,
) -> Result<WideString, IntegerError> {
    let radix = if base == 0 { 10 } else { validate_base(base)? };
    let mut rest = value;
    let mut digits = Vec::new();
    loop {
        digits.push(u16::from(RADIX_DIGITS[(rest % radix) as usize]));
        rest /= radix;
        if rest == 0 {
            break;
        }
    }
    digits.reverse();
    let required = digits.len() + 1;
    if required > maximum_chars {
        return Err(IntegerError::BufferOverflow { required });
    }
    Ok(WideString::from_slice(&digits))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_char_modes_match_wine_offsets() {
        let main = WideString::from_utf8("This is a String");
        let search = WideString::from_utf8("String");
        let mut position = 12345;

        assert_eq!(
            rtl_find_char_in_unicode_string(0, &main, &search, &mut position),
            ntstatus::STATUS_SUCCESS
        );
        assert_eq!(position, 6);
        assert_eq!(
            rtl_find_char_in_unicode_string(1, &main, &search, &mut position),
            ntstatus::STATUS_SUCCESS
        );
        assert_eq!(position, 30);
        assert_eq!(
            rtl_find_char_in_unicode_string(2, &main, &search, &mut position),
            ntstatus::STATUS_SUCCESS
        );
        assert_eq!(position, 2);
        assert_eq!(
            rtl_find_char_in_unicode_string(3, &main, &search, &mut position),
            ntstatus::STATUS_SUCCESS
        );
        assert_eq!(position, 18);
    }

    #[test]
    fn find_char_handles_misses_empty_sets_and_invalid_flags() {
        let main = WideString::from_utf8("abcdefghijklmnopqrstuvwxyz");
        let no_match = WideString::from_utf8("123");
        let empty = WideString::new();
        let mut position = 12345;

        assert_eq!(
            rtl_find_char_in_unicode_string(0, &main, &no_match, &mut position),
            ntstatus::STATUS_NOT_FOUND
        );
        assert_eq!(position, 0);
        assert_eq!(
            rtl_find_char_in_unicode_string(2, &main, &empty, &mut position),
            ntstatus::STATUS_SUCCESS
        );
        assert_eq!(position, 2);
        assert_eq!(
            rtl_find_char_in_unicode_string(3, &main, &empty, &mut position),
            ntstatus::STATUS_SUCCESS
        );
        assert_eq!(position, 50);

        position = 12345;
        assert_eq!(
            rtl_find_char_in_unicode_string(4, &main, &empty, &mut position),
            ntstatus::STATUS_NOT_FOUND
        );
        assert_eq!(position, 12345);
    }

    #[test]
    fn rtl_init_lengths() {
        let s = WideString::from_utf8("abc");
        let u = s.rtl_init();
        assert_eq!(u.length, 6);
        assert_eq!(u.maximum_length, 8);
        assert!(!u.buffer.is_null());
    }

    #[test]
    fn compare_orders() {
        let a = WideString::from_utf8("abc");
        let b = WideString::from_utf8("abd");
        let c = WideString::from_utf8("ab");
        assert!(a.compare(&b) < 0);
        assert!(b.compare(&a) > 0);
        assert_eq!(a.compare(&a), 0);
        assert!(c.compare(&a) < 0);
    }

    #[test]
    fn ignore_case() {
        let a = WideString::from_utf8("Kernel32.DLL");
        let b = WideString::from_utf8("kernel32.dll");
        assert!(a.equals_ignore_case(&b));
        assert!(!a.equals_ignore_case(&WideString::from_utf8("kernel33.dll")));
    }

    #[test]
    fn utf8_roundtrip() {
        let s = WideString::from_utf8("héllo");
        assert_eq!(s.to_string_lossy(), "héllo");
        assert_eq!(s.len(), 5);
    }

    #[test]
    fn constructors_and_mutable_abi_view() {
        let empty = WideString::new();
        assert!(empty.is_empty());
        assert_eq!(empty.as_slice(), &[]);
        assert_eq!(empty.len(), 0);
        assert_eq!(empty.byte_len(), 0);

        let mut s = WideString::from_slice(&[b'A' as u16, 0xD800]);
        assert!(!s.is_empty());
        assert_eq!(s.as_slice(), &[b'A' as u16, 0xD800]);
        let view = s.as_unicode_string_mut();
        assert_eq!(view.length, 4);
        assert_eq!(view.maximum_length, 6);
        assert!(!view.buffer.is_null());
        assert_eq!(s.to_string_lossy(), "A");
    }

    #[test]
    fn comparisons_and_case_folding_cover_boundaries() {
        let empty = WideString::new();
        assert_eq!(empty.compare(&empty), 0);
        assert!(WideString::from_utf8("b").compare(&WideString::from_utf8("a")) > 0);
        assert!(WideString::from_utf8("é").equals_ignore_case(&WideString::from_utf8("É")));
        assert!(
            WideString::from_slice(&[0xD7]).equals_ignore_case(&WideString::from_slice(&[0xD7]))
        );
        assert!(
            !WideString::from_utf8("same").equals_ignore_case(&WideString::from_utf8("different"))
        );

        let a = WideString::from_utf8("same");
        let b = WideString::from_utf8("SAME");
        assert_eq!(rtl_compare_unicode_strings(&a, &a), 0);
        assert!(rtl_compare_unicode_strings(&a, &b) != 0);
        assert!(rtl_equal_unicode_string_ignore_case(&a, &b));
        assert!(!rtl_equal_unicode_string_ignore_case(
            &a,
            &WideString::new()
        ));
    }

    #[test]
    fn abi_maximum_length_saturates() {
        let s = WideString::from_slice(&vec![b'x' as u16; 32_767]);
        let view = s.rtl_init();
        assert_eq!(view.length, 65_534);
        assert_eq!(view.maximum_length, u16::MAX);
    }

    #[test]
    fn copy_append_duplicate() {
        let src = WideString::from_utf8("hello");
        let mut dst = WideString::from_utf8("XXXXXXXXXX"); // capacity >= 10
        assert_eq!(
            rtl_copy_unicode_string(&mut dst, &src),
            ntstatus::STATUS_SUCCESS
        );
        assert_eq!(dst, src);

        let mut small = WideString::new();
        small.inner.reserve_exact(2);
        assert_eq!(
            rtl_copy_unicode_string(&mut small, &src),
            ntstatus::STATUS_BUFFER_OVERFLOW
        );
        assert_eq!(small.len(), 2);

        let mut dst = WideString::from_utf8("ab");
        assert_eq!(
            rtl_append_unicode_string_to_string(&mut dst, &WideString::from_utf8("cd")),
            ntstatus::STATUS_SUCCESS
        );
        assert_eq!(dst.to_string_lossy(), "abcd");
        assert_eq!(
            rtl_append_unicode_to_string(&mut dst, b'e' as u16),
            ntstatus::STATUS_SUCCESS
        );
        assert_eq!(dst.to_string_lossy(), "abcde");
        assert_eq!(rtl_duplicate_unicode_string(&src), src);
    }

    fn wide(text: &str) -> WideString {
        WideString::from_utf8(text)
    }

    #[test]
    fn to_integer_base_10_sign_and_whitespace() {
        assert_eq!(rtl_unicode_string_to_integer(&wide("  42"), 10), Ok(42));
        assert_eq!(rtl_unicode_string_to_integer(&wide("\u{1}\n 5"), 10), Ok(5));
        assert_eq!(
            rtl_unicode_string_to_integer(&wide("\t-7xyz"), 10),
            Ok(-7i32 as u32)
        );
        assert_eq!(rtl_unicode_string_to_integer(&wide("+0010"), 10), Ok(10));
        assert_eq!(rtl_unicode_string_to_integer(&wide("+-5"), 10), Ok(0));
        assert_eq!(rtl_unicode_string_to_integer(&wide("-"), 10), Ok(0));
        assert_eq!(rtl_unicode_string_to_integer(&WideString::new(), 10), Ok(0));
        assert_eq!(rtl_unicode_string_to_integer(&wide("9a"), 10), Ok(9));
    }

    #[test]
    fn to_integer_base_0_detects_prefixes() {
        assert_eq!(rtl_unicode_string_to_integer(&wide("0x1F"), 0), Ok(0x1F));
        assert_eq!(
            rtl_unicode_string_to_integer(&wide("-0x10"), 0),
            Ok(-16i32 as u32)
        );
        assert_eq!(rtl_unicode_string_to_integer(&wide("0b101"), 0), Ok(5));
        assert_eq!(rtl_unicode_string_to_integer(&wide("0o17"), 0), Ok(15));
        assert_eq!(rtl_unicode_string_to_integer(&wide("0x"), 0), Ok(0));
        assert_eq!(rtl_unicode_string_to_integer(&wide("0b2"), 0), Ok(0));
        assert_eq!(rtl_unicode_string_to_integer(&wide("0X1F"), 0), Ok(0));
        assert_eq!(rtl_unicode_string_to_integer(&wide("0"), 0), Ok(0));
        assert_eq!(rtl_unicode_string_to_integer(&wide("077"), 0), Ok(77));
    }

    #[test]
    fn to_integer_explicit_radix_ignores_prefix_and_stops_at_bad_digit() {
        assert_eq!(rtl_unicode_string_to_integer(&wide("ff"), 16), Ok(255));
        assert_eq!(rtl_unicode_string_to_integer(&wide("FfZ"), 16), Ok(255));
        assert_eq!(rtl_unicode_string_to_integer(&wide("0xff"), 16), Ok(0));
        assert_eq!(rtl_unicode_string_to_integer(&wide("1012"), 2), Ok(5));
        assert_eq!(rtl_unicode_string_to_integer(&wide("0x10"), 8), Ok(0));
        assert_eq!(rtl_unicode_string_to_integer(&wide("0x10"), 10), Ok(0));
    }

    #[test]
    fn to_integer_rejects_invalid_base() {
        assert_eq!(
            rtl_unicode_string_to_integer(&wide("1"), 3),
            Err(IntegerError::InvalidBase(3))
        );
        assert_eq!(
            IntegerError::InvalidBase(3).status(),
            ntstatus::STATUS_INVALID_PARAMETER
        );
    }

    #[test]
    fn to_integer_wraps_to_low_32_bits() {
        assert_eq!(
            rtl_unicode_string_to_integer(&wide("4294967296"), 10),
            Ok(0)
        );
        assert_eq!(
            rtl_unicode_string_to_integer(&wide("4294967297"), 10),
            Ok(1)
        );
        assert_eq!(
            rtl_unicode_string_to_integer(&wide("0xFFFFFFFF"), 0),
            Ok(u32::MAX)
        );
    }

    #[test]
    fn to_integer_ignores_non_ascii_digits() {
        assert_eq!(rtl_unicode_string_to_integer(&wide("\u{0663}"), 10), Ok(0));
    }

    #[test]
    fn integer_to_unicode_formats_each_radix() {
        assert_eq!(
            rtl_integer_to_unicode_string(0, 10, 2)
                .unwrap()
                .to_string_lossy(),
            "0"
        );
        assert_eq!(
            rtl_integer_to_unicode_string(255, 16, 4)
                .unwrap()
                .to_string_lossy(),
            "FF"
        );
        assert_eq!(
            rtl_integer_to_unicode_string(255, 2, 9)
                .unwrap()
                .to_string_lossy(),
            "11111111"
        );
        assert_eq!(
            rtl_integer_to_unicode_string(42, 0, 3)
                .unwrap()
                .to_string_lossy(),
            "42"
        );
        assert_eq!(
            rtl_integer_to_unicode_string(u32::MAX, 10, 11)
                .unwrap()
                .to_string_lossy(),
            "4294967295"
        );
    }

    #[test]
    fn integer_to_unicode_rejects_invalid_base() {
        assert_eq!(
            rtl_integer_to_unicode_string(1, 7, 8),
            Err(IntegerError::InvalidBase(7))
        );
    }

    #[test]
    fn integer_to_unicode_reserves_room_for_terminator() {
        assert_eq!(
            rtl_integer_to_unicode_string(12345, 10, 5),
            Err(IntegerError::BufferOverflow { required: 6 })
        );
        assert_eq!(
            IntegerError::BufferOverflow { required: 6 }.status(),
            ntstatus::STATUS_BUFFER_OVERFLOW
        );
        assert_eq!(
            rtl_integer_to_unicode_string(12345, 10, 6)
                .unwrap()
                .to_string_lossy(),
            "12345"
        );
    }

    #[test]
    fn integer_error_messages() {
        assert_eq!(
            IntegerError::InvalidBase(3).to_string(),
            "invalid conversion base 3"
        );
        assert_eq!(
            IntegerError::BufferOverflow { required: 6 }.to_string(),
            "buffer too small: 6 units required"
        );
    }

    #[test]
    fn case_conversion_and_ansi_roundtrip() {
        assert_eq!(rtl_upcase_unicode_char(b'a' as u16), b'A' as u16);
        assert_eq!(rtl_downcase_unicode_char(b'Z' as u16), b'z' as u16);
        assert_eq!(rtl_upcase_unicode_char(0xE9), 0xC9); // é -> É
        let s = WideString::from_utf8("KERNEL32.Dll");
        assert_eq!(
            rtl_upcase_unicode_string(&s).to_string_lossy(),
            "KERNEL32.DLL"
        );
        assert!(rtl_equal_unicode_string(
            &s,
            &WideString::from_utf8("KERNEL32.Dll")
        ));
        assert!(!rtl_equal_unicode_string(
            &s,
            &WideString::from_utf8("kernel32.dll")
        ));

        let wide = WideString::from_utf8("abc");
        let ansi = rtl_unicode_string_to_ansi_string(&wide);
        assert_eq!(ansi, b"abc");
        assert_eq!(rtl_ansi_string_to_unicode_string(&ansi), wide);
        // Non-Latin-1 unit truncates to '?'.
        let wide2 = WideString::from_slice(&[0x20AC]); // €
        assert_eq!(rtl_unicode_string_to_ansi_string(&wide2), b"?");
    }
}
