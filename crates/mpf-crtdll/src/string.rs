/// Errors returned when `_swab` cannot access the requested bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwabError {
    /// The positive length cannot be represented as a slice length on this target.
    LengthNotRepresentable { length: i32 },
    /// The source does not contain all bytes required for complete pairs.
    SourceTooShort { required: usize, actual: usize },
    /// The destination does not contain all bytes required for complete pairs.
    DestinationTooShort { required: usize, actual: usize },
}

impl std::fmt::Display for SwabError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::LengthNotRepresentable { length } => {
                write!(
                    formatter,
                    "_swab length {length} cannot be represented as a slice length"
                )
            }
            Self::SourceTooShort { required, actual } => {
                write!(
                    formatter,
                    "_swab source needs {required} bytes but has {actual}"
                )
            }
            Self::DestinationTooShort { required, actual } => write!(
                formatter,
                "_swab destination needs {required} bytes but has {actual}"
            ),
        }
    }
}

impl std::error::Error for SwabError {}

/// `_swab` from `dlls/msvcrt/string.c`. Each pair of bytes from `src` is copied to `dst` with its
/// two bytes swapped. A `len` of 1 or less, including every negative `len`, copies nothing, and an
/// odd `len` leaves the last byte of `dst` untouched.
///
/// Returns the number of bytes written, or an error if either slice is too short. Buffers are
/// validated before writing, so an error never leaves a partially modified destination.
///
/// # Errors
///
/// Returns [`SwabError::LengthNotRepresentable`] if the positive length cannot fit a slice length
/// on this target, or a corresponding short-buffer error if `src` or `dst` is too short.
pub fn swab(src: &[u8], dst: &mut [u8], len: i32) -> Result<usize, SwabError> {
    if len <= 1 {
        return Ok(0);
    }
    let byte_len =
        usize::try_from(len & !1).map_err(|_| SwabError::LengthNotRepresentable { length: len })?;
    if src.len() < byte_len {
        return Err(SwabError::SourceTooShort {
            required: byte_len,
            actual: src.len(),
        });
    }
    if dst.len() < byte_len {
        return Err(SwabError::DestinationTooShort {
            required: byte_len,
            actual: dst.len(),
        });
    }

    let (pairs, _) = src[..byte_len].as_chunks::<2>();
    let (outs, _) = dst[..byte_len].as_chunks_mut::<2>();
    for (pair, out) in pairs.iter().zip(outs) {
        out[0] = pair[1];
        out[1] = pair[0];
    }
    Ok(byte_len)
}
