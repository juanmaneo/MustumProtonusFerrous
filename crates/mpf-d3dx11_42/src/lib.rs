//! Port of the portable logic in Wine's `dlls/d3dx11_42/d3dx11_42_main.c`,
//! `d3dx11_42.spec`, and `Makefile.in`.
//!
//! Ported:
//! - `D3DX11CheckVersion`: [`check_version`], with the SDK versions from
//!   `d3d11.h` ([`D3D11_SDK_VERSION`]) and the `-DD3DX11_SDK_VERSION=42`
//!   build define from `Makefile.in` ([`D3DX11_SDK_VERSION`]).
//! - The spec's `-import` export target table and resolver: [`IMPORT_EXPORTS`],
//!   [`IMPORT_MODULES`], and [`resolve_export`].
//!
//! Skipped:
//! - The implementations behind imported targets: they live in the target modules.
//! - Every `@ stub` export: these are not implemented in Wine.

/// `D3D11_SDK_VERSION` from `d3d11.h`.
pub const D3D11_SDK_VERSION: u32 = 7;

/// `D3DX11_SDK_VERSION`, set by `-DD3DX11_SDK_VERSION=42` in `Makefile.in`.
pub const D3DX11_SDK_VERSION: u32 = 42;

mod exports;
pub use exports::{
    resolve_export, ExportTarget, IMPORT_EXPORTS, IMPORT_EXPORT_MODULE, IMPORT_MODULES,
};

/// `D3DX11CheckVersion`: true only when both SDK versions match exactly.
pub fn check_version(d3d_sdk_ver: u32, d3dx_sdk_ver: u32) -> bool {
    d3d_sdk_ver == D3D11_SDK_VERSION && d3dx_sdk_ver == D3DX11_SDK_VERSION
}

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
