//! Portable `ADsGetObject` authentication fallback policy from Wine's `activeds_main.c`.
//!
//! The provider lookup, COM activation, and object interface are platform-specific and are left
//! to the callback. This helper preserves Wine's choice of authentication flags and retry rule.

use crate::{HResult, E_ADS_BAD_PATHNAME};

/// `ADS_SECURE_AUTHENTICATION`, used by the first `ADsOpenObject` attempt.
pub const ADS_SECURE_AUTHENTICATION: u32 = 1;

/// Calls an object-opening operation with secure authentication, then retries without it.
///
/// Wine's `ADsGetObject` retries with flags `0` after a failing secure attempt, except when the
/// first result is `E_ADS_BAD_PATHNAME`. `Err` represents a failed HRESULT; a successful operation
/// returns its object in `Ok`.
pub fn open_object_with_fallback<T, F>(mut open: F) -> Result<T, HResult>
where
    F: FnMut(u32) -> Result<T, HResult>,
{
    match open(ADS_SECURE_AUTHENTICATION) {
        Err(E_ADS_BAD_PATHNAME) => Err(E_ADS_BAD_PATHNAME),
        Err(_) => open(0),
        result => result,
    }
}
