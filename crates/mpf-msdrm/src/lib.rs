//! Port of the portable logic in Wine's `dlls/msdrm/main.c` and `dlls/msdrm/msdrm.spec`, plus
//! the default `DllCanUnloadNow`, `DllRegisterServer` and `DllUnregisterServer` bodies from
//! `libs/winecrt0` that the spec exports as `-private`.
//!
//! Ported:
//! - `DRMRegisterContent`: returns `S_OK` whatever its `BOOL` argument: [`drm_register_content`],
//!   [`S_OK`]
//! - `DllCanUnloadNow`: returns `S_FALSE`: [`dll_can_unload_now`], [`S_FALSE`]
//! - `DllRegisterServer`, `DllUnregisterServer`: return `S_OK`, the value they start with when
//!   the module has no `WINE_REGISTRY` resources: [`dll_register_server`], [`dll_unregister_server`]
//! - The 85 `@ stub` exports, each as a helper named after the export in snake case (for example
//!   `DRMAcquireLicense` is [`drm_acquire_license`]). Each helper returns the
//!   `__wine_spec_unimplemented_stub` record it raises: [`wine_spec_unimplemented_stub`],
//!   [`StubException`], [`EXCEPTION_WINE_STUB`], [`EXCEPTION_NONCONTINUABLE`]
//!
//! Skipped:
//! - The `FIXME` trace of the `value` argument.

mod content;
mod dll;
mod stub;

pub use content::{drm_register_content, S_OK};
pub use dll::{dll_can_unload_now, dll_register_server, dll_unregister_server, S_FALSE};
pub use stub::*;

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
