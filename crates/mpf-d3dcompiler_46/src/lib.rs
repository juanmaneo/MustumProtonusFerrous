//! Port of the local export and stub behavior of Wine's `dlls/d3dcompiler_46`.
//!
//! Wine's `dlls/d3dcompiler_46/Makefile.in` sets `PARENTSRC = ../d3dcompiler_43` and
//! `-DD3D_COMPILER_VERSION=46`. The parent C sources are compiled into `d3dcompiler_46.dll`;
//! this is not a runtime forward to `d3dcompiler_43.dll`. [`EXPORTS`] and
//! [`parent_implementation`] record which exports resolve to those parent-source symbols, and
//! which are local stubs. Verdict: `partial`.
//!
//! Ported:
//! - `d3dcompiler_46.spec`'s 25 export records: [`EXPORTS`], [`ExportKind`], [`export_kind`],
//!   and [`parent_implementation`].
//! - The nine `@ stub` exports, which winebuild points at `__wine_spec_unimplemented_stub`:
//!   [`debug_set_mute`], [`d3d_compress_shaders`], [`d3d_decompress_shaders`],
//!   [`d3d_disassemble_10_effect`], [`d3d_disassemble_11_trace`], [`d3d_disassemble_region`],
//!   [`d3d_get_trace_instruction_offsets`], [`d3d_return_failure_1`] and
//!   [`d3d_set_blob_part`], with [`wine_spec_unimplemented_stub`] and [`StubException`]
//!   (`stub.rs`).
//!
//! Skipped:
//! - The C bodies of the parent-source exports, including `D3DAssemble`. The
//!   `d3dcompiler_43` crate covers only part of that tree.
//! - The `TRACE` output that the C code writes through `wine_dbgstr_*`. It is diagnostics only.

mod exports;
mod stub;

pub use exports::{
    export_kind, parent_implementation, ExportKind, ParentImplementation, D3D_COMPILER_VERSION,
    EXPORTS, PARENT_SOURCE,
};

pub use stub::{
    d3d_compress_shaders, d3d_decompress_shaders, d3d_disassemble_10_effect,
    d3d_disassemble_11_trace, d3d_disassemble_region, d3d_get_trace_instruction_offsets,
    d3d_return_failure_1, d3d_set_blob_part, debug_set_mute, wine_spec_unimplemented_stub,
    StubException, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
};

#[cfg(test)]
mod edge_checks;

#[cfg(test)]
mod oracle_checks;
