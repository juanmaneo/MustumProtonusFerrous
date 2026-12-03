//! Wine's currently stubbed profile and policy operations.

use std::fmt;

/// Win32 access-denied status.
pub const ERROR_ACCESS_DENIED: u32 = 5;
/// COM not-implemented status.
pub const E_NOTIMPL: u32 = 0x8000_4001;
/// Sign-extended predefined current-user registry handle.
pub const HKEY_CURRENT_USER: isize = -2147483647;

/// Failure returned by a Wine userenv stub.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum UserenvError {
    /// Wine returns FALSE without setting an error code.
    Unimplemented,
    /// Wine reports access denied.
    AccessDenied,
    /// Wine returns the E_NOTIMPL HRESULT.
    NotImplemented,
    /// Wine returns access denied as the return status, leaving last error unchanged.
    AccessDeniedStatus,
}

impl UserenvError {
    /// Returns the last-error code Wine sets, if any.
    #[must_use]
    pub const fn last_error(self) -> Option<u32> {
        match self {
            Self::AccessDenied => Some(ERROR_ACCESS_DENIED),
            Self::Unimplemented | Self::NotImplemented | Self::AccessDeniedStatus => None,
        }
    }

    /// Returns the Win32 status Wine returns directly, if any.
    #[must_use]
    pub const fn status_code(self) -> Option<u32> {
        match self {
            Self::AccessDeniedStatus => Some(ERROR_ACCESS_DENIED),
            Self::Unimplemented | Self::AccessDenied | Self::NotImplemented => None,
        }
    }

    /// Returns the HRESULT, if the failure has one.
    #[must_use]
    pub const fn hresult(self) -> Option<u32> {
        match self {
            Self::NotImplemented => Some(E_NOTIMPL),
            Self::Unimplemented | Self::AccessDenied | Self::AccessDeniedStatus => None,
        }
    }
}

impl fmt::Display for UserenvError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Unimplemented => "Wine stub returned false without an error code",
            Self::AccessDenied | Self::AccessDeniedStatus => "access denied",
            Self::NotImplemented => "not implemented",
        })
    }
}

impl std::error::Error for UserenvError {}

/// Wine's `GetProfileType` reports no flags.
#[must_use]
pub const fn get_profile_type() -> u32 {
    0
}

/// Wine's `LoadUserProfileA/W` reports the current-user registry handle.
#[must_use]
pub const fn load_user_profile() -> isize {
    HKEY_CURRENT_USER
}

/// Wine's `RegisterGPNotification` stub succeeds without registering an event.
#[must_use]
pub const fn register_gp_notification() -> bool {
    true
}

/// Wine's `UnregisterGPNotification` stub succeeds without unregistering an event.
#[must_use]
pub const fn unregister_gp_notification() -> bool {
    true
}

/// Wine's `LeaveCriticalPolicySection` stub succeeds without releasing a lock.
#[must_use]
pub const fn leave_critical_policy_section() -> bool {
    true
}

/// Wine's `GetDefaultUserProfileDirectoryA/W` stub fails without setting last error.
///
/// # Errors
/// Always returns [`UserenvError::Unimplemented`].
pub const fn get_default_user_profile_directory() -> Result<(), UserenvError> {
    Err(UserenvError::Unimplemented)
}

/// Wine's `GetAllUsersProfileDirectoryA/W` stub fails without setting last error.
///
/// # Errors
/// Always returns [`UserenvError::Unimplemented`].
pub const fn get_all_users_profile_directory() -> Result<(), UserenvError> {
    Err(UserenvError::Unimplemented)
}

/// Wine's `UnloadUserProfile` stub fails without setting last error.
///
/// # Errors
/// Always returns [`UserenvError::Unimplemented`].
pub const fn unload_user_profile() -> Result<(), UserenvError> {
    Err(UserenvError::Unimplemented)
}

/// Wine's `USERENV_138` shortcut stub fails without setting last error.
///
/// # Errors
/// Always returns [`UserenvError::Unimplemented`].
pub const fn userenv_138() -> Result<(), UserenvError> {
    Err(UserenvError::Unimplemented)
}

/// Wine's `EnterCriticalPolicySection` stub sets access denied.
///
/// # Errors
/// Always returns [`UserenvError::AccessDenied`].
pub const fn enter_critical_policy_section() -> Result<(), UserenvError> {
    Err(UserenvError::AccessDenied)
}

/// Wine's `GetAppliedGPOListW` stub returns access denied.
///
/// # Errors
/// Always returns [`UserenvError::AccessDeniedStatus`].
pub const fn get_applied_gpo_list() -> Result<(), UserenvError> {
    Err(UserenvError::AccessDeniedStatus)
}

/// Wine's `CreateAppContainerProfile` stub returns E_NOTIMPL.
///
/// # Errors
/// Always returns [`UserenvError::NotImplemented`].
pub const fn create_app_container_profile() -> Result<(), UserenvError> {
    Err(UserenvError::NotImplemented)
}
