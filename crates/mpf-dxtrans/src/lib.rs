//! Port of the portable logic in Wine's `dlls/dxtrans/main.c`, plus the
//! stub-export behaviour declared in `dlls/dxtrans/dxtrans.spec`, plus the default
//! `DllCanUnloadNow`, `DllRegisterServer` and `DllUnregisterServer` bodies from
//! `libs/winecrt0` that the spec exports as `-private`.
//!
//! Ported:
//! - `DllGetClassObject`: always `CLASS_E_CLASSNOTAVAILABLE`, ignoring its arguments:
//!   [`dll_get_class_object`], [`CLASS_E_CLASSNOTAVAILABLE`]
//! - `DllCanUnloadNow`: returns `S_FALSE`: [`dll_can_unload_now`], [`S_FALSE`]
//! - `DllRegisterServer`, `DllUnregisterServer`: return `S_OK`, the value they start
//!   with when the module has no `WINE_REGISTRY` resources: [`dll_register_server`],
//!   [`dll_unregister_server`]
//! - Unimplemented `@ stub` exports: the `__wine_spec_unimplemented_stub` path
//!   from `libs/winecrt0/stub.c`, which never returns and raises
//!   `EXCEPTION_WINE_STUB` non-continuably: [`unimplemented_stub`], [`StubException`],
//!   [`STUB_EXPORTS`]
//!
//! Skipped:
//! - The `FIXME` trace in `DllGetClassObject`: logging, no return value.
//! - The `DXConstOverArray`, `DXDitherArray` and similar DirectX transform
//!   implementations: not present in this Wine source; they are stubs only.

mod class_object;
mod dll;
mod stub_exports;

pub use class_object::{dll_get_class_object, CLASS_E_CLASSNOTAVAILABLE};
pub use dll::{dll_can_unload_now, dll_register_server, dll_unregister_server, S_FALSE, S_OK};
pub use stub_exports::{
    unimplemented_stub, StubException, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB, STUB_EXPORTS,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
