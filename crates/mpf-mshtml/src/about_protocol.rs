//! Local document generation from Wine 11.22's `AboutProtocol_Start`.
//!
//! Source: <https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/mshtml/protocol.c>
//! Reference tests: `do_test_about_protocol` in
//! <https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/mshtml/tests/protocol.c>.
// Copyright 2005 Jacek Caban

use std::{error::Error, fmt, mem::size_of_val};

const ABOUT_SCHEME: &[u16] = &[0x61, 0x62, 0x6f, 0x75, 0x74, 0x3a];
const HTML_PREFIX: &[u8] = b"\xff\xfe<\0H\0T\0M\0L\0>\0";
const HTML_SUFFIX: &[u8] = b"<\0/\0H\0T\0M\0L\0>\0\0\0";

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
