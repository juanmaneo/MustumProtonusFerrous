//! Portable model of Wine 11.22 `dlls/d3d12core/{Makefile.in,d3d12core.spec}` and
//! the shared stub helper in `libs/winecrt0/stub.c`. The module has no C sources;
//! `libs/winecrt0/dll_main.c` supplies its default entry.
//!
//! The separate [native runtime](../../mpf-d3d12core-runtime/PORTING.md) implements
//! the x86/x64 entry and raising stubs; its [live oracle](../../mpf-d3d12core-runtime/tests/README.md)
//! provides native ABI/SEH evidence. At this pin `D3D12SDKVersion` is callable
//! raising code, not data. Neither implementation provides Direct3D or VKD3D.
//!
//! Ported:
//! - `d3d12core.spec` export table: [`EXPORTS`], [`EXPORT_ORDINALS`], [`export_stub`],
//!   [`export_stub_by_ordinal`]
//! - `D3D12GetInterface` and `D3D12SDKVersion` (both `@ stub`): [`d3d12_get_interface`],
//!   [`d3d12_sdk_version`]
//! - `__wine_spec_unimplemented_stub` and the record it raises: [`wine_spec_unimplemented_stub`],
//!   [`StubException`], [`EXCEPTION_WINE_STUB`], [`EXCEPTION_NONCONTINUABLE`]
//!
//! Skipped:
//! - Native execution of the stubs: `libs/winecrt0/stub.c` loops on
//!   `RaiseException`; this model returns the exception record instead.
//! - The helper's `__cdecl` calling convention, generated export ABI, native
//!   `RaiseException`/SEH, and the default entry's attach-only
//!   `DisableThreadLibraryCalls` call and unconditional TRUE return.
//! - NULL `module` or `function` pointers and embedded NUL bytes. The port takes `&'static str`,
//!   so it cannot hold a NULL pointer, and it keeps the whole string where C stops at the first
//!   NUL. The oracle does not drive either case.
//! - Resolving an export by ordinal in this model's legacy live probe: the PE mapping is
//!   captured by [`EXPORT_ORDINALS`], but its `stubprobe.exe` accepts named exports only.
//!   The separate native oracle exercises both name and ordinal resolution on x86/x64.

mod exports;
mod stub;

pub use exports::{export_stub, export_stub_by_ordinal, EXPORTS, EXPORT_ORDINALS};
pub use stub::{
    d3d12_get_interface, d3d12_sdk_version, wine_spec_unimplemented_stub, StubException,
    EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
