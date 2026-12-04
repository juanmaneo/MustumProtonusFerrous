/// `EXCEPTION_WINE_STUB` from `include/winternl.h`, raised by `__wine_spec_unimplemented_stub`.
pub const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;

/// `EXCEPTION_NONCONTINUABLE` from `include/winnt.h`.
pub const EXCEPTION_NONCONTINUABLE: u32 = 0x0000_0001;

/// Number of arguments passed to `RaiseException` for a generated stub.
pub const STUB_ARGUMENT_COUNT: usize = 2;

/// Module name passed to `__wine_spec_unimplemented_stub`.
pub const MODULE_NAME: &str = "dciman32";

/// Exports declared `stub` in `dlls/dciman32/dciman32.spec`.
pub const STUB_EXPORTS: [&str; 17] = [
    "DCIBeginAccess",
    "DCICreateOffscreen",
    "DCICreateOverlay",
    "DCIDestroy",
    "DCIDraw",
    "DCIEndAccess",
    "DCIEnum",
    "DCISetClipList",
    "DCISetDestination",
    "DCISetSrcDestClip",
    "GetDCRegionData",
    "GetWindowRegionData",
    "WinWatchClose",
    "WinWatchDidStatusChange",
    "WinWatchGetClipList",
    "WinWatchNotify",
    "WinWatchOpen",
];

/// One `RaiseException` invocation made by a generated stub.
///
/// The two exception arguments are the module and function names, respectively.
/// This record does not simulate Windows exception dispatch or Wine's loop that
/// raises the exception again if execution resumes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StubFault {
    pub code: u32,
    pub flags: u32,
    pub argument_count: usize,
    pub module: &'static str,
    pub function: &'static str,
}

/// Fault raised by `function` if it is a `stub` export, or `None` otherwise.
/// Names are matched exactly, as `GetProcAddress` does.
pub fn stub_fault(function: &str) -> Option<StubFault> {
    STUB_EXPORTS
        .iter()
        .find(|&&name| name == function)
        .map(|&name| StubFault {
            code: EXCEPTION_WINE_STUB,
            flags: EXCEPTION_NONCONTINUABLE,
            argument_count: STUB_ARGUMENT_COUNT,
            module: MODULE_NAME,
            function: name,
        })
}
