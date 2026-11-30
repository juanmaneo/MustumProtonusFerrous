//! Portable description of the exception raised by Wine's named `@ stub` exports.

/// `EXCEPTION_WINE_STUB` from Wine's `winecrt0/stub.c`.
pub const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
/// `EXCEPTION_NONCONTINUABLE` from `winnt.h`.
pub const EXCEPTION_NONCONTINUABLE: u32 = 0x01;
const MODULE: &str = "dsquery.dll";

/// The data passed to the Wine stub-exception helper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StubException {
    pub code: u32,
    pub flags: u32,
    pub number_parameters: u32,
    pub module: &'static str,
    pub function: &'static str,
}

/// Models `__wine_spec_unimplemented_stub` for a named export.
pub fn unimplemented_stub(function: &'static str) -> StubException {
    StubException {
        code: EXCEPTION_WINE_STUB,
        flags: EXCEPTION_NONCONTINUABLE,
        number_parameters: 2,
        module: MODULE,
        function,
    }
}

/// Ordinal 256: `OpenSavedDsQuery`.
pub fn open_saved_ds_query() -> StubException {
    unimplemented_stub("OpenSavedDsQuery")
}

/// Ordinal 257: `OpenSavedDsQueryW`.
pub fn open_saved_ds_query_w() -> StubException {
    unimplemented_stub("OpenSavedDsQueryW")
}

/// Ordinal 258: the exported `OpenQueryWindow` entry (distinct from the COM vtable method).
pub fn open_query_window_export() -> StubException {
    unimplemented_stub("OpenQueryWindow")
}

/// The named `DllInstall` entry is an `@ stub` in `dsquery.spec`.
pub fn dll_install() -> StubException {
    unimplemented_stub("DllInstall")
}
