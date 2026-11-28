//! Spec-derived checks for the stub exports and SDK version behavior.

use super::*;

const EXPECTED_STUB_EXPORTS: [&str; 68] = [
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
    "D3DXGatherFragments",
    "D3DXGatherFragmentsFromFileA",
    "D3DXGatherFragmentsFromFileW",
    "D3DXGatherFragmentsFromResourceA",
    "D3DXGatherFragmentsFromResourceW",
    "D3DXGenerateOutputDecl",
    "D3DXGeneratePMesh",
    "D3DXGetTargetDescByName",
    "D3DXGetTargetDescByVersion",
    "D3DXLoadMeshFromXof",
    "D3DXLoadPRTBufferFromFileA",
    "D3DXLoadPRTBufferFromFileW",
    "D3DXLoadPRTCompBufferFromFileA",
    "D3DXLoadPRTCompBufferFromFileW",
    "D3DXLoadPatchMeshFromXof",
    "D3DXLoadVolumeFromResourceA",
    "D3DXLoadVolumeFromResourceW",
    "D3DXRectPatchSize",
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
fn stub_table_matches_spec_names_and_order() {
    assert_eq!(STUB_EXPORTS, EXPECTED_STUB_EXPORTS);
}

#[test]
fn every_spec_stub_returns_its_wine_exception_record() {
    assert_eq!(D3DX9_30_DLL_NAME, "d3dx9_30.dll");
    for &function in &EXPECTED_STUB_EXPORTS {
        assert_eq!(
            stub_export(function),
            Some(StubException {
                code: EXCEPTION_WINE_STUB,
                flags: EXCEPTION_NONCONTINUABLE,
                number_parameters: 2,
                module: D3DX9_30_DLL_NAME,
                function,
            })
        );
    }
}

#[test]
fn stub_lookup_rejects_names_not_in_the_spec() {
    assert_eq!(stub_export("NotAnExport"), None);
    assert_eq!(stub_export("D3DXCheckVersion"), None);
}

#[test]
fn generic_exception_record_preserves_names_and_fields() {
    assert_eq!(
        wine_spec_unimplemented_stub("custom.dll", "CustomExport"),
        StubException {
            code: EXCEPTION_WINE_STUB,
            flags: EXCEPTION_NONCONTINUABLE,
            number_parameters: 2,
            module: "custom.dll",
            function: "CustomExport",
        }
    );
}

#[test]
fn check_version_requires_both_sdk_values_to_match() {
    assert_eq!(D3D_SDK_VERSION, 32);
    assert_eq!(D3DX_SDK_VERSION, 30);
    assert!(d3dx_check_version(32, 30));
    assert!(!d3dx_check_version(31, 30));
    assert!(!d3dx_check_version(33, 30));
    assert!(!d3dx_check_version(32, 29));
    assert!(!d3dx_check_version(32, 31));
    assert!(!d3dx_check_version(u32::MAX, u32::MAX));
}

#[test]
fn dll_stub_helper_uses_the_module_name() {
    let record = d3dx9_30_stub("D3DXValidPatchMesh");
    assert_eq!(record.module, "d3dx9_30.dll");
    assert_eq!(record.function, "D3DXValidPatchMesh");
    assert_eq!(record, stub_export("D3DXValidPatchMesh").expect("stub"));
}
