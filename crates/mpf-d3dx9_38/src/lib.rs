//! First-pass, partial port of Wine's `dlls/d3dx9_38`.
//!
//! Ported:
//! - The 68 `@ stub` exports from `d3dx9_38.spec`, preserved in spec order as
//!   [`STUB_EXPORTS`]. [`stub_export`] returns the [`StubException`] record associated with a
//!   listed export; [`wine_spec_unimplemented_stub`] models the record raised by Wine's
//!   `__wine_spec_unimplemented_stub` (the non-returning exception loop is represented as a
//!   returned value).
//! - `D3DXCheckVersion` inherited through `PARENTSRC = ../d3dx9_36`, following the shared
//!   `main.c` comparison against `D3D_SDK_VERSION` (32 from Wine's `d3d9.h`) and this DLL's
//!   `D3DX_SDK_VERSION` (38 from its Makefile).
//!
//! Skipped:
//! - The `@ stdcall` export implementations from the shared parent and the many D3DX9 APIs
//!   declared by this spec. Only `D3DXCheckVersion` is ported; this crate does not implement the
//!   D3DX9 library as a whole.
//! - `D3DXCpuOptimizations` and other shared-parent behavior not requested as an export by this
//!   spec, and Wine's tracing/diagnostics, native ABI details, ordinals, and exception dispatch.

mod stub;

pub use stub::{
    d3dx9_38_stub, stub_export, wine_spec_unimplemented_stub, StubException, D3DX9_38_DLL_NAME,
    EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB, STUB_EXPORTS,
};

/// `D3D_SDK_VERSION`, from Wine's `include/d3d9.h`.
pub const D3D_SDK_VERSION: u32 = 32;

/// `D3DX_SDK_VERSION` from `dlls/d3dx9_38/Makefile.in`.
pub const D3DX_SDK_VERSION: u32 = 38;

/// Model of the shared-parent `D3DXCheckVersion` export.
///
/// Wine returns `TRUE` only when both SDK versions match the versions used to build this DLL.
pub fn d3dx9_38_check_version(d3d_sdk_version: u32, d3dx_sdk_version: u32) -> bool {
    d3d_sdk_version == D3D_SDK_VERSION && d3dx_sdk_version == D3DX_SDK_VERSION
}

#[cfg(test)]
mod checks;
