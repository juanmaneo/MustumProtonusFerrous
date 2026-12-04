//! Safe behavioral model of Wine's AMSI exports and the winecrt0 defaults used by amsi.dll.
//! This is not an FFI DLL: it does not expose Wine's ABI or dereference raw pointers.
//!
//! Ported:
//! - `AmsiInitialize`, `AmsiOpenSession`: declared inputs are represented safely, the fixed
//!   handle `0xdeadbeef` is stored through the out pointer, and `S_OK` is returned:
//!   [`amsi_initialize`], [`amsi_open_session`]
//! - `AmsiScanBuffer`, `AmsiScanString`: declared inputs are represented safely,
//!   `AMSI_RESULT_NOT_DETECTED` is stored through the result pointer, and `S_OK` is returned:
//!   [`amsi_scan_buffer`], [`amsi_scan_string`]
//! - NULL out pointers: Wine's unconditional C dereference is safely represented as
//!   [`NullOutPointer`] by the nullable `try_amsi_*` entry points
//! - `AmsiCloseSession`, `AmsiUninitialize`: no-ops: [`amsi_close_session`], [`amsi_uninitialize`]
//! - Export declarations in `amsi.spec`: [`export_kind`], [`ExportKind`], [`AMSI_DLL_NAME`],
//!   stdcall parameter types and stack sizes: [`stdcall_parameters`], [`SpecType`],
//!   [`stdcall_argument_count`], [`stdcall_stack_bytes_i386`]
//! - `@ stub` exports (`AmsiUacInitialize`, `AmsiUacScan`, `AmsiUacUninitialize`,
//!   `DllGetClassObject`): the exception record raised by [`wine_spec_unimplemented_stub`],
//!   including its two-entry argument array
//! - winecrt0 defaults for amsi.dll's `-private` exports and entry point: `DllMain`
//!   ([`dll_main`]), `DllCanUnloadNow` ([`dll_can_unload_now`]), `DllRegisterServer` and
//!   `DllUnregisterServer` ([`dll_register_server`], [`dll_unregister_server`]), with the
//!   resource loop of `__wine_register_resources` ([`wine_register_resources`]) and
//!   `__wine_unregister_resources` ([`wine_unregister_resources`])
//!
//! Skipped:
//! - The input values themselves are not interpreted by the Rust model. Wine diagnostic
//!   tracing is not reproduced, and borrowed slices are not raw-pointer/ABI equivalents.
//! - A NULL out pointer on the `&mut` entry points: the C bodies store through it and crash,
//!   so those signatures cannot take NULL. The `try_*` entry points report it as [`NullOutPointer`].
//! - `DllMain`'s `DisableThreadLibraryCalls` call: reported as a flag in [`DllMainOutcome`],
//!   not performed. The `__wine_init_so_dll` call on attach is Unix-side loader setup.
//! - The ATL registrar (`atl100.dll`) is abstracted as the [`Registrar`] trait. Registry script
//!   contents are not interpreted, and resource lookup failures are not modelled: resources
//!   are passed in as already-loaded strings.
//! - Export ordinals: `amsi.spec` gives none, so they come from winebuild's assignment rules,
//!   which were not verified here.
//! - Session and context lifecycle beyond the fixed handle: the C bodies keep no state, so
//!   there is no lifecycle to model. Tracking state would invent behaviour Wine does not have.
//! - Scan verdicts beyond NOT_DETECTED: a real antimalware provider is out of scope.
//! - The ntdll `RtlRaiseException` path: it is not part of the amsi DLL's own code.

mod api;
mod dll_defaults;
mod spec;
mod stub;

pub use api::{
    amsi_close_session, amsi_initialize, amsi_open_session, amsi_scan_buffer, amsi_scan_string,
    amsi_uninitialize, try_amsi_initialize, try_amsi_open_session, try_amsi_scan_buffer,
    try_amsi_scan_string, AmsiResult, Handle, Hresult, NullOutPointer,
    AMSI_RESULT_BLOCKED_BY_ADMIN_END, AMSI_RESULT_BLOCKED_BY_ADMIN_START, AMSI_RESULT_CLEAN,
    AMSI_RESULT_DETECTED, AMSI_RESULT_NOT_DETECTED, FAKE_HANDLE, S_OK,
};
pub use dll_defaults::{
    dll_can_unload_now, dll_main, dll_register_server, dll_unregister_server,
    wine_register_resources, wine_unregister_resources, DllMainOutcome, Registrar,
    AMSI_REGISTRY_RESOURCES, DLL_PROCESS_ATTACH, DLL_PROCESS_DETACH, DLL_THREAD_ATTACH,
    DLL_THREAD_DETACH, E_NOINTERFACE, S_FALSE,
};
pub use spec::{
    export_kind, stdcall_argument_count, stdcall_parameters, stdcall_stack_bytes_i386, ExportKind,
    SpecType, AMSI_DLL_NAME,
};
pub use stub::{
    amsi_stub_exception, wine_spec_unimplemented_stub, StubException, EXCEPTION_NONCONTINUABLE,
    EXCEPTION_WINE_STUB,
};

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;
