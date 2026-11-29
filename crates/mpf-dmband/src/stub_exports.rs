use super::*;
use mpf_winnt::HRESULT;

/// Generate a stub export that returns `STUB_EXCEPTION`.
macro_rules! stub_export {
    ($ord:expr, $name:ident, $ret:ty $(, $param:ty)*) => {
        #[no_mangle]
        pub unsafe extern "system" fn $name($(_: $param),*) -> $ret {
            0x8000_0100u32 as i32 // EXCEPTION_WINE_STUB
        }
    };
}

// dmband.spec exports
stub_export!(1, DllCanUnloadNow, HRESULT); // -> S_FALSE
stub_export!(2, DllGetClassObject, HRESULT); // -> STUB_EXCEPTION
stub_export!(3, DllRegisterServer, HRESULT); // -> S_OK
stub_export!(4, DllUnregisterServer, HRESULT); // -> S_OK
