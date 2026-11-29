//! Partial port of the portable Wine XAUDIO2 logic for version 4.
//!
//! Exposes the spec exports and deterministic GUID, class-factory, interface, HRESULT, XAPO,
//! and engine callback-table behavior. Object construction, COM vtables, and FAudio forwarding
//! remain outside this partial port.

mod exports;
mod xaudio2;

pub use exports::{find_by_name, ExportEntry, EXPORTS, MODULE_NAME};
pub use xaudio2::*;

#[cfg(test)]
mod checks;
