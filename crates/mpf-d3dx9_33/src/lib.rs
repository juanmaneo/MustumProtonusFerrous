//! Partial Rust port of Wine's `dlls/d3dx9_33`.
//!
//! Ported:
//! - The 68 `@ stub` exports from `d3dx9_33.spec`, in spec order, using the
//!   `__wine_spec_unimplemented_stub` exception record model in [`stub`].
//! - `D3DXCheckVersion` from inherited `dlls/d3dx9_36/main.c`, with the SDK values selected by
//!   `d3dx9_33/Makefile.in` (`D3D_SDK_VERSION = 32`, `D3DX_SDK_VERSION = 33`).
//!
//! Skipped:
//! - All other exports and implementations, including the `@ stdcall` exports backed by the
//!   shared D3DX9 sources. This crate is a partial port, not a full D3DX9 implementation.
//! - Wine's actual exception raising/control flow; [`wine_spec_unimplemented_stub`] returns the
//!   exception record instead of raising it.

mod stub;

pub use stub::{
    d3dx9_33_stub, wine_spec_unimplemented_stub, StubException, D3DX9_33_DLL_NAME,
    D3DX_SDK_VERSION, D3D_SDK_VERSION, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB, STUB_EXPORTS,
};

/// `D3DXCheckVersion` from `dlls/d3dx9_36/main.c` for the SDK versions selected by this crate.
///
/// The C `BOOL` result is represented as a Rust `bool`.
pub const fn d3dx_check_version(d3d_sdk_ver: u32, d3dx_sdk_ver: u32) -> bool {
    d3d_sdk_ver == D3D_SDK_VERSION && d3dx_sdk_ver == D3DX_SDK_VERSION
}

#[cfg(test)]
mod export_checks;
