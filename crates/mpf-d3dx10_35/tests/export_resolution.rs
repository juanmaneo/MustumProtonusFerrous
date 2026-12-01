use mpf_d3dx10_35::{export_kind, resolve_export_target, ExportKind, ExportTarget};

#[test]
fn resolves_local_exports_to_this_dll() {
    for name in [
        "D3DX10CheckVersion",
        "D3DX10CompileFromMemory",
        "D3DX10CreateEffectFromFileA",
        "D3DX10PreprocessShaderFromMemory",
    ] {
        assert_eq!(
            resolve_export_target(name),
            Some(ExportTarget {
                dll: "d3dx10_35",
                name,
            }),
            "{name} is implemented by d3dx10_35"
        );
        assert_eq!(export_kind(name), Some(ExportKind::Stdcall));
    }
}

#[test]
fn resolves_forwards_to_the_per_export_wine_spec_dll() {
    let forwarded_exports = [
        ("D3DX10CreateThreadPump", "d3dx10_43"),
        ("D3DX10DisassembleEffect", "d3dx10_39"),
        ("D3DX10DisassembleShader", "d3dx10_39"),
        ("D3DX10ReflectShader", "d3dx10_39"),
        ("D3DX10GetDriverLevel", "d3dx10_37"),
    ];

    for (name, dll) in forwarded_exports {
        assert_eq!(
            resolve_export_target(name),
            Some(ExportTarget { dll, name }),
            "{name} should resolve according to d3dx10_35.spec"
        );
        assert_eq!(export_kind(name), Some(ExportKind::Forward(dll)));
    }
}

#[test]
fn unknown_and_case_mismatched_exports_do_not_resolve() {
    assert_eq!(resolve_export_target("d3dx10checkversion"), None);
    assert_eq!(resolve_export_target("D3DX10CheckVersion "), None);
    assert_eq!(resolve_export_target("NotAnExport"), None);
    assert_eq!(export_kind("NotAnExport"), None);
}
