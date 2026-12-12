//! Port of Wine's `dlls/inkobj/inkobj.c`, `inkobj.spec`, and shared Wine CRT DLL defaults.
//!
//! Ported:
//! - All four PE exports, assigned ordinals, stdcall signatures, and `PRIVATE` import policy:
//!   [`EXPORTS`], [`Export`], [`ExportArg`], [`ExportKind`], [`export_kind`],
//!   [`export_ordinal`] and [`import_ordinal`].
//! - `DllGetClassObject`: always `CLASS_E_CLASSNOTAVAILABLE`, preserving the caller's `ppv`:
//!   [`dll_get_class_object`], [`Guid`], [`Hresult`], [`CLASS_E_CLASSNOTAVAILABLE`].
//! - Wine CRT defaults: [`dll_can_unload_now`] returns [`S_FALSE`]; registration and
//!   unregistration return [`S_OK`] because this DLL has no `WINE_REGISTRY` resource.
//! - Default Wine `DllMain`: [`dll_main`] returns TRUE and disables thread notifications only on
//!   process attach.
//!
//! The `FIXME` trace and actual `WINAPI` ABI are not represented by this portable model.

mod class_object;
mod exports;
mod runtime;

pub use class_object::{dll_get_class_object, Guid, Hresult, CLASS_E_CLASSNOTAVAILABLE};
pub use exports::{
    export_kind, export_ordinal, import_ordinal, Export, ExportArg, ExportKind, EXPORTS,
};
pub use runtime::{
    dll_can_unload_now, dll_main, dll_register_server, dll_unregister_server, DllMainOutcome,
    DLL_PROCESS_ATTACH, S_FALSE, S_OK,
};
/// Module name from `dlls/inkobj/Makefile.in`.
pub const MODULE_NAME: &str = "inkobj.dll";
/// C source from `dlls/inkobj/Makefile.in`.
pub const SOURCES: [&str; 1] = ["inkobj.c"];

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
