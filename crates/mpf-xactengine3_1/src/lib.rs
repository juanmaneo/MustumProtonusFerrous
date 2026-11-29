//! Partial port of the portable Wine `xactengine3_1` logic (`XACT3_VER=0x0301`).
//!
//! Reference: `dlls/xactengine3_1/Makefile.in`, `dlls/xactengine3_1/xactengine3_1.spec`,
//! `dlls/xactengine3_7/xact_classes.idl`, `dlls/xactengine3_7/xact_dll.c`, and `include/xact3.h`.
//!
//! Exposes the spec export table, version/GUID constants, notification type mappings,
//! `unwrap_notificationdesc` flag selection, callback payload dispatch, notification context
//! registration, and deterministic COM/class-factory/initialization gates.

mod exports;
mod xact;

pub use exports::{find_by_name, ExportEntry, EXPORTS, MODULE_NAME};
pub use xact::*;

#[cfg(test)]
mod checks;
