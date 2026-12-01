use mpf_d3dx10_37::{resolve_export, ExportKind, ExportResolution, EXPORTS};

#[test]
fn public_resolver_preserves_wine_forward_targets() {
    assert_eq!(
        resolve_export("D3DX10CreateDevice"),
        Some(ExportResolution::Forward {
            module: "d3dx10_43",
            symbol: "D3DX10CreateDevice",
        })
    );
    assert_eq!(
        resolve_export("D3DX10DisassembleShader"),
        Some(ExportResolution::Forward {
            module: "d3dx10_39",
            symbol: "D3DX10DisassembleShader",
        })
    );
}

#[test]
fn every_public_forward_resolves_to_its_wine_spec_symbol() {
    let mut forward_count = 0;

    for &(name, kind) in &EXPORTS {
        if let ExportKind::Forward(module) = kind {
            forward_count += 1;
            assert_eq!(
                resolve_export(name),
                Some(ExportResolution::Forward {
                    module,
                    symbol: name,
                }),
                "incorrect forward for {name}"
            );
        }
    }

    assert_eq!(forward_count, 171);
}

#[test]
fn resolver_distinguishes_local_stub_and_missing_exports() {
    assert_eq!(
        resolve_export("D3DX10CheckVersion"),
        Some(ExportResolution::Local)
    );
    assert!(matches!(
        resolve_export("D3DX10CreateReduction"),
        Some(ExportResolution::Stub(record))
            if record.module == "d3dx10_37.dll"
                && record.function == "D3DX10CreateReduction"
    ));
    assert_eq!(resolve_export("d3dx10createdevice"), None);
    assert_eq!(resolve_export("D3DX10Missing"), None);
}
