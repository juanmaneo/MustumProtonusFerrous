//! Port of the local portable logic in Wine's `dlls/d3dx10_40`.
//!
//! Ported:
//! - `D3DX10CheckVersion` from `d3dx10_40_main.c`, which checks the D3D10 SDK version and the
//!   D3DX10 SDK version this DLL was built against (`version.rs`).
//!
//! Skipped:
//! - Most exported functions are inherited from `dlls/d3dx9_36` via `PARENTSRC` or forwarded by
//!   the spec to `d3dx10_43`. Their target mapping is available through [`export_target`]; the
//!   function bodies are mostly COM, graphics, file, and decoder operations.
//! - There are no `@ stub` exports in `d3dx10_40.spec`.

mod exports;
mod version;

pub use exports::{
    export_kind, export_target, resolve_export, ExportKind, ExportResolution, EXPORTS,
};
pub use version::d3dx10_check_version;

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
