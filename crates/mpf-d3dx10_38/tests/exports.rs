use mpf_d3dx10_38::{resolve_export, ExportTarget};

#[test]
fn resolves_exports_to_their_wine_spec_targets() {
    assert_eq!(
        resolve_export("d3dx10_38.dll", "D3DX10CreateDeviceAndSwapChain"),
        Some(ExportTarget::Forward {
            dll: "d3dx10_43.dll",
            export: "D3DX10CreateDeviceAndSwapChain",
        })
    );
    assert_eq!(
        resolve_export("d3dx10_38.dll", "D3DX10DisassembleShader"),
        Some(ExportTarget::Forward {
            dll: "d3dx10_39.dll",
            export: "D3DX10DisassembleShader",
        })
    );
}

#[test]
fn identifies_local_and_stub_exports() {
    assert_eq!(
        resolve_export("d3dx10_38.dll", "D3DX10CompileFromMemory"),
        Some(ExportTarget::Local)
    );
    assert_eq!(
        resolve_export("d3dx10_38.dll", "D3DX10CreateReduction"),
        Some(ExportTarget::Stub)
    );
}

#[test]
fn unknown_dlls_and_exports_do_not_resolve() {
    assert_eq!(resolve_export("d3dx10_43.dll", "D3DX10CheckVersion"), None);
    assert_eq!(resolve_export("d3dx10_38.dll", "D3DX10NotAnExport"), None);
    assert_eq!(resolve_export("d3dx10_38.dll", "d3dx10checkversion"), None);
}

#[test]
fn matches_module_name_without_case_sensitivity() {
    assert_eq!(
        resolve_export("D3DX10_38.DLL", "D3DX10CheckVersion"),
        Some(ExportTarget::Local)
    );
}
