//! Portable behavior compiled into Wine's `atl90.dll`.
//!
//! The Wine 11.22 `dlls/atl90/Makefile.in` selects the shared `../atl` sources with
//! `_ATL_VER=_ATL_VER_90`; the DLL-specific export table is `atl90.spec`.
//!
//! Ported behavior:
//! - `AtlComModuleUnregisterServer`, including CLSID filtering, category-map callbacks, callback
//!   order, early failure returns, and optional type-library work (`register.rs`). The type-library
//!   callback stands in for Wine's `AtlLoadTypeLib` / `UnRegisterTypeLib` platform interaction.
//! - `AtlGetVersion`, `AtlSetPerUserRegistration`, and `AtlGetPerUserRegistration` from
//!   `dlls/atl/atl.c` compiled with `_ATL_VER_90` (`version.rs`).
//! - `AtlWinModuleInit`'s exact-size validation and pending-list reset, plus the thread-filtered
//!   create-window list used by `AtlWinModuleAddCreateWndData` and
//!   `AtlWinModuleExtractCreateWndData` (`win_module.rs`).
//! - The `@ stub` exports in `atl90.spec`, represented by the exception record that Wine's
//!   `__wine_spec_unimplemented_stub` raises (`stub.rs`).
//!
//! Not ported here: COM interface plumbing, actual registry/COM/type-library APIs, windowing and
//! ActiveX hosting, and the other shared ATL exports. Those require Windows handles, COM objects,
//! or other platform services; callback boundaries keep the portable module-walk behavior
//! executable without pretending to implement those services.

mod register;
mod stub;
mod version;
mod win_module;

pub use register::{
    atl_com_module_unregister_server, failed, CatMapEntry, Guid, HInstance, Hresult, ObjMapEntry,
    S_OK,
};
pub use stub::{
    atl_dev_mode_w2a, atl_set_error_info, atl_un_register_type_lib,
    atl_win_module_register_class_ex_a, atl_win_module_register_class_ex_w,
    atl_win_module_register_wnd_class_info_a, atl_win_module_register_wnd_class_info_w,
    atl_win_module_term, wine_spec_unimplemented_stub, StubException, EXCEPTION_NONCONTINUABLE,
    EXCEPTION_WINE_STUB,
};
pub use version::{
    atl_get_per_user_registration, atl_get_version, atl_set_per_user_registration, ATL_VER_90,
    E_NOTIMPL,
};
pub use win_module::{
    atl_win_module_add_create_wnd_data, atl_win_module_extract_create_wnd_data,
    atl_win_module_init, AtlWinModule, E_INVALIDARG,
};

#[cfg(test)]
mod source_checks;
