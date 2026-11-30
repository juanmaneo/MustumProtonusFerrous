/// `EXCEPTION_WINE_STUB` from Wine's `include/winternl.h`.
pub const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;

/// `EXCEPTION_NONCONTINUABLE` from Wine's `include/winnt.h`.
pub const EXCEPTION_NONCONTINUABLE: u32 = 0x01;

/// The module name from `MODULE = imm.dll16` in `dlls/imm.dll16/Makefile.in`.
const IMM_DLL16_NAME: &str = "imm.dll16";

/// The exception record that `__wine_spec_unimplemented_stub` raises for a missing export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StubException {
    pub code: u32,
    pub flags: u32,
    pub number_parameters: u32,
    pub module: &'static str,
    pub function: &'static str,
}

/// Portable representation of Wine's `__wine_spec_unimplemented_stub` from
/// `dlls/ntdll/exception.c`. The C helper raises this record forever instead of returning it.
pub fn wine_spec_unimplemented_stub(module: &'static str, function: &'static str) -> StubException {
    StubException {
        code: EXCEPTION_WINE_STUB,
        flags: EXCEPTION_NONCONTINUABLE,
        number_parameters: 2,
        module,
        function,
    }
}

pub(crate) fn imm_dll16_stub(function: &'static str) -> StubException {
    wine_spec_unimplemented_stub(IMM_DLL16_NAME, function)
}
