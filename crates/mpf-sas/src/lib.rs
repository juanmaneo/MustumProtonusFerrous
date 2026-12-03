//! Port of Wine's `dlls/sas/Makefile.in` and `dlls/sas/sas.spec`.
//!
//! There is no hand-written C source: the spec contains one `@ stub SendSAS` declaration. The
//! built PE exposes that entry by both its name and ordinal 1; these are two lookup forms for the
//! same export, not separate functions.
//!
//! Ported:
//! - The `MODULE` metadata from `Makefile.in`: [`MODULE_NAME`].
//! - The export table and name/ordinal resolution: [`EXPORTS`], [`Export`], [`ExportKind`],
//!   [`export_by_name`], [`export_by_ordinal`], [`export_kind`], and [`export_kind_by_ordinal`].
//! - `SendSAS` and the `__wine_spec_unimplemented_stub` exception record it raises:
//!   [`send_sas`], [`export_stub`], [`export_stub_by_ordinal`],
//!   [`wine_spec_unimplemented_stub`], [`StubException`], [`EXCEPTION_WINE_STUB`], and
//!   [`EXCEPTION_NONCONTINUABLE`].
//!
//! The stub never returns: this model returns its exception record rather than reproducing the
//! `__cdecl` entry point and `for (;;)` loop around `RtlRaiseException`.

mod exports;
mod stub;

pub use exports::{
    export_by_name, export_by_ordinal, export_kind, export_kind_by_ordinal, Export, ExportKind,
    EXPORTS, MODULE_NAME, SEND_SAS_ORDINAL,
};
pub use stub::{
    export_stub, export_stub_by_ordinal, send_sas, wine_spec_unimplemented_stub, StubException,
    EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
