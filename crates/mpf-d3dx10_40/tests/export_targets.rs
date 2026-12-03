use mpf_d3dx10_40::{
    export_kind, export_target, resolve_export, ExportKind, ExportResolution, EXPORTS,
};

const LOCAL_EXPORTS: [&str; 8] = [
    "D3DX10CheckVersion",
    "D3DX10CompileFromMemory",
    "D3DX10CreateEffectFromFileA",
    "D3DX10CreateEffectFromFileW",
    "D3DX10CreateEffectFromMemory",
    "D3DX10CreateEffectFromResourceA",
    "D3DX10CreateEffectFromResourceW",
    "D3DX10PreprocessShaderFromMemory",
];

#[test]
fn every_spec_entry_resolves_to_its_declared_target() {
    assert_eq!(EXPORTS.len(), 176);

    let mut local_count = 0;
    let mut forward_count = 0;
    for (index, &(name, kind)) in EXPORTS.iter().enumerate() {
        assert!(!EXPORTS[..index]
            .iter()
            .any(|(previous, _)| *previous == name));
        assert_eq!(export_kind(name), Some(kind), "kind for {name}");

        match (kind, export_target(name)) {
            (ExportKind::Stdcall, Some(ExportResolution::Local)) => {
                local_count += 1;
                assert!(
                    LOCAL_EXPORTS.contains(&name),
                    "unexpected local export {name}"
                );
            }
            (ExportKind::Forward(module), Some(ExportResolution::Forward { dll, symbol })) => {
                forward_count += 1;
                assert_eq!(module, "d3dx10_43", "forward DLL for {name}");
                assert_eq!(dll, module, "resolved DLL for {name}");
                assert_eq!(symbol, name, "forwarded symbol for {name}");
            }
            (expected, actual) => {
                panic!("unexpected target for {name}: {expected:?} -> {actual:?}")
            }
        }
    }

    assert_eq!(local_count, LOCAL_EXPORTS.len());
    assert_eq!(forward_count, EXPORTS.len() - LOCAL_EXPORTS.len());
    for name in LOCAL_EXPORTS {
        assert_eq!(export_kind(name), Some(ExportKind::Stdcall));
        assert_eq!(export_target(name), Some(ExportResolution::Local));
    }
}

#[test]
fn resolve_export_is_the_same_lookup_as_export_target() {
    for &(name, _) in EXPORTS.iter() {
        assert_eq!(resolve_export(name), export_target(name), "{name}");
    }
    assert_eq!(resolve_export("D3DX10Missing"), None);
    assert_eq!(resolve_export(""), None);
}

#[test]
fn unknown_and_non_spec_exports_have_no_target() {
    for name in [
        "D3DX10Missing",
        "D3DX10DisassembleShader",
        "D3DX10GetDriverLevel",
        "D3DX10ReflectShader",
        "d3dx10checkversion",
        "",
    ] {
        assert_eq!(export_kind(name), None, "kind for {name}");
        assert_eq!(export_target(name), None, "target for {name}");
    }
}
