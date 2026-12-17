//! Port of the portable logic in Wine's `dlls/mferror/mferror.mc` and `dlls/mferror/Makefile.in`.
//!
//! `dlls/mferror` has no `.spec`, `.c`, `.idl`, `.rc` or `.tlb` file. Its Makefile links with
//! `-Wl,-noentry` and has `mferror.mc` as its only source, so the DLL runs no code and exports
//! nothing. Its deterministic content is the message table that `wmc` compiles from `mferror.mc`.
//!
//! Ported:
//! - the `MessageId` table in `mferror.mc` order: [`MESSAGES`] and [`Message`]
//! - the `Severity` and `Facility` values: [`STATUS_SEVERITY_ERROR`], [`STATUS_SEVERITY_SUCCESS`]
//!   and [`FACILITY_MF`]
//! - the 32-bit value that `wmc` writes for each entry, from `complete_msg` in `tools/wmc/mcy.y`:
//!   [`make_message_id`] and [`Message::hresult`]
//! - lookups by `SymbolicName` and by HRESULT: [`find_by_symbol`] and [`find_by_hresult`]
//! - Live Wine 11.22 verification that all 101 entries' HRESULTs and strings match the compiled
//!   `RT_MESSAGETABLE`, queried through `FormatMessageW` (`live_oracle_checks`)
//!
//! Skipped:
//! - The `Customer` bit (`1 << 29`) that `complete_msg` sets when `custombit` is on. `mferror.mc`
//!   never sets it.
//! - `wmc`'s binary resource serialization and PE resource generation. The Rust crate models the
//!   complete message table but does not build a Windows DLL or implement the OS `FormatMessageW`
//!   API; the live test uses that API only to inspect Wine's compiled resource. The native x86/x64
//!   DLL, with all 33 translated tables, is built by `mpf-mferror-runtime`; see its
//!   [porting notes](../../mpf-mferror-runtime/PORTING.md).

mod message_id;
mod messages;

pub use message_id::{
    make_message_id, FACILITY_MF, STATUS_SEVERITY_ERROR, STATUS_SEVERITY_SUCCESS,
};
pub use messages::{find_by_hresult, find_by_symbol, Message, MESSAGES};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod live_oracle_checks;

#[cfg(test)]
mod edge_checks;
