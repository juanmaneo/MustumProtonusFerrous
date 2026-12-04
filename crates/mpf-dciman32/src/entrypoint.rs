/// `DLL_PROCESS_ATTACH` from the Windows headers.
pub const DLL_PROCESS_ATTACH: u32 = 1;

/// Module instance handle (`HINSTANCE`) represented as an integer address.
pub type Hinstance = usize;

/// Observable effects of Wine's default DLL entry point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DllEntryPointEffects {
    /// Wine's default `DllMain` returns `TRUE` for every reason.
    pub return_value: bool,
    /// The instance passed to `DisableThreadLibraryCalls` on process attach.
    /// `None` means that call is not made.
    pub disable_thread_library_calls: Option<Hinstance>,
}

/// Models the private `DllEntryPoint` export, which aliases Wine's default
/// `DllMain` when the DLL does not provide its own entry point.
///
/// The actual `DisableThreadLibraryCalls` API call is represented in the
/// returned effects and is not performed. The reserved pointer is ignored by
/// Wine's default implementation.
pub fn dll_entry_point(instance: Hinstance, reason: u32, _reserved: usize) -> DllEntryPointEffects {
    DllEntryPointEffects {
        return_value: true,
        disable_thread_library_calls: (reason == DLL_PROCESS_ATTACH).then_some(instance),
    }
}
