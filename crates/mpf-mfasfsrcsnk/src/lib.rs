//! Partial port of Wine's `dlls/mfasfsrcsnk/mfasfsrcsnk.c` and its registry resource.
//!
//! Models the class-factory lookup and the Media Foundation byte-stream
//! handler registration keys.
//!
//! `mfasfsrcsnk/Makefile.in` sets `PARENTSRC = ../mfsrcsnk`, so `media_source.c` is the
//! `mfsrcsnk` source. The spec exports only `DllGetClassObject`, `DllRegisterServer` and
//! `DllUnregisterServer`, and all three are `-private`, so no spec export name reaches the
//! shared code. The shared rate and thinning modules are re-exported below under their
//! `mpf-mfsrcsnk` names: [`rate`] and [`thin`]. `wave.c` is not compiled into this DLL and is
//! not re-exported. This crate's `Hresult` is `i32` and `mpf-mfsrcsnk` uses `u32`, so the
//! HRESULTs of the re-exported modules are not converted.

pub type Hresult = i32;
pub const S_OK: Hresult = 0;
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
pub const CLSID_ASF_BYTE_STREAM_PLUGIN: Guid = Guid {
    data1: 0x4145_7294,
    data2: 0x644c,
    data3: 0x4298,
    data4: [0xa2, 0x8a, 0xbd, 0x69, 0xf2, 0xc0, 0xcf, 0x3b],
};

pub const BYTE_STREAM_HANDLER_KEYS: [&str; 8] = [
    ".asf",
    ".wm",
    ".wma",
    ".wmv",
    "audio/x-ms-wma",
    "video/x-ms-asf",
    "video/x-ms-wm",
    "video/x-ms-wmv",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Factory {
    AsfByteStreamHandler,
}

/// `DllGetClassObject` clears the output for an unknown CLSID; a matching CLSID
/// delegates to the shared factory's QueryInterface.
pub fn dll_get_class_object(clsid: &Guid, iid: &Guid) -> Result<Factory, Hresult> {
    if *clsid != CLSID_ASF_BYTE_STREAM_PLUGIN {
        return Err(CLASS_E_CLASSNOTAVAILABLE);
    }
    if *iid == IID_IUNKNOWN || *iid == IID_ICLASSFACTORY {
        Ok(Factory::AsfByteStreamHandler)
    } else {
        Err(E_NOINTERFACE)
    }
}

/// Wine's generated registration entry point returns `S_OK` when the embedded
/// `.rgs` resource is successfully applied.
pub fn dll_register_server() -> Hresult {
    S_OK
}

pub fn dll_unregister_server() -> Hresult {
    S_OK
}

pub use mpf_mfsrcsnk::{rate, thin};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
