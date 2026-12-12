//! Port of the portable logic in Wine's `dlls/mgmtapi/mgmtapi.c` and `dlls/mgmtapi/mgmtapi.spec`.
//!
//! Ported:
//! - `SnmpMgrOpen` return value: [`snmp_mgr_open`], [`SnmpMgrSession`]
//! - `SnmpMgrTrapListen` return value and last error: [`snmp_mgr_trap_listen`],
//!   [`ERROR_CALL_NOT_IMPLEMENTED`]
//! - The default loader entry point from `libs/winecrt0/dll_main.c`: [`dll_main`]
//! - `mgmtapi.spec` exports, ordinals, signatures and importability: [`EXPORTS`], [`Export`],
//!   [`ExportArg`], [`ExportKind`], [`export_kind`], [`export_ordinal`] and [`import_ordinal`]
//! - The seven `@ stub` exports and the `__wine_spec_unimplemented_stub` record they raise:
//!   [`wine_spec_unimplemented_stub`], [`StubException`] and one helper per export, from
//!   [`snmp_mgr_close`] to [`snmp_mgr_str_to_oid`]
//!
//! Skipped:
//! - The `FIXME` traces; the function arguments are accepted but not used, as in Wine.
//! - The `WINAPI` calling convention and the global last-error slot (the port writes the value
//!   `SetLastError` stores into a caller-supplied slot).
//! - The `ExceptionRecord` (always NULL) and `ExceptionAddress` (the address of the stub) fields
//!   of the raised record, which the stub records do not carry.
//! - The ordinal form of the stub function name: every `mgmtapi.spec` export has a name, so
//!   `winebuild` never passes an ordinal.

mod exports;
mod mgmtapi;
mod stub;

pub use exports::{
    export_kind, export_ordinal, import_ordinal, Export, ExportArg, ExportKind, EXPORTS,
};
pub use mgmtapi::{
    dll_main, snmp_mgr_open, snmp_mgr_trap_listen, DllMainOutcome, SnmpMgrSession, TrapListenError,
    DLL_PROCESS_ATTACH, ERROR_CALL_NOT_IMPLEMENTED,
};
/// Module name from `dlls/mgmtapi/Makefile.in`.
pub const MODULE_NAME: &str = "mgmtapi.dll";
/// C source from `dlls/mgmtapi/Makefile.in`.
pub const SOURCES: [&str; 1] = ["mgmtapi.c"];
/// `EXTRADLLFLAGS` from the Makefile, without its `-Wb,` winebuild transport prefix.
pub const EXTRA_DLL_FLAGS: [&str; 1] = ["--prefer-native"];

pub use stub::{
    snmp_mgr_close, snmp_mgr_ctl, snmp_mgr_get_trap, snmp_mgr_get_trap_ex, snmp_mgr_oid_to_str,
    snmp_mgr_request, snmp_mgr_str_to_oid, wine_spec_unimplemented_stub, StubException,
    EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
};
