/// `EXCEPTION_WINE_STUB` from Wine's `include/winternl.h`.
pub const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;

/// `EXCEPTION_NONCONTINUABLE` from Wine's `include/winnt.h`.
pub const EXCEPTION_NONCONTINUABLE: u32 = 0x01;

/// Module name carried by Authz spec-file stubs.
pub const MODULE_FILE_NAME: &str = "authz.dll";

/// The exception record raised by Wine for an unimplemented spec-file export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StubException<'a> {
    pub code: u32,
    pub flags: u32,
    pub number_parameters: u32,
    /// `ExceptionInformation[0]`: the module name.
    pub module: &'static str,
    /// `ExceptionInformation[1]`: the export name.
    pub function: &'a str,
}

/// Models the shared behavior of an `@ stub` entry in `authz.spec`.
///
/// Wine raises this noncontinuable exception and does not return; the Rust model returns the
/// exception record so callers can inspect the deterministic outcome.
pub fn authz_spec_unimplemented_stub(function: &str) -> StubException<'_> {
    StubException {
        code: EXCEPTION_WINE_STUB,
        flags: EXCEPTION_NONCONTINUABLE,
        number_parameters: 2,
        module: MODULE_FILE_NAME,
        function,
    }
}
