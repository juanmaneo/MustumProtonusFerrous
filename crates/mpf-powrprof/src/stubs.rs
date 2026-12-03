//! Results of the Wine `powrprof` FIXME stubs, which ignore their arguments.

use std::fmt;

/// `PlatformRoleDesktop`.
pub const PLATFORM_ROLE_DESKTOP: u32 = 1;
/// The fake `HPOWERNOTIFY` Wine hands out.
pub const FAKE_NOTIFY_HANDLE: usize = 0xdead_beef;

/// Failure reported by a stub: a Win32 error code or an `HRESULT`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PowerError {
    /// `ERROR_FILE_NOT_FOUND` (2).
    FileNotFound,
    /// `ERROR_CALL_NOT_IMPLEMENTED` (120).
    CallNotImplemented,
    /// `E_NOTIMPL` (0x80004001).
    NotImplemented,
    /// `ERROR_INVALID_PARAMETER` (87).
    InvalidParameter,
}

impl PowerError {
    /// The raw Win32 error code or `HRESULT` Wine returns.
    #[must_use]
    pub const fn code(self) -> u32 {
        match self {
            Self::FileNotFound => 2,
            Self::CallNotImplemented => 120,
            Self::NotImplemented => 0x8000_4001,
            Self::InvalidParameter => 87,
        }
    }
}

impl fmt::Display for PowerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::FileNotFound => "ERROR_FILE_NOT_FOUND",
            Self::CallNotImplemented => "ERROR_CALL_NOT_IMPLEMENTED",
            Self::NotImplemented => "E_NOTIMPL",
            Self::InvalidParameter => "ERROR_INVALID_PARAMETER",
        };
        write!(f, "{name} (0x{:08x})", self.code())
    }
}

impl std::error::Error for PowerError {}

/// Result of a stub that returns FALSE with `SetLastError`, or success.
pub type PowerResult = Result<(), PowerError>;

macro_rules! stub {
    ($($(#[$doc:meta])* $name:ident -> $ty:ty = $value:expr;)*) => {
        $($(#[$doc])* #[must_use] pub const fn $name() -> $ty { $value })*
    };
}

const NOT_FOUND: PowerResult = Err(PowerError::FileNotFound);
const NOT_IMPLEMENTED: PowerResult = Err(PowerError::CallNotImplemented);

stub! {
    /// `DeletePwrScheme`.
    delete_pwr_scheme -> PowerResult = NOT_FOUND;
    /// `EnumPwrSchemes`.
    enum_pwr_schemes -> PowerResult = NOT_FOUND;
    /// `GetActivePwrScheme`.
    get_active_pwr_scheme -> PowerResult = NOT_FOUND;
    /// `ReadGlobalPwrPolicy`.
    read_global_pwr_policy -> PowerResult = NOT_FOUND;
    /// `ReadProcessorPwrScheme`.
    read_processor_pwr_scheme -> PowerResult = NOT_FOUND;
    /// `ReadPwrScheme`.
    read_pwr_scheme -> PowerResult = NOT_FOUND;
    /// `SetActivePwrScheme`.
    set_active_pwr_scheme -> PowerResult = NOT_FOUND;
    /// `WriteGlobalPwrPolicy`.
    write_global_pwr_policy -> PowerResult = NOT_IMPLEMENTED;
    /// `WriteProcessorPwrScheme`.
    write_processor_pwr_scheme -> PowerResult = NOT_IMPLEMENTED;
    /// `WritePwrScheme`.
    write_pwr_scheme -> PowerResult = NOT_IMPLEMENTED;
    /// `GetCurrentPowerPolicies`: returns FALSE; OS power queries are not performed.
    get_current_power_policies -> bool = false;
    /// `IsAdminOverrideActive`: always FALSE.
    is_admin_override_active -> bool = false;
    /// `SetSuspendState`: always TRUE.
    set_suspend_state -> bool = true;
    /// `PowerGetActiveScheme`.
    power_get_active_scheme -> PowerResult = NOT_IMPLEMENTED;
    /// `PowerReadDCValue`.
    power_read_dc_value -> PowerResult = NOT_IMPLEMENTED;
    /// `PowerReadFriendlyName`.
    power_read_friendly_name -> PowerResult = NOT_IMPLEMENTED;
    /// `PowerEnumerate`.
    power_enumerate -> PowerResult = NOT_IMPLEMENTED;
    /// `PowerSetActiveScheme`.
    power_set_active_scheme -> PowerResult = Ok(());
    /// `PowerReadACValueIndex`.
    power_read_ac_value_index -> PowerResult = Ok(());
    /// `PowerWriteACValueIndex`.
    power_write_ac_value_index -> PowerResult = Ok(());
    /// `PowerUnregisterSuspendResumeNotification`.
    power_unregister_suspend_resume_notification -> PowerResult = Ok(());
    /// `PowerSettingUnregisterNotification`.
    power_setting_unregister_notification -> PowerResult = Ok(());
    /// `PowerRegisterSuspendResumeNotification`: succeeds, handle is [`FAKE_NOTIFY_HANDLE`].
    power_register_suspend_resume_notification -> usize = FAKE_NOTIFY_HANDLE;
    /// `PowerSettingRegisterNotification`: succeeds, handle is [`FAKE_NOTIFY_HANDLE`].
    power_setting_register_notification -> usize = FAKE_NOTIFY_HANDLE;
    /// `PowerDeterminePlatformRole`.
    power_determine_platform_role -> u32 = PLATFORM_ROLE_DESKTOP;
    /// `PowerDeterminePlatformRoleEx`.
    power_determine_platform_role_ex -> u32 = PLATFORM_ROLE_DESKTOP;
    /// `PowerRegisterForEffectivePowerModeNotifications`.
    power_register_for_effective_power_mode_notifications -> PowerResult = Err(PowerError::NotImplemented);
}
