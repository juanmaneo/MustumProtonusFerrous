use std::cell::Cell;
use std::rc::Rc;

use mpf_d3d10_1::{
    create_device, create_device_and_swap_chain, AdapterSource, CreateDeviceError, DeviceHost,
    DeviceRequest, E_FAIL, E_INVALIDARG,
};

const DXGI_ERROR_INVALID_CALL: i32 = 0x887a_0001_u32 as i32;
const D3D10_CREATE_DEVICE_DEBUG: u32 = 0x2;
const D3D10_FEATURE_LEVEL_10_1: u32 = 0xa100;

#[derive(Debug, PartialEq, Eq)]
enum Call {
    Factory {
        has_adapter: bool,
    },
    CreateDevice {
        adapter: AdapterSource,
        flags: u32,
        feature_level: u32,
    },
    SwapChain,
}

#[derive(Debug)]
struct Device {
    drops: Rc<Cell<u32>>,
}

impl Drop for Device {
    fn drop(&mut self) {
        self.drops.set(self.drops.get() + 1);
    }
}

#[derive(Debug)]
struct SwapChain;

#[derive(Default)]
struct Host {
    calls: Vec<Call>,
    factory_failure: Option<i32>,
    device_failure: Option<i32>,
    swap_chain_failure: Option<i32>,
    drops: Rc<Cell<u32>>,
}

impl DeviceHost for Host {
    type Device = Device;
    type SwapChain = SwapChain;

    fn acquire_factory(&mut self, has_adapter: bool) -> Result<(), i32> {
        self.calls.push(Call::Factory { has_adapter });
        self.factory_failure.map_or(Ok(()), Err)
    }

    fn create_device(
        &mut self,
        adapter: AdapterSource,
        flags: u32,
        feature_level: u32,
    ) -> Result<Device, i32> {
        self.calls.push(Call::CreateDevice {
            adapter,
            flags,
            feature_level,
        });
        match self.device_failure {
            Some(hr) => Err(hr),
            None => Ok(Device {
                drops: Rc::clone(&self.drops),
            }),
        }
    }

    fn create_swap_chain(&mut self, _device: &Device) -> Result<SwapChain, i32> {
        self.calls.push(Call::SwapChain);
        match self.swap_chain_failure {
            Some(hr) => Err(hr),
            None => Ok(SwapChain),
        }
    }
}

fn hardware() -> DeviceRequest {
    DeviceRequest {
        has_device_output: true,
        has_adapter: false,
        driver_type: 0,
        has_swrast: false,
        flags: 0,
        feature_level: D3D10_FEATURE_LEVEL_10_1,
    }
}

#[test]
fn create_device_acquires_factory_then_creates_on_enumerated_adapter() {
    let mut host = Host::default();
    let device = create_device(&mut host, hardware()).expect("hardware device");
    drop(device);
    assert_eq!(
        host.calls,
        [
            Call::Factory { has_adapter: false },
            Call::CreateDevice {
                adapter: AdapterSource::EnumeratedHardware,
                flags: 0,
                feature_level: D3D10_FEATURE_LEVEL_10_1,
            },
        ]
    );
}

#[test]
fn create_device_forwards_flags_and_feature_level_unchanged() {
    let mut host = Host::default();
    let request = DeviceRequest {
        flags: D3D10_CREATE_DEVICE_DEBUG,
        feature_level: 0x1234,
        ..hardware()
    };
    create_device(&mut host, request).expect("device");
    assert_eq!(
        host.calls.last(),
        Some(&Call::CreateDevice {
            adapter: AdapterSource::EnumeratedHardware,
            flags: D3D10_CREATE_DEVICE_DEBUG,
            feature_level: 0x1234,
        })
    );
}

#[test]
fn provided_adapter_acquires_factory_from_adapter_and_ignores_driver() {
    let mut host = Host::default();
    let request = DeviceRequest {
        has_adapter: true,
        driver_type: 0xdead,
        ..hardware()
    };
    create_device(&mut host, request).expect("device on provided adapter");
    assert_eq!(
        host.calls,
        [
            Call::Factory { has_adapter: true },
            Call::CreateDevice {
                adapter: AdapterSource::Provided,
                flags: 0,
                feature_level: D3D10_FEATURE_LEVEL_10_1,
            },
        ]
    );
}

#[test]
fn null_device_output_fails_before_any_host_call() {
    let mut host = Host::default();
    let request = DeviceRequest {
        has_device_output: false,
        feature_level: 0,
        ..hardware()
    };
    let err = create_device(&mut host, request).expect_err("null output");
    assert_eq!(err, CreateDeviceError::NullDeviceOutput);
    assert!(host.calls.is_empty());
}

#[test]
fn zero_feature_level_fails_before_any_host_call() {
    let mut host = Host::default();
    let request = DeviceRequest {
        feature_level: 0,
        ..hardware()
    };
    let err = create_device(&mut host, request).expect_err("zero feature level");
    assert_eq!(err, CreateDeviceError::ZeroFeatureLevel);
    assert!(host.calls.is_empty());
}

#[test]
fn factory_failure_is_returned_before_driver_dispatch() {
    let mut host = Host {
        factory_failure: Some(E_INVALIDARG),
        ..Host::default()
    };
    let request = DeviceRequest {
        driver_type: 4,
        ..hardware()
    };
    let err = create_device(&mut host, request).expect_err("factory failure");
    assert_eq!(err, CreateDeviceError::FactoryUnavailable(E_INVALIDARG));
    assert_eq!(err.hresult(), E_INVALIDARG);
    assert_eq!(host.calls, [Call::Factory { has_adapter: false }]);
}

#[test]
fn unhandled_driver_fails_after_factory_without_creating_device() {
    let mut host = Host::default();
    let request = DeviceRequest {
        driver_type: 4,
        ..hardware()
    };
    let err = create_device(&mut host, request).expect_err("driver 4 is not a D3D10 type");
    assert_eq!(err, CreateDeviceError::UnhandledDriverType(4));
    assert_eq!(err.hresult(), E_FAIL);
    assert_eq!(host.calls, [Call::Factory { has_adapter: false }]);
}

#[test]
fn software_without_swrast_fails_after_factory_without_creating_device() {
    let mut host = Host::default();
    let request = DeviceRequest {
        driver_type: 3,
        has_swrast: false,
        ..hardware()
    };
    let err = create_device(&mut host, request).expect_err("no swrast");
    assert_eq!(err, CreateDeviceError::MissingSoftwareRasterizer);
    assert_eq!(host.calls, [Call::Factory { has_adapter: false }]);
}

#[test]
fn reference_driver_uses_reference_rasterizer_adapter() {
    let mut host = Host::default();
    let request = DeviceRequest {
        driver_type: 1,
        ..hardware()
    };
    create_device(&mut host, request).expect("reference device");
    assert_eq!(
        host.calls.last(),
        Some(&Call::CreateDevice {
            adapter: AdapterSource::ReferenceRasterizer,
            flags: 0,
            feature_level: D3D10_FEATURE_LEVEL_10_1,
        })
    );
}

#[test]
fn device_creation_failure_is_returned_without_swap_chain_step() {
    let mut host = Host {
        device_failure: Some(DXGI_ERROR_INVALID_CALL),
        ..Host::default()
    };
    let err = create_device_and_swap_chain(&mut host, hardware(), true)
        .map(|_| ())
        .expect_err("device failure");
    assert_eq!(
        err,
        CreateDeviceError::DeviceCreation(DXGI_ERROR_INVALID_CALL)
    );
    assert_eq!(err.hresult(), DXGI_ERROR_INVALID_CALL);
    assert!(!host.calls.contains(&Call::SwapChain));
}

#[test]
fn swap_chain_not_requested_returns_device_only() {
    let mut host = Host::default();
    let (device, swap_chain) =
        create_device_and_swap_chain(&mut host, hardware(), false).expect("device only");
    assert!(swap_chain.is_none());
    assert_eq!(host.drops.get(), 0);
    drop(device);
    assert_eq!(host.drops.get(), 1);
    assert!(!host.calls.contains(&Call::SwapChain));
}

#[test]
fn swap_chain_is_created_after_device_and_returned_with_it() {
    let mut host = Host::default();
    let (device, swap_chain) =
        create_device_and_swap_chain(&mut host, hardware(), true).expect("device and swap chain");
    assert!(swap_chain.is_some());
    assert_eq!(host.drops.get(), 0);
    drop(device);
    assert_eq!(
        host.calls,
        [
            Call::Factory { has_adapter: false },
            Call::CreateDevice {
                adapter: AdapterSource::EnumeratedHardware,
                flags: 0,
                feature_level: D3D10_FEATURE_LEVEL_10_1,
            },
            Call::SwapChain,
        ]
    );
}

#[test]
fn swap_chain_failure_releases_device_and_returns_its_hresult() {
    let mut host = Host {
        swap_chain_failure: Some(E_INVALIDARG),
        ..Host::default()
    };
    let err = create_device_and_swap_chain(&mut host, hardware(), true)
        .map(|_| ())
        .expect_err("swap chain failure");
    assert_eq!(err, CreateDeviceError::SwapChainCreation(E_INVALIDARG));
    assert_eq!(err.hresult(), E_INVALIDARG);
    assert_eq!(host.drops.get(), 1);
}

#[test]
fn swap_chain_is_not_attempted_without_device_output() {
    let mut host = Host::default();
    let request = DeviceRequest {
        has_device_output: false,
        ..hardware()
    };
    let err = create_device_and_swap_chain(&mut host, request, true)
        .map(|_| ())
        .expect_err("null output");
    assert_eq!(err, CreateDeviceError::NullDeviceOutput);
    assert!(host.calls.is_empty());
}

#[test]
fn error_hresults_match_wine_mapping() {
    assert_eq!(CreateDeviceError::NullDeviceOutput.hresult(), E_INVALIDARG);
    assert_eq!(CreateDeviceError::ZeroFeatureLevel.hresult(), E_INVALIDARG);
    assert_eq!(
        CreateDeviceError::MissingSoftwareRasterizer.hresult(),
        E_FAIL
    );
    assert_eq!(CreateDeviceError::UnhandledDriverType(9).hresult(), E_FAIL);
    assert_eq!(
        CreateDeviceError::FactoryUnavailable(DXGI_ERROR_INVALID_CALL).hresult(),
        DXGI_ERROR_INVALID_CALL
    );
    assert_eq!(
        CreateDeviceError::DeviceCreation(DXGI_ERROR_INVALID_CALL).hresult(),
        DXGI_ERROR_INVALID_CALL
    );
    assert_eq!(
        CreateDeviceError::SwapChainCreation(E_INVALIDARG).hresult(),
        E_INVALIDARG
    );
}

#[test]
fn host_error_messages_include_hresult() {
    assert_eq!(
        CreateDeviceError::FactoryUnavailable(E_INVALIDARG).to_string(),
        "dxgi factory unavailable (hresult 0x80070057)"
    );
    assert_eq!(
        CreateDeviceError::DeviceCreation(DXGI_ERROR_INVALID_CALL).to_string(),
        "device creation failed (hresult 0x887a0001)"
    );
    assert_eq!(
        CreateDeviceError::SwapChainCreation(E_INVALIDARG).to_string(),
        "swap chain creation failed (hresult 0x80070057)"
    );
}

// Conformance cases seeded from Wine dlls/d3d10_1/tests/d3d10_1.c. Each case is a
// headless equivalent of the cited Wine check; the host stands in for DXGI/D3D10.

// Wine test_create_device: "D3D10CreateDevice1(NULL, HARDWARE, ..., NULL)" -> E_INVALIDARG (l.128-130).
#[test]
fn wine_test_create_device_null_output_is_invalid_argument() {
    let mut host = Host::default();
    let request = DeviceRequest {
        has_device_output: false,
        ..hardware()
    };
    let err = create_device(&mut host, request).expect_err("null device output");
    assert_eq!(err.hresult(), E_INVALIDARG);
    assert!(host.calls.is_empty());
}

// Wine test_create_device: driver type 0xffffffff with a device pointer (l.132-136). The Wine test
// marks E_INVALIDARG as todo_wine; the Wine implementation (d3d10_1_main.c default case) returns
// E_FAIL after creating the DXGI factory, and the device output stays NULL.
#[test]
fn wine_test_create_device_unknown_driver_is_e_fail_after_factory() {
    let mut host = Host::default();
    let request = DeviceRequest {
        driver_type: 0xffff_ffff,
        ..hardware()
    };
    let err = create_device(&mut host, request).expect_err("unknown driver");
    assert_eq!(err.hresult(), E_FAIL);
    assert_eq!(host.calls, [Call::Factory { has_adapter: false }]);
}

// Wine test_create_device: feature level 0 -> E_INVALIDARG (l.138-142).
#[test]
fn wine_test_create_device_zero_feature_level_is_invalid_argument() {
    let mut host = Host::default();
    let request = DeviceRequest {
        feature_level: 0,
        ..hardware()
    };
    let err = create_device(&mut host, request).expect_err("zero feature level");
    assert_eq!(err.hresult(), E_INVALIDARG);
    assert!(host.calls.is_empty());
}

// Wine test_create_device: CreateDeviceAndSwapChain1 with no output pointers (l.220-222) and
// with a desc but no device (l.224-226): E_INVALIDARG and no device is made.
#[test]
fn wine_test_create_device_and_swap_chain_null_device_is_invalid_argument() {
    let mut host = Host::default();
    let no_device = DeviceRequest {
        has_device_output: false,
        ..hardware()
    };
    let err = create_device_and_swap_chain(&mut host, no_device, false)
        .map(|_| ())
        .expect_err("null device");
    assert_eq!(err.hresult(), E_INVALIDARG);
    let err = create_device_and_swap_chain(&mut host, no_device, true)
        .map(|_| ())
        .expect_err("null device with swap chain");
    assert_eq!(err.hresult(), E_INVALIDARG);
    assert!(host.calls.is_empty());
}

// Wine test_create_device: device pointer set, swapchain NULL (l.214-218), and OutputWindow NULL
// with no swapchain requested (l.242-247): S_OK with the device returned and no swap chain.
#[test]
fn wine_test_create_device_and_swap_chain_without_swap_chain_output_succeeds() {
    let mut host = Host::default();
    let (device, swap_chain) =
        create_device_and_swap_chain(&mut host, hardware(), false).expect("S_OK");
    assert!(swap_chain.is_none());
    drop(device);
    assert_eq!(host.drops.get(), 1);
}

// Wine test_create_device: swapchain requested with feature level 0 (l.230-234) and with a NULL
// device pointer (l.236-240): E_INVALIDARG, no swapchain, no device.
#[test]
fn wine_test_create_device_and_swap_chain_rejects_before_creating_anything() {
    let mut host = Host::default();
    let zero_level = DeviceRequest {
        feature_level: 0,
        ..hardware()
    };
    let err = create_device_and_swap_chain(&mut host, zero_level, true)
        .map(|_| ())
        .expect_err("zero level");
    assert_eq!(err.hresult(), E_INVALIDARG);
    let no_device = DeviceRequest {
        has_device_output: false,
        ..hardware()
    };
    let err = create_device_and_swap_chain(&mut host, no_device, true)
        .map(|_| ())
        .expect_err("null device");
    assert_eq!(err.hresult(), E_INVALIDARG);
    assert!(host.calls.is_empty());
}

// Wine test_create_device: swapchain requested with a NULL OutputWindow (l.249-256) gives
// DXGI_ERROR_INVALID_CALL from DXGI, and the device is released; the BC5 format case (l.258-266)
// gives E_INVALIDARG the same way. The DLL only propagates the factory's hresult.
#[test]
fn wine_test_create_device_and_swap_chain_failure_releases_device() {
    for hr in [DXGI_ERROR_INVALID_CALL, E_INVALIDARG] {
        let mut host = Host {
            swap_chain_failure: Some(hr),
            ..Host::default()
        };
        let err = create_device_and_swap_chain(&mut host, hardware(), true)
            .map(|_| ())
            .expect_err("swap chain creation fails");
        assert_eq!(err.hresult(), hr);
        assert_eq!(host.drops.get(), 1);
    }
}

// Wine test_create_device: successful swapchain creation (l.162-166).
#[test]
fn wine_test_create_device_and_swap_chain_success_returns_both() {
    let mut host = Host::default();
    let (device, swap_chain) =
        create_device_and_swap_chain(&mut host, hardware(), true).expect("S_OK");
    assert!(swap_chain.is_some());
    drop(device);
    assert_eq!(host.drops.get(), 1);
}
