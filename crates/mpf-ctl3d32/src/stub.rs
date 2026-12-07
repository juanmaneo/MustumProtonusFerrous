/// `EXCEPTION_WINE_STUB` from Wine's `include/winternl.h`.
pub const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;

/// `EXCEPTION_NONCONTINUABLE` from Wine's `include/winnt.h`.
pub const EXCEPTION_NONCONTINUABLE: u32 = 0x01;

/// The module name from `MODULE = ctl3d32.dll` in `dlls/ctl3d32/Makefile.in`.
const CTL3D32_MODULE: &str = "ctl3d32.dll";

/// The exception information supplied by Wine's generated unimplemented stub.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StubException {
    /// Exception code (`EXCEPTION_WINE_STUB`).
    pub code: u32,
    /// Exception flags (`EXCEPTION_NONCONTINUABLE`).
    pub flags: u32,
    /// Number of exception-information entries: module and function.
    pub number_parameters: u32,
    /// DLL/module name passed to `__wine_spec_unimplemented_stub`.
    pub module: &'static str,
    /// Export name passed to `__wine_spec_unimplemented_stub`.
    pub function: &'static str,
}

/// Describes the noncontinuable exception raised by a Wine spec stub.
///
/// Wine's `__wine_spec_unimplemented_stub` raises this record in a loop and never returns.
/// This safe model returns the record instead of raising a platform exception.
pub fn wine_spec_unimplemented_stub(module: &'static str, function: &'static str) -> StubException {
    StubException {
        code: EXCEPTION_WINE_STUB,
        flags: EXCEPTION_NONCONTINUABLE,
        number_parameters: 2,
        module,
        function,
    }
}

/// `Ctl3dSetStyle`, the parameterless `@ stub` at ordinal 19.
pub fn ctl3d_set_style() -> StubException {
    wine_spec_unimplemented_stub(CTL3D32_MODULE, "Ctl3dSetStyle")
}
