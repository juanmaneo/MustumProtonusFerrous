//! Local document generation and owned data lifecycle from Wine 11.22's `about:` protocol.
//!
//! Source: <https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/mshtml/protocol.c>
//! Reference tests: `do_test_about_protocol` in
//! <https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/mshtml/tests/protocol.c>.
// Copyright 2005 Jacek Caban

use std::{collections::TryReserveError, error::Error, fmt, mem::size_of_val};

const ABOUT_SCHEME: &[u16] = &[0x61, 0x62, 0x6f, 0x75, 0x74, 0x3a];
const HTML_PREFIX: &[u8] = b"\xff\xfe<\0H\0T\0M\0L\0>\0";
const HTML_SUFFIX: &[u8] = b"<\0/\0H\0T\0M\0L\0>\0\0\0";
const S_OK: i32 = 0;
const S_FALSE: i32 = 1;
const E_NOTIMPL: i32 = 0x8000_4001u32 as i32;

/// MIME type reported by Wine's `about:` protocol for every generated document.
pub const ABOUT_MIME_TYPE: &str = "text/html";

/// Failure to generate an `about:` document into caller-owned storage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum AboutDocumentError {
    /// The output is too short; no bytes have been changed.
    BufferTooSmall {
        /// Complete document size in bytes, including BOM and terminating UTF-16 NUL.
        required: usize,
        /// Supplied output capacity in bytes.
        available: usize,
    },
}

impl fmt::Display for AboutDocumentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooSmall {
                required,
                available,
            } => write!(
                formatter,
                "about: document requires {required} output bytes, but only {available} are available"
            ),
        }
    }
}

impl Error for AboutDocumentError {}

/// Failure to prepare an owned `about:` protocol document.
#[derive(Debug)]
#[non_exhaustive]
pub enum AboutProtocolError {
    /// Storage could not be reserved; the original allocation error is retained.
    Allocation(TryReserveError),
    /// Second-pass generation failed; the original sizing error is retained. The
    /// buffer is sized by the first pass, so this is not reachable in practice.
    Document(AboutDocumentError),
}

impl fmt::Display for AboutProtocolError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Allocation(cause) => {
                write!(
                    formatter,
                    "could not allocate about: protocol data: {cause}"
                )
            }
            Self::Document(cause) => {
                write!(
                    formatter,
                    "could not generate about: protocol data: {cause}"
                )
            }
        }
    }
}

impl Error for AboutProtocolError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Allocation(cause) => Some(cause),
            Self::Document(cause) => Some(cause),
        }
    }
}

/// Owns a generated `about:` document and its byte-oriented read cursor.
///
/// Construction performs the local data portion of Wine's `AboutProtocol_Start`.
/// There is no unstarted state: reads cannot encounter Wine's null-data `E_FAIL`
/// branch. Dropping this object releases its document; [`Self::terminate`] does
/// not. This is not a COM object and does not bind, notify a sink, or render HTML.
#[derive(Debug)]
pub struct AboutProtocol {
    data: Vec<u8>,
    cursor: usize,
}

impl AboutProtocol {
    /// Generates and owns the document for `url`, initially positioned at byte zero.
    ///
    /// URL interpretation and bytes are exactly those of [`write_about_document`].
    /// The input is borrowed only during this call, not retained by the object.
    ///
    /// # Errors
    ///
    /// Returns [`AboutProtocolError::Allocation`] if storage cannot be reserved,
    /// or [`AboutProtocolError::Document`] if generation fails.
    pub fn new(url: &[u16]) -> Result<Self, AboutProtocolError> {
        let required_bytes = match write_about_document(url, &mut []) {
            Ok(written) => written,
            Err(AboutDocumentError::BufferTooSmall { required, .. }) => required,
        };
        let mut data = Vec::new();
        data.try_reserve_exact(required_bytes)
            .map_err(AboutProtocolError::Allocation)?;
        data.resize(required_bytes, 0);
        let data_length =
            write_about_document(url, &mut data).map_err(AboutProtocolError::Document)?;
        data.truncate(data_length);
        Ok(Self { data, cursor: 0 })
    }

    /// Replaces the document with one generated from `url` and resets the cursor.
    ///
    /// This is the local data portion of another successful `AboutProtocol_Start`,
    /// including after EOF or termination. There is no separate rewind/reset:
    /// Wine only resets its cursor when starting another document.
    ///
    /// # Errors
    ///
    /// Returns the same errors as [`Self::new`]. The old data and cursor remain
    /// unchanged on failure, matching Wine's allocation-before-replacement order.
    pub fn start(&mut self, url: &[u16]) -> Result<(), AboutProtocolError> {
        let replacement = Self::new(url)?;
        *self = replacement;
        Ok(())
    }

    /// Copies the next bytes and writes their count to `bytes_read`.
    ///
    /// Copies `min(output.len(), remaining_bytes)` bytes, advances by that count,
    /// and leaves the rest of `output` unchanged. Counts and the cursor use bytes,
    /// not UTF-16 units: odd-sized reads may split any unit, the BOM, or final NUL.
    /// Returns HRESULT `S_OK` (`0`) for every nonzero copy, even a short final read.
    /// Returns `S_FALSE` (`1`) with count zero at EOF or for an empty output slice;
    /// neither case advances the cursor. Repeated EOF reads remain `S_FALSE`.
    #[must_use]
    pub fn read(&mut self, output: &mut [u8], bytes_read: &mut usize) -> i32 {
        let count = output.len().min(self.data.len() - self.cursor);
        *bytes_read = count;
        if count == 0 {
            return S_FALSE;
        }
        output[..count].copy_from_slice(&self.data[self.cursor..self.cursor + count]);
        self.cursor += count;
        S_OK
    }

    /// Returns HRESULT `S_OK` (`0`) without changing data or the cursor.
    ///
    /// Wine's `InternetProtocol_Terminate` ignores all `options`, does not free
    /// the document, and does not prevent further reads or starts. Repeated calls
    /// have the same no-op behavior; only dropping the object frees its data.
    #[must_use]
    pub fn terminate(&self, _options: u32) -> i32 {
        S_OK
    }

    /// Returns HRESULT `E_NOTIMPL` (`0x80004001`) without changing anything.
    ///
    /// Like Wine's `InternetProtocol_Seek`, this ignores every offset and origin,
    /// leaves a supplied new-position output untouched, and never resets the
    /// cursor. `None` represents an absent new-position output.
    #[must_use]
    pub fn seek(&self, _offset: i64, _origin: u32, _new_position: Option<&mut u64>) -> i32 {
        E_NOTIMPL
    }
}

/// Writes Wine's local `about:` HTML document as UTF-16LE bytes.
///
/// `url` contains UTF-16 code units, with or without a terminating NUL. As with
/// Wine's wide-string input, the first NUL ends the URL; subsequent units are
/// ignored. Only the case-sensitive `about:` prefix selects text. Exact `blank`,
/// an empty payload, and URLs without that prefix produce an empty document.
/// Other payloads are copied verbatim, including unpaired surrogates: no HTML
/// escaping, percent decoding, query/fragment removal, or Unicode repair occurs.
/// The output is a BOM, `<HTML>`, the selected text, `</HTML>`, and a UTF-16 NUL.
/// Its MIME type is [`ABOUT_MIME_TYPE`].
///
/// Returns the byte count written, including the BOM and NUL. Unused output bytes
/// are unchanged. This operation allocates nothing and is bounded by the supplied
/// slices; it performs no COM binding, sink notification, OS access, or rendering.
/// The caller must supply a URL, not an unbounded native pointer.
///
/// # Errors
///
/// Returns [`AboutDocumentError::BufferTooSmall`] with the complete required size
/// if `output` cannot hold the document. The entire output remains unchanged on
/// error, so callers may use an empty output slice to determine the required size.
pub fn write_about_document(url: &[u16], output: &mut [u8]) -> Result<usize, AboutDocumentError> {
    let url_length = url.iter().take_while(|unit| **unit != 0).count();
    let terminated_url = &url[..url_length];
    let document_text = match terminated_url.strip_prefix(ABOUT_SCHEME) {
        Some(payload) if !payload.iter().copied().eq("blank".encode_utf16()) => payload,
        _ => &[],
    };
    let text_bytes = size_of_val(document_text);
    // A valid u16 slice occupies at most isize::MAX bytes, so the fixed framing fits usize too.
    let required_bytes = HTML_PREFIX.len() + text_bytes + HTML_SUFFIX.len();
    if output.len() < required_bytes {
        return Err(AboutDocumentError::BufferTooSmall {
            required: required_bytes,
            available: output.len(),
        });
    }

    let (prefix_output, remaining_output) =
        output[..required_bytes].split_at_mut(HTML_PREFIX.len());
    let (text_output, suffix_output) = remaining_output.split_at_mut(text_bytes);
    prefix_output.copy_from_slice(HTML_PREFIX);
    for (destination, unit) in text_output
        .as_chunks_mut::<2>()
        .0
        .iter_mut()
        .zip(document_text)
    {
        destination.copy_from_slice(&unit.to_le_bytes());
    }
    suffix_output.copy_from_slice(HTML_SUFFIX);
    Ok(required_bytes)
}
