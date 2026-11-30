//! Name-based invocation of the portable `atmlib` export behavior.

use crate::{
    atm_finish, atm_properly_loaded, export_kind, unimplemented_stub, ExportKind, StubException,
};

/// Modeled result of invoking an `atmlib` export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportResult<'a> {
    /// Result of `ATMProperlyLoaded` (`BOOL` false).
    Boolean(bool),
    /// Result of `ATMFinish` (zero).
    Integer(i32),
    /// Exception record raised by an unimplemented export.
    Stub(StubException<'a>),
}

/// Invokes a known export by its exact, case-sensitive name.
///
/// Stub exports return the modeled exception record because Wine's stub raises the exception
/// rather than returning normally. Unknown names produce `None`.
pub fn invoke_export<'a>(module: &'a str, function: &'a str) -> Option<ExportResult<'a>> {
    match export_kind(function)? {
        ExportKind::Stub => Some(ExportResult::Stub(unimplemented_stub(module, function))),
        ExportKind::Stdcall => match function {
            "ATMProperlyLoaded" => Some(ExportResult::Boolean(atm_properly_loaded())),
            "ATMFinish" => Some(ExportResult::Integer(atm_finish())),
            _ => None,
        },
    }
}
