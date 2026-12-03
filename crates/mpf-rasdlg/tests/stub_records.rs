//! Public-API checks that every `@ stub` export of `dlls/rasdlg/rasdlg.spec` raises the
//! `__wine_spec_unimplemented_stub` record from `dlls/ntdll/exception.c`.

use mpf_rasdlg::{
    dw_terminal_dlg, export_kind, get_ras_dial_out_protocols, ras_autodial_disable_dlg_a,
    ras_autodial_disable_dlg_w, ras_autodial_query_dlg_a, ras_autodial_query_dlg_w, ras_dial_dlg_a,
    ras_dial_dlg_w, ras_entry_dlg_a, ras_monitor_dlg_a, ras_monitor_dlg_w, ras_phonebook_dlg_a,
    ras_phonebook_dlg_w, ras_srv_add_prop_pages, ras_srv_add_wiz_pages,
    ras_srv_allow_connections_config, ras_srv_cleanup_service, ras_srv_enum_connections,
    ras_srv_hangup_connection, ras_srv_initialize_service, ras_srv_is_connection_connected,
    ras_srv_is_service_running, ras_srv_query_show_icon, ras_user_enable_manual_dial,
    ras_user_get_manual_dial, ras_user_prefs_dlg, ras_wiz_create_new_entry, ras_wiz_get_ncc_flags,
    ras_wiz_get_suggested_entry_name, ras_wiz_get_user_input_connection_name,
    ras_wiz_is_entry_renamable, ras_wiz_query_max_page_count, ras_wiz_set_entry_name,
    router_entry_dlg_a, router_entry_dlg_w, wine_spec_unimplemented_stub, ExportKind,
    StubException, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB, EXPORTS,
};

type StubHelper = fn() -> StubException;

/// Each `@ stub` export of rasdlg.spec paired with the public helper that raises its record.
const STUB_HELPERS: [(&str, StubHelper); 35] = [
    ("DwTerminalDlg", dw_terminal_dlg),
    ("GetRasDialOutProtocols", get_ras_dial_out_protocols),
    ("RasAutodialDisableDlgA", ras_autodial_disable_dlg_a),
    ("RasAutodialDisableDlgW", ras_autodial_disable_dlg_w),
    ("RasAutodialQueryDlgA", ras_autodial_query_dlg_a),
    ("RasAutodialQueryDlgW", ras_autodial_query_dlg_w),
    ("RasDialDlgA", ras_dial_dlg_a),
    ("RasDialDlgW", ras_dial_dlg_w),
    ("RasEntryDlgA", ras_entry_dlg_a),
    ("RasMonitorDlgA", ras_monitor_dlg_a),
    ("RasMonitorDlgW", ras_monitor_dlg_w),
    ("RasPhonebookDlgA", ras_phonebook_dlg_a),
    ("RasPhonebookDlgW", ras_phonebook_dlg_w),
    ("RasSrvAddPropPages", ras_srv_add_prop_pages),
    ("RasSrvAddWizPages", ras_srv_add_wiz_pages),
    (
        "RasSrvAllowConnectionsConfig",
        ras_srv_allow_connections_config,
    ),
    ("RasSrvCleanupService", ras_srv_cleanup_service),
    ("RasSrvEnumConnections", ras_srv_enum_connections),
    ("RasSrvHangupConnection", ras_srv_hangup_connection),
    ("RasSrvInitializeService", ras_srv_initialize_service),
    (
        "RasSrvIsConnectionConnected",
        ras_srv_is_connection_connected,
    ),
    ("RasSrvIsServiceRunning", ras_srv_is_service_running),
    ("RasSrvQueryShowIcon", ras_srv_query_show_icon),
    ("RasUserEnableManualDial", ras_user_enable_manual_dial),
    ("RasUserGetManualDial", ras_user_get_manual_dial),
    ("RasUserPrefsDlg", ras_user_prefs_dlg),
    ("RasWizCreateNewEntry", ras_wiz_create_new_entry),
    ("RasWizGetNCCFlags", ras_wiz_get_ncc_flags),
    (
        "RasWizGetSuggestedEntryName",
        ras_wiz_get_suggested_entry_name,
    ),
    (
        "RasWizGetUserInputConnectionName",
        ras_wiz_get_user_input_connection_name,
    ),
    ("RasWizIsEntryRenamable", ras_wiz_is_entry_renamable),
    ("RasWizQueryMaxPageCount", ras_wiz_query_max_page_count),
    ("RasWizSetEntryName", ras_wiz_set_entry_name),
    ("RouterEntryDlgA", router_entry_dlg_a),
    ("RouterEntryDlgW", router_entry_dlg_w),
];

#[test]
fn constants_match_wine_headers() {
    assert_eq!(EXCEPTION_WINE_STUB, 0x8000_0100, "include/winternl.h");
    assert_eq!(EXCEPTION_NONCONTINUABLE, 0x01, "include/winnt.h");
}

#[test]
fn helpers_cover_exactly_the_stub_exports() {
    let stub_exports: Vec<&str> = EXPORTS
        .iter()
        .filter(|(_, kind)| *kind == ExportKind::Stub)
        .map(|(name, _)| *name)
        .collect();
    let helpers: Vec<&str> = STUB_HELPERS.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        helpers, stub_exports,
        "each @ stub export needs one public helper, in spec order"
    );
}

#[test]
fn every_stub_helper_raises_the_spec_record() {
    for (name, helper) in STUB_HELPERS {
        assert_eq!(
            helper(),
            StubException {
                code: 0x8000_0100,
                flags: 0x01,
                number_parameters: 2,
                module: "rasdlg.dll",
                function: name,
            },
            "{name} must raise the EXCEPTION_WINE_STUB record for rasdlg.dll"
        );
    }
}

#[test]
fn every_stub_helper_names_a_stub_export() {
    for (name, helper) in STUB_HELPERS {
        assert_eq!(
            export_kind(name),
            Some(ExportKind::Stub),
            "{name} must be a @ stub export of rasdlg.spec"
        );
        assert_eq!(
            helper().function,
            name,
            "the helper for {name} must report its own name"
        );
    }
}

#[test]
fn generic_stub_passes_module_and_function_through() {
    assert_eq!(
        wine_spec_unimplemented_stub("rasdlg.dll", "RasDialDlgW"),
        StubException {
            code: EXCEPTION_WINE_STUB,
            flags: EXCEPTION_NONCONTINUABLE,
            number_parameters: 2,
            module: "rasdlg.dll",
            function: "RasDialDlgW",
        },
        "the generic stub must raise the record with the module and function it was given"
    );
}
