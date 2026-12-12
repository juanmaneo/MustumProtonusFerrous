//! Default COM DLL entry points emitted by Wine's module build.

use crate::Hresult;

/// `S_OK` from the default registration entry points.
pub const S_OK: Hresult = 0;
/// `S_FALSE` from the default unload-query entry point.
pub const S_FALSE: Hresult = 1;

/// Default `DllCanUnloadNow` behavior observed from Wine's live `msisys.ocx`.
pub fn dll_can_unload_now() -> Hresult {
    S_FALSE
}

/// Default `DllRegisterServer` behavior observed from Wine's live `msisys.ocx`.
pub fn dll_register_server() -> Hresult {
    S_OK
}

/// Default `DllUnregisterServer` behavior observed from Wine's live `msisys.ocx`.
pub fn dll_unregister_server() -> Hresult {
    S_OK
}
