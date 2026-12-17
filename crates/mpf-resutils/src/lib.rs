//! Portable model of Wine 11.22 `dlls/resutils/{resutils.spec,Makefile.in}`, pinned at
//! `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
//!
//! `dlls/resutils` has no module C, IDL, RC or TLB sources. Its 71 `@ stub` exports are
//! raising code using shared `libs/winecrt0/stub.c`: imported `RaiseException` in an
//! endless retry loop, with module/export-name payloads. This model returns records
//! instead of raising; constants and modeled payloads are not native ABI/SEH proof.
//! See the [native runtime and builder contract](../../mpf-resutils-runtime/PORTING.md).
//!
//! Ported:
//! - `resutils.spec` export table: [`EXPORTS`], [`export_stub`]
//! - the 71 `@ stub` exports, one helper each, named in snake_case after the C names (for example
//!   [`res_util_dup_string`] for `ResUtilDupString`)
//! - `__wine_spec_unimplemented_stub` and the record it raises: [`wine_spec_unimplemented_stub`],
//!   [`StubException`], [`EXCEPTION_WINE_STUB`], [`EXCEPTION_NONCONTINUABLE`]
//!
//! Portable-only omissions (not native runtime omissions):
//! - Native calling conventions, default winecrt0 BOOL entry, exception dispatch/unwind and
//!   retry behavior. Upstream exports are raising stubs, not working cluster/resource APIs.
//! - Native ordinal lookup and winebuild's ordinal fallback for unnamed payloads. All exports
//!   here are named; native ordinals 1–71 follow the pinned source declaration order.
//! - `--prefer-native`: an image bit with real Wine loader-policy effects, preserved by the
//!   native builder but not represented by this model. `IMPORTLIB = resutils` requests an
//!   upstream build artifact, not a runtime dependency.

mod exports;
mod stub;

pub use exports::{export_stub, EXPORTS};
pub use stub::*;

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
