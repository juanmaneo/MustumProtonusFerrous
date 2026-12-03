/// `EXCEPTION_WINE_STUB` from `include/winternl.h`.
pub const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;

/// `EXCEPTION_NONCONTINUABLE` from `include/winnt.h`.
pub const EXCEPTION_NONCONTINUABLE: u32 = 0x01;

/// The null `ExceptionRecord` link in Wine's `EXCEPTION_RECORD`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExceptionRecordPointer {
    Null,
}

/// Symbolic value for the `ExceptionAddress` in Wine's `EXCEPTION_RECORD`.
///
/// Wine points this field at its common `__wine_spec_unimplemented_stub` helper. The actual
/// address is process- and build-specific, so the safe portable model records its identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExceptionAddress {
    WineSpecUnimplementedStub,
}

/// The complete exception payload raised by an `@ stub` export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StubException {
    pub code: u32,
    pub flags: u32,
    pub exception_record: ExceptionRecordPointer,
    pub exception_address: ExceptionAddress,
    pub number_parameters: u32,
    pub module: &'static str,
    pub function: &'static str,
}

/// `__wine_spec_unimplemented_stub` from `dlls/ntdll/exception.c`. It raises a non-continuable
/// `EXCEPTION_WINE_STUB` record with the module and function as its two information values. The
/// C function repeatedly raises the same record and never returns, so this safe portable model
/// returns the complete record payload instead of performing the native exception transfer.
pub fn wine_spec_unimplemented_stub(module: &'static str, function: &'static str) -> StubException {
    StubException {
        code: EXCEPTION_WINE_STUB,
        flags: EXCEPTION_NONCONTINUABLE,
        exception_record: ExceptionRecordPointer::Null,
        exception_address: ExceptionAddress::WineSpecUnimplementedStub,
        number_parameters: 2,
        module,
        function,
    }
}
