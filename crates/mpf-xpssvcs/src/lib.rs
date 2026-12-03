//! Port of the export contract of Wine `dlls/xpssvcs` (`xpssvcs.spec` and `Makefile.in`).
//!
//! Wine's `dlls/xpssvcs` has no C sources: every export in `xpssvcs.spec` is `@ stub`, so
//! winebuild routes each one to `__wine_spec_unimplemented_stub`. Ported:
//! - the module name and the export table: [`MODULE`], [`STUB_EXPORTS`]
//! - the stub exception record raised by each export: [`unimplemented_stub`],
//!   [`StubException`], [`EXCEPTION_WINE_STUB`], [`EXCEPTION_NONCONTINUABLE`]
//! - name-based dispatch of an export to that record: [`invoke_export`]
//!
//! Skipped:
//! - `FIXME` tracing in the stub path: debug-channel output, no state.
//! - The raise loop and `RtlRaiseException`: OS exception delivery.
//! - The record's `ExceptionRecord` (always NULL) and `ExceptionAddress` (address of the stub
//!   function) are not modelled.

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
