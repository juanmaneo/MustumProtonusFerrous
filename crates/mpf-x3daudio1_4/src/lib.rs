//! Partial port of the portable Wine X3DAUDIO logic for x3daudio1_4.dll.
//!
//! Built from `dlls/xaudio2_7/x3daudio.c` with `X3DAUDIO1_VER=4` and `XAUDIO2_VER=4`.
//! Exposes the spec exports, version constants, handle size, and thin wrappers that describe
//! the F3DAudio call each export forwards to. FAudio itself is not linked.

mod exports;
mod x3daudio;

pub use exports::{find_by_name, ExportEntry, EXPORTS, MODULE_NAME};
pub use x3daudio::*;

#[cfg(test)]
mod checks;
