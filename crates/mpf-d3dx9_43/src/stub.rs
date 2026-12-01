/// `D3D_SDK_VERSION` from Wine's `include/d3d9.h`.
pub const D3D_SDK_VERSION: u32 = 32;

/// `D3DX_SDK_VERSION` passed by `dlls/d3dx9_43/Makefile.in`.
pub const D3DX_SDK_VERSION: u32 = 43;

/// `EXCEPTION_WINE_STUB` from Wine's `include/winternl.h`.
pub const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;

/// `EXCEPTION_NONCONTINUABLE` from Wine's `include/winnt.h`.
pub const EXCEPTION_NONCONTINUABLE: u32 = 0x01;

/// Module name passed by winebuild for this DLL's unimplemented stubs.
pub const D3DX9_43_DLL_NAME: &str = "d3dx9_43.dll";

/// Wine's shared implementation target for `@ stub` exports.
pub const WINE_SPEC_STUB_TARGET: &str = "__wine_spec_unimplemented_stub";

/// Resolves a Wine spec export name to its implementation target.
///
/// The spec's `@ stub` entries share Wine's unimplemented-stub target. Other exports
/// inherit their same-named target from `d3dx9_36`; this crate models only
/// `D3DXCheckVersion` among those exports.
pub fn wine_spec_export_target(export: &str) -> Option<&'static str> {
    if STUB_EXPORTS.contains(&export) {
        Some(WINE_SPEC_STUB_TARGET)
    } else if export == "D3DXCheckVersion" {
        Some("D3DXCheckVersion")
    } else {
        None
    }
}

/// The exception record that `__wine_spec_unimplemented_stub` raises.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StubException {
    pub code: u32,
    pub flags: u32,
    pub number_parameters: u32,
    pub module: &'static str,
    pub function: &'static str,
}

/// Models `__wine_spec_unimplemented_stub` from `dlls/ntdll/exception.c`.
///
/// Wine raises this record in a loop; the Rust port returns the record instead.
pub fn wine_spec_unimplemented_stub(module: &'static str, function: &'static str) -> StubException {
    StubException {
        code: EXCEPTION_WINE_STUB,
        flags: EXCEPTION_NONCONTINUABLE,
        number_parameters: 2,
        module,
        function,
    }
}

/// `D3DXCheckVersion` from `dlls/d3dx9_36/main.c`.
pub const fn d3dx_check_version(d3d_sdk_version: u32, d3dx_sdk_version: u32) -> bool {
    d3d_sdk_version == D3D_SDK_VERSION && d3dx_sdk_version == D3DX_SDK_VERSION
}

/// The 63 `@ stub` exports of `dlls/d3dx9_43/d3dx9_43.spec`, in spec order.
pub const STUB_EXPORTS: [&str; 63] = [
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

/// Returns the Wine stub exception record for a name in [`STUB_EXPORTS`].
pub fn stub_export(function: &str) -> Option<StubException> {
    if wine_spec_export_target(function) != Some(WINE_SPEC_STUB_TARGET) {
        return None;
    }

    STUB_EXPORTS
        .iter()
        .find(|&&name| name == function)
        .map(|&name| wine_spec_unimplemented_stub(D3DX9_43_DLL_NAME, name))
}
