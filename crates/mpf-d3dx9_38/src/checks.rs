//! Table, exception-record, and version checks for this partial port.

use super::*;
use std::collections::HashSet;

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
fn stub_table_matches_spec_names_and_order() {
    assert_eq!(STUB_EXPORTS, EXPECTED_STUB_EXPORTS);
    let mut unique = HashSet::new();
    assert!(STUB_EXPORTS.iter().all(|name| unique.insert(*name)));
}

#[test]
fn stub_exports_produce_the_expected_exception_record() {
    assert_eq!(D3DX9_38_DLL_NAME, "d3dx9_38.dll");
    assert_eq!(STUB_EXPORTS.len(), 68);

    for &name in &STUB_EXPORTS {
        assert_eq!(
            stub_export(name),
            Some(StubException {
                code: EXCEPTION_WINE_STUB,
                flags: EXCEPTION_NONCONTINUABLE,
                number_parameters: 2,
                module: D3DX9_38_DLL_NAME,
                function: name,
            })
        );
    }

    assert_eq!(stub_export("D3DXCheckVersion"), None);
    assert_eq!(stub_export("NotAnExport"), None);
}

#[test]
fn generic_stub_record_preserves_module_and_function() {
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
fn check_version_accepts_only_the_build_sdk_pair() {
    assert_eq!(D3D_SDK_VERSION, 32);
    assert_eq!(D3DX_SDK_VERSION, 38);
    assert!(d3dx9_38_check_version(32, 38));
    assert!(!d3dx9_38_check_version(31, 38));
    assert!(!d3dx9_38_check_version(33, 38));
    assert!(!d3dx9_38_check_version(32, 37));
    assert!(!d3dx9_38_check_version(32, 39));
    assert!(!d3dx9_38_check_version(u32::MAX, u32::MAX));
}
