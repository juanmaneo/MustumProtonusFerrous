//! Public-API checks against the export directory of the oracle `sfc.dll` PE.

use mpf_sfc::{export_by_name, export_by_ordinal, name_table, DLL_NAME, EXPORTS, FORWARD_MODULE};

/// `(ordinal, exported name, forwarded-to symbol)`, in export-address-table order.
/// The first nine rows have no name pointer and are therefore ordinal-only exports.
const PE_EXPORTS: [(u16, Option<&str>, &str); 16] = [
    (1, None, "SfcInitProt"),
    (2, None, "SfcTerminateWatcherThread"),
    (3, None, "SfcConnectToServer"),
    (4, None, "SfcClose"),
    (5, None, "SfcFileException"),
    (6, None, "SfcInitiateScan"),
    (7, None, "SfcInstallProtectedFiles"),
    (8, None, "SfpInstallCatalog"),
    (9, None, "SfpDeleteCatalog"),
    (10, Some("SRSetRestorePoint"), "SRSetRestorePointA"),
    (11, Some("SRSetRestorePointA"), "SRSetRestorePointA"),
    (12, Some("SRSetRestorePointW"), "SRSetRestorePointW"),
    (
        13,
        Some("SfcGetNextProtectedFile"),
        "SfcGetNextProtectedFile",
    ),
    (14, Some("SfcIsFileProtected"), "SfcIsFileProtected"),
    (15, Some("SfcIsKeyProtected"), "SfcIsKeyProtected"),
    (16, Some("SfpVerifyFile"), "SfpVerifyFile"),
];

/// `(name-pointer hint, exported name, ordinal)`, as shown by the PE name-pointer table.
const PE_NAME_TABLE: [(&str, u16); 7] = [
    ("SRSetRestorePoint", 10),
    ("SRSetRestorePointA", 11),
    ("SRSetRestorePointW", 12),
    ("SfcGetNextProtectedFile", 13),
    ("SfcIsFileProtected", 14),
    ("SfcIsKeyProtected", 15),
    ("SfpVerifyFile", 16),
];

#[test]
fn public_export_lookups_match_every_oracle_pe_forwarder() {
    assert_eq!(DLL_NAME, "sfc.dll");
    assert_eq!(FORWARD_MODULE, "sfc_os");
    assert_eq!(EXPORTS.len(), PE_EXPORTS.len());

    for &(ordinal, name, target_symbol) in &PE_EXPORTS {
        let export = export_by_ordinal(ordinal).expect("oracle ordinal is exported");
        assert_eq!(export.ordinal, ordinal);
        assert_eq!(export.name, name);
        assert_eq!(
            export.link_name,
            format!("{FORWARD_MODULE}.{target_symbol}")
        );
        assert_eq!(
            export.forward_target(),
            Some((FORWARD_MODULE, target_symbol)),
            "ordinal {ordinal}"
        );

        if let Some(name) = name {
            assert_eq!(export_by_name(name), Some(export), "{name}");
        } else {
            assert!(
                export_by_name(target_symbol).is_none(),
                "ordinal-only target {target_symbol} is not an exported name"
            );
        }
    }
}

#[test]
fn public_name_table_matches_oracle_pe_hints() {
    let table = name_table();
    assert_eq!(table.len(), PE_NAME_TABLE.len());

    for (hint, &(name, ordinal)) in PE_NAME_TABLE.iter().enumerate() {
        assert_eq!(table[hint].name, Some(name), "hint {hint}");
        assert_eq!(table[hint].ordinal, ordinal, "hint {hint}");
    }
}
