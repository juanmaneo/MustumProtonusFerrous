//! Tests for Wine's `d3dx10_34.spec` export and forwarder map.

use super::*;

#[test]
fn export_lookup_reports_forward_alias_targets() {
    assert_eq!(
        export_kind("D3DX10GetDriverLevel"),
        Some(ExportKind::Forward("d3dx10_37"))
    );
    assert_eq!(
        resolve_export("D3DX10GetDriverLevel"),
        Some(ExportResolution::Forward {
            dll: "d3dx10_37",
            symbol: "D3DX10GetDriverLevel",
        })
    );
    assert_eq!(
        resolve_export("D3DX10DisassembleEffect"),
        Some(ExportResolution::Forward {
            dll: "d3dx10_39",
            symbol: "D3DX10DisassembleEffect",
        })
    );
    assert_eq!(
        resolve_export("D3DX10CreateDevice"),
        Some(ExportResolution::Forward {
            dll: "d3dx10_43",
            symbol: "D3DX10CreateDevice",
        })
    );
}

#[test]
fn export_lookup_reports_local_names_and_rejects_unknown_names() {
    assert_eq!(export_kind("D3DX10CheckVersion"), Some(ExportKind::Stdcall));
    assert_eq!(
        resolve_export("D3DX10CheckVersion"),
        Some(ExportResolution::Local)
    );
    for name in [
        "D3DX10Missing",
        "D3DX10CheckVersio",
        "d3dx10checkversion",
        "",
    ] {
        assert_eq!(export_kind(name), None, "{name:?}");
        assert_eq!(resolve_export(name), None, "{name:?}");
    }
}

#[test]
fn spec_table_has_the_expected_forwarder_inventory() {
    assert_eq!(EXPORTS.len(), 180);
    let forward_count = EXPORTS
        .iter()
        .filter(|(_, kind)| matches!(kind, ExportKind::Forward(_)))
        .count();
    assert_eq!(forward_count, 172);
    assert_eq!(EXPORTS.len() - forward_count, 8);
}
