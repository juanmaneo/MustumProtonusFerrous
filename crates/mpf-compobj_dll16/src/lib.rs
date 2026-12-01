//! Portable behavior from Wine 11.22's `dlls/compobj.dll16/compobj.c` and
//! `compobj.dll16.spec`.
//!
//! Ported behavior includes the Win16 GUID parser/formatter and comparison, the fixed-result
//! COM entry points, the task state used by `LookupETask`/`SetETask`, and metadata for the
//! C-backed function exports and legacy GUID data exports.
//!
//! Win16 segmented-pointer operations, WOW callbacks, heap/registry access, module loading,
//! and delegated Win32 APIs are intentionally not emulated. In particular, this crate does not
//! provide a COM allocator or execute `CoGetClassObject`'s registry/load/callback path.

mod exports;
mod guid;
mod malloc;
mod state;

pub use exports::{
    export, export_kind, legacy_guid, Export, ExportKind, IMPLEMENTED_EXPORTS, MODULE_NAME,
};
pub use guid::{
    clsid_from_string, is_equal_guid, string_from_clsid, string_from_guid2, Guid, CHARS_IN_GUID,
    CO_E_CLASSSTRING, E_OUTOFMEMORY, S_OK,
};
pub use malloc::{Allocation, MallocAllocator, MallocState, OLE_E_ENUM_NOMORE};
pub use state::{
    call_object_in_wow, co_create_instance, co_disconnect_object, co_get_state,
    co_lock_object_external, co_register_class_object, co_register_message_filter,
    co_revoke_class_object, dll_entry_point, lookup_etask, set_etask, ETaskState,
    LookupETaskResult, ETASK_TABLE_WORDS, E_NOTIMPL,
};

#[cfg(test)]
mod checks;
