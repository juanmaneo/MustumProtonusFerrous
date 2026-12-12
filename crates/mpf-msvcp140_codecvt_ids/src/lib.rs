//! Port of Wine's data-only `dlls/msvcp140_codecvt_ids` DLL.
//!
//! Ported:
//! - All four exported `locale_id` objects, their exact names, C symbols, ordinals and zero
//!   initial values: [`EXPORTS`], [`LocaleIdExport`], [`LocaleId`]
//! - Name lookup and generated `winebuild --def` output for four PE architectures:
//!   [`export_by_name`], [`def_file`], [`def_line`], [`Cpu`]
//! - DLL build metadata: [`MODULE_NAME`], [`SOURCES`], [`SPEC_FILE`]
//!
//! The DLL only defines zero-initialized storage. The runtime's `++_Id_cnt` numbering that assigns
//! IDs on first use lives elsewhere (for example, `dlls/msvcp90/locale.c`).

mod build_metadata;
mod def;
mod exports;

pub use build_metadata::{MODULE_NAME, SOURCES, SPEC_FILE};
pub use def::{def_file, def_line, Cpu};
pub use exports::{export_by_name, LocaleId, LocaleIdExport, EXPORTS};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;

#[cfg(test)]
mod build_checks;
