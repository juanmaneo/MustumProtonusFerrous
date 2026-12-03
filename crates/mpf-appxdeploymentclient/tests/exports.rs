//! The export table of `dlls/appxdeploymentclient/appxdeploymentclient.spec`, and `DllCanUnloadNow`.

use mpf_appxdeploymentclient::{
    dll_can_unload_now, find_export, find_export_by_ordinal, ExportKind, EXCEPTION_WINE_STUB,
    EXPORTS, S_FALSE,
};

#[test]
fn table_has_the_82_spec_entries() {
    assert_eq!(EXPORTS.len(), 82);

    let stubs = EXPORTS
        .iter()
        .filter(|entry| entry.kind == ExportKind::Stub)
        .count();
    assert_eq!(stubs, 79);

    let stdcall = EXPORTS
        .iter()
        .filter(|entry| matches!(entry.kind, ExportKind::Stdcall { .. }))
        .count();
    assert_eq!(stdcall, 3);
}

#[test]
fn ordinals_are_unique_and_dense_from_one() {
    let mut ordinals: Vec<u16> = EXPORTS.iter().map(|entry| entry.ordinal).collect();
    ordinals.sort_unstable();
    assert_eq!(ordinals, (1..=82).collect::<Vec<u16>>());
}

#[test]
fn explicit_ordinals_1_and_16_are_nameless_stubs() {
    for ordinal in [1, 16] {
        let entry = find_export_by_ordinal(ordinal).expect("ordinal is defined");
        assert_eq!(entry.name, None);
        assert_eq!(entry.kind, ExportKind::Stub);
        assert!(!entry.private);
    }
}

#[test]
fn automatic_ordinals_fill_the_gaps_left_by_explicit_ones() {
    let ordinal_of = |name: &str| find_export(name).map(|entry| entry.ordinal);
    assert_eq!(ordinal_of("GetApplicability"), Some(2));
    assert_eq!(ordinal_of("GetPackageApplicabilityForUserLogon"), Some(15));
    assert_eq!(ordinal_of("AppxStagePackage"), Some(17));
    assert_eq!(
        ordinal_of("CheckForUpdatesAndWaitForInstallerIfNeeded"),
        Some(79)
    );
}

#[test]
fn real_exports_are_private_stdcall_with_their_spec_parameter_counts() {
    let rows: [(&str, u8, u16); 3] = [
        ("DllCanUnloadNow", 0, 80),
        ("DllGetActivationFactory", 2, 81),
        ("DllGetClassObject", 3, 82),
    ];
    for (name, params, ordinal) in rows {
        let entry = find_export(name).expect("export is defined");
        assert_eq!(entry.kind, ExportKind::Stdcall { params }, "{name}");
        assert!(entry.private, "{name}");
        assert_eq!(entry.ordinal, ordinal, "{name}");
        assert_eq!(entry.name, Some(name));
    }
}

#[test]
fn named_stubs_are_not_private() {
    let entry = find_export("IsPackageInstalled").expect("export is defined");
    assert_eq!(entry.kind, ExportKind::Stub);
    assert!(!entry.private);
}

#[test]
fn lookups_miss_for_unknown_names_and_ordinals() {
    assert!(find_export("DllRegisterServer").is_none());
    assert!(
        find_export("getapplicability").is_none(),
        "names are case-sensitive"
    );
    assert!(find_export_by_ordinal(0).is_none());
    assert!(find_export_by_ordinal(83).is_none());
}

#[test]
fn stub_entries_raise_the_wine_stub_exception() {
    assert_eq!(EXCEPTION_WINE_STUB, 0x8000_0100);
    for entry in EXPORTS
        .iter()
        .filter(|entry| entry.kind == ExportKind::Stub)
    {
        assert_eq!(
            entry.stub_exception(),
            Some(EXCEPTION_WINE_STUB),
            "{:?}",
            entry.name
        );
    }
}

#[test]
fn real_exports_raise_no_stub_exception() {
    for name in [
        "DllCanUnloadNow",
        "DllGetActivationFactory",
        "DllGetClassObject",
    ] {
        let entry = find_export(name).expect("export is defined");
        assert_eq!(entry.stub_exception(), None, "{name}");
    }
}

#[test]
fn dll_can_unload_now_returns_s_false() {
    assert_eq!(S_FALSE, 1);
    assert_eq!(dll_can_unload_now(), S_FALSE);
}
