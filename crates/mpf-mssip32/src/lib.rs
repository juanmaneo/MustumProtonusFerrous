//! Port of the portable logic in Wine's `dlls/mssip32/mssip32.spec` and `dlls/mssip32/Makefile.in`.
//!
//! Ported:
//! - The complete `mssip32.spec` table, including names, ordinals, kinds, and import-library
//!   privacy: [`EXPORTS`], [`Export`], [`ExportKind`], [`export`], [`export_kind`]
//! - All seven CryptSIP stubs and their `__wine_spec_unimplemented_stub` records
//! - `DllRegisterServer` and `DllUnregisterServer`, which live Wine 11.22 exposes as private
//!   zero-argument entries returning [`S_OK`]
//! - Live Wine 11.22 checks of every export by name and ordinal, every stub exception record, and
//!   both registration return values (`live_oracle_checks`)
//!
//! Skipped:
//! - CryptSIP function bodies: the reference declares all seven as `@ stub`, so Wine raises the
//!   unimplemented-stub exception instead of implementing their APIs.
//! - The per-architecture machine code winebuild emits around stubs (padding and PIC thunks).

mod exports;
mod stub;

pub use exports::{export, export_kind, Export, ExportKind, EXPORTS};
pub use stub::{
    crypt_sip_create_indirect_data, crypt_sip_get_info, crypt_sip_get_reg_working_flags,
    crypt_sip_get_signed_data_msg, crypt_sip_put_signed_data_msg, crypt_sip_remove_signed_data_msg,
    crypt_sip_verify_indirect_data, dll_register_server, dll_unregister_server,
    wine_spec_unimplemented_stub, StubException, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
    S_OK,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod live_oracle_checks;

#[cfg(test)]
mod edge_checks;
