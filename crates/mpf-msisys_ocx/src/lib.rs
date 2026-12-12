//! Port of the portable logic in Wine's `dlls/msisys.ocx/msisys.c` and `dlls/msisys.ocx/msisys.ocx.spec`.
//!
//! Ported:
//! - `DllGetClassObject`, which always returns `CLASS_E_CLASSNOTAVAILABLE`: [`dll_get_class_object`]
//! - Default `DllCanUnloadNow`, `DllRegisterServer`, and `DllUnregisterServer` return values:
//!   [`dll_can_unload_now`], [`dll_register_server`], [`dll_unregister_server`]
//! - `HRESULT` values: [`Hresult`], [`CLASS_E_CLASSNOTAVAILABLE`], [`S_OK`], [`S_FALSE`]
//! - The four spec exports, ordinals, visibility/body classification, `MODULE`, `SOURCES`, and
//!   `uuid` build import: [`Export`], [`ExportKind`], [`EXPORTS`], [`IMPORTS`], [`MODULE_NAME`],
//!   [`SOURCES`], [`export_kind`]
//!
//! Skipped:
//! - The diagnostic `FIXME` trace in `DllGetClassObject`. Its arguments have no functional effect.
//! - The `__wine_spec_unimplemented_stub` model: `msisys.ocx.spec` has no `@ stub` exports.

mod build_metadata;
mod class_object;
mod entrypoints;
mod spec;

pub use build_metadata::{MODULE_NAME, SOURCES};
pub use class_object::{dll_get_class_object, Hresult, CLASS_E_CLASSNOTAVAILABLE};
pub use entrypoints::{
    dll_can_unload_now, dll_register_server, dll_unregister_server, S_FALSE, S_OK,
};
pub use spec::{export_kind, Export, ExportKind, EXPORTS, IMPORTS};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;

#[cfg(test)]
mod build_checks;
