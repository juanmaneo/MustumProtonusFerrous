//! Partial port of the portable Wine X3DAudio logic for `x3daudio1_1.dll`.
//!
//! Exposes the spec exports, version and calling-convention metadata, and thin forwarding
//! wrappers for `F3DAudioInitialize` and `F3DAudioCalculate`. FAudio itself is not linked.

mod exports;
mod x3daudio;

pub use exports::{find_by_name, ExportEntry, EXPORTS, MODULE_NAME};
pub use x3daudio::*;

#[cfg(test)]
mod checks;
