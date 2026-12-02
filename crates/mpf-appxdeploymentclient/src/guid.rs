//! The GUIDs that `package.c` compares in `QueryInterface`, from the `uuid` attributes of Wine's IDL files.

/// A GUID in the field layout of `guiddef.h`. Two GUIDs are equal only when every field is equal,
/// as `IsEqualGUID` compares them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// `IID_IUnknown` from `include/unknwn.idl`.
pub const IID_IUNKNOWN: Guid = Guid {
    data1: 0x0000_0000,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// `IID_IInspectable` from `include/inspectable.idl`.
pub const IID_IINSPECTABLE: Guid = Guid {
    data1: 0xaf86_e2e0,
    data2: 0xb12d,
    data3: 0x4c6a,
    data4: [0x9c, 0x5a, 0xd7, 0xaa, 0x65, 0x10, 0x1e, 0x90],
};

/// `IID_IAgileObject` from `include/objidlbase.idl`.
pub const IID_IAGILE_OBJECT: Guid = Guid {
    data1: 0x94ea_2b94,
    data2: 0xe9cc,
    data3: 0x49e0,
    data4: [0xc0, 0xff, 0xee, 0x64, 0xca, 0x8f, 0x5b, 0x90],
};

/// `IID_IActivationFactory` from `include/activation.idl`.
pub const IID_IACTIVATION_FACTORY: Guid = Guid {
    data1: 0x0000_0035,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// `IID_IPackageManager` from `include/windows.management.deployment.idl`.
pub const IID_IPACKAGE_MANAGER: Guid = Guid {
    data1: 0x9a7d_4b65,
    data2: 0x5e8f,
    data3: 0x4fc7,
    data4: [0xa2, 0xe5, 0x7f, 0x69, 0x25, 0xcb, 0x8b, 0x53],
};

/// `IID_IPackageManager2` from `include/windows.management.deployment.idl`.
pub const IID_IPACKAGE_MANAGER2: Guid = Guid {
    data1: 0xf7aa_d08d,
    data2: 0x0840,
    data3: 0x46f2,
    data4: [0xb5, 0xd8, 0xca, 0xd4, 0x76, 0x93, 0xa0, 0x95],
};
