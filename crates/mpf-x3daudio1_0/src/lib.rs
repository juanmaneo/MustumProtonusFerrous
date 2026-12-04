//! Export metadata for Wine's `x3daudio1_0.dll` spec.
//!
//! This crate does not implement the DLL entrypoints or X3DAudio calculations. The spec targets
//! are recorded as metadata and are not PE forwarder strings.

//! `x3daudio.rs` also preserves source-derived wrapper call descriptions and version constants;
//! those helpers do not execute the native X3DAudio algorithms.

mod exports;
mod x3daudio;

pub use exports::{find_by_name, ExportEntry, EXPORTS, MODULE_NAME};
pub use x3daudio::*;

#[cfg(test)]
mod checks;
