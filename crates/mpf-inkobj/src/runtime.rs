/// `S_FALSE` from `include/winerror.h`.
pub const S_FALSE: i32 = 1;
/// `S_OK` from `include/winerror.h`.
pub const S_OK: i32 = 0;
/// `DLL_PROCESS_ATTACH` from `include/winnt.h`.
pub const DLL_PROCESS_ATTACH: u32 = 1;

/// Observable effects of Wine's default DLL entry point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DllMainOutcome {
    /// The `BOOL` return value.
    pub ret: bool,
    /// Whether `DisableThreadLibraryCalls` is called.
    pub disable_thread_library_calls: bool,
}

/// `DllCanUnloadNow` from `libs/winecrt0/dll_canunload.c` always returns `S_FALSE`.
#[must_use]
pub const fn dll_can_unload_now() -> i32 {
    S_FALSE
}

/// `DllRegisterServer` from `libs/winecrt0/dll_register.c`.
///
/// `inkobj.dll` has no `WINE_REGISTRY` resource, so `__wine_register_resources` performs no
/// registrations and returns its initial `S_OK` result.
#[must_use]
pub const fn dll_register_server() -> i32 {
    S_OK
}

/// `DllUnregisterServer` from `libs/winecrt0/dll_register.c`.
///
/// `inkobj.dll` has no `WINE_REGISTRY` resource, so `__wine_unregister_resources` performs no
/// removals and returns its initial `S_OK` result.
#[must_use]
pub const fn dll_unregister_server() -> i32 {
    S_OK
}

/// The default entry point from `libs/winecrt0/dll_main.c`.
#[must_use]
pub const fn dll_main(reason: u32) -> DllMainOutcome {
    DllMainOutcome {
        ret: true,
        disable_thread_library_calls: reason == DLL_PROCESS_ATTACH,
    }
}
