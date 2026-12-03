//! Safe Rust port of the complete `dlls/dpnlobby` source metadata.
//!
//! The Wine directory contains only `dpnlobby.spec` and `Makefile.in`; it has no C implementation.
//! The port models the module/version metadata, data-only setting, one typed forwarder, exact
//! name/ordinal lookups, and the corresponding `.def` line rules. The forwarded implementation
//! remains in `dpnet` and is not reimplemented here.
//!
//! The conformance tests check the source files and parse the built x86-64 PE's export directory
//! using bounds-checked byte reads. There are no stubs or function pointers in this crate.

mod exports;
mod module;

pub use exports::{
    export_by_name, export_by_ordinal, forwarder_by_name, forwarder_by_ordinal, Export, Forwarder,
    EXPORTS, FORWARDS,
};
pub use module::{
    data_only_accepts, DATA_ONLY, DLL_NAME, FILE_DESCRIPTION, MODULE, PRODUCT_VERSION,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
