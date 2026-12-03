//! Headless subset of Wine's `dlls/faultrep/faultrep.c` fault-report API.
//!
//! Exclusions are written to the caller's MPF registry, not the host registry.
//! Unlike Wine's BOOL return, the Rust API reports write and close errors.
//! Non-ASCII ANSI conversion and the report pipeline are not modelled.
//!
//! Ported (partial):
//! - `AddERExcludedApplicationW`: `add_excluded_application_w` writes `EXCLUSION_VALUE_DATA` under `EXCLUSION_LIST_KEY` in an `mpf_advapi32::Registry`; `excluded_application_value_name` is the name computation alone.
//! - `AddERExcludedApplicationA`: `add_excluded_application_a` writes to the registry model; `excluded_application_value_name_a` computes the name. Only the basename must be ASCII; a non-ASCII basename is rejected because the host code page is not modelled, while a non-ASCII directory is accepted as Wine does.
//! - `ReportFault`: `report_fault`; Wine's body ignores both arguments and returns `frrvOk`.
//!
//! Skipped:
//! - The 11 other `faultrep.spec` entries (`CreateMinidump*`, `ReportEREvent*`, `ReportFaultDWM`, `ReportFaultFromQueue`, `ReportFaultToQueue`, `ReportHang`, `ReportKernelFault*`): `@ stub` in the spec, not implemented in `faultrep.c`.

use mpf_advapi32::{RegValue, Registry, RootKey, ERROR_SUCCESS};
use std::fmt;
use std::string::FromUtf16Error;

/// Why `add_excluded_application_w` failed.
#[derive(Debug)]
#[non_exhaustive]
pub enum ExclusionError {
    /// The name is null, empty or ends in a backslash; carries the Win32 last error.
    InvalidName(u32),
    /// The value name is not valid UTF-16, so the registry model cannot store it.
    InvalidUtf16(FromUtf16Error),
    /// A registry call failed with this Win32 error code.
    Registry(u32),
    /// Both the value write and closing the registry key failed.
    RegistryWriteAndClose {
        /// Win32 error from the value write.
        write: u32,
        /// Win32 error from closing the key.
        close: u32,
    },
}

impl fmt::Display for ExclusionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidName(code) => write!(f, "invalid application name (error {code})"),
            Self::InvalidUtf16(err) => write!(f, "application name is not valid UTF-16: {err}"),
            Self::Registry(code) => write!(f, "registry call failed (error {code})"),
            Self::RegistryWriteAndClose { write, close } => {
                write!(
                    f,
                    "registry write failed (error {write}); close failed (error {close})"
                )
            }
        }
    }
}

impl std::error::Error for ExclusionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidUtf16(err) => Some(err),
            _ => None,
        }
    }
}

/// Win32 `ERROR_INVALID_PARAMETER`, the last error that a failed `AddERExcludedApplicationW` sets.
pub const ERROR_INVALID_PARAMETER: u32 = 87;
/// Win32 `ERROR_NO_UNICODE_TRANSLATION`, returned for ANSI names the port cannot convert.
pub const ERROR_NO_UNICODE_TRANSLATION: u32 = 1113;
/// The key under `HKEY_LOCAL_MACHINE` that `AddERExcludedApplicationW` writes its value to.
pub const EXCLUSION_LIST_KEY: &str = "Software\\Microsoft\\PCHealth\\ErrorReporting\\ExclusionList";
/// The `REG_DWORD` data stored under each excluded application's value name.
pub const EXCLUSION_VALUE_DATA: u32 = 1;
/// Wine's `frrvOk` value from `EFaultRepRetVal`.
pub const FRRV_OK: u32 = 0;

const BACKSLASH: u16 = b'\\' as u16;

/// The code units of a NUL-terminated UTF-16 string, without the terminator.
fn wstr(text: &[u16]) -> &[u16] {
    match text.iter().position(|&c| c == 0) {
        Some(end) => &text[..end],
        None => text,
    }
}

/// Returns the value name that `AddERExcludedApplicationW` registers: the text after the last backslash of `app_file_name`, or the whole name when it has none.
///
/// Returns `ERROR_INVALID_PARAMETER` when the name is null or empty, or when nothing follows its last backslash. A null name has no oracle row, because the C body passes it to `wcsrchr`.
pub fn excluded_application_value_name(app_file_name: Option<&[u16]>) -> Result<&[u16], u32> {
    let name = wstr(app_file_name.ok_or(ERROR_INVALID_PARAMETER)?);
    let value = match name.iter().rposition(|&c| c == BACKSLASH) {
        Some(index) => &name[index + 1..],
        None => name,
    };
    if value.is_empty() {
        Err(ERROR_INVALID_PARAMETER)
    } else {
        Ok(value)
    }
}

/// Performs `AddERExcludedApplicationW` against `registry`: creates `EXCLUSION_LIST_KEY` under HKLM and sets the application's value name to `EXCLUSION_VALUE_DATA`, replacing any existing value.
///
/// # Errors
///
/// `InvalidName` as in [`excluded_application_value_name`]; `InvalidUtf16` when the name holds an unpaired surrogate (checked before any registry change); `Registry` when a registry call fails.
pub fn add_excluded_application_w(
    registry: &mut Registry,
    app_file_name: Option<&[u16]>,
) -> Result<(), ExclusionError> {
    let value_name =
        excluded_application_value_name(app_file_name).map_err(ExclusionError::InvalidName)?;
    register_value_name(registry, value_name)
}

fn register_value_name(registry: &mut Registry, value_name: &[u16]) -> Result<(), ExclusionError> {
    let registry_name = String::from_utf16(value_name).map_err(ExclusionError::InvalidUtf16)?;
    let key = registry
        .reg_create_key_ex_w(RootKey::LocalMachine, EXCLUSION_LIST_KEY)
        .map_err(ExclusionError::Registry)?;
    let status =
        registry.reg_set_value_ex_w(key, &registry_name, RegValue::Dword(EXCLUSION_VALUE_DATA));
    let closed = registry.reg_close_key(key);
    if status != ERROR_SUCCESS {
        if closed != ERROR_SUCCESS {
            return Err(ExclusionError::RegistryWriteAndClose {
                write: status,
                close: closed,
            });
        }
        return Err(ExclusionError::Registry(status));
    }
    if closed != ERROR_SUCCESS {
        return Err(ExclusionError::Registry(closed));
    }
    Ok(())
}

/// Performs `AddERExcludedApplicationA` against `registry`, converting `app_file_name` as [`excluded_application_value_name_a`] does and then registering it as [`add_excluded_application_w`] does.
///
/// # Errors
///
/// `InvalidName` carries `ERROR_NO_UNICODE_TRANSLATION` for non-ASCII names; otherwise as in [`add_excluded_application_w`].
pub fn add_excluded_application_a(
    registry: &mut Registry,
    app_file_name: Option<&[u8]>,
) -> Result<(), ExclusionError> {
    let wide =
        excluded_application_value_name_a(app_file_name).map_err(ExclusionError::InvalidName)?;
    register_value_name(registry, &wide)
}

/// Returns the value name that `AddERExcludedApplicationA` registers, after converting `app_file_name` to UTF-16.
///
/// The name is cut at its first NUL byte, as a C string is.
///
/// # Errors
///
/// Returns `ERROR_NO_UNICODE_TRANSLATION` when the part after the last backslash has a non-ASCII byte before that NUL, because the host code page is not modelled. Otherwise the errors are those of [`excluded_application_value_name`].
pub fn excluded_application_value_name_a(app_file_name: Option<&[u8]>) -> Result<Vec<u16>, u32> {
    let bytes = app_file_name.ok_or(ERROR_INVALID_PARAMETER)?;
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let path = &bytes[..end];
    // Only the part after the last backslash is registered, so a non-ASCII directory must not fail.
    let name = match path.iter().rposition(|&b| b == b'\\') {
        Some(index) => &path[index + 1..],
        None => path,
    };
    if !name.is_ascii() {
        return Err(ERROR_NO_UNICODE_TRANSLATION);
    }
    let wide: Vec<u16> = name.iter().map(|&b| u16::from(b)).collect();
    excluded_application_value_name(Some(&wide)).map(<[u16]>::to_vec)
}

/// Returns Wine's `ReportFault` result.
///
/// The Wine implementation is a stub: it logs the pointer and option value, ignores both, and returns `frrvOk`.
pub fn report_fault(_exception_pointers: Option<usize>, _options: u32) -> u32 {
    FRRV_OK
}
