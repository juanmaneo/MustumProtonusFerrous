use std::ffi::CStr;
use std::fmt;

/// `ERROR_CALL_NOT_IMPLEMENTED` from `include/winerror.h`.
pub const ERROR_CALL_NOT_IMPLEMENTED: u32 = 120;

/// `DLL_PROCESS_ATTACH` from `include/winnt.h`.
pub const DLL_PROCESS_ATTACH: u32 = 1;

/// Observable effects of the default Wine `DllMain`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DllMainOutcome {
    /// The `BOOL` return value.
    pub ret: bool,
    /// Whether the body calls `DisableThreadLibraryCalls`.
    pub disable_thread_library_calls: bool,
}

/// The default entry point from `libs/winecrt0/dll_main.c`.
#[must_use]
pub fn dll_main(reason: u32) -> DllMainOutcome {
    DllMainOutcome {
        ret: true,
        disable_thread_library_calls: reason == DLL_PROCESS_ATTACH,
    }
}

/// `LPSNMP_MGR_SESSION` from `include/mgmtapi.h`, a `void *`. Wine never creates a session, so
/// the type has no values and a `None` return is the only possible result.
#[derive(Debug)]
pub enum SnmpMgrSession {}

/// Failure of `SnmpMgrTrapListen` (the BOOL result is FALSE).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TrapListenError {
    /// The C body calls `SetLastError(ERROR_CALL_NOT_IMPLEMENTED)`.
    CallNotImplemented,
}

impl TrapListenError {
    /// The Win32 last-error value the C body stores.
    #[must_use]
    pub fn last_error(self) -> u32 {
        match self {
            Self::CallNotImplemented => ERROR_CALL_NOT_IMPLEMENTED,
        }
    }
}

impl fmt::Display for TrapListenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CallNotImplemented => f.write_str("SnmpMgrTrapListen: call not implemented"),
        }
    }
}

impl std::error::Error for TrapListenError {}

/// `SnmpMgrOpen` from `dlls/mgmtapi/mgmtapi.c`: always returns NULL.
#[must_use]
pub fn snmp_mgr_open(
    _hostname: Option<&CStr>,
    _community: Option<&CStr>,
    _timeout: i32,
    _retries: i32,
) -> Option<SnmpMgrSession> {
    None
}

/// `SnmpMgrTrapListen` from `dlls/mgmtapi/mgmtapi.c`; the optional handle is unchanged.
/// `last_error` is the thread's last-error slot, overwritten as `SetLastError` does.
///
/// # Errors
/// Always [`TrapListenError::CallNotImplemented`].
pub fn snmp_mgr_trap_listen(
    _available: Option<&mut usize>,
    last_error: &mut u32,
) -> Result<(), TrapListenError> {
    let error = TrapListenError::CallNotImplemented;
    *last_error = error.last_error();
    Err(error)
}
