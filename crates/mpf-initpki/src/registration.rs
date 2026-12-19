//! Resource-registration results for Wine 11.22 `initpki.dll`.
//!
//! `dlls/initpki/` defines no resources. The shared `winecrt0` helpers enumerate
//! `WINE_REGISTRY` resources and return their initial `S_OK` result unchanged.

/// HRESULT success returned by Wine's shared registration helpers here.
pub const S_OK: i32 = 0;

/// `DllRegisterServer` for this resource-free source module.
pub fn dll_register_server() -> i32 {
    S_OK
}

/// `DllUnregisterServer` for this resource-free source module.
pub fn dll_unregister_server() -> i32 {
    S_OK
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_private_registration_exports_return_s_ok_without_registry_resources() {
        assert_eq!(dll_register_server(), S_OK);
        assert_eq!(dll_unregister_server(), S_OK);
    }
}
