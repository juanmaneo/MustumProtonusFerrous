/// `S_OK` from `include/winerror.h`.
pub const S_OK: i32 = 0;
/// `S_FALSE` from `include/winerror.h`.
pub const S_FALSE: i32 = 1;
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

/// `IsInternetConnected`: always returns `S_OK` without checking connectivity.
#[must_use]
pub const fn is_internet_connected() -> i32 {
    S_OK
}

/// `DllCanUnloadNow` from `libs/winecrt0/dll_canunload.c`: always returns `S_FALSE`.
#[must_use]
pub const fn dll_can_unload_now() -> i32 {
    S_FALSE
}

/// The default entry point from `libs/winecrt0/dll_main.c`.
#[must_use]
pub const fn dll_main(reason: u32) -> DllMainOutcome {
    DllMainOutcome {
        ret: true,
        disable_thread_library_calls: reason == DLL_PROCESS_ATTACH,
    }
}
