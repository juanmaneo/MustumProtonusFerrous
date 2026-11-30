//! Build-contract subset of Wine `dlls/d3d10_1`; runtime behavior is not reimplemented.
//!
//! The pure, deterministic argument handling of `D3D10CreateDevice1` and
//! `D3D10CreateDeviceAndSwapChain1` is ported here. Device creation itself needs
//! DXGI and a real adapter, so it is out of scope.
use std::fmt;

pub const MODULE: &str = "d3d10_1.dll";
pub const IMPORTS: &str = "dxguid d3d10core dxgi";
pub const EXPORT_DECLARATIONS: usize = 30;
pub const STUB_DECLARATIONS: usize = 5;
pub const BUILD_INPUTS: usize = 1;

pub const E_FAIL: i32 = 0x8000_4005_u32 as i32;
pub const E_INVALIDARG: i32 = 0x8007_0057_u32 as i32;

pub fn driver_type_name(driver_type: u32) -> &'static str {
    match driver_type {
        0 => "D3D10_DRIVER_TYPE_HARDWARE",
        1 => "D3D10_DRIVER_TYPE_REFERENCE",
        2 => "D3D10_DRIVER_TYPE_NULL",
        3 => "D3D10_DRIVER_TYPE_SOFTWARE",
        5 => "D3D10_DRIVER_TYPE_WARP",
        _ => "unrecognized",
    }
}

pub fn feature_level_name(feature_level: u32) -> &'static str {
    match feature_level {
        0xa000 => "D3D10_FEATURE_LEVEL_10_0",
        0xa100 => "D3D10_FEATURE_LEVEL_10_1",
        0x9100 => "D3D10_FEATURE_LEVEL_9_1",
        0x9200 => "D3D10_FEATURE_LEVEL_9_2",
        0x9300 => "D3D10_FEATURE_LEVEL_9_3",
        _ => "unrecognized",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdapterSource {
    Provided,
    EnumeratedHardware,
    ReferenceRasterizer,
    SoftwareRasterizer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateDeviceError {
    NullDeviceOutput,
    ZeroFeatureLevel,
    MissingSoftwareRasterizer,
    UnhandledDriverType(u32),
}

impl CreateDeviceError {
    pub fn hresult(self) -> i32 {
        match self {
            Self::NullDeviceOutput | Self::ZeroFeatureLevel => E_INVALIDARG,
            Self::MissingSoftwareRasterizer | Self::UnhandledDriverType(_) => E_FAIL,
        }
    }
}

impl fmt::Display for CreateDeviceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NullDeviceOutput => f.write_str("device output pointer is null"),
            Self::ZeroFeatureLevel => f.write_str("feature level is zero"),
            Self::MissingSoftwareRasterizer => {
                f.write_str("software driver requested without a swrast module")
            }
            Self::UnhandledDriverType(driver_type) => {
                write!(f, "unhandled driver type {driver_type:#x}")
            }
        }
    }
}

impl std::error::Error for CreateDeviceError {}

pub fn validate_device_args(
    has_device_output: bool,
    feature_level: u32,
) -> Result<(), CreateDeviceError> {
    if !has_device_output {
        return Err(CreateDeviceError::NullDeviceOutput);
    }
    if feature_level == 0 {
        return Err(CreateDeviceError::ZeroFeatureLevel);
    }
    Ok(())
}

pub fn select_adapter_source(
    has_adapter: bool,
    driver_type: u32,
    has_swrast: bool,
) -> Result<AdapterSource, CreateDeviceError> {
    if has_adapter {
        return Ok(AdapterSource::Provided);
    }
    match driver_type {
        0 | 5 => Ok(AdapterSource::EnumeratedHardware),
        1 | 2 => Ok(AdapterSource::ReferenceRasterizer),
        3 if has_swrast => Ok(AdapterSource::SoftwareRasterizer),
        3 => Err(CreateDeviceError::MissingSoftwareRasterizer),
        other => Err(CreateDeviceError::UnhandledDriverType(other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "d3d10_1.dll");
        assert_eq!(IMPORTS, "dxguid d3d10core dxgi");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (30, 5, 1)
        );
    }
}
