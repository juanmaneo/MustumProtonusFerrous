//! Port of the portable logic in Wine's `dlls/icmui/icmui.c`, plus the stub-export behaviour
//! declared in `dlls/icmui/icmui.spec`.
//!
//! Ported:
//! - `SetupColorMatchingW` (`@ stdcall`): always `FALSE` with `ERROR_INVALID_PARAMETER`:
//!   [`setup_color_matching_w`], [`SetupColorMatchingWResult`], [`ERROR_INVALID_PARAMETER`]
//! - `SetupColorMatchingA` (`@ stub`) and the `__wine_spec_unimplemented_stub` record it raises:
//!   [`setup_color_matching_a`], [`wine_spec_unimplemented_stub`], [`StubException`]
//! - Default Wine `DllMain` and the `icmui.spec` export table, ordinals, signatures and import
//!   policy: [`dll_main`], [`DllMainOutcome`], [`EXPORTS`], [`Export`], [`ExportArg`],
//!   [`ExportKind`], [`export_kind`], [`export_ordinal`] and [`import_ordinal`].
//!
//! Skipped:
//! - The `FIXME` trace of `cms` and actual `__stdcall` ABI entry; the C body only prints `cms`
//!   and never dereferences it, so the portable model takes no argument.
//! - The `WINE_DEFAULT_DEBUG_CHANNEL` setup and the OS call to `DisableThreadLibraryCalls`.

mod dllmain;
mod exports;
mod setup;
mod stub;

pub use dllmain::{dll_main, DllMainOutcome, DLL_PROCESS_ATTACH};
pub use exports::{
    export_kind, export_ordinal, import_ordinal, Export, ExportArg, ExportKind, EXPORTS,
};
pub use setup::{setup_color_matching_w, SetupColorMatchingWResult, ERROR_INVALID_PARAMETER};
/// Module name from `dlls/icmui/Makefile.in`.
pub const MODULE_NAME: &str = "icmui.dll";
/// Import library name from `dlls/icmui/Makefile.in`.
pub const IMPORTLIB: &str = "icmui";
/// C sources from `dlls/icmui/Makefile.in`.
pub const SOURCES: [&str; 1] = ["icmui.c"];
/// No extra DLL flags are declared by `dlls/icmui/Makefile.in`.
pub const EXTRA_DLL_FLAGS: [&str; 0] = [];
pub use stub::{
    setup_color_matching_a, wine_spec_unimplemented_stub, StubException, EXCEPTION_NONCONTINUABLE,
    EXCEPTION_WINE_STUB,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
