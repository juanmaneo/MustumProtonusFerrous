//! Headless port of Wine 11.22's `dlls/imm.dll16`.
//!
//! `imm.dll16` has no C sources in Wine 11.22. Its spec contains 51 active `stub` exports; the
//! crate models the `imm.dll16.spec` export table ([`EXPORTS`], [`export_stub`]) and the record
//! each export passes to `__wine_spec_unimplemented_stub` ([`StubException`],
//! [`wine_spec_unimplemented_stub`]).
//!
//! The stub call raises a noncontinuable `EXCEPTION_WINE_STUB` containing the module and function
//! pointers, then loops forever. The portable model returns the exception record instead.
//!
//! Skipped: the `#15`, `#160`, and `#161` lines commented out in `imm.dll16.spec`; the Win16
//! calling convention, 16-bit build flags, thunking and link behavior; and real exception delivery.

mod exports;
mod stub;

pub use exports::{export_stub, EXPORTS};
pub use stub::{
    wine_spec_unimplemented_stub, StubException, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
};

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod source_checks;
