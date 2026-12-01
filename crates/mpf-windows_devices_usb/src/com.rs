//! COM values used by the port: `HRESULT`s, GUIDs and the interface tag that stands in for `*out`.

/// `HRESULT`, as a signed 32-bit value so that `FAILED` is a sign test.
pub type Hresult = i32;

pub const S_OK: Hresult = 0;
pub const S_FALSE: Hresult = 1;
pub const E_NOTIMPL: Hresult = 0x8000_4001_u32 as i32;
pub const E_NOINTERFACE: Hresult = 0x8000_4002_u32 as i32;
pub const E_INVALIDARG: Hresult = 0x8007_0057_u32 as i32;
pub const CLASS_E_CLASSNOTAVAILABLE: Hresult = 0x8004_0111_u32 as i32;

/// `GUID`. Compared by value, as `IsEqualGUID` does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// `IID_IUnknown` (`include/unknwn.idl`).
pub const IID_IUNKNOWN: Guid = Guid {
    data1: 0x0000_0000,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// `IID_IInspectable` (`include/inspectable.idl`).
pub const IID_IINSPECTABLE: Guid = Guid {
    data1: 0xAF86_E2E0,
    data2: 0xB12D,
    data3: 0x4C6A,
    data4: [0x9C, 0x5A, 0xD7, 0xAA, 0x65, 0x10, 0x1E, 0x90],
};

/// `IID_IAgileObject` (`include/objidl.idl`).
pub const IID_IAGILEOBJECT: Guid = Guid {
    data1: 0x94EA_2B94,
    data2: 0xE9CC,
    data3: 0x49E0,
    data4: [0xC0, 0xFF, 0xEE, 0x64, 0xCA, 0x8F, 0x5B, 0x90],
};

/// `IID_IActivationFactory` (`include/activation.idl`).
pub const IID_IACTIVATIONFACTORY: Guid = Guid {
    data1: 0x0000_0035,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// `IID_IUsbDeviceStatics`: `uuid(066b85a2-09b7-4446-8502-6fe6dcaa7309)` in
/// `include/windows.devices.usb.idl`.
pub const IID_IUSBDEVICESTATICS: Guid = Guid {
    data1: 0x066B_85A2,
    data2: 0x09B7,
    data3: 0x4446,
    data4: [0x85, 0x02, 0x6F, 0xE6, 0xDC, 0xAA, 0x73, 0x09],
};

/// The interface a successful `QueryInterface` hands out, in place of `*out`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interface {
    /// `&impl->IActivationFactory_iface`.
    ActivationFactory,
    /// `&impl->IUsbDeviceStatics_iface`.
    UsbDeviceStatics,
}
