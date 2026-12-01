//! Partial Rust port of Wine's `dlls/d3dx9_35`.
//!
//! Ported:
//! - The 68 `@ stub` exports in `d3dx9_35.spec`, with names and order from Wine's spec.
//! - The exception-record model used by `__wine_spec_unimplemented_stub`.
//! - `D3DXCheckVersion` inherited from `dlls/d3dx9_36/main.c`, using the SDK values selected by
//!   this DLL (`D3D_SDK_VERSION = 32`, `D3DX_SDK_VERSION = 35`).
//!
//! Skipped:
//! - All other exports and implementations, including the `@ stdcall` exports backed by the
//!   shared D3DX9 sources. This crate is a partial port, not a full D3DX9 implementation.
//! - Wine's actual exception raising/control flow; [`wine_spec_unimplemented_stub`] returns the
//!   exception record instead of raising it.

mod exports;
mod stub;

pub use exports::{resolve_export_target, EXPORT_TARGETS};
pub use stub::{
    d3dx9_35_stub, stub_export, wine_spec_unimplemented_stub, StubException, D3DX9_35_DLL_NAME,
    D3DX_SDK_VERSION, D3D_SDK_VERSION, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB, STUB_EXPORTS,
};

/// `D3DXCheckVersion` from `dlls/d3dx9_36/main.c` for this DLL's SDK versions.
pub const fn d3dx_check_version(d3d_sdk_ver: u32, d3dx_sdk_ver: u32) -> bool {
    d3d_sdk_ver == D3D_SDK_VERSION && d3dx_sdk_ver == D3DX_SDK_VERSION
}

#[cfg(test)]
mod export_checks;
