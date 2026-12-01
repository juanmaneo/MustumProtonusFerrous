//! HRESULT values, GUIDs, and interface identification without COM plumbing.

/// `HRESULT`, as a signed 32-bit value so that `FAILED` is a sign test.
pub type Hresult = i32;

pub const S_OK: Hresult = 0;
pub const S_FALSE: Hresult = 1;
pub const E_NOTIMPL: Hresult = 0x8000_4001_u32 as i32;
pub const E_NOINTERFACE: Hresult = 0x8000_4002_u32 as i32;
pub const CLASS_E_CLASSNOTAVAILABLE: Hresult = 0x8004_0111_u32 as i32;
pub const E_INVALIDARG: Hresult = 0x8007_0057_u32 as i32;

/// `HRESULT_FROM_WIN32` from `include/winerror.h`: values that are not positive as an
/// `HRESULT` pass through, others become `0x8007xxxx` with the low 16 bits kept.
#[must_use]
pub fn hresult_from_win32(code: u32) -> Hresult {
    let as_hresult = code as Hresult;
    if as_hresult > 0 {
        ((code & 0xFFFF) | 0x8007_0000) as Hresult
    } else {
        as_hresult
    }
}

/// `GUID`. Compared by value, as `IsEqualGUID` does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// `00000000-0000-0000-c000-000000000046`.
pub const IID_IUNKNOWN: Guid = Guid {
    data1: 0,
    data2: 0,
    data3: 0,
    data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
};
/// `af86e2e0-b12d-4c6a-9c5a-d7aa65101e90`.
pub const IID_IINSPECTABLE: Guid = Guid {
    data1: 0xAF86_E2E0,
    data2: 0xB12D,
    data3: 0x4C6A,
    data4: [0x9C, 0x5A, 0xD7, 0xAA, 0x65, 0x10, 0x1E, 0x90],
};
/// `94ea2b94-e9cc-49e0-c0ff-ee64ca8f5b90`.
pub const IID_IAGILEOBJECT: Guid = Guid {
    data1: 0x94EA_2B94,
    data2: 0xE9CC,
    data3: 0x49E0,
    data4: [0xC0, 0xFF, 0xEE, 0x64, 0xCA, 0x8F, 0x5B, 0x90],
};
/// `00000035-0000-0000-c000-000000000046`.
pub const IID_IACTIVATIONFACTORY: Guid = Guid {
    data1: 0x35,
    data2: 0,
    data3: 0,
    data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
};
/// `4e534bdf-2960-4878-97a4-9624deb72f2d` (`include/windows.applicationmodel.idl`).
pub const IID_IPACKAGESTATICS: Guid = Guid {
    data1: 0x4E53_4BDF,
    data2: 0x2960,
    data3: 0x4878,
    data4: [0x97, 0xA4, 0x96, 0x24, 0xDE, 0xB7, 0x2F, 0x2D],
};
/// `163c792f-bd75-413c-bf23-b1fe7b95d825` (`include/windows.applicationmodel.idl`).
pub const IID_IPACKAGE: Guid = Guid {
    data1: 0x163C_792F,
    data2: 0xBD75,
    data3: 0x413C,
    data4: [0xBF, 0x23, 0xB1, 0xFE, 0x7B, 0x95, 0xD8, 0x25],
};
/// `2c3893cc-f81a-4e7a-b857-76a80887e185` (`include/windows.applicationmodel.idl`).
pub const IID_IDESIGNMODESTATICS: Guid = Guid {
    data1: 0x2C38_93CC,
    data2: 0xF81A,
    data3: 0x4E7A,
    data4: [0xB8, 0x57, 0x76, 0xA8, 0x08, 0x87, 0xE1, 0x85],
};
/// `80cf8137-b064-4858-bec8-3eba22357535` (`include/windows.applicationmodel.idl`).
pub const IID_IDESIGNMODESTATICS2: Guid = Guid {
    data1: 0x80CF_8137,
    data2: 0xB064,
    data3: 0x4858,
    data4: [0xBE, 0xC8, 0x3E, 0xBA, 0x22, 0x35, 0x75, 0x35],
};
/// `72d1cb78-b3ef-4f75-a80b-6fd9dae2944b` (`include/windows.storage.idl`).
pub const IID_ISTORAGEFOLDER: Guid = Guid {
    data1: 0x72D1_CB78,
    data2: 0xB3EF,
    data3: 0x4F75,
    data4: [0xA8, 0x0B, 0x6F, 0xD9, 0xDA, 0xE2, 0x94, 0x4B],
};
/// `4207a996-ca2f-42f7-bde8-8b10457a7f30` (`include/windows.storage.idl`).
pub const IID_ISTORAGEITEM: Guid = Guid {
    data1: 0x4207_A996,
    data2: 0xCA2F,
    data3: 0x42F7,
    data4: [0xBD, 0xE8, 0x8B, 0x10, 0x45, 0x7A, 0x7F, 0x30],
};

/// The interface a successful `QueryInterface` hands out, in place of `*out`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interface {
    ActivationFactory,
    PackageStatics,
    DesignModeStatics,
    DesignModeStatics2,
    Package,
    StorageFolder,
    StorageItem,
}

/// `IUnknown`, `IInspectable`, `IAgileObject` or `IActivationFactory`: the IIDs both
/// activation factories answer with their `IActivationFactory` interface.
pub(crate) fn is_factory_iid(iid: &Guid) -> bool {
    *iid == IID_IUNKNOWN
        || *iid == IID_IINSPECTABLE
        || *iid == IID_IAGILEOBJECT
        || *iid == IID_IACTIVATIONFACTORY
}
