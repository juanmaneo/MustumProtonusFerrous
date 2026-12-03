//! Portable model of Wine's spec-only `dlls/wdscore` module.
//!
//! All 93 entries in `wdscore.spec` are unconditional `@ stub` exports. Wine's
//! `__wine_spec_unimplemented_stub` raises `EXCEPTION_WINE_STUB` with the module and
//! export names; this crate models that exception rather than raising a native exception.
//!
//! Ported:
//! - The spec-order export table, implicit ordinals, and architecture availability:
//!   [`EXPORTS`], [`StubExport`], [`Arch`], [`find_export`], [`find_export_by_ordinal`],
//!   [`find_export_for_arch`]
//! - Stub dispatch by name or ordinal: [`dispatch_export`], [`dispatch_export_by_ordinal`]
//! - The Wine stub exception record: [`StubException`], [`wine_spec_unimplemented_stub`]
//! - Module and build metadata from `Makefile.in`: [`MODULE_NAME`], [`EXTRA_DLL_FLAGS`]
//!
//! This crate does not execute DLL code. The live oracle probe called every named export and
//! observed the same noncontinuable stub exception for each.

mod dispatch;
mod exports;
mod module;
mod stub;

pub use dispatch::{
    dispatch_export, dispatch_export_by_ordinal, export_stub, export_stub_by_ordinal, DispatchError,
};
pub use exports::{
    find_export, find_export_by_ordinal, find_export_for_arch, Arch, StubExport, EXPORTS,
};
pub use module::{prefers_native, EXTRA_DLL_FLAGS, MODULE_NAME};

/// Backwards-compatible name for the module constant from the initial crate scaffold.
pub const MODULE: &str = MODULE_NAME;
pub use stub::{
    wine_spec_unimplemented_stub, StubException, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
};

/// Non-comment export declarations in `wdscore.spec`.
pub const EXPORT_DECLARATIONS: usize = 93;
/// `@ stub` declarations in `wdscore.spec`.
pub const STUB_DECLARATIONS: usize = 93;
/// Named exports in `wdscore.spec`; every declaration is named.
pub const NAMED_EXPORT_DECLARATIONS: usize = 93;
/// Ordinal-only exports in `wdscore.spec`.
pub const ORDINAL_ONLY_EXPORTS: usize = 0;
/// Architecture-restricted exports in `wdscore.spec`.
pub const ARCH_RESTRICTED_EXPORTS: usize = 0;
/// C, IDL, resource, or other implementation inputs listed by `Makefile.in`.
pub const BUILD_INPUTS: usize = 0;

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;
#[cfg(test)]
mod spec_checks;
