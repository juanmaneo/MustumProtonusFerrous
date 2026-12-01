use mpf_d3dx9_35::{resolve_export_target, stub_export, EXPORT_TARGETS, STUB_EXPORTS};

#[test]
fn resolves_callable_exports_to_their_wine_spec_targets() {
    for export in [
        "D3DXAssembleShader",
        "D3DXCheckVersion",
        "D3DXCreateTextureFromFileExW",
        "D3DXMatrixRotationYawPitchRoll",
        "D3DXVec3TransformCoord",
    ] {
        assert_eq!(resolve_export_target(export), Some(export));
    }
}

#[test]
fn only_callable_exports_have_implementation_targets() {
    for stub in STUB_EXPORTS {
        assert_eq!(resolve_export_target(stub), None, "{stub} is a stub export");
        assert!(stub_export(stub).is_some());
    }

    assert_eq!(resolve_export_target("NotAnExport"), None);
    assert_eq!(resolve_export_target("d3dxcheckversion"), None);
}

#[test]
fn public_target_table_matches_the_spec_exports() {
    assert_eq!(EXPORT_TARGETS.len(), 266);

    for (index, &export) in EXPORT_TARGETS.iter().enumerate() {
        assert!(!EXPORT_TARGETS[index + 1..].contains(&export));
        assert!(!STUB_EXPORTS.contains(&export));
        assert_eq!(resolve_export_target(export), Some(export));
    }
}
