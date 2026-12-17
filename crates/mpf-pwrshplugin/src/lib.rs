//! Portable model of Wine 11.22's `dlls/pwrshplugin/{pwrshplugin.spec,Makefile.in}`,
//! pinned at `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
//!
//! There is no module C implementation, logger, CLR or PowerShell backend. Although there is
//! no module `.rc`, the Makefile/common.ver generate a version resource. The default BOOL
//! entry comes from `libs/winecrt0/dll_main.c`; the shared raising helper comes from
//! `libs/winecrt0/stub.c`, which retries imported `RaiseException` if it returns.
//! This model returns records rather than raising native exceptions; its constants/records
//! are not native ABI, entry, resource, SEH or loader proof. See the
//! [native runtime and builder contract](../../mpf-pwrshplugin-runtime/PORTING.md).
//!
//! Ported:
//! - `pwrshplugin.spec` export table: [`EXPORTS`], [`export_stub`]
//! - The twelve `@ stub` exports, one helper each (such as [`ws_man_plugin_command`]), and a
//!   model of the `__wine_spec_unimplemented_stub` payload: [`wine_spec_unimplemented_stub`],
//!   [`StubException`]
//! - `EXCEPTION_WINE_STUB` and `EXCEPTION_NONCONTINUABLE`, and the `MODULE` name `pwrshplugin.dll`
//!
//! Not implemented by the pinned source:
//! - Functional WSMan/PowerShell services, including `GetCLRVersionForPSVersion`: all are stubs.
//!
//! Portable-model omissions (not native-runtime omissions):
//! - Native ABI/SEH and the `ExceptionAddress` field, whose address belongs to the loaded binary.
//! - The default DLL entry and generated version resource; see the native contract above.
//! - The `ExceptionInformation` entries past the first two, which the C body never sets.
//! - The `for (;;)` RaiseException retry loop: this model returns the record instead.

mod exports;
mod stub;

pub use exports::{export_stub, EXPORTS};
pub use stub::{
    get_clr_version_for_ps_version, perform_ws_man_plugin_report_completion,
    wine_spec_unimplemented_stub, ws_man_plugin_command, ws_man_plugin_connect,
    ws_man_plugin_receive, ws_man_plugin_release_command_context,
    ws_man_plugin_release_shell_context, ws_man_plugin_send, ws_man_plugin_shell,
    ws_man_plugin_shutdown, ws_man_plugin_signal, ws_man_plugin_startup, StubException,
    EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
