//! Portable behavior from Wine 11.22's `dlls/atl100` export surface.
//!
//! The ATL100 DLL is built from the shared `dlls/atl` sources with
//! `_ATL_VER = _ATL_VER_100` (`0x0a00`). This crate models behavior that does not require an
//! operating-system COM, registry, windowing, or resource implementation:
//!
//! - ATL COM object-map class-factory, class-object registration/revocation, and server
//!   unregistration walks (`AtlComModuleGetClassObject`, `AtlComModuleRegisterClassObjects`,
//!   `AtlComModuleRevokeClassObjects`, `AtlComModuleUnregisterServer`).
//! - The `AtlInternalQueryInterface` interface-map rules and connection-point advise/unadvise
//!   callback sequencing.
//! - ATL module termination callbacks and per-thread create-window data bookkeeping.
//! - The direct return behavior of ATL100's explicit marshal/persistence stubs, per-user
//!   registration exports, and winebuild `@ stub` exports.
//!
//! COM calls, registry operations, type-library loading, windows, resource conversion, and
//! message dispatch are represented by callbacks or excluded where their behavior depends on
//! those external APIs. This is a behavioral subset, not an ABI-compatible Windows DLL.

mod connection_point;
mod module_state;
mod object_map;
mod query_interface;
mod stub;

pub use connection_point::{atl_advise, atl_unadvise, ConnectionPointCallbacks};
pub use module_state::{AtlModule, CreateWndData};
pub use object_map::{
    atl_com_module_get_class_object, atl_com_module_get_class_object_optional,
    atl_com_module_register_class_objects, atl_com_module_register_class_objects_optional,
    atl_com_module_revoke_class_objects, atl_com_module_revoke_class_objects_optional,
    atl_com_module_unregister_server, atl_com_module_unregister_server_optional, CatMapEntry,
    ClassObjectEntry, GetClassObject, Guid, HInstance, Hresult, UnregisterEntry, E_FAIL,
    E_INVALIDARG, S_OK,
};
pub use query_interface::{
    atl_com_ptr_assign, atl_com_qiptr_assign, atl_internal_query_interface, InterfaceMapEntry,
    InterfaceMapTarget, IID_IUNKNOWN,
};
pub use stub::{
    atl_dev_mode_w2a, atl_free_marshal_stream, atl_get_per_user_registration, atl_get_version,
    atl_ipersist_property_bag_load, atl_ipersist_property_bag_save, atl_ipersist_stream_init_load,
    atl_ipersist_stream_init_save, atl_marshal_ptr_in_proc, atl_set_error_info,
    atl_set_per_user_registration, atl_un_register_type_lib, atl_unmarshal_ptr,
    atl_win_module_register_class_ex_a, atl_win_module_register_class_ex_w,
    atl_win_module_register_wnd_class_info_a, atl_win_module_register_wnd_class_info_w,
    atl_win_module_term, wine_spec_unimplemented_stub, StubException, ATL_VER_100,
    EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB, E_NOTIMPL,
};

#[cfg(test)]
mod source_checks;
