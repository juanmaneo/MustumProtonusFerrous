//! Port of the portable logic in Wine's `dlls/ksuser/ksuser.spec` and `dlls/ksuser/Makefile.in`.
//!
//! `dlls/ksuser` has no C, IDL, resource or type library sources. Its spec declares four named
//! exports, all `@ stub`; the x86_64 oracle PE assigns them ordinals 1 through 4 in spec order.
//!
//! Ported:
//! - `ksuser.spec` named and ordinal export table: [`EXPORTS`], [`stub_for_export`],
//!   [`stub_for_ordinal`]
//! - The four `@ stub` exports: [`ks_create_allocator`], [`ks_create_clock`], [`ks_create_pin`],
//!   [`ks_create_topology_node`]
//! - `__wine_spec_unimplemented_stub` (`dlls/ntdll/exception.c`) and the record it raises:
//!   [`wine_spec_unimplemented_stub`], [`StubException`], [`EXCEPTION_WINE_STUB`],
//!   [`EXCEPTION_NONCONTINUABLE`]
//!
//! Scope:
//! - The `.spec` is architecture-independent; the checked live DLL is PE32+ AMD64. PE headers,
//!   generated machine code, and version resources are not represented by this Rust logic model.
//! - The C function raises the record with `RtlRaiseException` and never returns; this port returns
//!   the record for inspection instead.
//! - `VER_PRODUCTVERSION` in `Makefile.in` is version resource metadata and is not modeled.

mod exports;
mod stub;

pub use exports::{stub_for_export, stub_for_ordinal, Export, EXPORTS};
pub use stub::{
    ks_create_allocator, ks_create_clock, ks_create_pin, ks_create_topology_node,
    wine_spec_unimplemented_stub, StubException, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
