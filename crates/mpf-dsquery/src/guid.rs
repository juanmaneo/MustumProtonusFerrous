//! COM identifiers from Wine's imported `include/cmnquery.idl` and `unknwn.idl`.

/// A Windows `GUID`; field equality matches `IsEqualGUID`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    pub fn is_equal(&self, other: &Guid) -> bool {
        self == other
    }
}

/// `IID_IUnknown` from `unknwn.idl`.
pub const IID_IUNKNOWN: Guid = Guid {
    data1: 0x0000_0000,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// `IID_IClassFactory` from `unknwn.idl`.
pub const IID_ICLASSFACTORY: Guid = Guid {
    data1: 0x0000_0001,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// `IID_ICommonQuery` from Wine's imported `include/cmnquery.idl`.
pub const IID_ICOMMON_QUERY: Guid = Guid {
    data1: 0xab50_dec0,
    data2: 0x6f1d,
    data3: 0x11d0,
    data4: [0xa1, 0xc4, 0x00, 0xaa, 0x00, 0xc1, 0x6e, 0x65],
};

/// `CLSID_CommonQuery` from Wine's imported `include/cmnquery.idl`.
pub const CLSID_COMMON_QUERY: Guid = Guid {
    data1: 0x83bc_5ec0,
    data2: 0x6f2a,
    data3: 0x11d0,
    data4: [0xa1, 0xc4, 0x00, 0xaa, 0x00, 0xc1, 0x6e, 0x65],
};
