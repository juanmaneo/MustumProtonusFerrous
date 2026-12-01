use mpf_d3dx10_33::{export_kind, resolve_export, ExportKind, ExportResolution, EXPORTS};

#[test]
fn spec_table_covers_every_entry_and_forward_target() {
    assert_eq!(EXPORTS.len(), 177);

    let forwards: Vec<_> = EXPORTS
        .iter()
        .filter_map(|(name, kind)| match kind {
            ExportKind::Forward(dll) => Some((*name, *dll)),
            ExportKind::Stdcall => None,
        })
        .collect();
    assert_eq!(forwards.len(), 169);
    assert_eq!(
        forwards
            .iter()
            .filter(|(_, dll)| *dll == "d3dx10_43")
            .count(),
        165
    );
    assert_eq!(
        forwards
            .iter()
            .filter(|(_, dll)| *dll == "d3dx10_39")
            .count(),
        3
    );
    assert_eq!(
        forwards
            .iter()
            .filter(|(_, dll)| *dll == "d3dx10_37")
            .count(),
        1
    );

    let locals: Vec<_> = EXPORTS
        .iter()
        .filter(|(_, kind)| *kind == ExportKind::Stdcall)
        .map(|(name, _)| *name)
        .collect();
    assert_eq!(
        locals,
        [
            "D3DX10CheckVersion",
            "D3DX10CompileFromMemory",
            "D3DX10CreateEffectFromFileA",
            "D3DX10CreateEffectFromFileW",
            "D3DX10CreateEffectFromMemory",
            "D3DX10CreateEffectFromResourceA",
            "D3DX10CreateEffectFromResourceW",
            "D3DX10PreprocessShaderFromMemory",
        ]
    );
}

#[test]
fn names_resolve_to_the_exact_wine_spec_forwarders() {
    for (name, dll) in [
        ("D3DX10CreateThreadPump", "d3dx10_43"),
        ("D3DX10DisassembleShader", "d3dx10_39"),
        ("D3DX10GetDriverLevel", "d3dx10_37"),
        ("D3DXCreateMatrixStack", "d3dx10_43"),
    ] {
        assert_eq!(
            resolve_export(name),
            Some(ExportResolution::Forward { dll, symbol: name }),
            "Wine spec forwarder for {name}"
        );
    }
}

#[test]
fn local_and_unknown_names_resolve_without_inventing_forwarders() {
    assert_eq!(
        export_kind("D3DX10CreateEffectFromFileA"),
        Some(ExportKind::Stdcall)
    );
    assert_eq!(
        resolve_export("D3DX10CreateEffectFromFileA"),
        Some(ExportResolution::Local)
    );

    assert_eq!(export_kind("d3dx10createeffectfromfilea"), None);
    assert_eq!(resolve_export("D3DX10NotInTheSpec"), None);
}
