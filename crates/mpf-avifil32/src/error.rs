//! Typed AVI errors, with the HRESULT values from Wine's vfw.h.
use crate::HResult;

/// AVI failure codes. `InvalidData` is a safe-port error mapped to `AVIERR_ERROR`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AviError {
    /// `AVIERR_BADPARAM`.
    BadParam,
    /// `AVIERR_BADSIZE`.
    BadSize,
    /// `AVIERR_MEMORY`.
    Memory,
    /// `AVIERR_BUFFERTOOSMALL`.
    BufferTooSmall,
    /// `AVIERR_NODATA`.
    NoData,
    /// A corrupt internal record that C would read out of bounds.
    InvalidData,
    /// `AVIERR_ERROR`.
    Error,
}

impl From<AviError> for HResult {
    fn from(error: AviError) -> Self {
        0x8004_4000
            + match error {
                AviError::BadParam => 106,
                AviError::BadSize => 107,
                AviError::Memory => 103,
                AviError::BufferTooSmall => 116,
                AviError::NoData => 115,
                AviError::InvalidData => 199,
                AviError::Error => 199,
            }
    }
}

impl std::fmt::Display for AviError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "AVI error {:#010x} ({self:?})", HResult::from(*self))
    }
}
impl std::error::Error for AviError {}
