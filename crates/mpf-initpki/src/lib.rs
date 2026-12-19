//! Port of the portable logic in Wine's `dlls/initpki/initpki.spec` and `dlls/initpki/Makefile.in`.
//!
//! The DLL directory has no C sources or resources. Its two `@ stub` exports
//! use winebuild's shared `__wine_spec_unimplemented_stub`; its two private
//! registration exports use shared winecrt0 helpers and return `S_OK` because
//! there are no `WINE_REGISTRY` resources to process.
//!
//! Ported:
//! - `initpki.spec` export table: [`EXPORTS`], [`ExportKind`], [`export_kind`]
//! - `DllInstall` and `InitializePKI` (`@ stub`), and the `__wine_spec_unimplemented_stub` record
//!   they raise: [`dll_install`], [`initialize_pki`], [`wine_spec_unimplemented_stub`],
//!   [`StubException`]
//! - `DllRegisterServer` and `DllUnregisterServer` (`@ stdcall -private`): the shared winecrt0
//!   registration helpers enumerate `WINE_REGISTRY`, then return `S_OK` because this module has
//!   no resources: [`dll_register_server`], [`dll_unregister_server`], [`S_OK`]
//! - `EXTRADLLFLAGS = -Wb,--prefer-native` from `Makefile.in`: [`EXTRA_DLL_FLAGS`]
//!
//! The native runtime includes the shared resource enumeration call and PE
//! `--prefer-native` characteristic; it does not attempt registration behavior
//! for resources absent from the pinned module.
//! - The `NULL` pointer case of the stub arguments: winebuild always passes string literals, so
//!   the port takes `&'static str`.
//! - The ordinal form of the function argument: every `initpki.spec` export has a name.

mod exports;
mod registration;
mod stub;

pub use exports::{export_kind, ExportKind, EXPORTS, EXTRA_DLL_FLAGS};
pub use registration::{dll_register_server, dll_unregister_server, S_OK};
pub use stub::{
    dll_install, initialize_pki, wine_spec_unimplemented_stub, StubException,
    EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
