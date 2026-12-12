//! Port of the export table, ABI signatures and build metadata in Wine's `dlls/softpub/softpub.spec` and `dlls/softpub/Makefile.in`.
//!
//! `dlls/softpub` has no C sources. `Makefile.in` sets `MODULE = softpub.dll` and
//! `IMPORTS = wintrust`, and `softpub.spec` defines the whole DLL.
//!
//! Ported:
//! - The complete `softpub.spec` export table, including every parameter list: [`EXPORTS`], [`Export`], [`ExportKind`], [`find_export`]
//! - i386 stdcall stack-byte counts and winebuild `.def` output for four PE targets: [`Export::stack_bytes`], [`def_file`], [`def_line`], [`Cpu`]
//! - Module name, import module and source metadata from `Makefile.in`: [`MODULE_NAME`], [`IMPORTS`], [`SOURCES`], [`EXTRA_DLL_FLAGS`]
//! - Forward resolution for the 21 `stdcall` lines that forward to `wintrust`: [`forward_target`]
//! - Live Wine 11.22 comparison of exports by name and ordinal, plus forwarder identity
//! - `EXCEPTION_WINE_STUB` and `EXCEPTION_NONCONTINUABLE`: [`EXCEPTION_WINE_STUB`],
//!   [`EXCEPTION_NONCONTINUABLE`]
//!
//! Modelled:
//! - The three `stub` exports and the `__wine_spec_unimplemented_stub` record they raise:
//!   [`wine_spec_unimplemented_stub`], [`StubException`], with one helper per export:
//!   [`softpub_free_def_usage_call_data`], [`softpub_load_def_usage_call_data`],
//!   [`add_personal_trust_db_pages`]
//!
//! Skipped:
//! - The forwarded functions themselves. They live in `wintrust.dll`, which the loader resolves.
//!   This crate records only the target.

//! - The ordinal branch of `__wine_spec_unimplemented_stub`, which takes the ordinal when an export
//!   has no name. `softpub.spec` names every export.
//! - The `for (;;)` loop in `__wine_spec_unimplemented_stub`. The port returns its exception record
//!   instead of looping.

mod build_metadata;
mod def;
mod exports;
mod stub;

pub use build_metadata::{EXTRA_DLL_FLAGS, IMPORTS, MODULE_NAME, SOURCES};
pub use def::{def_file, def_line, Cpu};
pub use exports::{find_export, forward_target, Export, ExportKind, EXPORTS};
pub use stub::{
    add_personal_trust_db_pages, softpub_free_def_usage_call_data,
    softpub_load_def_usage_call_data, wine_spec_unimplemented_stub, StubException,
    EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;

#[cfg(test)]
mod build_checks;
