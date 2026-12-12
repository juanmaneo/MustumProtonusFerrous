//! Port of Wine's `dlls/msctfmonitor/main.c`, `msctfmonitor.spec`, and shared Wine CRT defaults.
//!
//! Ported:
//! - All seven PE exports, their automatic ordinals, signature and import-library visibility:
//!   [`EXPORTS`], [`Export`], [`ExportArg`], [`ExportKind`], [`export_kind`],
//!   [`export_ordinal`] and [`import_ordinal`].
//! - `InitLocalMsCtfMonitor`: returns `E_FAIL` for every flags value:
//!   [`init_local_ms_ctf_monitor`], [`E_FAIL`].
//! - Wine CRT defaults: [`dll_can_unload_now`] returns [`S_FALSE`]; registration functions return
//!   [`S_OK`] because the module contains no `WINE_REGISTRY` resources.
//! - Default Wine `DllMain`: [`dll_main`] returns TRUE and disables thread notifications only on
//!   process attach.
//! - `@ stub` exports and the `__wine_spec_unimplemented_stub` exception record they raise:
//!   [`dll_get_class_object`], [`do_ms_ctf_monitor`], [`un_init_local_ms_ctf_monitor`],
//!   [`wine_spec_unimplemented_stub`], [`StubException`].
//!
//! The portable stub model returns the noncontinuable exception record instead of raising it in an
//! infinite `RtlRaiseException` loop. The diagnostic `FIXME` trace and native `WINAPI` ABI are not
//! represented.

mod dll;
mod exports;
mod init;
mod stub;

pub use dll::{
    dll_can_unload_now, dll_main, dll_register_server, dll_unregister_server, DllMainOutcome,
    Hresult, DLL_PROCESS_ATTACH, S_FALSE, S_OK,
};
pub use exports::{
    export_kind, export_ordinal, import_ordinal, Export, ExportArg, ExportKind, EXPORTS,
};
pub use init::{init_local_ms_ctf_monitor, E_FAIL};
pub use stub::{
    dll_get_class_object, do_ms_ctf_monitor, un_init_local_ms_ctf_monitor,
    wine_spec_unimplemented_stub, StubException, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
