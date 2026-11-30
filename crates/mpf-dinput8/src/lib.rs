//! Portable DLL-level logic from Wine 11.22 `dlls/dinput8`.
//!
//! `dinput8/Makefile.in` compiles the shared `dlls/dinput` sources with
//! `DIRECTINPUT_VERSION=0x0800`. This crate models the dinput8 export declarations, coclass
//! metadata, `DirectInput8Create`/`Initialize` validation, and its static class factory. Device
//! state, COM vtables, Windows handles, registration plumbing, and input-thread behavior remain
//! outside the portable slice.
//!
//! The `DllCanUnloadNow`, `DllRegisterServer`, and `DllUnregisterServer` names are recorded as
//! spec exports only; the Wine source tree provides no C bodies for them in this DLL.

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
