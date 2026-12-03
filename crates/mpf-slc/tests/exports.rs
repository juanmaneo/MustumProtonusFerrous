use mpf_slc::{
    export_kind, sl_close, sl_get_licensing_status_information, sl_open, ExportKind, EXPORTS,
};

#[test]
fn spec_has_41_unique_exports() {
    assert_eq!(EXPORTS.len(), 41);
    for (index, (name, _)) in EXPORTS.iter().enumerate() {
        assert!(
            EXPORTS[..index].iter().all(|(other, _)| other != name),
            "{name} should be listed once"
        );
    }
}

#[test]
fn export_kinds_match_slc_spec() {
    let count = |wanted: fn(&ExportKind) -> bool| EXPORTS.iter().filter(|(_, k)| wanted(k)).count();
    assert_eq!(count(|k| matches!(k, ExportKind::Stdcall)), 2);
    assert_eq!(count(|k| matches!(k, ExportKind::Forward(_))), 3);
    assert_eq!(count(|k| matches!(k, ExportKind::Stub)), 36);
}

#[test]
fn forwarders_target_sppc() {
    for name in ["SLClose", "SLOpen", "SLGetLicensingStatusInformation"] {
        assert_eq!(
            export_kind(name),
            Some(ExportKind::Forward("sppc")),
            "{name} should forward to sppc"
        );
    }
}

#[test]
fn bodies_and_stubs_are_classified() {
    assert_eq!(
        export_kind("SLGetWindowsInformation"),
        Some(ExportKind::Stdcall)
    );
    assert_eq!(
        export_kind("SLGetWindowsInformationDWORD"),
        Some(ExportKind::Stdcall)
    );
    assert_eq!(export_kind("SLpCheckProductKey"), Some(ExportKind::Stub));
    assert_eq!(
        export_kind("SLUnregisterWindowsEvent"),
        Some(ExportKind::Stub)
    );
}

#[test]
fn names_outside_slc_spec_are_not_exported() {
    assert_eq!(export_kind("SLPersistApplicationPolicies"), None);
    assert_eq!(export_kind("slopen"), None, "names are case-sensitive");
}

#[test]
fn forwarded_sl_open_stores_sppc_handle() {
    let mut handle = 0;
    assert_eq!(sl_open(Some(&mut handle)), mpf_sppc::S_OK);
    assert_eq!(
        handle,
        mpf_sppc::SLC_HANDLE,
        "SLOpen should store the sppc handle"
    );
}

#[test]
fn forwarded_sl_open_rejects_null_handle() {
    assert_eq!(sl_open(None), mpf_sppc::E_INVALIDARG);
}

#[test]
fn forwarded_sl_close_returns_sppc_result() {
    assert_eq!(sl_close(mpf_sppc::SLC_HANDLE), mpf_sppc::S_OK);
}

#[test]
fn forwarded_licensing_status_returns_sppc_result() {
    assert_eq!(
        sl_get_licensing_status_information(),
        mpf_sppc::SL_E_RIGHT_NOT_CONSUMED
    );
}
