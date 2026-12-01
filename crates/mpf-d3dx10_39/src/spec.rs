//! Export mappings from Wine's `dlls/d3dx10_39/d3dx10_39.spec`.

/// Destination module used by the forwarded exports in the Wine spec.
pub const WINE_SPEC_FORWARDER_MODULE: &str = "d3dx10_43";

/// How an export in the Wine spec is provided by this DLL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WineSpecExportKind {
    /// Implemented by this DLL (including bodies inherited from `d3dx9_36`).
    Local,
    /// A Wine unimplemented stub.
    Stub,
    /// Forwarded to a symbol in another DLL.
    Forwarder {
        module: &'static str,
        symbol: &'static str,
    },
}

/// One named export in Wine's `d3dx10_39.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WineSpecExport {
    pub name: &'static str,
    pub kind: WineSpecExportKind,
}

const LOCAL_EXPORTS: &str = "\
D3DX10CheckVersion
D3DX10CompileFromMemory
D3DX10CreateEffectFromFileA
D3DX10CreateEffectFromFileW
D3DX10CreateEffectFromMemory
D3DX10CreateEffectFromResourceA
D3DX10CreateEffectFromResourceW
D3DX10PreprocessShaderFromMemory
";

const STUB_EXPORTS: &str = "\
D3DX10CreateReduction
D3DX10DisassembleEffect
D3DX10DisassembleShader
D3DX10ReflectShader
";

const FORWARDER_EXPORTS: &str = "\
D3DX10CreateThreadPump
D3DX10CompileFromFileA
D3DX10CompileFromFileW
D3DX10CompileFromResourceA
D3DX10CompileFromResourceW
D3DX10ComputeNormalMap
D3DX10CreateAsyncCompilerProcessor
D3DX10CreateAsyncEffectCreateProcessor
D3DX10CreateAsyncEffectPoolCreateProcessor
D3DX10CreateAsyncFileLoaderA
D3DX10CreateAsyncFileLoaderW
D3DX10CreateAsyncMemoryLoader
D3DX10CreateAsyncResourceLoaderA
D3DX10CreateAsyncResourceLoaderW
D3DX10CreateAsyncShaderPreprocessProcessor
D3DX10CreateAsyncShaderResourceViewProcessor
D3DX10CreateAsyncTextureInfoProcessor
D3DX10CreateAsyncTextureProcessor
D3DX10CreateDevice
D3DX10CreateDeviceAndSwapChain
D3DX10CreateEffectPoolFromFileA
D3DX10CreateEffectPoolFromFileW
D3DX10CreateEffectPoolFromMemory
D3DX10CreateEffectPoolFromResourceA
D3DX10CreateEffectPoolFromResourceW
D3DX10CreateFontA
D3DX10CreateFontIndirectA
D3DX10CreateFontIndirectW
D3DX10CreateFontW
D3DX10CreateMesh
D3DX10CreateShaderResourceViewFromFileA
D3DX10CreateShaderResourceViewFromFileW
D3DX10CreateShaderResourceViewFromMemory
D3DX10CreateShaderResourceViewFromResourceA
D3DX10CreateShaderResourceViewFromResourceW
D3DX10CreateSkinInfo
D3DX10CreateSprite
D3DX10CreateTextureFromFileA
D3DX10CreateTextureFromFileW
D3DX10CreateTextureFromMemory
D3DX10CreateTextureFromResourceA
D3DX10CreateTextureFromResourceW
D3DX10FilterTexture
D3DX10GetFeatureLevel1
D3DX10GetImageInfoFromFileA
D3DX10GetImageInfoFromFileW
D3DX10GetImageInfoFromMemory
D3DX10GetImageInfoFromResourceA
D3DX10GetImageInfoFromResourceW
D3DX10LoadTextureFromTexture
D3DX10PreprocessShaderFromFileA
D3DX10PreprocessShaderFromFileW
D3DX10PreprocessShaderFromResourceA
D3DX10PreprocessShaderFromResourceW
D3DX10SHProjectCubeMap
D3DX10SaveTextureToFileA
D3DX10SaveTextureToFileW
D3DX10SaveTextureToMemory
D3DX10UnsetAllDeviceObjects
D3DXBoxBoundProbe
D3DXColorAdjustContrast
D3DXColorAdjustSaturation
D3DXComputeBoundingBox
D3DXComputeBoundingSphere
D3DXCpuOptimizations
D3DXCreateMatrixStack
D3DXFloat16To32Array
D3DXFloat32To16Array
D3DXFresnelTerm
D3DXIntersectTri
D3DXMatrixAffineTransformation2D
D3DXMatrixAffineTransformation
D3DXMatrixDecompose
D3DXMatrixDeterminant
D3DXMatrixInverse
D3DXMatrixLookAtLH
D3DXMatrixLookAtRH
D3DXMatrixMultiply
D3DXMatrixMultiplyTranspose
D3DXMatrixOrthoLH
D3DXMatrixOrthoOffCenterLH
D3DXMatrixOrthoOffCenterRH
D3DXMatrixOrthoRH
D3DXMatrixPerspectiveFovLH
D3DXMatrixPerspectiveFovRH
D3DXMatrixPerspectiveLH
D3DXMatrixPerspectiveOffCenterLH
D3DXMatrixPerspectiveOffCenterRH
D3DXMatrixPerspectiveRH
D3DXMatrixReflect
D3DXMatrixRotationAxis
D3DXMatrixRotationQuaternion
D3DXMatrixRotationX
D3DXMatrixRotationY
D3DXMatrixRotationYawPitchRoll
D3DXMatrixRotationZ
D3DXMatrixScaling
D3DXMatrixShadow
D3DXMatrixTransformation2D
D3DXMatrixTransformation
D3DXMatrixTranslation
D3DXMatrixTranspose
D3DXPlaneFromPointNormal
D3DXPlaneFromPoints
D3DXPlaneIntersectLine
D3DXPlaneNormalize
D3DXPlaneTransform
D3DXPlaneTransformArray
D3DXQuaternionBaryCentric
D3DXQuaternionExp
D3DXQuaternionInverse
D3DXQuaternionLn
D3DXQuaternionMultiply
D3DXQuaternionNormalize
D3DXQuaternionRotationAxis
D3DXQuaternionRotationMatrix
D3DXQuaternionRotationYawPitchRoll
D3DXQuaternionSlerp
D3DXQuaternionSquad
D3DXQuaternionSquadSetup
D3DXQuaternionToAxisAngle
D3DXSHAdd
D3DXSHDot
D3DXSHEvalConeLight
D3DXSHEvalDirection
D3DXSHEvalDirectionalLight
D3DXSHEvalHemisphereLight
D3DXSHEvalSphericalLight
D3DXSHMultiply2
D3DXSHMultiply3
D3DXSHMultiply4
D3DXSHMultiply5
D3DXSHMultiply6
D3DXSHRotate
D3DXSHRotateZ
D3DXSHScale
D3DXSphereBoundProbe
D3DXVec2BaryCentric
D3DXVec2CatmullRom
D3DXVec2Hermite
D3DXVec2Normalize
D3DXVec2Transform
D3DXVec2TransformArray
D3DXVec2TransformCoord
D3DXVec2TransformCoordArray
D3DXVec2TransformNormal
D3DXVec2TransformNormalArray
D3DXVec3BaryCentric
D3DXVec3CatmullRom
D3DXVec3Hermite
D3DXVec3Normalize
D3DXVec3Project
D3DXVec3ProjectArray
D3DXVec3Transform
D3DXVec3TransformArray
D3DXVec3TransformCoord
D3DXVec3TransformCoordArray
D3DXVec3TransformNormal
D3DXVec3TransformNormalArray
D3DXVec3Unproject
D3DXVec3UnprojectArray
D3DXVec4BaryCentric
D3DXVec4CatmullRom
D3DXVec4Cross
D3DXVec4Hermite
D3DXVec4Normalize
D3DXVec4Transform
D3DXVec4TransformArray
";

/// Looks up an export name in Wine's `d3dx10_39.spec`.
///
/// Forwarder symbols have the same name as the export and target
/// [`WINE_SPEC_FORWARDER_MODULE`]. Names are case-sensitive, as Windows export names are.
pub fn wine_spec_export(name: &str) -> Option<WineSpecExport> {
    if let Some(export) = LOCAL_EXPORTS
        .split_ascii_whitespace()
        .find(|export| *export == name)
    {
        return Some(WineSpecExport {
            name: export,
            kind: WineSpecExportKind::Local,
        });
    }
    if let Some(export) = STUB_EXPORTS
        .split_ascii_whitespace()
        .find(|export| *export == name)
    {
        return Some(WineSpecExport {
            name: export,
            kind: WineSpecExportKind::Stub,
        });
    }
    FORWARDER_EXPORTS
        .split_ascii_whitespace()
        .find(|export| *export == name)
        .map(|symbol| WineSpecExport {
            name: symbol,
            kind: WineSpecExportKind::Forwarder {
                module: WINE_SPEC_FORWARDER_MODULE,
                symbol,
            },
        })
}

/// Iterates over all named exports in Wine's spec, grouped as local, stub, then forwarded.
pub fn wine_spec_exports() -> impl Iterator<Item = WineSpecExport> {
    LOCAL_EXPORTS
        .split_ascii_whitespace()
        .map(|name| WineSpecExport {
            name,
            kind: WineSpecExportKind::Local,
        })
        .chain(
            STUB_EXPORTS
                .split_ascii_whitespace()
                .map(|name| WineSpecExport {
                    name,
                    kind: WineSpecExportKind::Stub,
                }),
        )
        .chain(
            FORWARDER_EXPORTS
                .split_ascii_whitespace()
                .map(|symbol| WineSpecExport {
                    name: symbol,
                    kind: WineSpecExportKind::Forwarder {
                        module: WINE_SPEC_FORWARDER_MODULE,
                        symbol,
                    },
                }),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn public_export_map_is_complete_and_unique() {
        let exports: Vec<_> = wine_spec_exports().collect();
        assert_eq!(exports.len(), 180);

        let unique_names: HashSet<_> = exports.iter().map(|export| export.name).collect();
        assert_eq!(unique_names.len(), exports.len());

        for export in exports {
            assert_eq!(wine_spec_export(export.name), Some(export));
        }
        assert_eq!(wine_spec_export("d3dx10createfonta"), None);
        assert_eq!(wine_spec_export("NotAnExport"), None);
    }

    #[test]
    fn public_export_map_reports_all_three_export_kinds() {
        assert_eq!(
            wine_spec_export("D3DX10CheckVersion").unwrap().kind,
            WineSpecExportKind::Local
        );
        assert_eq!(
            wine_spec_export("D3DX10DisassembleShader").unwrap().kind,
            WineSpecExportKind::Stub
        );
        assert_eq!(
            wine_spec_export("D3DX10CreateFontA").unwrap().kind,
            WineSpecExportKind::Forwarder {
                module: "d3dx10_43",
                symbol: "D3DX10CreateFontA",
            }
        );
    }
}
