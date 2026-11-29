//! Partial port of the portable Wine `xactengine3_6` logic (`XACT3_VER = 0x0306`).
//!
//! Reference: `dlls/xactengine3_6/Makefile.in`, `dlls/xactengine3_6/xactengine3_6.spec`,
//! `dlls/xactengine3_7/xact_dll.c`, and `include/xact3.h`.
//!
//! Exposes the spec exports, version and GUID constants (`CLSID_XACTENGINE`, `IID_IXACT3ENGINE`),
//! notification type maps, notification field-selection flags, callback dispatch classification,
//! notification registration/unregistration type-range gates, COM class-factory/interface gates,
//! and version-gated stub behavior. Live FACT engine/bank/cue/wave pointers and red-black tree
//! lookup remain outside this partial port.

mod exports;
mod xact;

pub use exports::{find_by_name, ExportEntry, EXPORTS, MODULE_NAME};
pub use xact::*;

#[cfg(test)]
mod checks;
