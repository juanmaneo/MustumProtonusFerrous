//! GUIDs and coclass metadata from `dlls/dinput8/dinput8.idl` and `include/dinput.h`.

/// The Windows `GUID` layout used by the DirectInput 8 ABI.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// `IID_IUnknown` from `guiddef.h`.
pub const IID_IUNKNOWN: Guid = Guid {
    data1: 0,
    data2: 0,
    data3: 0,
    data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
};

/// `IID_IClassFactory` from `objbase.h`.
pub const IID_ICLASS_FACTORY: Guid = Guid {
    data1: 1,
    data2: 0,
    data3: 0,
    data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
};

/// `CLSID_DirectInput8` from `include/dinput.h` and the `DirectInput8` coclass in the IDL.
pub const CLSID_DIRECT_INPUT8: Guid = Guid {
    data1: 0x25e6_09e4,
    data2: 0xb259,
    data3: 0x11cf,
    data4: [0xbf, 0xc7, 0x44, 0x45, 0x53, 0x54, 0, 0],
};

/// `CLSID_DirectInputDevice` from the `DirectInputDevice` coclass in the IDL.
pub const CLSID_DIRECT_INPUT_DEVICE: Guid = Guid {
    data1: 0x25e6_09e5,
    data2: 0xb259,
    data3: 0x11cf,
    data4: [0xbf, 0xc7, 0x44, 0x45, 0x53, 0x54, 0, 0],
};

/// `IID_IDirectInput8A` from `include/dinput.h`.
pub const IID_IDIRECT_INPUT8_A: Guid = Guid {
    data1: 0xbf79_8030,
    data2: 0x483a,
    data3: 0x4da2,
    data4: [0xaa, 0x99, 0x5d, 0x64, 0xed, 0x36, 0x97, 0],
};

/// `IID_IDirectInput8W` from `include/dinput.h`.
pub const IID_IDIRECT_INPUT8_W: Guid = Guid {
    data1: 0xbf79_8031,
    data2: 0x483a,
    data3: 0x4da2,
    data4: [0xaa, 0x99, 0x5d, 0x64, 0xed, 0x36, 0x97, 0],
};

/// Threading model specified by a Wine IDL coclass declaration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadingModel {
    Both,
}

/// IDL coclass information. The interface is named as it appears in the IDL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Coclass {
    pub clsid: Guid,
    pub helpstring: &'static str,
    pub threading_model: ThreadingModel,
    pub interface: &'static str,
}

/// The coclasses declared by `dinput8.idl` in source order.
pub const COCLASSES: [Coclass; 2] = [
    Coclass {
        clsid: CLSID_DIRECT_INPUT8,
        helpstring: "DirectInput8 Object",
        threading_model: ThreadingModel::Both,
        interface: "IDirectInput8",
    },
    Coclass {
        clsid: CLSID_DIRECT_INPUT_DEVICE,
        helpstring: "DirectInputDevice8 Object",
        threading_model: ThreadingModel::Both,
        interface: "IDirectInputDevice8",
    },
];
