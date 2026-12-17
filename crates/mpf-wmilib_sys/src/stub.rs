/// `EXCEPTION_WINE_STUB` from `include/winternl.h`.
pub const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;

/// `EXCEPTION_NONCONTINUABLE` from `include/winnt.h`.
pub const EXCEPTION_NONCONTINUABLE: u32 = 0x01;

/// The module name `winebuild` passes to stubs, from `MODULE = wmilib.sys` in `dlls/wmilib.sys/Makefile.in`.
pub const MODULE_NAME: &str = "wmilib.sys";

/// Portable value model of the record that `__wine_spec_unimplemented_stub` raises.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StubException {
    pub code: u32,
    pub flags: u32,
    pub number_parameters: u32,
    pub module: &'static str,
    pub function: &'static str,
}

/// Models Wine 11.22 `__wine_spec_unimplemented_stub` from `libs/winecrt0/stub.c`.
/// The C helper loops over noncontinuable `RaiseException` calls, retrying if one
/// returns. This portable model returns the payload instead; real native raising,
/// caller SEH and retries belong to the separate `mpf-wmilib-runtime` crate.
pub fn wine_spec_unimplemented_stub(module: &'static str, function: &'static str) -> StubException {
    StubException {
        code: EXCEPTION_WINE_STUB,
        flags: EXCEPTION_NONCONTINUABLE,
        // The module and the function name.
        number_parameters: 2,
        module,
        function,
    }
}
