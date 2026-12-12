//! Port of the portable logic in Wine's `dlls/msisys.ocx/msisys.c` and `dlls/msisys.ocx/msisys.ocx.spec`.
//!
//! Ported:
//! - `DllGetClassObject`, which always returns `CLASS_E_CLASSNOTAVAILABLE`: [`dll_get_class_object`]
//! - `HRESULT` and `CLASS_E_CLASSNOTAVAILABLE` from `include/winerror.h`: [`Hresult`],
//!   [`CLASS_E_CLASSNOTAVAILABLE`]
//! - The four spec exports, ordinals, visibility/body classification, and `uuid` build import:
//!   [`Export`], [`ExportKind`], [`EXPORTS`], [`IMPORTS`], [`export_kind`]
//!
//! Skipped:
//! - The diagnostic `FIXME` trace in `DllGetClassObject`; its pointer arguments are accepted but
//!   ignored, and `ppv` remains unchanged.
//! - `DllCanUnloadNow`, `DllRegisterServer`, `DllUnregisterServer`: declared `-private` in
//!   `msisys.ocx.spec` with no body in `msisys.c`, so there is no behaviour to port.
//!   [`export_kind`] classifies them only; live Wine tests verify each name/ordinal resolves.
//! - The `__wine_spec_unimplemented_stub` model: `msisys.ocx.spec` has no `@ stub` exports.

mod class_object;
mod spec;

pub use class_object::{dll_get_class_object, Hresult, CLASS_E_CLASSNOTAVAILABLE};
pub use spec::{export_kind, Export, ExportKind, EXPORTS, IMPORTS};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
