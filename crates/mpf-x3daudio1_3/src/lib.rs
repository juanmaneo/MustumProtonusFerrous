//! Export metadata for Wine's `x3daudio1_3.dll`.
//!
//! This crate describes the DLL's spec and PE exports only; it does not implement X3DAudio.

//! `x3daudio.rs` also preserves source-derived wrapper call descriptions and version constants;
//! those helpers do not execute the native X3DAudio algorithms.

mod exports;
mod x3daudio;

pub use exports::{find_by_name, ExportEntry, EXPORTS, MODULE_NAME};
pub use x3daudio::*;

#[cfg(test)]
mod checks;
