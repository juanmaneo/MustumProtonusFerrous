//! Partial port of Wine's `dlls/d3dx9_41`.
//!
//! The DLL's `Makefile.in` sets `PARENTSRC = ../d3dx9_36` and
//! `D3DX_SDK_VERSION = 41`.
//!
//! Ported:
//! - All 68 `@ stub` exports from `d3dx9_41.spec`, in spec order: [`STUB_EXPORTS`].
//! - The exception record produced for these exports by
//!   [`wine_spec_unimplemented_stub`], and [`stub_export`] for looking up a record by export.
//! - The inherited `D3DXCheckVersion` implementation from `d3dx9_36/main.c` as
//!   [`d3dx_check_version`]. Wine's `D3D_SDK_VERSION` is 32 and this DLL's D3DX SDK version is
//!   41, so both arguments must match those values.
//!
//! Skipped:
//! - Every other `@ stdcall` export and its implementation inherited from `d3dx9_36`; this crate
//!   does not claim to implement D3DX9 generally or to port the complete DLL.
//! - The non-returning exception-raising loop in Wine's stub helper. The Rust model returns the
//!   exception record instead of raising it.

mod stub;

pub use stub::{
    d3dx_check_version, stub_export, wine_spec_unimplemented_stub, StubException,
    D3DX9_41_DLL_NAME, D3DX_SDK_VERSION, D3D_SDK_VERSION, EXCEPTION_NONCONTINUABLE,
    EXCEPTION_WINE_STUB, STUB_EXPORTS,
};

#[cfg(test)]
mod checks;
