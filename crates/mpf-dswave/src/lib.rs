//! Partial port of Wine's `dlls/dswave/dswave_main.c` and `dswave.idl`.
//!
//! Models `DllGetClassObject` factory selection and the winecrt0 unload and
//! registration results. The `wave_create` object implementation is part of
//! Wine's shared `dmusic` sources and is not ported here yet.

pub type Hresult = i32;
pub const S_OK: Hresult = 0;
pub const S_FALSE: Hresult = 1;
pub const E_NOINTERFACE: Hresult = 0x8000_4002u32 as i32;
pub const CLASS_E_CLASSNOTAVAILABLE: Hresult = 0x8004_0111u32 as i32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

pub const IID_IUNKNOWN: Guid = Guid {
    data1: 0,
    data2: 0,
    data3: 0,
    data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
};
pub const IID_ICLASSFACTORY: Guid = Guid {
    data1: 1,
    data2: 0,
    data3: 0,
    data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
};
pub const CLSID_DIRECT_SOUND_WAVE: Guid = Guid {
    data1: 0x8a66_7154,
    data2: 0xf9cb,
    data3: 0x11d2,
    data4: [0xad, 0x8a, 0, 0x60, 0xb0, 0x57, 0x5a, 0xbc],
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Factory {
    DirectSoundWave,
}

/// `DllGetClassObject` exposes the static wave factory only for its CLSID and
/// `IID_IClassFactory`; the factory's QueryInterface also accepts `IUnknown`.
pub fn dll_get_class_object(clsid: &Guid, iid: &Guid) -> Result<Factory, Hresult> {
    if *clsid != CLSID_DIRECT_SOUND_WAVE || *iid != IID_ICLASSFACTORY {
        return Err(CLASS_E_CLASSNOTAVAILABLE);
    }
    Ok(Factory::DirectSoundWave)
}

pub fn factory_query_interface(iid: &Guid) -> Hresult {
    if *iid == IID_IUNKNOWN || *iid == IID_ICLASSFACTORY {
        S_OK
    } else {
        E_NOINTERFACE
    }
}

pub fn dll_can_unload_now() -> Hresult {
    S_FALSE
}

/// Success result for the self-registration resource generated from `dswave.idl`.
pub fn dll_register_server() -> Hresult {
    S_OK
}

pub fn dll_unregister_server() -> Hresult {
    S_OK
}

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
