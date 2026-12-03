//! Port of the portable logic in Wine's `dlls/esent/esent.spec` and `dlls/esent/Makefile.in`.
//!
//! Wine's esent has no `.c`, `.idl`, `.rc` or `.tlb` source, so no export has a body to port.
//! All 336 exports are `@ stub`, and the port models what those stubs do.
//!
//! Ported:
//! - The 336 `@ stub` exports, in spec order: [`EXPORTS`], [`ExportKind`], [`export_kind`],
//!   [`export_stub`]
//! - The x86-64 PE's sequential ordinal mapping: [`EXPORT_ORDINAL_BASE`],
//!   [`export_name_by_ordinal`], [`export_stub_by_ordinal`]
//! - The `__wine_spec_unimplemented_stub` record each stub raises: [`wine_spec_unimplemented_stub`],
//!   [`StubException`], [`EXCEPTION_WINE_STUB`], [`EXCEPTION_NONCONTINUABLE`]
//! - One helper per export, named after the C export in snake_case (`JetAddColumn` becomes
//!   `jet_add_column`). Each raises the record for its export with the module `esent.dll`, from
//!   `MODULE` in `dlls/esent/Makefile.in`. The helpers are re-exported at the crate root.
//!
//! Caveats:
//! - `esent.spec` declares no explicit ordinals. The supplied PE oracle has 336 named exports and
//!   no ordinal-only exports; winebuild assigns ordinals 1 through 336 in spec order. This observed
//!   mapping is modeled, but only the x86-64 PE was available to verify it.
//! - The supplied live oracle DLL is x86-64 only. Other architectures have not been checked.
//! - The winebuild thunk assembly and the `.L__wine_spec_file_name` string are not modeled; the
//!   port passes the module and function names directly.
//! - `EXTRADLLFLAGS = -Wb,--prefer-native` in `Makefile.in` is a build flag, not runtime behavior.

mod export_stubs;
mod exports;
mod stub;

pub use export_stubs::*;
pub use exports::{
    export_kind, export_name_by_ordinal, export_stub, export_stub_by_ordinal, ExportKind, EXPORTS,
    EXPORT_ORDINAL_BASE,
};
pub use stub::{
    wine_spec_unimplemented_stub, StubException, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
