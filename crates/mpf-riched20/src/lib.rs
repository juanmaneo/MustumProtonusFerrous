//! Safe, dependency-free ports of deterministic Wine `dlls/riched20` algorithms.
//!
//! # Ported
//! - `reader.c`: [`rtf_char_to_hex`], the complete 691-entry `rtfKey` table and lookup,
//!   token identifiers from `rtf.h`, the RTF/plain-text tokenizer, pushback, group skipping,
//!   line tracking, and the fixed charset-to-codepage mapping. See [`reader`] and [`keys`].
//! - `writer.c`: RTF text escaping (including UTF-8 chunk boundaries), hex data, explicit
//!   header serialization, font/colour tables and character-property deltas. See [`writer`].
//! - `style.c`: the complete field/mask transformation of `ME_ApplyStyle` in [`charformat`].
//! - `string.c`/`editor.h`: `ME_WordBreakProc`, `ME_IsWSpace`, `ME_GetOptimalBuffer` in [`wordbreak`].
//! - `editor.c`: URL neutrality, candidate scanning and case-sensitive URL prefixes in [`url`].
//!
//! # Skipped
//! - COM, window messages, editor/run/paragraph state, GDI rendering, clipboard and OLE.
//! - RTF destination interpreters (font/colour/style readers), document text extraction,
//!   callbacks, editor attribute hooks, pictures, tables and paragraph numbering.
//! - PARAFORMAT merging, ANSI CHARFORMAT conversion, style interning and font caches.
//! - Writer document traversal, paragraph/table/picture serialization and stream callbacks.
//!
//! # Divergences
//! - Slice/value APIs replace pointers and OS state. No Win32 ABI, allocations-failing-as-NULL,
//!   best-fit conversion, OS locale lookup or `TranslateCharsetInfo` fallback is emulated.
//!   The writer takes an encoder and explicit codepage/language; unknown charsets map to 0.
//! - Token spelling uses a growable vector instead of C's 1024-byte buffer. Unused major/minor
//!   fields are -1 rather than stale state; parameters wrap explicitly on overflow (undefined
//!   in C). Double pushback, pushback before a token/after EOF/in text mode return false.
//! - Format face names are length-delimited UTF-16, not fixed NUL-terminated arrays. Callers
//!   supply the logical name without its terminator. Empty font lookup and empty encodings
//!   have defined results instead of out-of-bounds/uninitialized reads.
//! - URL scanning treats the supplied slice as one complete run, without cursor bookkeeping.
//!   Word-break lengths/left offsets are bounded by the slice; invalid delimiter offsets
//!   return zero. Buffer-size overflow returns None; negative output offsets use i64 negation.
//! - Preserved quirks include first-match `caps` lookup, NUL-to-space input conversion,
//!   signed Unicode escapes, unsigned negative spacing output, and non-Unicode word whitespace.
//!   Tests cite C routines separately from Windows editor expectations (which can differ).

#![forbid(unsafe_code)]

pub mod charformat;
pub mod keys;
pub mod reader;
pub mod rtf;
pub mod string;
pub mod url;
pub mod wordbreak;
pub mod writer;

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;

/// Converts an input byte using Wine's `RTFCharToHex` arithmetic.
///
/// ASCII uppercase letters are folded to lowercase; ASCII digits map to 0–9,
/// and all other bytes follow the source helper's `c - 'a' + 10` calculation.
pub const fn rtf_char_to_hex(byte: u8) -> i32 {
    let byte = if byte.is_ascii_uppercase() {
        byte + (b'a' - b'A')
    } else {
        byte
    };

    if byte.is_ascii_digit() {
        (byte - b'0') as i32
    } else {
        (byte as i32) - (b'a' as i32) + 10
    }
}
