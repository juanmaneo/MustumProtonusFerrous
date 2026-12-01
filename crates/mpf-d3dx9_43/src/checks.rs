//! Table and version checks for `mpf-d3dx9_43`.

use super::*;

const EXPECTED_STUB_EXPORTS: [&str; 63] = [
    "D3DXComputeIMTFromPerTexelSignal",
    "D3DXComputeIMTFromPerVertexSignal",
    "D3DXComputeIMTFromSignal",
    "D3DXComputeIMTFromTexture",
    "D3DXComputeTangent",
    "D3DXComputeTangentFrame",
    "D3DXConcatenateMeshes",
    "D3DXConvertMeshSubsetToStrips",
    "D3DXCreateCompressedAnimationSet",
    "D3DXCreateCubeTextureFromResourceA",
    "D3DXCreateCubeTextureFromResourceExA",
    "D3DXCreateCubeTextureFromResourceExW",
    "D3DXCreateCubeTextureFromResourceW",
    "D3DXCreateNPatchMesh",
    "D3DXCreatePMeshFromStream",
    "D3DXCreatePRTBuffer",
    "D3DXCreatePRTBufferTex",
    "D3DXCreatePRTCompBuffer",
    "D3DXCreatePRTEngine",
    "D3DXCreatePatchMesh",
    "D3DXCreateSPMesh",
    "D3DXCreateSkinInfoFromBlendedMesh",
    "D3DXCreateTextureGutterHelper",
    "D3DXCreateVolumeTextureFromResourceA",
    "D3DXCreateVolumeTextureFromResourceExA",
    "D3DXCreateVolumeTextureFromResourceExW",
    "D3DXCreateVolumeTextureFromResourceW",
    "D3DXFrameAppendChild",
    "D3DXFrameCalculateBoundingSphere",
    "D3DXFrameNumNamedMatrices",
    "D3DXFrameRegisterNamedMatrices",
    "D3DXGenerateOutputDecl",
    "D3DXGeneratePMesh",
    "D3DXLoadMeshFromXof",
    "D3DXLoadPRTBufferFromFileA",
    "D3DXLoadPRTBufferFromFileW",
    "D3DXLoadPRTCompBufferFromFileA",
    "D3DXLoadPRTCompBufferFromFileW",
    "D3DXLoadPatchMeshFromXof",
    "D3DXLoadVolumeFromResourceA",
    "D3DXLoadVolumeFromResourceW",
    "D3DXRectPatchSize",
    "D3DXSHMultiply5",
    "D3DXSHMultiply6",
    "D3DXSHPRTCompSplitMeshSC",
    "D3DXSHPRTCompSuperCluster",
    "D3DXSaveMeshHierarchyToFileA",
    "D3DXSaveMeshHierarchyToFileW",
    "D3DXSaveMeshToXA",
    "D3DXSaveMeshToXW",
    "D3DXSavePRTBufferToFileA",
    "D3DXSavePRTBufferToFileW",
    "D3DXSavePRTCompBufferToFileA",
    "D3DXSavePRTCompBufferToFileW",
    "D3DXSimplifyMesh",
    "D3DXSplitMesh",
    "D3DXTessellateRectPatch",
    "D3DXTessellateTriPatch",
    "D3DXTriPatchSize",
    "D3DXUVAtlasCreate",
    "D3DXUVAtlasPack",
    "D3DXUVAtlasPartition",
    "D3DXValidPatchMesh",
];

#[test]
fn stub_table_matches_spec_order_and_count() {
    assert_eq!(STUB_EXPORTS.len(), 63);
    assert_eq!(STUB_EXPORTS, EXPECTED_STUB_EXPORTS);
}

#[test]
fn wine_spec_export_targets_resolve_aliases_and_known_implementation() {
    assert_eq!(
        wine_spec_export_target("D3DXComputeTangent"),
        Some(WINE_SPEC_STUB_TARGET)
    );
    assert_eq!(
        wine_spec_export_target("D3DXComputeTangentFrame"),
        Some(WINE_SPEC_STUB_TARGET)
    );
    assert_eq!(
        wine_spec_export_target("D3DXCheckVersion"),
        Some("D3DXCheckVersion")
    );
}

#[test]
fn wine_spec_export_target_returns_none_for_unknown_or_unmodeled_exports() {
    assert_eq!(wine_spec_export_target("NotAnExport"), None);
    assert_eq!(wine_spec_export_target("D3DXAssembleShader"), None);
}

#[test]
fn stub_export_records_match_stub_table() {
    for export in STUB_EXPORTS {
        let record = stub_export(export).expect("missing stub export");
        assert_eq!(record.code, EXCEPTION_WINE_STUB, "{export} code");
        assert_eq!(record.flags, EXCEPTION_NONCONTINUABLE, "{export} flags");
        assert_eq!(record.number_parameters, 2, "{export} parameter count");
        assert_eq!(record.module, D3DX9_43_DLL_NAME, "{export} module");
        assert_eq!(record.function, export, "{export} function");
    }
}

#[test]
fn stub_export_returns_none_for_non_stub_export() {
    assert_eq!(stub_export("D3DXCheckVersion"), None);
    assert_eq!(stub_export("D3DXAssembleShader"), None);
    assert_eq!(stub_export("D3DXVec3Dot"), None);
}

#[test]
fn version_check_matches_and_mismatches() {
    const MATCH: bool = d3dx_check_version(D3D_SDK_VERSION, D3DX_SDK_VERSION);
    const _: () = assert!(MATCH);

    assert!(d3dx_check_version(D3D_SDK_VERSION, D3DX_SDK_VERSION));
    assert!(!d3dx_check_version(D3D_SDK_VERSION + 1, D3DX_SDK_VERSION));
    assert!(!d3dx_check_version(D3D_SDK_VERSION, D3DX_SDK_VERSION + 1));
    assert!(!d3dx_check_version(
        D3D_SDK_VERSION + 1,
        D3DX_SDK_VERSION + 1
    ));
}

#[test]
fn wine_spec_unimplemented_stub_preserves_names() {
    let record = wine_spec_unimplemented_stub("other-module.dll", "SomeExport");
    assert_eq!(record.code, EXCEPTION_WINE_STUB);
    assert_eq!(record.flags, EXCEPTION_NONCONTINUABLE);
    assert_eq!(record.number_parameters, 2);
    assert_eq!(record.module, "other-module.dll");
    assert_eq!(record.function, "SomeExport");
}
