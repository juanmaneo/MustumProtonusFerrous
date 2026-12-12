//! Safe Rust model of Wine 11.22's `dlls/dmusic32` component.
//!
//! The component's C implementation consists of two undocumented stubs. Both
//! emit the same Wine `FIXME` trace and unconditionally return `S_OK`; the
//! pointer arguments are not read. This crate models the return behavior and
//! the declared `.spec` exports, implementation aliases, `uuid` import, build
//! version metadata, and structured `FIXME` trace descriptors. The Rust functions
//! do not themselves emit Wine debug-channel output or produce a PE DLL / Windows
//! ABI shim. The live integration test checks export calls and trace messages
//! against Wine 11.22.
//!
//! The source exposes no `DllMain`, class factory, or DirectMusic engine
//! implementation. Those behaviors are not provided here; the DirectMusic
//! engine lives outside this `dmusic32` component.

mod exports;
mod stubs;

pub use exports::{
    CallingConvention, Export, EXPORTS, FILE_DESCRIPTION, IMPORTS, MODULE_NAME, PRODUCT_VERSION,
};
pub use stubs::{
    create_cdirectmusic_emulate_port, create_cdirectmusic_emulate_port_trace, enum_legacy_devices,
    enum_legacy_devices_trace, DebugTrace, CREATE_PORT_TRACE, ENUM_LEGACY_DEVICES_TRACE, S_OK,
};

#[cfg(test)]
mod abi_checks;

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
