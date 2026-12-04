//! Export metadata for Wine's `x3daudio1_2.dll`.
//!
//! The source directory supplies a spec and Makefile but no DLL implementation of its own.
//! This crate records that export metadata; it does not implement X3DAudio runtime behavior.

//! `x3daudio.rs` also preserves source-derived wrapper call descriptions and version constants;
//! those helpers do not execute the native X3DAudio algorithms.

mod exports;
mod x3daudio;

pub use exports::{find_by_name, ExportEntry, EXPORTS, MODULE_NAME};
pub use x3daudio::*;

#[cfg(test)]
mod checks;
