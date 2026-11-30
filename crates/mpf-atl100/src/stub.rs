use crate::object_map::Hresult;

/// `_ATL_VER_100` from Wine's ATL headers, supplied by atl100's `EXTRADEFS`.
pub const ATL_VER_100: u32 = 0x0a00;
/// `E_FAIL` from `include/winerror.h`.
const E_FAIL: Hresult = 0x8000_4005_u32 as Hresult;
/// `E_NOTIMPL` from `include/winerror.h`.
pub const E_NOTIMPL: Hresult = 0x8000_4001_u32 as Hresult;
/// `EXCEPTION_WINE_STUB` from Wine's `include/winternl.h`.
pub const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
/// `EXCEPTION_NONCONTINUABLE` from Wine's `include/winnt.h`.
pub const EXCEPTION_NONCONTINUABLE: u32 = 0x01;

/// The exception payload raised by Wine's `__wine_spec_unimplemented_stub`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StubException {
    pub code: u32,
    pub flags: u32,
    pub number_parameters: u32,
    pub module: &'static str,
    pub function: &'static str,
}

/// Models the exception raised by `__wine_spec_unimplemented_stub`; the C function does not
/// return, while the portable port returns its payload as data.
pub fn wine_spec_unimplemented_stub(module: &'static str, function: &'static str) -> StubException {
    StubException {
        code: EXCEPTION_WINE_STUB,
        flags: EXCEPTION_NONCONTINUABLE,
        number_parameters: 2,
        module,
        function,
    }
}

const ATL100_DLL_NAME: &str = "atl100.dll";

/// `AtlSetErrorInfo`, atl100.spec ordinal 25 (`@ stub`).
pub fn atl_set_error_info() -> StubException {
    wine_spec_unimplemented_stub(ATL100_DLL_NAME, "AtlSetErrorInfo")
}

/// `AtlDevModeW2A`, atl100.spec ordinal 29 (`@ stub`).
pub fn atl_dev_mode_w2a() -> StubException {
    wine_spec_unimplemented_stub(ATL100_DLL_NAME, "AtlDevModeW2A")
}

/// `AtlWinModuleRegisterWndClassInfoW`, atl100.spec ordinal 45 (`@ stub`).
pub fn atl_win_module_register_wnd_class_info_w() -> StubException {
    wine_spec_unimplemented_stub(ATL100_DLL_NAME, "AtlWinModuleRegisterWndClassInfoW")
}

/// `AtlWinModuleRegisterWndClassInfoA`, atl100.spec ordinal 46 (`@ stub`).
pub fn atl_win_module_register_wnd_class_info_a() -> StubException {
    wine_spec_unimplemented_stub(ATL100_DLL_NAME, "AtlWinModuleRegisterWndClassInfoA")
}

/// `AtlUnRegisterTypeLib`, atl100.spec ordinal 55 (`@ stub`).
pub fn atl_un_register_type_lib() -> StubException {
    wine_spec_unimplemented_stub(ATL100_DLL_NAME, "AtlUnRegisterTypeLib")
}

/// `AtlWinModuleRegisterClassExW`, atl100.spec ordinal 62 (`@ stub`).
pub fn atl_win_module_register_class_ex_w() -> StubException {
    wine_spec_unimplemented_stub(ATL100_DLL_NAME, "AtlWinModuleRegisterClassExW")
}

/// `AtlWinModuleRegisterClassExA`, atl100.spec ordinal 63 (`@ stub`).
pub fn atl_win_module_register_class_ex_a() -> StubException {
    wine_spec_unimplemented_stub(ATL100_DLL_NAME, "AtlWinModuleRegisterClassExA")
}

/// `AtlWinModuleTerm`, atl100.spec ordinal 66 (`@ stub`).
pub fn atl_win_module_term() -> StubException {
    wine_spec_unimplemented_stub(ATL100_DLL_NAME, "AtlWinModuleTerm")
}

/// `AtlFreeMarshalStream` from `dlls/atl/atl.c`: Wine currently returns `S_OK` without freeing.
pub fn atl_free_marshal_stream() -> Hresult {
    0
}

/// `AtlMarshalPtrInProc` is a Wine FIXME stub that returns `E_FAIL`.
pub fn atl_marshal_ptr_in_proc() -> Hresult {
    E_FAIL
}

/// `AtlUnmarshalPtr` is a Wine FIXME stub that returns `E_FAIL`.
pub fn atl_unmarshal_ptr() -> Hresult {
    E_FAIL
}

/// `AtlIPersistStreamInit_Load` is a Wine FIXME stub that returns `S_OK`.
pub fn atl_ipersist_stream_init_load() -> Hresult {
    0
}

/// `AtlIPersistStreamInit_Save` is a Wine FIXME stub that returns `S_OK`.
pub fn atl_ipersist_stream_init_save() -> Hresult {
    0
}

/// `AtlIPersistPropertyBag_Load` is a Wine FIXME stub that returns `S_OK`.
pub fn atl_ipersist_property_bag_load() -> Hresult {
    0
}

/// `AtlIPersistPropertyBag_Save` is a Wine FIXME stub that returns `S_OK`.
pub fn atl_ipersist_property_bag_save() -> Hresult {
    0
}

/// `AtlSetPerUserRegistration` is a Wine FIXME stub that returns `E_NOTIMPL`.
pub fn atl_set_per_user_registration(_enable: bool) -> Hresult {
    E_NOTIMPL
}

/// `AtlGetPerUserRegistration` writes false and returns `S_OK` in Wine 11.22.
pub fn atl_get_per_user_registration(enabled: &mut bool) -> Hresult {
    *enabled = false;
    0
}

/// `AtlGetVersion` returns the `_ATL_VER` value compiled into atl100.dll.
pub fn atl_get_version() -> u32 {
    ATL_VER_100
}
