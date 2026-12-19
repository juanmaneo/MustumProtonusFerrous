/// `EXCEPTION_WINE_STUB` from `include/winternl.h`.
pub const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;

/// `EXCEPTION_NONCONTINUABLE` from `include/winnt.h`.
pub const EXCEPTION_NONCONTINUABLE: u32 = 0x01;

/// The function argument `winebuild` passes to `__wine_spec_unimplemented_stub`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StubFunction {
    /// A named export: the name string.
    Name(&'static str),
    /// A nameless `@` export: the ordinal, passed where a name string would otherwise go.
    Ordinal(u16),
}

/// The record that `__wine_spec_unimplemented_stub` raises.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StubException {
    pub code: u32,
    pub flags: u32,
    pub number_parameters: u32,
    pub module: &'static str,
    pub function: StubFunction,
}

/// Models `__wine_spec_unimplemented_stub` from Wine 11.22's pinned
/// `libs/winecrt0/stub.c`. The shared helper calls imported `RaiseException` with
/// the module/function payload and retries if it returns; this portable model
/// returns a record instead of raising or implementing that native retry loop.
pub fn wine_spec_unimplemented_stub(module: &'static str, function: StubFunction) -> StubException {
    StubException {
        code: EXCEPTION_WINE_STUB,
        flags: EXCEPTION_NONCONTINUABLE,
        // The module and the function argument.
        number_parameters: 2,
        module,
        function,
    }
}
