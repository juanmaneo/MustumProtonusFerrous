//! Port of Wine's `dlls/connect/main.c`, `connect.spec`, and shared Wine CRT defaults.
//!
//! Ported:
//! - All fifteen PE exports, automatic ordinals and private import policy: [`EXPORTS`],
//!   [`Export`], [`ExportKind`], [`export_kind`], [`export_ordinal`] and [`import_ordinal`].
//! - `IsInternetConnected` always returns [`S_OK`], without checking network state.
//! - `DllCanUnloadNow` always returns [`S_FALSE`].
//! - The default Wine `DllMain` returns TRUE and disables thread notifications only on process
//!   attach: [`dll_main`], [`DllMainOutcome`].
//! - All thirteen `@ stub` exports raise `EXCEPTION_WINE_STUB`; [`stub_fault`] returns the exact
//!   exception code, flags, parameter count and module/function names.
//!
//! The portable model returns the noncontinuable exception record instead of raising it in Wine's
//! infinite `RtlRaiseException` loop. The diagnostic `FIXME` trace and native `WINAPI` ABI are not
//! represented.

mod exports;
mod runtime;
mod stubs;

pub use exports::{export_kind, export_ordinal, import_ordinal, Export, ExportKind, EXPORTS};
pub use runtime::{
    dll_can_unload_now, dll_main, is_internet_connected, DllMainOutcome, DLL_PROCESS_ATTACH,
    S_FALSE, S_OK,
};
pub use stubs::{
    stub_fault, StubFault, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB, MODULE_NAME, STUB_EXPORTS,
};

#[cfg(test)]
mod edge_checks;

#[cfg(test)]
mod oracle_checks;
