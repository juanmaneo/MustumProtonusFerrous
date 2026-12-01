//! Portable behavior ported from Wine 11.22's `dlls/atl/atl.c`,
//! `dlls/atl110/atl110.spec`, and `include/atlbase.h` as built for ATL 110.
//!
//! Implemented behavior:
//! - The ATL 110 `_ATL_OBJMAP_ENTRY_EX` cache-based implementations of
//!   `AtlComModuleGetClassObject`, `AtlComModuleRegisterClassObjects`,
//!   `AtlComModuleRevokeClassObjects`, and `AtlComModuleUnregisterServer` (`com`).
//! - `AtlModuleAddTermFunc` / `AtlCallTermFunc` LIFO termination callbacks and the
//!   thread-specific create-window data stack plus `AtlWinModuleInit` (`module`).
//! - `AtlGetVersion`, `AtlSetPerUserRegistration`, and `AtlGetPerUserRegistration`.
//! - `AtlInternalQueryInterface` interface-map dispatch (`interface_map`).
//!
//! Windows COM, registry, resource, and window-system calls are represented by caller-supplied
//! runtime callbacks; this crate does not implement COM ABI/vtables or invoke Windows APIs. The
//! ATL ActiveX host and dialog-template conversion paths, registration-script COM plumbing, and
//! exports whose behavior depends on those APIs are not modeled here.

mod com;
mod interface_map;
mod module;

pub use com::{
    atl_com_module_get_class_object, atl_com_module_register_class_objects,
    atl_com_module_revoke_class_objects, atl_com_module_unregister_server, CatMapEntry, ComRuntime,
    Guid, Hresult, ObjMapEntry, CLASS_E_CLASSNOTAVAILABLE, E_FAIL, E_INVALIDARG, E_NOINTERFACE,
    IID_IUNKNOWN, S_FALSE, S_OK,
};
pub use interface_map::{
    atl_internal_query_interface, InterfaceMapEntry, InterfaceMapFunction, InterfaceMapRuntime,
};
pub use module::{
    atl_call_term_func, atl_get_per_user_registration, atl_get_version, atl_module_add_term_func,
    atl_set_per_user_registration, atl_win_module_add_create_wnd_data,
    atl_win_module_extract_create_wnd_data, atl_win_module_init, CreateWndData, TermCallback,
    TermFunc, WinModule, ATL_VER_110, E_NOTIMPL,
};

#[cfg(test)]
mod interface_map_checks;
#[cfg(test)]
mod source_checks;
