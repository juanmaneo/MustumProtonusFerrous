//! Partial port of the portable Wine XACT2 logic for `xactengine2_7.dll` (`XACT3_VER = 0x0207`).
//!
//! Reference: `dlls/xactengine2_7/Makefile.in`, `dlls/xactengine2_7/xactengine2_7.spec`,
//! `dlls/xactengine3_7/xact_dll.c`, and `include/xact.h`.
//!
//! Exposes the spec exports, version constants, COM GUIDs, class-factory and interface
//! dispatch gates, notification type maps, notification field selection (`notify_flags`),
//! and version-gated helpers. Live FACT pointers, COM vtables, and heap/rbtree wrappers
//! remain outside this partial port.

mod exports;
mod xact;

pub use exports::{find_by_name, ExportEntry, EXPORTS, MODULE_NAME};
pub use xact::*;

#[cfg(test)]
mod checks;
