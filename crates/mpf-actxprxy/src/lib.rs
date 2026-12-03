//! Port of the portable logic in Wine's `dlls/actxprxy/usrmarshal.c` and of the `DllCanUnloadNow`
//! and `DllGetClassObject` exports that `dlls/actxprxy/Makefile.in` generates through
//! `include/rpcproxy.h`.
//!
//! Ported:
//! - The pointer-forwarding proxies and stubs (`IServiceProvider_QueryService`,
//!   `ICatInformation_*`, `IPrint_Print`, `IModalWindow_Show`, `IFolderView2_GetGroupBy`,
//!   `IParentAndItem_GetParentAndItem`): matching `*_proxy` and `*_stub` functions below.
//! - `IEnumShellItems_Next_Proxy`: [`enum_next_proxy`]
//! - `IEnumObjects_Next_Proxy`: [`enum_objects_next_proxy`]
//! - `IEnumShellItems_Next_Stub`: [`enum_shell_items_next_stub`]
//! - `IEnumObjects_Next_Stub`: [`enum_objects_next_stub`]
//! - `IEnumOleDocumentViews_Next_Proxy` and `_Stub`: [`enum_ole_document_views_next_proxy`] and
//!   [`enum_ole_document_views_next_stub`]
//! - `DllCanUnloadNow`, which returns `NdrDllCanUnloadNow(&gPFactory)` from `dlls/rpcrt4/cpsf.c`:
//!   [`dll_can_unload_now`]
//! - `DllGetClassObject`, which forwards to `NdrDllGetClassObject` in `dlls/rpcrt4/cpsf.c`:
//!   [`dll_get_class_object`], with the factory modelled by [`PsFactoryBuffer`]
//! - The `HRESULT` values the bodies compare against: [`Hresult`], [`S_OK`], [`S_FALSE`],
//!   [`E_NOINTERFACE`], [`CLASS_E_CLASSNOTAVAILABLE`]
//! - The IIDs that `CStdPSFactory_QueryInterface` compares against: [`IID_IUNKNOWN`] and
//!   [`IID_IPS_FACTORY_BUFFER`]
//!
//! - The build manifest from `actxprxy.spec`, `Makefile.in` and the twelve `actxprxy_*.idl`
//!   wrappers: [`EXPORTS`], [`WRAPPER_IDLS`], [`SOURCES`], [`IMPORTS`], [`EXTRA_DEFS`],
//!   [`MODULE_NAME`], with lookups [`export_by_name`] and [`wrapper_for_idl`].
//!
//! Skipped:
//! - The `TRACE` calls, and the `rgelt` and `riid` pointers, which the C bodies pass through
//!   without reading.
//! - Generated proxy tables, COM pointer identity/lifetime, and the concrete RPC wire encoding. The
//!   forwarding wrappers model only the arguments and pointer effects in `usrmarshal.c`.
//! - The generated `ProxyFileInfo` tables that `DllGetClassObject` searches. They are not in the
//!   Wine tree, so the caller supplies the proxied IIDs to [`dll_get_class_object`].
//! - The `*ppv` output of `DllGetClassObject` and `CStdPSFactory_QueryInterface`. The Rust model
//!   returns only the `HRESULT`, and the caller keeps the factory.
//! - `GetProxyDllInfo`, which is generated from `include/rpcproxy.h` (`DLLDATA_GETPROXYDLLINFO`)
//!   and returns the generated proxy file list. Only its ordinal from `actxprxy.spec` is modelled:
//!   [`GET_PROXY_DLL_INFO_ORDINAL`].
//! - `DllRegisterServer` and `DllUnregisterServer`. Their bodies call
//!   `__wine_register_resources` and `__wine_unregister_resources` (`include/rpcproxy.h`), which
//!   read the PE resources and the registry, so they need a host environment.
//! - The `PSFactoryBuffer` CLSID shared by the twelve `actxprxy_*.idl` wrappers:
//!   [`PS_FACTORY_BUFFER_CLSID`]. Generated `*_p.c` proxy tables and stub table sizes are not in
//!   the Wine tree, so they are not modelled.
//! - `actxprxy.spec` has no `@ stub` entries, so no `__wine_spec_unimplemented_stub` record is
//!   modelled.

mod dlldata;
mod manifest;
mod usrmarshal;

pub use dlldata::{
    dll_can_unload_now, dll_get_class_object, PsFactoryBuffer, CLASS_E_CLASSNOTAVAILABLE,
    E_NOINTERFACE, GET_PROXY_DLL_INFO_ORDINAL, IID_IPS_FACTORY_BUFFER, IID_IUNKNOWN,
    PS_FACTORY_BUFFER_CLSID,
};
pub use manifest::{
    export_by_name, wrapper_for_idl, CallingConvention, ExportEntry, ManifestError, SpecArg,
    WrapperIdl, EXPORTS, EXTRA_DEFS, IMPORTS, MODULE_NAME, SOURCES, WRAPPER_IDLS,
};
pub use usrmarshal::{
    enum_classes_of_categories_proxy, enum_classes_of_categories_stub, enum_next_proxy,
    enum_objects_next_proxy, enum_objects_next_stub, enum_ole_document_views_next_proxy,
    enum_ole_document_views_next_stub, enum_shell_items_next_stub, get_group_by_proxy,
    get_group_by_stub, get_parent_and_item_proxy, get_parent_and_item_stub,
    is_class_of_categories_proxy, is_class_of_categories_stub, modal_window_show_proxy,
    modal_window_show_stub, print_proxy, print_stub, query_service_proxy, query_service_stub,
    DocumentViewsNextFn, EnumClassesOfCategoriesFn, GetGroupByFn, GetParentAndItemFn, Hresult,
    IsClassOfCategoriesFn, ModalWindowShowFn, NextFn, PrintArgs, PrintFn, QueryServiceFn, S_FALSE,
    S_OK,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;

#[cfg(test)]
mod manifest_checks;

#[cfg(test)]
mod class_object_checks;
