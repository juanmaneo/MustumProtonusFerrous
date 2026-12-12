//! Complete metadata port of Wine's `dlls/sfc/sfc.spec` and `dlls/sfc/Makefile.in`.
//!
//! `dlls/sfc` has no C sources and no entry point (`-Wl,-noentry`). Its 16 exports are all PE
//! forwarders to `sfc_os`; nine are ordinal-only and seven are named. This crate records and
//! resolves that forwarding table without loading a DLL or calling any forwarded API.
//!
//! Ported:
//! - DLL and forward-module names: [`DLL_NAME`], [`FORWARD_MODULE`]
//! - The complete export table in spec order, including Wine's assigned ordinals and link targets:
//!   [`EXPORTS`], [`Export`]
//! - The name-pointer table sorted as in the PE export directory, where each index is a hint:
//!   [`name_table`]
//! - Lookup by name and ordinal: [`export_by_name`], [`export_by_ordinal`]
//! - Safe decomposition of a PE forwarder string: [`Export::forward_target`]
//! - i386 stdcall argument bytes encoded by each spec signature: [`Export::stack_bytes`]
//!
//! Function implementations belong to `mpf-sfc_os`; they are intentionally not called here. The
//! spec contains no `@ stub` records, so no Wine unimplemented-stub behavior needs porting.

mod def;
mod exports;

pub use def::{def_file, def_line, Cpu, EXTRA_DLL_FLAGS, IMPORT_LIB, MODULE_NAME, SOURCES};
pub use exports::{
    export_by_name, export_by_ordinal, name_table, Export, DLL_NAME, EXPORTS, FORWARD_MODULE,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod build_checks;

#[cfg(test)]
mod edge_checks;
