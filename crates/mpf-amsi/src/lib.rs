//! Port of the portable logic in Wine's `dlls/amsi/main.c`, `dlls/amsi/amsi.spec`,
//! and the `__wine_spec_unimplemented_stub` handler in `libs/winecrt0/stub.c`.
//!
//! Ported:
//! - `AmsiInitialize`, `AmsiOpenSession`: the fixed handle `0xdeadbeef` is stored
//!   through the out pointer and `S_OK` is returned: [`amsi_initialize`], [`amsi_open_session`]
//! - `AmsiScanBuffer`, `AmsiScanString`: `AMSI_RESULT_NOT_DETECTED` is stored through the
//!   result pointer and `S_OK` is returned: [`amsi_scan_buffer`], [`amsi_scan_string`]
//! - NULL out pointers: Wine's unconditional C dereference is safely represented as
//!   [`NullOutPointer`] by the nullable `try_amsi_*` entry points
//! - `AmsiCloseSession`, `AmsiUninitialize`: no-ops: [`amsi_close_session`], [`amsi_uninitialize`]
//! - Export declarations in `amsi.spec`: [`export_kind`], [`ExportKind`], [`AMSI_DLL_NAME`],
//!   stdcall parameter types and stack sizes: [`stdcall_parameters`], [`SpecType`],
//!   [`stdcall_argument_count`], [`stdcall_stack_bytes_i386`]
//! - `@ stub` exports (`AmsiUacInitialize`, `AmsiUacScan`, `AmsiUacUninitialize`,
//!   `DllGetClassObject`): the exception record raised by [`wine_spec_unimplemented_stub`],
//!   including its two-entry argument array
//!
//! Skipped:
//! - Input arguments that the C bodies only pass to `FIXME` tracing and never read
//!   (`appname`, `context`, `session`, `buffer`, `length`, `name`, `string`).
//! - A NULL out pointer: the C bodies store through it and crash. The port takes `&mut`,
//!   so this input is not representable (see the excluded oracle vector).
//! - `DllCanUnloadNow`, `DllRegisterServer`, `DllUnregisterServer`: declared `-private` in
//!   `amsi.spec` but with no body in `dlls/amsi/main.c`, so there is no behaviour to port.
//!   [`export_kind`] classifies them only.
//! - Export ordinals: `amsi.spec` gives none, so they come from winebuild's assignment rules,
//!   which were not verified here.
//! - Session and context lifecycle beyond the fixed handle: the C bodies keep no state, so
//!   there is no lifecycle to model. Tracking state would invent behaviour Wine does not have.
//! - Scan verdicts beyond NOT_DETECTED: a real antimalware provider is out of scope.
//! - The ntdll `RtlRaiseException` path: it is not part of the amsi DLL's own code.

mod api;
mod spec;
mod stub;

pub use api::{
    amsi_close_session, amsi_initialize, amsi_open_session, amsi_scan_buffer, amsi_scan_string,
    amsi_uninitialize, try_amsi_initialize, try_amsi_open_session, try_amsi_scan_buffer,
    try_amsi_scan_string, AmsiResult, Handle, Hresult, NullOutPointer,
    AMSI_RESULT_BLOCKED_BY_ADMIN_END, AMSI_RESULT_BLOCKED_BY_ADMIN_START, AMSI_RESULT_CLEAN,
    AMSI_RESULT_DETECTED, AMSI_RESULT_NOT_DETECTED, FAKE_HANDLE, S_OK,
};
pub use spec::{
    export_kind, stdcall_argument_count, stdcall_parameters, stdcall_stack_bytes_i386, ExportKind,
    SpecType, AMSI_DLL_NAME,
};
pub use stub::{
    wine_spec_unimplemented_stub, StubException, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
};

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;
