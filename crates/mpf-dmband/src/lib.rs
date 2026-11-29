//! Port of the portable logic in Wine's `dlls/dmband/dmband_main.c`.
//!
//! Reference: `dlls/dmband/dmband.spec` + `dmband_main.c`.
//!
//! Ported:
//! - `DllCanUnloadNow`: [`dll_can_unload_now`], [`S_FALSE`] (winecrt0 default)
//! - `DllGetClassObject`: [`dll_get_class_object`], [`STUB_EXCEPTION`]
//! - `DllRegisterServer`: [`dll_register_server`], [`S_OK`] (winecrt0 default)
//! - `DllUnregisterServer`: [`dll_unregister_server`], [`S_OK`] (winecrt0 default)

/// `HRESULT` type used by dmband exports.
pub type Hresult = i32;

/// `S_OK` from `include/winerror.h`.
pub const S_OK: Hresult = 0;

/// `S_FALSE` from `include/winerror.h`.
pub const S_FALSE: Hresult = 1;

/// `DllCanUnloadNow` from `libs/winecrt0/dll_canunload.c`: always `S_FALSE`.
pub fn dll_can_unload_now() -> Hresult {
    S_FALSE
}

/// `DllGetClassObject` from `dmband.spec` as `-private` stub.
pub fn dll_get_class_object() -> Hresult {
    0x8000_0100u32 as i32 // EXCEPTION_WINE_STUB
}

/// `DllRegisterServer` from `libs/winecrt0/dll_register.c`: returns `S_OK`
/// when no `WINE_REGISTRY` resources (no `RC_SRCS`).
pub fn dll_register_server() -> Hresult {
    S_OK
}

/// `DllUnregisterServer` from `libs/winecrt0/dll_register.c`: returns `S_OK`
/// when no `WINE_REGISTRY` resources (no `RC_SRCS`).
pub fn dll_unregister_server() -> Hresult {
    S_OK
}

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
