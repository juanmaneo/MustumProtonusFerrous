use mpf_bthprops_cpl::{bluetooth_import_target, ExportKind};

#[test]
fn imported_export_resolves_to_the_same_name_in_bluetoothapis() {
    assert_eq!(
        bluetooth_import_target("BluetoothEnableDiscovery"),
        Some(String::from("bluetoothapis.BluetoothEnableDiscovery"))
    );
}

#[test]
fn import_resolution_preserves_case_sensitive_export_names() {
    assert_eq!(bluetooth_import_target("bluetoothenablediscovery"), None);
}

#[test]
fn non_imported_exports_do_not_resolve_to_a_forwarding_target() {
    assert_eq!(bluetooth_import_target("BluetoothAddressToString"), None);
    assert_eq!(bluetooth_import_target("BluetoothGetDeviceInfo"), None);
    assert_eq!(bluetooth_import_target("DllCanUnloadNow"), None);
}

#[test]
fn unknown_names_do_not_resolve_to_a_forwarding_target() {
    assert_eq!(bluetooth_import_target("NotAnExport"), None);
}

#[test]
fn import_resolution_agrees_with_export_kind() {
    assert_eq!(
        mpf_bthprops_cpl::export_kind("BluetoothGetRadioInfo"),
        Some(ExportKind::Import)
    );
    assert!(bluetooth_import_target("BluetoothGetRadioInfo").is_some());
}
