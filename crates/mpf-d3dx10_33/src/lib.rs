//! Port of the portable logic in Wine's `dlls/d3dx10_33`.
//!
//! The C bodies for this DLL are in the parent directory, `dlls/d3dx9_36`, because
//! `dlls/d3dx10_33/Makefile.in` sets `PARENTSRC = ../d3dx9_36`. The local directory holds only
//! `d3dx10_33_main.c` and `d3dx10_33.spec`.
//!
//! Ported:
//! - `D3DX10CheckVersion` from `d3dx10_33_main.c`: [`d3dx10_check_version`].
//! - The complete `d3dx10_33.spec` export table and explicit name-to-forwarder resolution API:
//!   [`EXPORTS`], [`ExportKind`], [`ExportResolution`], [`export_kind`], [`resolve_export`].
//!
//! Skipped:
//! - Executing the forwarders: their implementations are in other DLLs, and resolving PE
//!   forwarders at runtime is the Windows loader's job.
//! - The `@ stub` exports. `d3dx10_33.spec` has no `@ stub` lines, so there are no
//!   `StubException` records to model.
//! - The bodies of `D3DX10CompileFromMemory`, `D3DX10CreateEffectFromFileA/W`,
//!   `D3DX10CreateEffectFromMemory`, `D3DX10CreateEffectFromResourceA/W` and
//!   `D3DX10PreprocessShaderFromMemory`. They are in `dlls/d3dx9_36/d3dx10_compiler.c`, which
//!   this DLL compiles through `PARENTSRC`. They are wrappers around `D3DCompile`,
//!   `D3DPreprocess` and `D3D10CreateEffectFromMemory`, plus file and resource loading, so the
//!   portable part is not separable from those calls. The verdict for this component is therefore
//!   `partial`.

mod exports;
mod version;

pub use exports::{export_kind, resolve_export, ExportKind, ExportResolution, EXPORTS};
pub use version::d3dx10_check_version;

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;
