//! Port of the portable logic in Wine's `dlls/security/security.spec` and `dlls/security/Makefile.in`.
//!
//! Ported:
//! - The `security.spec` export table: [`EXPORTS`], [`Export`], [`export_by_name`] and
//!   [`export_by_ordinal`]. Every line is `@ stdcall` and forwards to `secur32`. The ordinals and
//!   argument counts are the ones `winebuild` derives in `parse_spec_export` and `assign_ordinals`
//!   (`tools/winebuild/parser.c`).
//! - The forward split: [`split_forward`].
//! - The PE-verified, data-only forwarding alias table and exact-name/ordinal lookup:
//!   [`EXPORT_ALIASES`], [`ExportAlias`], [`resolve_export_alias`] and
//!   [`resolve_export_alias_by_ordinal`]. Lookups return inert metadata; they do not load or call
//!   `secur32`.
//! - `MODULE` and `IMPORTS` from `Makefile.in`: [`MODULE`], [`IMPORTS`].
//!
//! Skipped:
//! - `security.dll` has no `.c` sources. Its only code is the forwards to `secur32`, which live in
//!   another DLL, so there is no function body to port.
//! - `@ stub` exports and the `__wine_spec_unimplemented_stub` record. The spec has none.
//! - The argument types (`ptr`, `str`, `long`, ...). Only the count is kept. The spec has no
//!   `-flag` tokens, explicit ordinals, or `thiscall` and `fastcall` entries.
//! - The `winebuild` lexer (`GetToken`) and its parse errors.

#![forbid(unsafe_code)]

mod aliases;
mod def;
mod exports;

pub use aliases::{
    resolve_export_alias, resolve_export_alias_by_ordinal, ExportAlias, EXPORT_ALIASES,
};
pub use def::{def_file, def_line, Cpu, EXTRA_DLL_FLAGS, IMPORTS_DLL, MODULE_NAME, SOURCES};
pub use exports::{
    export_by_name, export_by_ordinal, split_forward, Export, EXPORTS, IMPORTS, MODULE,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;

#[cfg(test)]
mod pe_conformance;
