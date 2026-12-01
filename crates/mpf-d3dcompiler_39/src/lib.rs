//! Port of selected portable behavior from Wine's `dlls/d3dcompiler_39` and its shared
//! `dlls/d3dcompiler_43` implementation.
//!
//! The directory has no C sources. `Makefile.in` sets `PARENTSRC = ../d3dcompiler_43`, so the
//! exported functions are the `d3dcompiler_43` sources built with `D3D_COMPILER_VERSION=39`.
//!
//! Ported:
//! - `d3dcompiler_39.spec` export descriptions and unimplemented stub records.
//! - The section-selection and argument-precondition slice of the three signature-blob exports
//!   from the shared `d3dcompiler_43/blob.c` implementation. Callers provide the section tags
//!   obtained by parsing DXBC; this crate does not parse containers or construct output blobs.
//!
//! Skipped:
//! - Compiler, disassembler, preprocessing, reflection, forwarding targets, DXBC parsing and
//!   blob allocation/serialization. The `@ stdcall` ABI wrappers are also not implemented.

mod exports;
mod signature_blob;
mod stub;

pub use exports::{export_kind, ExportKind, EXPORTS};
pub use signature_blob::{signature_blob_sections, SignatureBlobError, SignatureBlobKind};
pub use stub::{
    d3d_disassemble_effect, d3d_return_failure1, debug_set_mute, wine_spec_unimplemented_stub,
    StubException, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;

#[cfg(test)]
mod signature_checks;
