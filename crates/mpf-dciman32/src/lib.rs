//! Safe-Rust model of the implemented behavior in Wine 11.22's
//! `dlls/dciman32` component.
//!
//! Ported:
//! - `DCIOpenProvider`, `DCICloseProvider`, `DCICreatePrimary`: their C bodies
//!   set `ERROR_CALL_NOT_IMPLEMENTED`, then return `NULL`, `void`, or
//!   `DCI_FAIL_UNSUPPORTED`: [`Dciman32`]. Last error is explicit per model
//!   instance rather than the operating system's thread-local slot.
//! - `DCI_*` return codes from `include/dciddi.h`: [`DCI_OK`], [`DCI_FAIL_GENERIC`],
//!   [`DCI_FAIL_UNSUPPORTEDVERSION`], [`DCI_FAIL_INVALIDSURFACE`], [`DCI_FAIL_UNSUPPORTED`].
//! - The private `DllEntryPoint` alias to Wine's default `DllMain`: its always-true
//!   result and requested `DisableThreadLibraryCalls` effect on process attach:
//!   [`dll_entry_point`]. The OS call is represented as data, not performed.
//! - The `stub` exports in `dciman32.spec`: export names and the one
//!   non-continuable `EXCEPTION_WINE_STUB` raise (including its arguments):
//!   [`STUB_EXPORTS`], [`stub_fault`].
//!
//! Not modeled: `FIXME` logging; actual Windows exception dispatch and the
//! generated stub's repeated-raise loop; and execution of the OS thread-library
//! notification call. The Wine source contains no successful implementations
//! for the 17 `stub` exports.

mod entrypoint;
mod provider;
mod stubs;

pub use entrypoint::{dll_entry_point, DllEntryPointEffects, Hinstance, DLL_PROCESS_ATTACH};
pub use provider::{
    Dciman32, Hdc, DCI_FAIL_GENERIC, DCI_FAIL_INVALIDSURFACE, DCI_FAIL_UNSUPPORTED,
    DCI_FAIL_UNSUPPORTEDVERSION, DCI_OK, ERROR_CALL_NOT_IMPLEMENTED, NULL_HDC,
};
pub use stubs::{
    stub_fault, StubFault, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB, MODULE_NAME,
    STUB_ARGUMENT_COUNT, STUB_EXPORTS,
};

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod entrypoint_checks;
#[cfg(test)]
mod oracle_checks;
