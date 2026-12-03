//! Partial behavior port for Wine's `dlls/d3dcompiler_40`.
//!
//! Its `Makefile.in` sets `PARENTSRC = ../d3dcompiler_43`, so the callable export bodies are
//! shared with `d3dcompiler_43`; the local DLL directory supplies the versioned export spec.
//!
//! Ported:
//! - The 12 entries of `d3dcompiler_40.spec`, with their kind (`stdcall` or `stub`):
//!   [`EXPORTS`], [`Export`], [`Kind`] and [`export`].
//! - The three `@ stub` exports, `DebugSetMute`, `D3DDisassemble10Effect` and
//!   `D3DReturnFailure1`, which winebuild points at `__wine_spec_unimplemented_stub`:
//!   [`debug_set_mute`], [`d3d_disassemble10_effect`], [`d3d_return_failure1`] and
//!   [`stub_exception`], with [`wine_spec_unimplemented_stub`] and [`StubException`] (`stub.rs`).
//!
//! Skipped:
//! - The bodies of the nine `stdcall` exports. They are in `dlls/d3dcompiler_43`, which this
//!   crate does not port, so this component is partial.
//! - The `D3DGetBlobPart` signature selection behavior from `dlls/d3dcompiler_43/blob.c` for
//!   input, output, and input-and-output signatures: [`get_signature_sections`]. It selects
//!   DXBC chunks; it does not build blobs or implement the COM blob API.
//!
//! Not ported: compiler bodies, DXBC serialization, other blob-part types, and trace output.
//! - Blob creation and serialization (`D3DCreateBlob`, `D3DStripShader`, and the other
//!   `D3DGetBlobPart` parts).
//! - `TRACE` output: diagnostics only.

mod dxbc;
mod spec;
mod stub;

pub use dxbc::{
    get_signature_sections, BlobPartError, DxbcSection, SignaturePart, SignatureSections,
};
pub use spec::{export, Export, Kind, EXPORTS};
pub use stub::{
    d3d_disassemble10_effect, d3d_return_failure1, debug_set_mute, stub_exception,
    wine_spec_unimplemented_stub, StubException, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
};

#[cfg(test)]
mod dxbc_checks;
#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;
