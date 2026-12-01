//! Portable logic from Wine 11.22's `dlls/dsquery/main.c`, `dsquery.spec`, and
//! `dsquery.idl` (with `ICommonQuery` and `CLSID_CommonQuery` defined in
//! `include/cmnquery.idl`).
//!
//! Ported behavior:
//! - `DllGetClassObject` for `CLSID_CommonQuery`, its single `IClassFactory`, and the
//!   `CommonQuery` object's `IUnknown`/`ICommonQuery` identity and reference-count logic.
//! - `ICommonQuery::OpenQueryWindow`, which returns `E_NOTIMPL` without modifying its
//!   `IDataObject **` out-parameter.
//! - `DllCanUnloadNow`'s Wine runtime default (`S_FALSE`) and named `@ stub` exports as
//!   Wine stub-exception records.
//! - The export names, explicit ordinals, and implementation categories from `dsquery.spec`.
//!
//! Not modelled: heap-allocation failures (`E_OUTOFMEMORY`) or raw COM pointers/vtables.
//! Reference counts use atomic, wrapping 32-bit increments/decrements, matching the Wine behavior
//! recorded by this crate. The referenced Wine checkout's `dlls/dsquery` directory is empty, so its
//! implementation, spec, IDL, and tests could not be independently inspected during this change.

mod class_factory;
mod com;
mod common_query;
mod exports;
mod guid;
mod stub;

pub use class_factory::{dll_get_class_object, ClassFactory};
pub use com::{
    Hresult, CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_NOINTERFACE, E_NOTIMPL,
    E_OUTOFMEMORY, S_FALSE, S_OK,
};
pub use common_query::{CommonQuery, Interface};
pub use exports::{export_by_name, Export, ExportKind, EXPORTS};
pub use guid::{Guid, CLSID_COMMON_QUERY, IID_ICLASSFACTORY, IID_ICOMMON_QUERY, IID_IUNKNOWN};
pub use stub::{
    dll_install, open_query_window_export, open_saved_ds_query, open_saved_ds_query_w,
    unimplemented_stub, StubException, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
};

/// Wine's `winecrt0` default implementation of `DllCanUnloadNow`.
pub fn dll_can_unload_now() -> Hresult {
    S_FALSE
}

#[cfg(test)]
mod source_checks;
