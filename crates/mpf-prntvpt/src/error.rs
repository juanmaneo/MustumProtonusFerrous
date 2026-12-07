use thiserror::Error;

/// A Windows `HRESULT` value represented as its signed 32-bit bit pattern.
pub type HResult = i32;

/// Success status returned by the provider APIs.
pub const S_OK: HResult = 0;
/// `PTMergeAndValidatePrintTicket` status returned when no conflicts were found.
pub const S_PT_NO_CONFLICT: HResult = 0x0004_0001;
/// `PTMergeAndValidatePrintTicket` status returned when conflicts were resolved.
pub const S_PT_CONFLICT_RESOLVED: HResult = 0x0004_0002;
/// Generic failure HRESULT.
pub const E_FAIL: HResult = 0x8000_4005_u32 as i32;
/// Invalid-argument HRESULT.
pub const E_INVALIDARG: HResult = 0x8007_0057_u32 as i32;
/// Invalid-handle HRESULT.
pub const E_HANDLE: HResult = 0x8007_0006_u32 as i32;
/// Not-implemented HRESULT used by `PTQuerySchemaVersionSupport`.
pub const E_NOTIMPL: HResult = 0x8000_4001_u32 as i32;
/// Print-ticket format HRESULT from Wine's `include/prntvpt.h`.
pub const E_PRINTTICKET_FORMAT: HResult = 0x8004_0003_u32 as i32;
/// Out-of-memory HRESULT.
pub const E_OUTOFMEMORY: HResult = 0x8007_000e_u32 as i32;

/// Typed failures produced by the safe `prntvpt` behavioral model.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum PrntvptError {
    /// An API argument or version value is invalid.
    #[error("invalid argument")]
    InvalidArgument,
    /// A provider is closed or is being used from a different thread.
    #[error("invalid or wrong-thread provider handle")]
    InvalidHandle,
    /// The requested printer could not be opened.
    #[error("printer open failed: {0}")]
    PrinterOpen(#[source] BackendError),
    /// XML is not well formed or cannot be decoded by the XML parser.
    #[error("invalid XML: {0}")]
    Xml(#[from] roxmltree::Error),
    /// The PrintTicket has a well-formed XML document but an invalid root or direct child.
    #[error("invalid PrintTicket format")]
    TicketFormat,
    /// A generated ticket references a paper code Wine cannot map to a PrintSchema keyword.
    #[error("unsupported paper code {0}")]
    UnsupportedPaper(i32),
    /// A DEVMODE input size is invalid according to the modeled structure boundary.
    #[error("invalid DEVMODE size")]
    InvalidDevmode,
    /// A required printer capability is unavailable; the Win32 error is mapped to HRESULT.
    #[error("printer capability {capability} unavailable (Win32 error {win32_error})")]
    CapabilityUnavailable {
        /// Wine/Win32 capability that failed.
        capability: &'static str,
        /// Error code returned by the abstract printer backend.
        win32_error: u32,
    },
    /// A printer capability's parallel result arrays have inconsistent lengths.
    #[error("printer capability lists have inconsistent lengths")]
    CapabilityListMismatch,
    /// An exported Wine stub is represented as a structured exception record, not executed.
    #[error("{0} is a Wine stub")]
    WineStub(&'static str),
    /// Export names not found in `prntvpt.spec` are rejected by metadata lookup helpers.
    #[error("unknown export {0}")]
    UnknownExport(String),
    /// Wine returns `E_NOTIMPL` from the export without raising a stub exception.
    #[error("operation is not implemented by Wine")]
    NotImplemented,
}

impl PrntvptError {
    /// Returns the HRESULT returned for this error, if it has one.
    ///
    /// Wine stubs raise an exception rather than returning an HRESULT, and an unknown export
    /// does not describe a call to an implemented entry point.
    #[must_use]
    pub fn hresult(&self) -> Option<HResult> {
        Some(match self {
            Self::InvalidArgument | Self::InvalidDevmode => E_INVALIDARG,
            Self::InvalidHandle => E_HANDLE,
            Self::PrinterOpen(error) => hresult_from_win32(error.win32_error),
            Self::Xml(_) => E_FAIL,
            Self::TicketFormat => E_PRINTTICKET_FORMAT,
            Self::UnsupportedPaper(_) | Self::CapabilityListMismatch => E_FAIL,
            Self::CapabilityUnavailable { win32_error, .. } => hresult_from_win32(*win32_error),
            Self::NotImplemented => E_NOTIMPL,
            Self::WineStub(_) | Self::UnknownExport(_) => return None,
        })
    }
}

/// Printer backend error retained by the typed API and mapped to an HRESULT.
#[derive(Debug, Error)]
#[error("{message} (Win32 error {win32_error})")]
pub struct BackendError {
    /// The `GetLastError`-style code returned by the backend.
    pub win32_error: u32,
    /// A stable diagnostic suitable for surfacing to callers.
    pub message: String,
}

impl BackendError {
    /// Creates a backend error from a Win32 error code and diagnostic.
    #[must_use]
    pub fn new(win32_error: u32, message: impl Into<String>) -> Self {
        Self {
            win32_error,
            message: message.into(),
        }
    }
}

/// Applies the Windows `HRESULT_FROM_WIN32` conversion.
#[must_use]
pub const fn hresult_from_win32(error: u32) -> HResult {
    if error == 0 || error & 0x8000_0000 != 0 {
        error as i32
    } else {
        ((error & 0x0000_ffff) | 0x8007_0000) as i32
    }
}
