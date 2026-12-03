//! Port of the portable logic in Wine's `dlls/d3dx10_42`.
//!
//! `Makefile.in` sets `PARENTSRC = ../d3dx9_36`. Its `SOURCES` are the local
//! `d3dx10_42_main.c` plus `d3dx10_compiler.c` and `d3dx_helpers.c`, which live in
//! `dlls/d3dx9_36`. The local `d3dx10_42.spec` forwards most exports to `d3dx10_43` and leaves
//! eight unforwarded, so their bodies come from the parent directory. This crate ports the
//! local `D3DX10CheckVersion` and the control flow of the eight unforwarded entry points.
//!
//! Ported:
//! - `D3DX10CheckVersion` from `d3dx10_42_main.c`: [`d3dx10_check_version`].
//! - Wine spec export resolution: [`resolve_export`] and [`ExportResolution`].
//! - `d3dx10_compiler.c` (built with `D3DX10_SDK_VERSION=42`): the `D3DX10CreateEffectFrom*`
//!   and `D3DX10PreprocessShaderFromMemory` / `D3DX10CompileFromMemory` decision logic, with
//!   the compiler, effect framework and loaders supplied through [`ShaderHost`].
//!
//! Skipped, parent-source bodies (`dlls/d3dx9_36`):
//! - `d3dx_helpers.c`: about 3.5k lines of WIC, DDS, TGA, pixel format and filter code shared
//!   with `d3dx9_36`. Its port belongs to the `d3dx9_36` component.
//! - The real `D3DCompile`, `D3DPreprocess` and `D3D10CreateEffectFromMemory` implementations,
//!   and the `d3dx_load_file` and `d3dx_load_resource_*` loaders. They are host services here.
//! - Trace output and `FIXME` diagnostics.
//!
//! Oracle provenance: see `oracle_checks.rs`. Boundaries are listed in `PORTING.md`.

mod compiler;
mod exports;
mod version;

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;

pub use compiler::{
    d3dx10_compile_from_memory, d3dx10_create_effect_from_file, d3dx10_create_effect_from_memory,
    d3dx10_create_effect_from_resource, d3dx10_preprocess_shader_from_memory, Blob, CompileRequest,
    Created, EffectError, EffectOptions, Failure, HResult, LoadError, ShaderHost,
    D3D10_ERROR_FILE_NOT_FOUND, D3DERR_INVALIDCALL, D3DX10_ERR_INVALID_DATA, E_FAIL,
};
pub use exports::{resolve_export, ExportResolution};
pub use version::d3dx10_check_version;
