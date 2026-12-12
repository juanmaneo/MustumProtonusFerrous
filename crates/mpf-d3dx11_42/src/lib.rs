//! Port of Wine's `dlls/d3dx11_42/d3dx11_42_main.c`, `d3dx11_42.spec` and `Makefile.in`.
//!
//! Ported:
//! - `D3DX11CheckVersion`: [`check_version`], with the SDK versions from
//!   `d3d11.h` ([`D3D11_SDK_VERSION`]) and the `-DD3DX11_SDK_VERSION=42`
//!   build define from `Makefile.in` ([`D3DX11_SDK_VERSION`]).
//! - The full 44-entry export table, spec arguments and private/stub metadata: [`EXPORTS`], [`Export`], [`ExportKind`].
//! - The spec's `-import` export targets and resolver: [`IMPORT_EXPORTS`], [`IMPORT_MODULES`], [`resolve_export`].
//! - i386 stdcall byte counts and winebuild `.def` output for four PE architectures: [`def_file`], [`def_line`], [`Cpu`].
//! - Makefile build metadata and the Wine unimplemented-stub exception record: [`MODULE_NAME`], [`IMPORT_LIB`], [`IMPORTS`], [`SOURCES`], [`EXTRA_DEFINES`], [`stub_exception`].
//! - Live Wine 11.22 validation of every export and `D3DX11CheckVersion`.
//!
//! Imported implementations remain in `d3dx11_43.dll`; this crate models their forward targets.

/// `D3D11_SDK_VERSION` from `d3d11.h`.
pub const D3D11_SDK_VERSION: u32 = 7;

/// `D3DX11_SDK_VERSION`, set by `-DD3DX11_SDK_VERSION=42` in `Makefile.in`.
pub const D3DX11_SDK_VERSION: u32 = 42;

mod build_metadata;
mod def;
mod exports;
mod stub;

pub use build_metadata::{
    EXTRA_DEFINES, FILE_DESCRIPTION, IMPORTS, IMPORT_LIB, MODULE_NAME, PRODUCT_VERSION, SOURCES,
    SPEC_FILE,
};
pub use def::{def_file, def_line, Cpu};
pub use exports::{
    resolve_export, Export, ExportKind, ExportTarget, EXPORTS, IMPORT_EXPORTS,
    IMPORT_EXPORT_MODULE, IMPORT_MODULES,
};
pub use stub::{stub_exception, StubException, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB};

/// `D3DX11CheckVersion`: true only when both SDK versions match exactly.
pub fn check_version(d3d_sdk_ver: u32, d3dx_sdk_ver: u32) -> bool {
    d3d_sdk_ver == D3D11_SDK_VERSION && d3dx_sdk_ver == D3DX11_SDK_VERSION
}

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;

#[cfg(test)]
mod build_checks;
