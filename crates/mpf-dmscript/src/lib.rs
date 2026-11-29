//! Partial port of Wine's `dlls/dmscript/dmscript_main.c` and `dmscript.idl`.
//!
//! Models the class IDs and `DllGetClassObject` factory selection, plus the
//! `winecrt0` unload and registration results. `script.c`, `scripttrack.c`,
//! and the unimplemented script classes remain to be ported.

pub type Hresult = i32;
pub const S_OK: Hresult = 0;
pub const S_FALSE: Hresult = 1;
pub const CLASS_E_CLASSNOTAVAILABLE: Hresult = 0x8004_0111u32 as i32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

pub const IID_ICLASSFACTORY: Guid = Guid {
    data1: 1,
    data2: 0,
    data3: 0,
    data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
};
pub const CLSID_SCRIPT_AUTO_IMP_SEGMENT: Guid = Guid {
    data1: 0x4062_c116,
    data2: 0x0270,
    data3: 0x11d3,
    data4: [0x8b, 0xcb, 0, 0x60, 0x08, 0x93, 0xb1, 0xb6],
};
pub const CLSID_SCRIPT_TRACK: Guid = Guid {
    data1: 0x4108_fa85,
    data2: 0x3586,
    data3: 0x11d3,
    data4: [0x8b, 0xd7, 0, 0x60, 0x08, 0x93, 0xb1, 0xb6],
};
pub const CLSID_SCRIPT: Guid = Guid {
    data1: 0x810b_5013,
    data2: 0xe88d,
    data3: 0x11d2,
    data4: [0x8b, 0xc1, 0, 0x60, 0x08, 0x93, 0xb1, 0xb6],
};
pub const CLSID_SCRIPT_AUTO_IMP_PERFORMANCE: Guid = Guid {
    data1: 0xa861_c6e2,
    data2: 0xfcfc,
    data3: 0x11d2,
    data4: [0x8b, 0xc9, 0, 0x60, 0x08, 0x93, 0xb1, 0xb6],
};
pub const CLSID_SCRIPT_SOURCE_CODE_LOADER: Guid = Guid {
    data1: 0xc70e_b77f,
    data2: 0xefd4,
    data3: 0x4678,
    data4: [0xa2, 0x7b, 0xbf, 0x16, 0x48, 0xf3, 0x0d, 0x04],
};
pub const CLSID_SCRIPT_AUTO_IMP_SEGMENT_STATE: Guid = Guid {
    data1: 0xebf2_320a,
    data2: 0x2502,
    data3: 0x11d3,
    data4: [0x8b, 0xd1, 0, 0x60, 0x08, 0x93, 0xb1, 0xb6],
};
pub const CLSID_SCRIPT_AUTO_IMP_AUDIO_PATH_CONFIG: Guid = Guid {
    data1: 0x1ceb_de3e,
    data2: 0x6b91,
    data3: 0x484a,
    data4: [0xaf, 0x48, 0x5e, 0x4f, 0x4e, 0xd6, 0xb1, 0xe1],
};
pub const CLSID_SCRIPT_AUTO_IMP_AUDIO_PATH: Guid = Guid {
    data1: 0x2c5f_9b72,
    data2: 0x7148,
    data3: 0x4d97,
    data4: [0xbf, 0xc9, 0x68, 0xa0, 0xe0, 0x76, 0xbe, 0xbd],
};
pub const CLSID_SCRIPT_AUTO_IMP_SONG: Guid = Guid {
    data1: 0xa16f_1761,
    data2: 0xb6d8,
    data3: 0x42eb,
    data4: [0x8d, 0x57, 0x4a, 0x44, 0xfe, 0xdd, 0x3b, 0xd2],
};
pub const CLSID_AUDIO_VB_SCRIPT: Guid = Guid {
    data1: 0x4ee1_7959,
    data2: 0x931e,
    data3: 0x49e4,
    data4: [0xa2, 0xc6, 0x97, 0x7e, 0xcf, 0x36, 0x28, 0xf3],
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Factory {
    Unimplemented,
    ScriptTrack,
    Script,
}

/// `DllGetClassObject` only accepts `IID_IClassFactory`; a known class with a
/// different IID falls through to `CLASS_E_CLASSNOTAVAILABLE` in Wine's body.
pub fn dll_get_class_object(clsid: &Guid, iid: &Guid) -> Result<Factory, Hresult> {
    if *iid != IID_ICLASSFACTORY {
        return Err(CLASS_E_CLASSNOTAVAILABLE);
    }
    let factory = if *clsid == CLSID_SCRIPT_AUTO_IMP_SEGMENT {
        Factory::Unimplemented
    } else if *clsid == CLSID_SCRIPT_TRACK {
        Factory::ScriptTrack
    } else if *clsid == CLSID_SCRIPT {
        Factory::Script
    } else if *clsid == CLSID_SCRIPT_AUTO_IMP_PERFORMANCE {
        Factory::Unimplemented
    } else if *clsid == CLSID_SCRIPT_SOURCE_CODE_LOADER {
        Factory::Unimplemented
    } else if *clsid == CLSID_SCRIPT_AUTO_IMP_SEGMENT_STATE {
        Factory::Unimplemented
    } else if *clsid == CLSID_SCRIPT_AUTO_IMP_AUDIO_PATH_CONFIG {
        Factory::Unimplemented
    } else if *clsid == CLSID_SCRIPT_AUTO_IMP_AUDIO_PATH {
        Factory::Unimplemented
    } else if *clsid == CLSID_SCRIPT_AUTO_IMP_SONG {
        Factory::Unimplemented
    } else if *clsid == CLSID_AUDIO_VB_SCRIPT {
        Factory::Unimplemented
    } else {
        return Err(CLASS_E_CLASSNOTAVAILABLE);
    };
    Ok(factory)
}

pub fn dll_can_unload_now() -> Hresult {
    S_FALSE
}

/// Success result after processing the `WINE_REGISTRY` resource in `rsrc.rc`.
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
