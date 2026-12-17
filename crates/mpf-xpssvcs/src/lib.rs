//! Portable export/exception model of Wine 11.22 `dlls/xpssvcs` (`xpssvcs.spec` and `Makefile.in`).
//!
//! Wine's `dlls/xpssvcs` has no C sources: every export is `@ stub`, routed by winebuild to
//! `__wine_spec_unimplemented_stub` in `libs/winecrt0/stub.c`. That pinned helper loops on
//! imported `RaiseException` and has no `FIXME` logger; Wine's exception dispatcher may emit
//! diagnostics instead.
//!
//! The separate [native runtime](../../mpf-xpssvcs-runtime/PORTING.md) implements x86/x64 entry,
//! raising stubs and image flags. This model does not execute native ABI/SEH or loader policy;
//! paired native proof remains pending until main confirms the integrated live runs.
//!
//! Ported:
//! - the module name and the export table: [`MODULE`], [`STUB_EXPORTS`]
//! - the stub exception record raised by each export: [`unimplemented_stub`],
//!   [`StubException`], [`EXCEPTION_WINE_STUB`], [`EXCEPTION_NONCONTINUABLE`]
//! - name-based dispatch of an export to that record: [`invoke_export`]
//!
//! Skipped:
//! - The imported `RaiseException` call/retry loop, native calling convention and SEH delivery.
//! - OS-created exception-record fields beyond this model's code, flags and string payload.
//! - The default entry from `libs/winecrt0/dll_main.c`: attach-only
//!   `DisableThreadLibraryCalls`, ignored backend result/reserved pointer, unconditional TRUE.

mod stub;

pub use stub::{unimplemented_stub, StubException, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB};

/// The DLL module name declared by Wine's `Makefile.in`.
pub const MODULE: &str = "xpssvcs.dll";
/// Function exports declared as stubs by Wine's `xpssvcs.spec`, in declaration order.
pub const STUB_EXPORTS: [&str; 9] = [
    "CreateContainerConsumer",
    "CreateContainerProducer",
    "CreateReachPackageReceiver",
    "CreateReachPackageSender",
    "CreateSeekableBuffer",
    "CreateStreamReceiverOnFileHandle",
    "CreateStreamSenderOnFileHandle",
    "CreateStreamSenderOnIStream",
    "DDLogHelper",
];
pub const EXPORT_DECLARATIONS: usize = STUB_EXPORTS.len();
pub const STUB_DECLARATIONS: usize = STUB_EXPORTS.len();
pub const BUILD_INPUTS: usize = 0;

/// Invokes an export by its exact, case-sensitive name.
///
/// Every export is a stub, so a known name yields the record that Wine raises instead of
/// returning. Unknown names yield `None`.
pub fn invoke_export(function: &str) -> Option<StubException<'_>> {
    STUB_EXPORTS
        .contains(&function)
        .then(|| unimplemented_stub(MODULE, function))
}
