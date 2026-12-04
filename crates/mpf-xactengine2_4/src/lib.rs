//! Spec-derived PE export metadata for Wine's `xactengine2_4.dll`.
//!
//! The exact export declarations are in `target/wine/dlls/xactengine2_4/xactengine2_4.spec`;
//! `Makefile.in` selects the Wine C implementation from `../xactengine3_7` with
//! `XACT3_VER=0x0204`. Alongside export metadata, this crate preserves partial source-derived
//! models for notification mapping and COM/HRESULT gates; those helpers are not the DLL runtime.

mod exports;
mod xact;

pub use exports::{
    find_by_name, find_by_ordinal, CallingConvention, ExportEntry, SpecArg, EXPORTS, MODULE_NAME,
};
pub use xact::*;

#[cfg(test)]
mod checks;
