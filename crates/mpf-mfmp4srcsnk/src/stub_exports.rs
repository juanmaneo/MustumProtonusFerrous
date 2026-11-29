use super::*;

/// Generate a stub export that returns `STUB_EXCEPTION`.
macro_rules! stub_export {
    ($ord:expr, $name:ident, $ret:ty $(, $param:ty)*) => {
        #[no_mangle]
        pub unsafe extern "system" fn $name($(_: $param),*) -> $ret {
            0x8000_0100u32 as i32 // EXCEPTION_WINE_STUB
        }
    };
}

// mfmp4srcsnk.spec exports - only DllGetClassObject, DllRegisterServer, DllUnregisterServer
// DllCanUnloadNow is not in this spec
stub_export!(1, DllGetClassObject, HRESULT); // -> STUB_EXCEPTION
stub_export!(2, DllRegisterServer, HRESULT); // -> S_OK
stub_export!(3, DllUnregisterServer, HRESULT); // -> S_OK
