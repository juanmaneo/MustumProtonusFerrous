//! Public-API checks of the `rasdlg.spec` export table against `dlls/rasdlg/rasdlg.spec`.

use mpf_rasdlg::{export_kind, ExportKind, EXPORTS};

/// The 36 export lines of `dlls/rasdlg/rasdlg.spec`, in spec order, with the `stdcall` line
/// for `RasEntryDlgW` as the only non-stub.
const SPEC_NAMES: [&str; 36] = [
    "DwTerminalDlg",
    "GetRasDialOutProtocols",
    "RasAutodialDisableDlgA",
    "RasAutodialDisableDlgW",
    "RasAutodialQueryDlgA",
    "RasAutodialQueryDlgW",
    "RasDialDlgA",
    "RasDialDlgW",
    "RasEntryDlgA",
    "RasEntryDlgW",
    "RasMonitorDlgA",
    "RasMonitorDlgW",
    "RasPhonebookDlgA",
    "RasPhonebookDlgW",
    "RasSrvAddPropPages",
    "RasSrvAddWizPages",
    "RasSrvAllowConnectionsConfig",
    "RasSrvCleanupService",
    "RasSrvEnumConnections",
    "RasSrvHangupConnection",
    "RasSrvInitializeService",
    "RasSrvIsConnectionConnected",
    "RasSrvIsServiceRunning",
    "RasSrvQueryShowIcon",
    "RasUserEnableManualDial",
    "RasUserGetManualDial",
    "RasUserPrefsDlg",
    "RasWizCreateNewEntry",
    "RasWizGetNCCFlags",
    "RasWizGetSuggestedEntryName",
    "RasWizGetUserInputConnectionName",
    "RasWizIsEntryRenamable",
    "RasWizQueryMaxPageCount",
    "RasWizSetEntryName",
    "RouterEntryDlgA",
    "RouterEntryDlgW",
];

#[test]
fn export_names_match_spec_in_order() {
    let names: Vec<&str> = EXPORTS.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        names, SPEC_NAMES,
        "EXPORTS must list the rasdlg.spec names in spec order"
    );
}

#[test]
fn only_ras_entry_dlg_w_is_stdcall() {
    for (name, kind) in EXPORTS {
        let expected = if name == "RasEntryDlgW" {
            ExportKind::Stdcall
        } else {
            ExportKind::Stub
        };
        assert_eq!(kind, expected, "{name} must be {expected:?} in rasdlg.spec");
    }
}

#[test]
fn spec_has_35_stubs_and_one_stdcall() {
    let stubs = EXPORTS
        .iter()
        .filter(|(_, kind)| *kind == ExportKind::Stub)
        .count();
    let stdcalls = EXPORTS
        .iter()
        .filter(|(_, kind)| *kind == ExportKind::Stdcall)
        .count();
    assert_eq!(stubs, 35, "rasdlg.spec has 35 @ stub lines");
    assert_eq!(stdcalls, 1, "rasdlg.spec has 1 @ stdcall line");
}

#[test]
fn export_kind_resolves_every_spec_name() {
    for (name, kind) in EXPORTS {
        assert_eq!(
            export_kind(name),
            Some(kind),
            "export_kind({name:?}) must return the EXPORTS kind"
        );
    }
}

#[test]
fn export_kind_rejects_names_outside_the_spec() {
    for name in [
        "",
        "rasentrydlgw",
        "RasEntryDlgW ",
        "RasEntryDlg",
        "RasEntryDlgWA",
        "RasDialDlg",
        "ntdll.RasEntryDlgW",
    ] {
        assert_eq!(
            export_kind(name),
            None,
            "{name:?} is not exported by rasdlg.spec"
        );
    }
}
