/// `DLL_PROCESS_ATTACH` from Wine's Windows headers.
pub const DLL_PROCESS_ATTACH: u32 = 1;

/// Observable effects of the default Wine DLL entry point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DllMainOutcome {
    /// The `BOOL` return value.
    pub ret: bool,
    /// Whether Wine calls `DisableThreadLibraryCalls`.
    pub disable_thread_library_calls: bool,
}

/// The default `DllMain` from `libs/winecrt0/dll_main.c`.
#[must_use]
pub const fn dll_main(reason: u32) -> DllMainOutcome {
    DllMainOutcome {
        ret: true,
        disable_thread_library_calls: reason == DLL_PROCESS_ATTACH,
    }
}
