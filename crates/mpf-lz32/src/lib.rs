//! Port of the portable logic in Wine's `dlls/lz32/lz32.spec` and `dlls/lz32/Makefile.in`.
//!
//! `dlls/lz32` has no C sources. Its `lz32.spec` lists twelve `@ stdcall` exports, each with a
//! `kernel32.<name>` forward target, so the DLL carries no code of its own. The forwarding table
//! is complete and live-checked; this does not imply that all target `kernel32` LZ behavior is
//! ported.
//!
//! Ported:
//! - `lz32.spec` export table: [`EXPORTS`], [`Export`], [`ArgKind`] and [`export`], with the
//!   i386 byte count that `winebuild` writes as `@N` ([`Export::stdcall_bytes`]), the forward
//!   target split ([`Export::forward`]) and the `.def` line ([`Export::def_line`])
//! - the `.def` body that `winebuild --def` derives from the table: [`def_body`]
//! - `Makefile.in` constants: [`MODULE_NAME`], [`IMPORT_LIB`] and [`PRODUCT_VERSION`]
//! - Live Wine 11.22 verification that all twelve names and ordinals resolve to the corresponding
//!   `kernel32` exports (`tests/live_forwarders.rs`)
//!
//! - the SZDD routines the forwards resolve to in `dlls/kernel32/lzexpand.c`: [`LzReader`]
//!   (`LZInit`/`LZRead`/`LZSeek`/`LZCopy`/`LZOpenFileA` read mode) and [`expanded_name`]
//!
//! Skipped:
//! - The handle table (`0x400..0x410`), `OFSTRUCT` filling, `LZOpenFile` modes other than read,
//!   `LZStart`/`LZDone`, the file-time copy of `LZCopy`, and the wide-string wrappers.
//! - `dlls/lz32/tests/lzexpand_main.c`, the test suite for the forwarded functions.
//! - The `-Wl,-noentry` link flag, which only affects the PE entry point.
//! - The `@ stub` model: `lz32.spec` has no stub entries.

mod exports;
mod lzexpand;
mod module;

pub use exports::{
    export, export_by_ordinal, forward_export, forward_export_by_ordinal, ArgKind, Export,
    ForwardTarget, EXPORTS,
};
pub use lzexpand::{expanded_name, LzError, LzReader};
pub use module::{def_body, IMPORT_LIB, MODULE_NAME, PRODUCT_VERSION};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
