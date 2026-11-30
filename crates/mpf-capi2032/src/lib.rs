//! Port of the portable logic in Wine's `dlls/capi2032`.
//!
//! Ported in part (2 of 11 exports):
//! - `CAPI_GET_MANUFACTURER`: [`normalize_manufacturer`] ports the buffer rewrite
//!   from `cap20wxx.c`.
//! - `CAPI_GET_VERSION`: [`get_version`] ports the controller selection, status
//!   mapping, and version field order from `unixlib.c` without calling `libcapi20`.
//!
//! Skipped (9 of 11):
//! - `CAPI_REGISTER`, `CAPI_RELEASE`, `CAPI_PUT_MESSAGE`, `CAPI_GET_MESSAGE`,
//!   `CAPI_WAIT_FOR_SIGNAL`, `CAPI_GET_SERIAL_NUMBER`, `CAPI_GET_PROFILE`, and
//!   `CAPI_INSTALLED`: delegate to the external `capi20_*` C library.
//! - `CAPI_MANUFACTURER`: stub in Wine, returns `0x1109`, nothing to port.

/// The fixed status returned by Wine's unsupported `CAPI_MANUFACTURER` export.
pub const fn manufacturer_status() -> u32 {
    0x1109
}

/// The CAPI manufacturer string that Wine substitutes for "AVM".
pub const AVM_MANUFACTURER: &[u8] = b"AVM-GmbH";
/// The prefix Wine checks for in the manufacturer buffer.
pub const AVM_PREFIX: &[u8] = b"AVM";

/// If `buffer` starts with `b"AVM"`, replaces it with `b"AVM-GmbH\0"`.
///
/// Returns `true` if a replacement was made, `false` otherwise. Does nothing
/// when the buffer is too short to hold the replacement, which is a Rust-side
/// guard: the C code relies on the caller's buffer being large enough.
pub fn normalize_manufacturer(buffer: &mut [u8]) -> bool {
    const REPLACEMENT: &[u8] = b"AVM-GmbH\0";

    if buffer.len() < REPLACEMENT.len() || !buffer.starts_with(AVM_PREFIX) {
        return false;
    }
    buffer[..REPLACEMENT.len()].copy_from_slice(REPLACEMENT);
    true
}

/// The four `DWORD` outputs of a successful `CAPI_GET_VERSION` call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapiVersion {
    /// CAPI major version.
    pub capi_major: u32,
    /// CAPI minor version.
    pub capi_minor: u32,
    /// Manufacturer major version.
    pub manufacturer_major: u32,
    /// Manufacturer minor version.
    pub manufacturer_minor: u32,
}

/// Failure reported by the portable `CAPI_GET_VERSION` wrapper.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum GetVersionError {
    /// The CAPI backend returned no version.
    VersionUnavailable,
}

impl GetVersionError {
    /// Returns the `DWORD` status reported by Wine for this error.
    #[must_use]
    pub fn status_code(&self) -> u32 {
        match self {
            Self::VersionUnavailable => 0x1108,
        }
    }
}

impl std::fmt::Display for GetVersionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::VersionUnavailable => formatter.write_str("CAPI backend returned no version"),
        }
    }
}

impl std::error::Error for GetVersionError {}

/// Queries controller 0 and maps the four backend words in Wine's output order.
///
/// `query` represents `capi20_get_version`: it returns the four native version
/// words on success or `None` to represent the C library's null result.
///
/// # Errors
///
/// Returns [`GetVersionError::VersionUnavailable`] when `query` returns `None`.
pub fn get_version(
    query: impl FnOnce(u32) -> Option<[u32; 4]>,
) -> Result<CapiVersion, GetVersionError> {
    let [capi_major, capi_minor, manufacturer_major, manufacturer_minor] =
        query(0).ok_or(GetVersionError::VersionUnavailable)?;

    Ok(CapiVersion {
        capi_major,
        capi_minor,
        manufacturer_major,
        manufacturer_minor,
    })
}

#[cfg(test)]
pub mod edge_checks;
#[cfg(test)]
pub mod oracle_checks;
