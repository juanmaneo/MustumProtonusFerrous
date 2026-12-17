//! Portable export/exception-record model of Wine 11.22's `dlls/npptools`, pinned
//! at `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
//!
//! Sources: `dlls/npptools/{Makefile.in,npptools.spec}` and shared
//! `libs/winecrt0/{dll_main.c,stub.c}`. There is no module-specific C implementation;
//! all 60 exports are unknown-signature stubs. The shared helper uses imported
//! `RaiseException`, not `RtlRaiseException` or a logger.
//!
//! Modeled:
//! - The spec-order export inventory: [`is_export`], [`call_export`], [`STUB_EXPORTS`].
//! - One helper per `@ stub`, such as [`create_blob`], returning an exception record:
//!   [`wine_spec_unimplemented_stub`], [`StubException`].
//! - Record values: [`EXCEPTION_WINE_STUB`], [`EXCEPTION_NONCONTINUABLE`] and
//!   [`NPPTOOLS_DLL_NAME`].
//!
//! Portable-only omissions:
//! - Helpers return records instead of raising through the shared `RaiseException`
//!   retry loop. No packet-capture/network/blob/backend API is implemented.
//! - Native ABI, PE ordinals, default winecrt0 BOOL entry, SEH and loader policy are
//!   not exercised here. The Makefile's `--prefer-native` sets a real Wine loader bit:
//!   default selection consults the builtin's bit, not the native candidate's bit.
//!
//! These modeled values are not native proof; portable omissions are not native omissions.
//! See the [native runtime port](../../mpf-npptools-runtime/PORTING.md) for its source
//! contract, implementation, offline builds and validation scope.

mod exports;
mod stub;

pub use exports::{call_export, is_export};
pub use stub::*;

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
