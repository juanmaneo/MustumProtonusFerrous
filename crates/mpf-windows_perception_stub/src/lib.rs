//! Port of the deterministic `DllGetActivationFactory` class-id dispatch in Wine's
//! `dlls/windows.perception.stub/main.c`.
//!
//! The returned [`ActivationFactory`] identifies which reference factory is selected. COM
//! interfaces, reference counts and the implementations behind those factories are not modeled.

pub const MODULE: &str = "windows.perception.stub.dll";
pub const IMPORTS: &str = "combase user32";
pub const EXPORT_DECLARATIONS: usize = 5;
pub const STUB_DECLARATIONS: usize = 2;
pub const BUILD_INPUTS: usize = 7;

/// `HRESULT`, represented by its 32-bit bit pattern.
pub type HResult = u32;

pub const S_OK: HResult = 0;
pub const CLASS_E_CLASSNOTAVAILABLE: HResult = 0x8004_0111;

/// The activation factory returned for a supported runtime class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActivationFactory {
    SpatialSurfaceObserver,
    HolographicSpace,
    SpatialAnchorExporter,
}

impl ActivationFactory {
    /// The runtime class name that selects this factory.
    pub const fn runtime_class_name(self) -> &'static str {
        match self {
            Self::SpatialSurfaceObserver => {
                "Windows.Perception.Spatial.Surfaces.SpatialSurfaceObserver"
            }
            Self::HolographicSpace => "Windows.Graphics.Holographic.HolographicSpace",
            Self::SpatialAnchorExporter => "Windows.Perception.Spatial.SpatialAnchorExporter",
        }
    }
}

/// `DllGetActivationFactory` class-id dispatch.
///
/// The reference compares `WindowsGetStringRawBuffer(classid, NULL)` with `wcscmp`, so the
/// class id is interpreted as UTF-16 and matching stops at its first NUL code unit.
pub fn dll_get_activation_factory(class_id: &[u16]) -> Result<ActivationFactory, HResult> {
    let class_id = class_id.iter().copied().take_while(|&unit| unit != 0);

    [
        ActivationFactory::SpatialSurfaceObserver,
        ActivationFactory::HolographicSpace,
        ActivationFactory::SpatialAnchorExporter,
    ]
    .into_iter()
    .find(|factory| {
        class_id
            .clone()
            .eq(factory.runtime_class_name().encode_utf16())
    })
    .ok_or(CLASS_E_CLASSNOTAVAILABLE)
}
