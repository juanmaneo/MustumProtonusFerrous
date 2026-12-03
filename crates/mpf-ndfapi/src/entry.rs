/// `S_OK` from `include/winerror.h`.
pub const S_OK: i32 = 0;

/// `S_FALSE` from `include/winerror.h`.
pub const S_FALSE: i32 = 1;

/// `DLL_PROCESS_ATTACH` from `include/winnt.h`.
pub const DLL_PROCESS_ATTACH: u32 = 1;

/// What the default `DllMain` linked into `ndfapi.dll` did for one notification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DllMainOutcome {
    /// Whether it called `DisableThreadLibraryCalls(hinst)`.
    pub disabled_thread_calls: bool,
    /// The `BOOL` it returned.
    pub result: bool,
}

/// Default `DllCanUnloadNow` that `winebuild` links for `stdcall -private DllCanUnloadNow()`
/// with no body in `dlls/ndfapi`: it returns `S_FALSE`, so the DLL is never unloaded.
pub fn dll_can_unload_now() -> i32 {
    S_FALSE
}

/// Default `DllMain`, as disassembled from the Wine-built `ndfapi.dll`: on `DLL_PROCESS_ATTACH`
/// it disables thread notifications; every reason returns `TRUE`.
pub fn dll_main(reason: u32) -> DllMainOutcome {
    DllMainOutcome {
        disabled_thread_calls: reason == DLL_PROCESS_ATTACH,
        result: true,
    }
}

/// `DllRegisterServer`, a jump to `__wine_register_resources`. `ndfapi.dll` has no
/// `WINE_REGISTRY` resources, so the enumeration registers nothing and returns `S_OK`.
/// Not oracle-derived for the registry path: that path needs `AtlCreateRegistrar` and is not ported.
pub fn dll_register_server() -> i32 {
    S_OK
}

/// `DllUnregisterServer`, a jump to `__wine_unregister_resources`. With no `WINE_REGISTRY`
/// resources it unregisters nothing and returns `S_OK`.
pub fn dll_unregister_server() -> i32 {
    S_OK
}
