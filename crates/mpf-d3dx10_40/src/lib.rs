//! Port of the local portable logic in Wine's `dlls/d3dx10_40`.
//!
//! Ported:
//! - `D3DX10CheckVersion` from `d3dx10_40_main.c`, which checks the D3D10 SDK version and the
//!   D3DX10 SDK version this DLL was built against (`version.rs`).
//! - The argument checks and input dispatch of `create_effect` and the effect entry points in
//!   `d3dx10_compiler.c`, which `d3dx10_40` builds from `PARENTSRC` (`effect.rs`).
//!
//! Skipped:
//! - Most exported functions are inherited from `dlls/d3dx9_36` via `PARENTSRC` or forwarded by
//!   the spec to `d3dx10_43`. Their target mapping is available through [`export_target`]; the
//!   function bodies are mostly COM, graphics, file, and decoder operations.
//! - The compile, preprocess, and effect-creation calls into d3dcompiler and the D3D10 device,
//!   and the file and resource I/O, are not ported. See `PORTING.md`.
//! - There are no `@ stub` exports in `d3dx10_40.spec`.

mod effect;
mod exports;
mod version;

pub use effect::{
    effect_input_from_file, effect_input_from_memory, effect_input_from_resource, preprocess_input,
    EffectError, EffectInput, FileLoadError, HResult,
};
pub use exports::{
    export_kind, export_target, resolve_export, ExportKind, ExportResolution, EXPORTS,
};
pub use version::d3dx10_check_version;

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
