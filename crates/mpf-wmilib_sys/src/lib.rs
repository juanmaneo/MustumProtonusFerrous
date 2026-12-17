//! Portable model of Wine 11.22 `dlls/wmilib.sys/{main.c,wmilib.sys.spec}` and
//! `libs/winecrt0/stub.c`, not a native ABI runtime or an actual WMI implementation.
//!
//! The separate `mpf-wmilib-runtime` crate supplies the native x86/x64 driver entry,
//! PE exports and real exception paths; it does not depend on this model.
//!
//! Ported:
//! - `DriverEntry`, which returns `STATUS_SUCCESS` without using its arguments: [`driver_entry`],
//!   [`NtStatus`], [`STATUS_SUCCESS`]
//! - The 5 `@ stub` exports in `wmilib.sys.spec`: one function per export, named by the snake_case
//!   of the export name, each returning the record that `__wine_spec_unimplemented_stub` raises:
//!   [`dll_initialize`], [`dll_unload`], [`wmi_complete_request`], [`wmi_fire_event`],
//!   [`wmi_system_control`], [`wine_spec_unimplemented_stub`], [`StubException`], [`MODULE_NAME`],
//!   [`EXCEPTION_WINE_STUB`], [`EXCEPTION_NONCONTINUABLE`]
//!
//! Omitted from this portable model (not from the separate native runtime):
//! - The `driver` and `path` arguments of `DriverEntry`: the C body never reads them.
//! - Native calling conventions, PE loading and name/ordinal export lookup.
//! - Raising/unwinding exceptions and the retry loop if `RaiseException` returns:
//!   helpers return a [`StubException`] value instead.
//!
//! Every spec export is named, so the modeled exception's `function` field is a
//! name rather than an ordinal. This does not mean native ordinal lookup is absent.

mod driver;
mod stub;
mod stubs;

pub use driver::{driver_entry, NtStatus, STATUS_SUCCESS};
pub use stub::{
    wine_spec_unimplemented_stub, StubException, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
    MODULE_NAME,
};
pub use stubs::{
    dll_initialize, dll_unload, wmi_complete_request, wmi_fire_event, wmi_system_control,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
