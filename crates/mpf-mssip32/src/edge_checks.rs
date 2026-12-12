//! Edge-case checks for the mssip32 export metadata and modeled behavior.

use super::*;

#[test]
fn constants_are_pinned() {
    // Header constants from include/winternl.h and include/winnt.h.
    assert_eq!(EXCEPTION_WINE_STUB, 0x8000_0100);
    assert_eq!(EXCEPTION_NONCONTINUABLE, 0x01);
    assert_eq!(S_OK, 0);
}

#[test]
fn stub_names_pass_through_unchanged() {
    let other = wine_spec_unimplemented_stub("other.dll", "Foo");
    assert_eq!(other.module, "other.dll");
    assert_eq!(other.function, "Foo");
    assert_eq!(other.code, EXCEPTION_WINE_STUB);
    assert_eq!(other.flags, EXCEPTION_NONCONTINUABLE);
    assert_eq!(other.number_parameters, 2);

    let empty = wine_spec_unimplemented_stub("", "");
    assert_eq!(empty.module, "");
    assert_eq!(empty.function, "");
}

#[test]
fn every_stub_export_has_a_helper() {
    let helpers: [fn() -> StubException; 7] = [
        crypt_sip_get_info,
        crypt_sip_get_reg_working_flags,
        crypt_sip_create_indirect_data,
        crypt_sip_get_signed_data_msg,
        crypt_sip_put_signed_data_msg,
        crypt_sip_remove_signed_data_msg,
        crypt_sip_verify_indirect_data,
    ];
    let stubs = EXPORTS
        .iter()
        .filter(|entry| entry.kind == ExportKind::Stub)
        .collect::<Vec<_>>();
    assert_eq!(helpers.len(), stubs.len());
    for (helper, export) in helpers.iter().zip(stubs) {
        let record = helper();
        assert_eq!(record.module, "mssip32.dll");
        assert_eq!(record.function, export.name);
        assert_eq!(export_kind(export.name), Some(ExportKind::Stub));
    }
}

#[test]
fn export_table_matches_the_complete_spec_contract() {
    let expected = [
        ("CryptSIPGetInfo", 1, ExportKind::Stub),
        ("CryptSIPGetRegWorkingFlags", 2, ExportKind::Stub),
        ("CryptSIPCreateIndirectData", 3, ExportKind::Stub),
        ("CryptSIPGetSignedDataMsg", 4, ExportKind::Stub),
        ("CryptSIPPutSignedDataMsg", 5, ExportKind::Stub),
        ("CryptSIPRemoveSignedDataMsg", 6, ExportKind::Stub),
        ("CryptSIPVerifyIndirectData", 7, ExportKind::Stub),
        ("DllRegisterServer", 8, ExportKind::StdcallPrivate),
        ("DllUnregisterServer", 9, ExportKind::StdcallPrivate),
    ];
    assert_eq!(EXPORTS.len(), expected.len());
    for (entry, (name, ordinal, kind)) in EXPORTS.iter().zip(expected) {
        assert_eq!(
            (entry.name, entry.ordinal, entry.kind),
            (name, ordinal, kind)
        );
        assert!(entry.private);
        assert_eq!(export(name), Some(*entry));
        assert_eq!(export_kind(name), Some(kind));
    }
    assert_eq!(export_kind("cryptsipgetinfo"), None);
    assert_eq!(export(""), None);
}

#[test]
fn private_registration_exports_return_s_ok() {
    assert_eq!(dll_register_server(), S_OK);
    assert_eq!(dll_unregister_server(), S_OK);
}
