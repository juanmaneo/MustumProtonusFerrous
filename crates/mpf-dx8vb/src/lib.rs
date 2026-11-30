//! Port of the portable logic in Wine's `dlls/dx8vb/main.c` and `dlls/dx8vb/dx8vb.spec`.
//!
//! Ported:
//! - `DllGetClassObject` dispatch (riid check, class lookup, allocation result): [`dll_get_class_object`]
//! - Class factory `QueryInterface`, `AddRef`, `Release` and `LockServer`: [`ClassFactory`], [`lock_server`]
//! - The 135 `@ stub` exports of `dx8vb.spec`, modelled on `__wine_spec_unimplemented_stub`:
//!   [`STUB_EXPORTS`], [`unimplemented_stub`]
//!
//! Skipped:
//! - `classfactory_CreateInstance`: the object table holds only `GUID_NULL`, whose creation
//!   callback is NULL, so there is no object constructor to model.
//! - `DllCanUnloadNow`, `DllRegisterServer`, `DllUnregisterServer`: declared `-private` in the
//!   spec, with no body in `main.c`, so no return value can be derived.
//! - `GetProcessHeap`, `HeapAlloc`, `HeapFree`, `Interlocked*`: OS calls. The allocation result
//!   is passed in as a bool.

mod class_factory;
mod image_format;
mod stubs;

pub use class_factory::{
    dll_get_class_object, lock_server, ClassFactory, Guid, HResult, CLASS_E_CLASSNOTAVAILABLE,
    E_NOINTERFACE, E_OUTOFMEMORY, GUID_NULL, IID_CLASS_FACTORY, IID_UNKNOWN, S_OK,
};
pub use image_format::D3dxImageFileFormat;
pub use stubs::{
    unimplemented_stub, StubException, EXCEPTION_WINE_STUB, STUB_EXPORTS, WINE_SPEC_FILE_NAME,
};

/// Returns the deterministic output of the class-factory probe in `oracle/wine/probes/dx8vb.c`.
///
/// The observations are derived from `DllGetClassObject`, `classfactory_QueryInterface`,
/// `classfactory_LockServer`, and `classfactory_Release`.
pub fn oracle_expected_output() -> String {
    let mut factory = dll_get_class_object(&GUID_NULL, &IID_CLASS_FACTORY, true)
        .expect("GUID_NULL has a class factory");
    let query_hr = match factory.query_interface(&IID_UNKNOWN) {
        Ok(()) => S_OK,
        Err(hr) => hr,
    };
    let query_ref = factory.ref_count();
    let release_unknown_ref = factory.release();
    let lock_hr = lock_server(true);
    let release_factory_ref = factory.release();

    format!(
        "class_factory={S_OK:08X}\nquery_iunknown={query_hr:08X}\nquery_ref={query_ref}\nlock_server={lock_hr:08X}\nrelease_unknown_ref={release_unknown_ref}\nrelease_factory_ref={release_factory_ref}"
    )
}

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;
