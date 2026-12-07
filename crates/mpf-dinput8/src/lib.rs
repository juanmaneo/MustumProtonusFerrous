//! Portable DLL-level logic from Wine 11.22 `dlls/dinput8`.
//!
//! `dinput8/Makefile.in` compiles the shared `dlls/dinput` sources with
//! `DIRECTINPUT_VERSION=0x0800`. This crate models the dinput8 export declarations, coclass
//! metadata, `DirectInput8Create`/`Initialize` validation, and its static class factory. Device
//! state, COM vtables, Windows handles, registration plumbing, and input-thread behavior remain
//! outside the portable slice.
//!
//! `dinput8/Makefile.in` sets `PARENTSRC = ../dinput`, so the shared `keyboard.c`, `joystick_hid.c`
//! and device-type logic are the `mpf-dinput` implementations. They are re-exported here, not
//! reimplemented: [`map_dik_code`], [`device_type_for_version`], [`convert_directions`], the
//! `DIEFF_*` flags, and the axis scaling functions with [`ObjectProperties`] and [`ValueRange`].
//! The `GUID`-typed items (`object_usage_to_guid`, `effect_guid_to_usage`,
//! `effect_usage_to_guid`, `GUID_*`) are not re-exported, because `mpf-dinput` and this crate
//! define distinct `Guid` types.
//!
//! Stub-only (no C body in this DLL): `DllCanUnloadNow`, `DllRegisterServer`, and
//! `DllUnregisterServer` are recorded as spec exports only.

mod class_object;
mod create;
mod exports;
mod guid;
mod hresult;

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;

pub use class_object::{
    class_factory_create_instance, class_factory_lock_server, dll_get_class_object, ClassFactory,
    DIRECT_INPUT8_CLASS_FACTORY,
};
pub use create::{
    direct_input8_create, direct_input8_initialize_result, is_supported_interface,
    DIRECTINPUT_VERSION,
};
pub use exports::{export, Export, ExportKind, EXPORTS};
pub use guid::{
    Coclass, Guid, ThreadingModel, CLSID_DIRECT_INPUT8, CLSID_DIRECT_INPUT_DEVICE, COCLASSES,
    IID_ICLASS_FACTORY, IID_IDIRECT_INPUT8_A, IID_IDIRECT_INPUT8_W, IID_IUNKNOWN,
};
pub use hresult::{
    Hresult, CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, DIERR_BETADIRECTINPUTVERSION,
    DIERR_INVALIDPARAM, DIERR_NOINTERFACE, DIERR_NOTINITIALIZED, DIERR_OLDDIRECTINPUTVERSION,
    E_INVALIDARG, E_NOINTERFACE, E_POINTER, S_OK,
};
pub use mpf_dinput::{
    clamp_to_physical_value, convert_directions, device_type_for_version, map_dik_code,
    scale_axis_value, scale_to_logical_value, scale_value, sign_extend, ObjectProperties,
    ValueRange, DIEFF_CARTESIAN, DIEFF_POLAR, DIEFF_SPHERICAL,
};
