//! Portable `ADsGetObject` authentication fallback policy from Wine's `activeds_main.c`.
//!
//! The provider lookup, COM activation, and object interface are platform-specific and are left
//! to the callback. This helper preserves Wine's choice of authentication flags and retry rule.

use crate::{HResult, E_ADS_BAD_PATHNAME};

/// The provider selected by Wine's `ADsOpenObject` path-prefix scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderMatch {
    /// Provider name as registered, preserving its original spelling.
    pub name: String,
    /// Path remainder after the matched provider name and colon.
    pub path_suffix: String,
}

/// Finds the first registered provider whose name matches the path before its colon.
///
/// Matching is ASCII-case-insensitive, and provider iteration order is preserved, as in Wine's
/// registry enumeration loop.
#[must_use]
pub fn find_provider<'a>(
    path: &str,
    providers: impl IntoIterator<Item = &'a str>,
) -> Option<ProviderMatch> {
    providers.into_iter().find_map(|name| {
        let prefix_end = name.len();
        let prefix = path.get(..prefix_end)?;
        let suffix = path.get(prefix_end..)?;

        if prefix.eq_ignore_ascii_case(name) {
            let path_suffix = suffix.strip_prefix(':')?;
            Some(ProviderMatch {
                name: name.to_owned(),
                path_suffix: path_suffix.to_owned(),
            })
        } else {
            None
        }
    })
}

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
