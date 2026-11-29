//! Partial port of Wine's `dlls/dmband/dmband_main.c` and `dmband.idl`.
//!
//! Models class-factory selection in `DllGetClassObject`, the `winecrt0`
//! unload result, and the registration-server success path. The band and band
//! track COM object implementations remain in Wine's shared `dmusic` sources
//! and are not implemented by this crate yet.

/// HRESULT returned by COM entry points.
pub type Hresult = i32;

pub const S_OK: Hresult = 0;
pub const S_FALSE: Hresult = 1;
pub const E_NOINTERFACE: Hresult = 0x8000_4002u32 as i32;
pub const CLASS_E_CLASSNOTAVAILABLE: Hresult = 0x8004_0111u32 as i32;

/// A Windows `GUID`.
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
pub const CLSID_DIRECT_MUSIC_BAND: Guid = Guid {
    data1: 0x79ba_9e00,
    data2: 0xb6ee,
    data3: 0x11d1,
    data4: [0x86, 0xbe, 0, 0xc0, 0x4f, 0xbf, 0x8f, 0xef],
};
pub const CLSID_DIRECT_MUSIC_BAND_TRACK: Guid = Guid {
    data1: 0xd2ac_2894,
    data2: 0xb39b,
    data3: 0x11d1,
    data4: [0x87, 0x04, 0, 0x60, 0x08, 0x93, 0xb1, 0xbd],
};

/// Factory selected by `DllGetClassObject`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Factory {
    Band,
    BandTrack,
}

/// Models the two class-factory lookups and `IClassFactory_QueryInterface`.
/// Unknown CLSIDs return `CLASS_E_CLASSNOTAVAILABLE`; a matching class with
/// an unsupported IID returns `E_NOINTERFACE`.
pub fn dll_get_class_object(clsid: &Guid, iid: &Guid) -> Result<Factory, Hresult> {
    let factory = if *clsid == CLSID_DIRECT_MUSIC_BAND {
        Factory::Band
    } else if *clsid == CLSID_DIRECT_MUSIC_BAND_TRACK {
        Factory::BandTrack
    } else {
        return Err(CLASS_E_CLASSNOTAVAILABLE);
    };

    if *iid == IID_IUNKNOWN || *iid == IID_ICLASSFACTORY {
        Ok(factory)
    } else {
        Err(E_NOINTERFACE)
    }
}

/// `DllCanUnloadNow` from winecrt0 always returns `S_FALSE`.
pub fn dll_can_unload_now() -> Hresult {
    S_FALSE
}

/// Success result for the `WINE_REGISTRY` resources generated from `dmband.idl`.
pub fn dll_register_server() -> Hresult {
    S_OK
}

/// Success result for unregistering the `WINE_REGISTRY` resources generated from `dmband.idl`.
pub fn dll_unregister_server() -> Hresult {
    S_OK
}

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
