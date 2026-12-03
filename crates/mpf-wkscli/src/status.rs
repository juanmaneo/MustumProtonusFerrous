//! The explicit functions in `dlls/wkscli/wkscli.c` that return a fixed status and never read
//! their arguments.

use std::fmt;

/// `NERR_Success` from `include/lmerr.h`.
pub const NERR_SUCCESS: u32 = 0;

/// `ERROR_INVALID_PARAMETER` from `include/winerror.h`.
pub const ERROR_INVALID_PARAMETER: u32 = 87;

/// `ERROR_NOT_SUPPORTED` from `include/winerror.h`.
pub const ERROR_NOT_SUPPORTED: u32 = 50;

/// A non-success `NET_API_STATUS` returned by the wkscli functions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum WkscliError {
    /// `ERROR_INVALID_PARAMETER`.
    InvalidParameter,
    /// `ERROR_NOT_SUPPORTED`.
    NotSupported,
}

impl WkscliError {
    /// The Win32 status code the C function returns.
    #[must_use]
    pub fn code(self) -> u32 {
        match self {
            Self::InvalidParameter => ERROR_INVALID_PARAMETER,
            Self::NotSupported => ERROR_NOT_SUPPORTED,
        }
    }
}

impl fmt::Display for WkscliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameter => write!(f, "invalid parameter ({ERROR_INVALID_PARAMETER})"),
            Self::NotSupported => write!(f, "not supported ({ERROR_NOT_SUPPORTED})"),
        }
    }
}

impl std::error::Error for WkscliError {}

/// `NetUseAdd` from `dlls/wkscli/wkscli.c`: reports success.
///
/// # Errors
/// Never fails.
pub fn net_use_add() -> Result<(), WkscliError> {
    Ok(())
}

/// `NetUseDel` from `dlls/wkscli/wkscli.c`: reports success.
///
/// # Errors
/// Never fails.
pub fn net_use_del() -> Result<(), WkscliError> {
    Ok(())
}

/// `NetUseEnum` from `dlls/wkscli/wkscli.c`.
///
/// # Errors
/// Always [`WkscliError::NotSupported`].
pub fn net_use_enum() -> Result<(), WkscliError> {
    Err(WkscliError::NotSupported)
}

/// `NetUseGetInfo` from `dlls/wkscli/wkscli.c`.
///
/// # Errors
/// Always [`WkscliError::NotSupported`].
pub fn net_use_get_info() -> Result<(), WkscliError> {
    Err(WkscliError::NotSupported)
}

/// `NetWkstaTransportEnum` from `dlls/wkscli/wkscli.c`.
///
/// # Errors
/// Always [`WkscliError::NotSupported`].
pub fn net_wksta_transport_enum() -> Result<(), WkscliError> {
    Err(WkscliError::NotSupported)
}
