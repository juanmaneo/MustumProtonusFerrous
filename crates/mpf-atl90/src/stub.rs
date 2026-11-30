/// `EXCEPTION_WINE_STUB` from `include/winternl.h`.
pub const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
/// `EXCEPTION_NONCONTINUABLE` from `include/winnt.h`.
pub const EXCEPTION_NONCONTINUABLE: u32 = 0x01;

const ATL90_DLL_NAME: &str = "atl90.dll";

/// The exception data raised by Wine's `__wine_spec_unimplemented_stub`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StubException {
    pub code: u32,
    pub flags: u32,
    pub number_parameters: u32,
    pub module: &'static str,
    pub function: &'static str,
}

/// Models the non-returning Wine stub by returning its exception record.
pub fn wine_spec_unimplemented_stub(module: &'static str, function: &'static str) -> StubException {
    StubException {
        code: EXCEPTION_WINE_STUB,
        flags: EXCEPTION_NONCONTINUABLE,
        number_parameters: 2,
        module,
        function,
    }
}

macro_rules! atl90_stub {
    ($name:ident, $export:literal) => {
        pub fn $name() -> StubException {
            wine_spec_unimplemented_stub(ATL90_DLL_NAME, $export)
        }
    };
}

atl90_stub!(atl_set_error_info, "AtlSetErrorInfo");
atl90_stub!(atl_dev_mode_w2a, "AtlDevModeW2A");
atl90_stub!(
    atl_win_module_register_wnd_class_info_w,
    "AtlWinModuleRegisterWndClassInfoW"
);
atl90_stub!(
    atl_win_module_register_wnd_class_info_a,
    "AtlWinModuleRegisterWndClassInfoA"
);
atl90_stub!(atl_un_register_type_lib, "AtlUnRegisterTypeLib");
atl90_stub!(
    atl_win_module_register_class_ex_w,
    "AtlWinModuleRegisterClassExW"
);
atl90_stub!(
    atl_win_module_register_class_ex_a,
    "AtlWinModuleRegisterClassExA"
);
atl90_stub!(atl_win_module_term, "AtlWinModuleTerm");
