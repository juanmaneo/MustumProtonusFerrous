//! The `GUID` values that Wine's `dlls/activeds` compares: the coclass ids from `include/iads.idl`,
//! the interface ids from `iads.idl`, `unknwn.idl` and `oaidl.idl`.

/// A 128-bit identifier, laid out as the COM `GUID` struct.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }
}

/// `CLSID_Pathname`.
pub const CLSID_PATHNAME: Guid = Guid::new(
    0x080d_0d78,
    0xf421,
    0x11d0,
    [0xa3, 0x6e, 0x00, 0xc0, 0x4f, 0xb9, 0x50, 0xdc],
);

/// `CLSID_DNWithString`, which has no class object in Wine's `DllGetClassObject`.
pub const CLSID_DN_WITH_STRING: Guid = Guid::new(
    0x3348_57cc,
    0xf934,
    0x11d2,
    [0xba, 0x96, 0x00, 0xc0, 0x4f, 0xb6, 0xd0, 0xd1],
);

/// `CLSID_DNWithBinary`.
pub const CLSID_DN_WITH_BINARY: Guid = Guid::new(
    0x7e99_c0a3,
    0xf935,
    0x11d2,
    [0xba, 0x96, 0x00, 0xc0, 0x4f, 0xb6, 0xd0, 0xd1],
);

/// `IADsPathname`.
pub const IID_IADS_PATHNAME: Guid = Guid::new(
    0xd592_aed4,
    0xf420,
    0x11d0,
    [0xa3, 0x6e, 0x00, 0xc0, 0x4f, 0xb9, 0x50, 0xdc],
);

/// `IADsDNWithBinary`.
pub const IID_IADS_DN_WITH_BINARY: Guid = Guid::new(
    0x7e99_c0a2,
    0xf935,
    0x11d2,
    [0xba, 0x96, 0x00, 0xc0, 0x4f, 0xb6, 0xd0, 0xd1],
);

/// `IUnknown`.
pub const IID_IUNKNOWN: Guid = Guid::new(0, 0, 0, [0xc0, 0, 0, 0, 0, 0, 0, 0x46]);

/// `IDispatch`.
pub const IID_IDISPATCH: Guid = Guid::new(0x0002_0400, 0, 0, [0xc0, 0, 0, 0, 0, 0, 0, 0x46]);

/// `IClassFactory`.
pub const IID_ICLASS_FACTORY: Guid = Guid::new(1, 0, 0, [0xc0, 0, 0, 0, 0, 0, 0, 0x46]);
