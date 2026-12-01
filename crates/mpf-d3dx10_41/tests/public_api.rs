use mpf_d3dx10_41::{export_kind, resolve_export, ExportKind, ExportResolution, EXPORTS};

#[test]
fn spec_table_has_the_expected_forwarders_and_local_exports() {
    assert_eq!(EXPORTS.len(), 176);
    assert_eq!(
        EXPORTS
            .iter()
            .filter(|(_, kind)| matches!(kind, ExportKind::Forward(_)))
            .count(),
        168
    );
    assert_eq!(
        EXPORTS
            .iter()
            .filter(|(_, kind)| matches!(kind, ExportKind::Stdcall))
            .count(),
        8
    );
    assert!(EXPORTS
        .iter()
        .all(|(_, kind)| !matches!(kind, ExportKind::Forward(dll) if *dll != "d3dx10_43")));
}

#[test]
fn resolver_returns_local_exports_and_same_named_forward_targets() {
    assert_eq!(
        resolve_export("D3DX10CheckVersion"),
        Some(ExportResolution::Local)
    );
    assert_eq!(
        resolve_export("D3DX10CompileFromMemory"),
        Some(ExportResolution::Local)
    );
    assert_eq!(
        resolve_export("D3DX10CreateThreadPump"),
        Some(ExportResolution::Forward {
            dll: "d3dx10_43",
            symbol: "D3DX10CreateThreadPump",
        })
    );
    assert_eq!(resolve_export("D3DX10Missing"), None);
}

#[test]
fn export_lookup_is_case_sensitive_and_reports_each_spec_entry() {
    assert_eq!(export_kind("D3DX10CheckVersion"), Some(ExportKind::Stdcall));
    assert_eq!(export_kind("d3dx10checkversion"), None);
    assert_eq!(export_kind(""), None);

    for (name, kind) in EXPORTS {
        assert_eq!(export_kind(name), Some(kind), "{name}");
        assert!(resolve_export(name).is_some(), "{name}");
    }
}
