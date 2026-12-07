//! Partial port of Wine's `dlls/mfmp4srcsnk/mfmp4srcsnk.c` and its registry resource.
//!
//! Models class-factory lookup and the registry keys for MPEG-4 byte-stream
//! handlers.
//!
//! `mfmp4srcsnk/Makefile.in` sets `PARENTSRC = ../mfsrcsnk`, so `media_source.c` is the
//! `mfsrcsnk` source. The spec exports only `DllGetClassObject`, `DllRegisterServer` and
//! `DllUnregisterServer`, and all three are `-private`, so no spec export name reaches the
//! shared code. The shared rate and thinning modules are re-exported below under their
//! `mpf-mfsrcsnk` names: [`rate`] and [`thin`]. `media_sink.c` is compiled into this DLL but
//! has no port in `mpf-mfsrcsnk`, so the MPEG-4 sink is not ported here. `wave.c` is not
//! compiled into this DLL and is not re-exported. This crate's `Hresult` is `i32` and
//! `mpf-mfsrcsnk` uses `u32`, so the HRESULTs of the re-exported modules are not converted.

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
pub const CLSID_MPEG4_BYTE_STREAM_HANDLER: Guid = Guid {
    data1: 0x271c_3902,
    data2: 0x6095,
    data3: 0x4c45,
    data4: [0xa2, 0x2f, 0x20, 0x09, 0x18, 0x16, 0xee, 0x9e],
};
pub const CLSID_MP3_SINK_CLASS_FACTORY: Guid = Guid {
    data1: 0x1127_5a82,
    data2: 0x5e5a,
    data3: 0x47fd,
    data4: [0xa0, 0x1c, 0x36, 0x83, 0xc1, 0x2f, 0xb1, 0x96],
};
pub const CLSID_MPEG4_SINK_CLASS_FACTORY: Guid = Guid {
    data1: 0xa22c_4fc7,
    data2: 0x6e91,
    data3: 0x4e1d,
    data4: [0x89, 0xe9, 0x53, 0xb2, 0x66, 0x7b, 0x72, 0xba],
};

pub const BYTE_STREAM_HANDLER_KEYS: [&str; 20] = [
    ".3g2",
    ".3gp",
    ".3gp2",
    ".3gpp",
    ".m4a",
    ".m4v",
    ".mov",
    ".mp4",
    ".mp4v",
    ".uvu",
    "audio/3gpp",
    "audio/3gpp2",
    "audio/mp4",
    "audio/MP4A-LATM",
    "audio/x-m4a",
    "video/3gpp",
    "video/3gpp2",
    "video/mp4",
    "video/vnd.dece.mp4",
    "video/x-m4v",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Factory {
    Mpeg4ByteStreamHandler,
    Mp3Sink,
    Mpeg4Sink,
}

/// `DllGetClassObject` clears its output before lookup, then queries one of the
/// three static factories for the requested interface.
pub fn dll_get_class_object(clsid: &Guid, iid: &Guid) -> Result<Factory, Hresult> {
    let factory = if *clsid == CLSID_MPEG4_BYTE_STREAM_HANDLER {
        Factory::Mpeg4ByteStreamHandler
    } else if *clsid == CLSID_MP3_SINK_CLASS_FACTORY {
        Factory::Mp3Sink
    } else if *clsid == CLSID_MPEG4_SINK_CLASS_FACTORY {
        Factory::Mpeg4Sink
    } else {
        return Err(CLASS_E_CLASSNOTAVAILABLE);
    };
    if *iid == IID_IUNKNOWN || *iid == IID_ICLASSFACTORY {
        Ok(factory)
    } else {
        Err(E_NOINTERFACE)
    }
}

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
