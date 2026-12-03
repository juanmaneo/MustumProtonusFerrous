//! Headless model of Wine `dlls/d3d10_1` (`d3d10_1_main.c`).
//!
//! Ported: the argument checks, the driver-type dispatch, and the control flow of
//! `D3D10CreateDevice1` and `D3D10CreateDeviceAndSwapChain1`. The DXGI and D3D10 calls
//! those functions make are supplied through [`DeviceHost`]. The forwarded exports and the
//! `@ stub` exports of the spec file are not implemented here.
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
    FactoryUnavailable(i32),
    DeviceCreation(i32),
    SwapChainCreation(i32),
}

impl CreateDeviceError {
    pub fn hresult(self) -> i32 {
        match self {
            Self::NullDeviceOutput | Self::ZeroFeatureLevel => E_INVALIDARG,
            Self::MissingSoftwareRasterizer | Self::UnhandledDriverType(_) => E_FAIL,
            Self::FactoryUnavailable(hr)
            | Self::DeviceCreation(hr)
            | Self::SwapChainCreation(hr) => hr,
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
            Self::FactoryUnavailable(hr) => {
                write!(f, "dxgi factory unavailable (hresult {hr:#x})")
            }
            Self::DeviceCreation(hr) => write!(f, "device creation failed (hresult {hr:#x})"),
            Self::SwapChainCreation(hr) => {
                write!(f, "swap chain creation failed (hresult {hr:#x})")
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

/// Arguments of `D3D10CreateDevice1`; `has_*` fields model whether the pointer is non-NULL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceRequest {
    pub has_device_output: bool,
    pub has_adapter: bool,
    pub driver_type: u32,
    pub has_swrast: bool,
    pub flags: u32,
    pub feature_level: u32,
}

/// Environment the DLL calls into. Each method returns the HRESULT of the failed call.
pub trait DeviceHost {
    type Device;
    type SwapChain;

    /// Gets the DXGI factory: `GetParent` of the provided adapter, or `CreateDXGIFactory`.
    fn acquire_factory(&mut self, has_adapter: bool) -> Result<(), i32>;

    /// Resolves `adapter` to a DXGI adapter and calls `D3D10CoreCreateDevice`.
    fn create_device(
        &mut self,
        adapter: AdapterSource,
        flags: u32,
        feature_level: u32,
    ) -> Result<Self::Device, i32>;

    /// Queries `IDXGIDevice`, gets its adapter and factory, then calls `CreateSwapChain`.
    /// The intermediate queries share this error path, so any of them failing is an `Err` here.
    fn create_swap_chain(&mut self, device: &Self::Device) -> Result<Self::SwapChain, i32>;
}

/// `D3D10CreateDevice1`: checks run in Wine's order, and the factory is acquired before the
/// driver type is dispatched.
pub fn create_device<H: DeviceHost>(
    host: &mut H,
    request: DeviceRequest,
) -> Result<H::Device, CreateDeviceError> {
    validate_device_args(request.has_device_output, request.feature_level)?;
    host.acquire_factory(request.has_adapter)
        .map_err(CreateDeviceError::FactoryUnavailable)?;
    let adapter =
        select_adapter_source(request.has_adapter, request.driver_type, request.has_swrast)?;
    host.create_device(adapter, request.flags, request.feature_level)
        .map_err(CreateDeviceError::DeviceCreation)
}

/// `D3D10CreateDeviceAndSwapChain1`. A failure after the device exists drops the device, which
/// matches Wine releasing it on the cleanup path.
pub fn create_device_and_swap_chain<H: DeviceHost>(
    host: &mut H,
    request: DeviceRequest,
    swap_chain_requested: bool,
) -> Result<(H::Device, Option<H::SwapChain>), CreateDeviceError> {
    let device = create_device(host, request)?;
    if !swap_chain_requested {
        return Ok((device, None));
    }
    let swap_chain = host
        .create_swap_chain(&device)
        .map_err(CreateDeviceError::SwapChainCreation)?;
    Ok((device, Some(swap_chain)))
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
