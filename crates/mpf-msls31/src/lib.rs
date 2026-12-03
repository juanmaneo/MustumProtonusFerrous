//! Port of the portable metadata and stub-record behavior in Wine's `dlls/msls31`.
//!
//! The source has no C, IDL, resource or typelib files. Its 79 spec entries are all `@ stub`; the
//! Makefile names the module `msls31.dll` and requests native-DLL preference. The spec and Makefile
//! have no architecture-specific export conditions. The supplied live oracle is an x86-64 PE32+
//! DLL, while this safe Rust model is platform-neutral.
//!
//! Ported:
//! - `msls31.spec` export inventory and its PE ordinals: [`EXPORTS`], [`export_ordinal`],
//!   [`stub_exception`], [`stub_exception_by_ordinal`]
//! - `msls31/Makefile.in` metadata: [`MODULE_NAME`], [`PREFER_NATIVE`]
//! - `__wine_spec_unimplemented_stub`'s observable exception fields and its two information
//!   parameters: [`wine_spec_unimplemented_stub`], [`StubException`], [`EXCEPTION_WINE_STUB`],
//!   [`EXCEPTION_NONCONTINUABLE`]
//! - One helper per export in `stub.rs`; each returns the record for its own export name.
//!
//! Not modeled:
//! - Line Services logic: every export is a stub, and no return value or further behavior exists.
//! - The `__cdecl` calling convention, runtime exception address/nested-record fields, and the
//!   `RtlRaiseException` loop. The port returns the observable record instead of raising it.

mod exports;
mod stub;

pub use exports::{
    export_ordinal, stub_exception, stub_exception_by_ordinal, EXPORTS, EXPORT_ORDINAL_BASE,
};
pub use stub::{
    wine_spec_unimplemented_stub, StubException, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
    MODULE_NAME,
};

/// `EXTRADLLFLAGS = -Wb,--prefer-native` from `dlls/msls31/Makefile.in`.
pub const PREFER_NATIVE: bool = true;

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
