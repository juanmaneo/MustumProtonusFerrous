//! Portable model of Wine 11.22 `dlls/ksuser/{ksuser.spec,Makefile.in}` and the
//! common stub helper in `libs/winecrt0/stub.c`.
//!
//! Upstream has no module C, IDL, hand-written resource or type library sources;
//! the Makefile generates version metadata and winecrt0 supplies the default entry.
//! All four named exports are `@ stub`, with ordinals 1 through 4 in spec order.
//!
//! The separate [native runtime](../../mpf-ksuser-runtime/PORTING.md) implements
//! the x86/x64 entry, raising stubs and complete version resource; its
//! [live oracle](../../mpf-ksuser-runtime/tests/README.md) supplies native ABI/SEH
//! and resource evidence. This model does not execute those paths. Neither
//! implementation provides real KS/device/allocator/clock/pin functionality.
//!
//! Ported:
//! - `ksuser.spec` named and ordinal export table: [`EXPORTS`], [`stub_for_export`],
//!   [`stub_for_ordinal`]
//! - The four `@ stub` exports: [`ks_create_allocator`], [`ks_create_clock`], [`ks_create_pin`],
//!   [`ks_create_topology_node`]
//! - `__wine_spec_unimplemented_stub` (`libs/winecrt0/stub.c`) and the record it raises:
//!   [`wine_spec_unimplemented_stub`], [`StubException`], [`EXCEPTION_WINE_STUB`],
//!   [`EXCEPTION_NONCONTINUABLE`]
//!
//! Scope:
//! - The `.spec` is architecture-independent; this model's legacy live probe uses PE32+ AMD64.
//!   The separate native oracle checks x86/x64, including name and ordinal resolution.
//! - PE headers, generated machine code, default entry and version resources are not represented
//!   by this model. The entry calls `DisableThreadLibraryCalls` only on process attach, ignores
//!   its result/reserved pointer and always returns TRUE.
//! - `libs/winecrt0/stub.c` loops on `RaiseException` and never returns; this model returns the
//!   record for inspection rather than executing the native calling convention or SEH.
//! - `VER_PRODUCTVERSION` generates complete 5.3.0.900 version metadata upstream; that resource
//!   is implemented and byte-checked separately by the native runtime and oracle, not this model.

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
