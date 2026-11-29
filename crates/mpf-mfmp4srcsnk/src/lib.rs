//! Port of the portable logic in Wine's `dlls/mfmp4srcsnk/mfmp4srcsnk.c`.
//!
//! Reference: `dlls/mfmp4srcsnk/mfmp4srcsnk.spec` + `mfmp4srcsnk.c`.
//!
//! Ported:
//! - `DllGetClassObject`: [`dll_get_class_object`], [`STUB_EXCEPTION`]
//! - `DllRegisterServer`: [`dll_register_server`], [`S_OK`] (winecrt0 default)
//! - `DllUnregisterServer`: [`dll_unregister_server`], [`S_OK`] (winecrt0 default)
//!
//! Note: `DllCanUnloadNow` is NOT exported by mfmp4srcsnk.spec.

/// `HRESULT` type used by mfmp4srcsnk exports.
pub type Hresult = i32;

/// `S_OK` from `include/winerror.h`.
pub const S_OK: Hresult = 0;

/// `DllGetClassObject` from `mfmp4srcsnk.spec` as `-private` stub.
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
