//! Metadata-only description of Wine's `x3daudio1_7.dll` exports.
//!
//! Wine builds this DLL from shared C source and links FAudio; this crate does
//! not implement those routines. It records the spec declarations and the
//! resulting PE export metadata only.

//! `x3daudio.rs` also preserves source-derived wrapper call descriptions and version constants;
//! those helpers do not execute the native X3DAudio algorithms.

mod exports;
mod x3daudio;

pub use exports::{find_by_name, ExportEntry, EXPORTS, MODULE_NAME};
pub use x3daudio::*;

#[cfg(test)]
mod checks;
