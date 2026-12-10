use std::error::Error;
use std::fmt;
use std::io::{self, Read, Write};
use std::num::TryFromIntError;

use crate::il_get_size;

/// Failure to read or write a length-prefixed PIDL stream record.
#[derive(Debug)]
#[non_exhaustive]
pub enum PidlStreamError {
    /// The payload is not a complete, structurally valid, terminated PIDL.
    InvalidPidl,
    /// The terminated PIDL cannot fit in the record's 16-bit byte count.
    TooLarge {
        /// Size of the terminated PIDL, excluding any trailing input bytes.
        size: usize,
        /// The failed conversion to the record's 16-bit byte count.
        source: TryFromIntError,
    },
    /// The underlying stream failed, including premature EOF or a zero-byte write.
    Io(io::Error),
}

impl PidlStreamError {
    /// Returns the underlying I/O kind, `InvalidData` for malformed PIDLs,
    /// or `InvalidInput` for PIDLs too large to serialize.
    #[must_use]
    pub fn kind(&self) -> io::ErrorKind {
        match self {
            Self::InvalidPidl => io::ErrorKind::InvalidData,
            Self::TooLarge { .. } => io::ErrorKind::InvalidInput,
            Self::Io(error) => error.kind(),
        }
    }

    /// Returns the original OS error code, if the underlying I/O error has one.
    #[must_use]
    pub fn raw_os_error(&self) -> Option<i32> {
        match self {
            Self::Io(error) => error.raw_os_error(),
            Self::InvalidPidl | Self::TooLarge { .. } => None,
        }
    }
}

impl fmt::Display for PidlStreamError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPidl => formatter.write_str("invalid or unterminated PIDL payload"),
            Self::TooLarge { size, .. } => {
                write!(
                    formatter,
                    "PIDL size {size} exceeds the 16-bit stream length"
                )
            }
            Self::Io(error) => write!(formatter, "PIDL stream I/O failed: {error}"),
        }
    }
}

impl Error for PidlStreamError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::TooLarge { source, .. } => Some(source),
            Self::InvalidPidl => None,
        }
    }
}

impl From<io::Error> for PidlStreamError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Writes one record in Wine's `ILSaveToStream` wire format.
///
/// A little-endian 16-bit byte count precedes the PIDL, including its two-byte
/// terminator. `None` writes just a zero count (a null PIDL); `Some(&[0, 0])`
/// writes a count of two and the desktop PIDL. Bytes after the first PIDL
/// terminator in the input are ignored, as with `ILGetSize`.
///
/// The payload is structurally validated before any writes. Item contents are
/// opaque: no shell item types, names, filesystem objects, or COM objects are
/// interpreted. The stream is neither flushed nor rewound.
///
/// # Errors
///
/// Returns [`PidlStreamError::InvalidPidl`] for a malformed or unterminated
/// PIDL, [`PidlStreamError::TooLarge`] if its terminated size exceeds `u16::MAX`,
/// or [`PidlStreamError::Io`] if either the header or payload cannot be fully
/// written. Unlike Wine's narrowing conversion, oversized lengths are rejected
/// rather than truncated. An I/O error can leave a partially written record.
pub fn il_save_to_stream<W: Write + ?Sized>(
    stream: &mut W,
    pidl: Option<&[u8]>,
) -> Result<(), PidlStreamError> {
    let (length, payload) = match pidl {
        None => (0, &[][..]),
        Some(input) => {
            let size = il_get_size(input).ok_or(PidlStreamError::InvalidPidl)?;
            let word_size =
                u16::try_from(size).map_err(|source| PidlStreamError::TooLarge { size, source })?;
            (word_size, &input[..size])
        }
    };

    stream.write_all(&length.to_le_bytes())?;
    stream.write_all(payload)?;
    Ok(())
}

/// Reads one record in Wine's `ILLoadFromStream` wire format.
///
/// Reads a little-endian 16-bit byte count followed by exactly that many bytes.
/// A zero count returns `None`, distinct from a desktop PIDL (`Some(vec![0, 0])`).
/// Nonzero payloads must contain a structurally valid terminated PIDL; item
/// contents remain opaque. Any bytes within the declared payload after the
/// first terminator are preserved. Bytes after the record remain unread, so
/// multiple records may share a stream. Payload allocation is at most 65,535
/// bytes; this does not deserialize COM objects or access the filesystem.
///
/// # Errors
///
/// Returns [`PidlStreamError::Io`] if either the header or payload cannot be
/// fully read (`UnexpectedEof` for truncated records), or
/// [`PidlStreamError::InvalidPidl`] if a fully read payload has malformed item
/// lengths or no terminator. These failures are explicit rather than copying
/// Wine's unchecked short reads or successful HRESULT with a discarded PIDL.
/// The stream is not rewound on failure.
pub fn il_load_from_stream<R: Read + ?Sized>(
    stream: &mut R,
) -> Result<Option<Vec<u8>>, PidlStreamError> {
    let mut header = [0; 2];
    stream.read_exact(&mut header)?;
    let length = usize::from(u16::from_le_bytes(header));
    if length == 0 {
        return Ok(None);
    }

    let mut payload = vec![0; length];
    stream.read_exact(&mut payload)?;
    il_get_size(&payload).ok_or(PidlStreamError::InvalidPidl)?;
    Ok(Some(payload))
}
