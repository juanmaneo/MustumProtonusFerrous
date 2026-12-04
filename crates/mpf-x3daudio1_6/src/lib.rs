//! Wine export metadata for `x3daudio1_6.dll`.
//!
//! The export table follows `dlls/x3daudio1_6/x3daudio1_6.spec`; the descriptive call model
//! is based on the shared `dlls/xaudio2_7/x3daudio.c` source. This crate does not implement
//! the DLL runtime or link FAudio.

mod exports;
mod x3daudio;

pub use exports::{find_by_name, ExportEntry, ExportTarget, SpecOrdinal, EXPORTS, MODULE_NAME};
pub use x3daudio::*;

#[cfg(test)]
mod checks;
