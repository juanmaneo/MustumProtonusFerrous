//! `AVISaveOptionsFree` (`api.c`): releases the blocks that `AVISaveOptions` allocated into an
//! array of `AVICOMPRESSOPTIONS`.

use crate::{AviError, FourCc};

/// `AVICOMPRESSF_VALID`: the options block was filled in by `AVISaveOptions`.
pub const AVICOMPRESSF_VALID: u32 = 0x0000_0008;

/// An `AVICOMPRESSOPTIONS` with its two heap blocks owned, so dropping them is freeing them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompressOptions {
    /// `fccType`.
    pub stream_type: FourCc,
    /// `fccHandler`.
    pub handler: FourCc,
    /// `dwKeyFrameEvery`.
    pub key_frame_every: u32,
    /// `dwQuality`.
    pub quality: u32,
    /// `dwBytesPerSecond`.
    pub bytes_per_second: u32,
    /// `dwFlags`.
    pub flags: u32,
    /// `lpFormat`: `None` is a NULL pointer.
    pub format: Option<Vec<u8>>,
    /// `cbFormat`. Wine keeps it independent of `lpFormat`, so the port does too.
    pub format_size: u32,
    /// `lpParms`: `None` is a NULL pointer.
    pub parms: Option<Vec<u8>>,
    /// `cbParms`.
    pub parms_size: u32,
    /// `dwInterleaveEvery`.
    pub interleave_every: u32,
}

/// `AVISaveOptionsFree`: for the first `count` entries, clears `AVICOMPRESSF_VALID` and frees the
/// `lpParms` and `lpFormat` blocks, zeroing their sizes only when a block was present.
///
/// A `None` array or a negative `count` is `AVIERR_BADPARAM`, as in Wine. A `count` beyond the
/// array reads past the C array, so the port also reports `AVIERR_BADPARAM` for it.
pub fn save_options_free(
    count: i32,
    options: Option<&mut [Option<CompressOptions>]>,
) -> Result<(), AviError> {
    let Some(options) = options else {
        return Err(AviError::BadParam);
    };
    let count = usize::try_from(count).map_err(|_| AviError::BadParam)?;
    let entries = options.get_mut(..count).ok_or(AviError::BadParam)?;
    for entry in entries.iter_mut().rev().flatten() {
        entry.flags &= !AVICOMPRESSF_VALID;
        if entry.parms.take().is_some() {
            entry.parms_size = 0;
        }
        if entry.format.take().is_some() {
            entry.format_size = 0;
        }
    }
    Ok(())
}
