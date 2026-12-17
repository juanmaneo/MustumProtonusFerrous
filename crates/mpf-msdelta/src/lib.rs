//! Portable export/exception model of Wine 11.22 `dlls/msdelta` (`msdelta.spec` and `Makefile.in`).
//!
//! `dlls/msdelta` has no `.c`, `.idl`, `.rc` or `.tlb` file. Its spec exports 15 names, all `@ stub`.
//! Winebuild routes them to `__wine_spec_unimplemented_stub` in `libs/winecrt0/stub.c`, not
//! `dlls/ntdll/exception.c`. That pinned shared helper loops on imported `RaiseException` and
//! has no `FIXME` logger; Wine's exception dispatcher may emit diagnostics instead.
//!
//! The separate [native runtime](../../mpf-msdelta-runtime/PORTING.md) implements x86/x64 entry,
//! raising stubs and image flags. This model returns records; it does not execute native
//! ABI/SEH or loader policy. Paired native proof remains pending main's integrated live runs.
//!
//! Ported:
//! - `msdelta.spec` export table: [`EXPORTS`], [`export_stub`]
//! - The 15 `@ stub` exports, one helper each (for example [`apply_delta_a`]), and the
//!   `__wine_spec_unimplemented_stub` record they raise: [`wine_spec_unimplemented_stub`],
//!   [`StubException`], [`EXCEPTION_WINE_STUB`], [`EXCEPTION_NONCONTINUABLE`]
//!
//! Skipped:
//! - The delta logic (`ApplyDelta*`, `CreateDelta*`, `GetDeltaInfo*`, `GetDeltaSignature*`,
//!   `DeltaFree`, `DeltaNormalizeProvidedB`). Wine ships only the stubs, so the reference has no
//!   code to port.
//! - The imported `RaiseException` call/retry loop, native calling convention and SEH delivery.
//! - The default entry from `libs/winecrt0/dll_main.c`: attach-only
//!   `DisableThreadLibraryCalls`, ignored backend result/reserved pointer, unconditional TRUE.
//! - `EXTRADLLFLAGS = -Wb,--prefer-native`: image bit 0x10 and Wine loader selection, not
//!   portable model behavior. Default competition consults the builtin's bit, not the candidate's.

mod exports;
mod stub;

pub use exports::{export_stub, EXPORTS};
pub use stub::{
    apply_delta_a, apply_delta_b, apply_delta_provided_b, apply_delta_w, create_delta_a,
    create_delta_b, create_delta_w, delta_free, delta_normalize_provided_b, get_delta_info_a,
    get_delta_info_b, get_delta_info_w, get_delta_signature_a, get_delta_signature_b,
    get_delta_signature_w, wine_spec_unimplemented_stub, StubException, EXCEPTION_NONCONTINUABLE,
    EXCEPTION_WINE_STUB,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
