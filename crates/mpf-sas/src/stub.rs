/// `EXCEPTION_WINE_STUB` from `include/winternl.h`.
pub const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;

/// `EXCEPTION_NONCONTINUABLE` from `include/winnt.h`.
pub const EXCEPTION_NONCONTINUABLE: u32 = 0x01;

/// The record that `__wine_spec_unimplemented_stub` raises.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StubException {
    pub code: u32,
    pub flags: u32,
    pub number_parameters: u32,
    pub module: &'static str,
    pub function: &'static str,
}

/// `__wine_spec_unimplemented_stub` from `dlls/ntdll/exception.c`. The C function raises
/// the record in a loop and never returns, so the port returns the record instead.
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

/// Resolves a named stub export to the exception record it raises.
#[must_use]
pub fn export_stub(name: &str) -> Option<StubException> {
    let export = crate::export_by_name(name)?;
    match export.kind {
        crate::ExportKind::Stub => Some(wine_spec_unimplemented_stub(
            crate::MODULE_NAME,
            export.name,
        )),
    }
}

/// Resolves an ordinal stub export to the exception record it raises.
#[must_use]
pub fn export_stub_by_ordinal(ordinal: u16) -> Option<StubException> {
    let export = crate::export_by_ordinal(ordinal)?;
    match export.kind {
        crate::ExportKind::Stub => Some(wine_spec_unimplemented_stub(
            crate::MODULE_NAME,
            export.name,
        )),
    }
}

/// `SendSAS`, exported as `@ stub` in `dlls/sas/sas.spec`.
#[must_use]
pub fn send_sas() -> StubException {
    wine_spec_unimplemented_stub(crate::MODULE_NAME, "SendSAS")
}
