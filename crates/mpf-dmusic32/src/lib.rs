//! Safe Rust model of Wine 11.22's `dlls/dmusic32` component.
//!
//! The component's C implementation consists of two undocumented stubs. Both
//! emit the same Wine `FIXME` trace and unconditionally return `S_OK`; the
//! pointer arguments are not read. This crate models the return behavior and
//! the declared `.spec` exports/build version metadata, but does not emit Wine's
//! debug trace or produce a PE DLL / Windows ABI shim.
//!
//! The source exposes no `DllMain`, class factory, or DirectMusic engine
//! implementation. Those behaviors are not provided here; the DirectMusic
//! engine lives outside this `dmusic32` component.

mod exports;
mod stubs;

pub use exports::{
    CallingConvention, Export, EXPORTS, FILE_DESCRIPTION, MODULE_NAME, PRODUCT_VERSION,
};
pub use stubs::{create_cdirectmusic_emulate_port, enum_legacy_devices, S_OK};

#[cfg(test)]
mod abi_checks;

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
