//! Headless subset of Wine's `dlls/amstream`: audio data, audio streaming, factory selection,
//! and audio/video media-type checks.
//!
//! Ported behavior (existing format helpers have C-oracle checks; streaming/factory behavior
//! has separate public-API integration tests):
//! - [`audio`]: the PCM media-type check of `audio_sink_ReceiveConnection` and the argument
//!   check of `IAudioData::SetFormat`.
//! - [`audio_data`]: the buffer initialization, metadata, and PCM format state of `IAudioData`.
//! - [`video`]: the pixel format to subtype mapping `subtype_from_pf`, the stream format
//!   compatibility check `is_format_compatible`, and the decision of `ddraw_sink_QueryAccept`.
//! - [`audio_stream`]: format negotiation, FIFO sample updates, timestamps (including DWORD
//!   wrapping), state transitions, EOS/flush, pin identity, and media-type enumeration.
//! - [`class_factory`]: class/interface selection and aggregation rejection, not COM activation.
//!
//! Skipped: COM ownership and interfaces, synchronization and blocking waits, allocator
//! negotiation, filter graph/clock notifications, multimedia-stream orchestration, and DirectDraw
//! surfaces/palettes/sample updates. See `PORTING.md` for coverage and portable-model differences.

pub mod audio;
pub mod audio_data;
pub mod audio_stream;
pub mod class_factory;
pub mod video;

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;
#[cfg(test)]
mod stream_time_checks;

/// An `HRESULT`.
pub type Hresult = u32;

pub const S_OK: Hresult = 0x0000_0000;
pub const S_FALSE: Hresult = 0x0000_0001;
pub const E_POINTER: Hresult = 0x8000_4003;
pub const E_INVALIDARG: Hresult = 0x8007_0057;
pub const E_OUTOFMEMORY: Hresult = 0x8007_000E;
pub const VFW_E_ALREADY_CONNECTED: Hresult = 0x8004_0204;
pub const VFW_E_TYPE_NOT_ACCEPTED: Hresult = 0x8004_022A;
pub const MS_E_NOSTREAM: Hresult = 0x8004_0403;
pub const MS_E_NOTINIT: Hresult = 0x8004_0407;
pub const E_NOTIMPL: Hresult = 0x8000_4001;
pub const E_NOINTERFACE: Hresult = 0x8000_4002;
pub const E_FAIL: Hresult = 0x8000_4005;
pub const CLASS_E_NOAGGREGATION: Hresult = 0x8004_0110;
pub const CLASS_E_CLASSNOTAVAILABLE: Hresult = 0x8004_0111;
pub const VFW_E_INVALID_DIRECTION: Hresult = 0x8004_0208;
pub const VFW_E_WRONG_STATE: Hresult = 0x8004_0227;
pub const MS_S_PENDING: Hresult = 0x0004_0001;
pub const MS_S_ENDOFSTREAM: Hresult = 0x0004_0003;
pub const MS_E_BUSY: Hresult = 0x8004_0406;
pub const MS_E_NOTRUNNING: Hresult = 0x8004_040a;

/// A `GUID`, with the fields of Wine's `guiddef.h`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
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
    ..IID_IUNKNOWN
};
pub const CLSID_AMMULTIMEDIASTREAM: Guid = Guid {
    data1: 0x49c4_7ce5,
    data2: 0x9ba4,
    data3: 0x11d0,
    data4: [0x82, 0x12, 0, 0xc0, 0x4f, 0xc3, 0x2c, 0x45],
};
pub const CLSID_AMDIRECTDRAWSTREAM: Guid = Guid {
    data1: 0x49c4_7ce4,
    ..CLSID_AMMULTIMEDIASTREAM
};
pub const CLSID_MEDIASTREAMFILTER: Guid = Guid {
    data1: 0x49c4_7ce0,
    ..CLSID_AMMULTIMEDIASTREAM
};
pub const CLSID_AMAUDIOSTREAM: Guid = Guid {
    data1: 0x8496_e040,
    data2: 0xaf4c,
    ..CLSID_AMMULTIMEDIASTREAM
};
pub const CLSID_AMAUDIODATA: Guid = Guid {
    data1: 0xf246_8580,
    data2: 0xaf8a,
    ..CLSID_AMMULTIMEDIASTREAM
};

pub const MEDIATYPE_AUDIO: Guid = Guid {
    data1: 0x7364_7561,
    data2: 0x0000,
    data3: 0x0010,
    data4: [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71],
};

pub const MEDIATYPE_VIDEO: Guid = Guid {
    data1: 0x7364_6976,
    data2: 0x0000,
    data3: 0x0010,
    data4: [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71],
};

pub const FORMAT_VIDEOINFO: Guid = Guid {
    data1: 0x0558_9f80,
    data2: 0xc356,
    data3: 0x11ce,
    data4: [0xbf, 0x01, 0x00, 0xaa, 0x00, 0x55, 0x59, 0x5a],
};

pub const FORMAT_WAVEFORMATEX: Guid = Guid {
    data1: 0x0558_9f81,
    data2: 0xc356,
    data3: 0x11ce,
    data4: [0xbf, 0x01, 0x00, 0xaa, 0x00, 0x55, 0x59, 0x5a],
};

pub const MEDIASUBTYPE_RGB8: Guid = Guid {
    data1: 0xe436_eb7a,
    data2: 0x524f,
    data3: 0x11ce,
    data4: [0x9f, 0x53, 0x00, 0x20, 0xaf, 0x0b, 0xa7, 0x70],
};

pub const MEDIASUBTYPE_RGB555: Guid = Guid {
    data1: 0xe436_eb7c,
    data2: 0x524f,
    data3: 0x11ce,
    data4: [0x9f, 0x53, 0x00, 0x20, 0xaf, 0x0b, 0xa7, 0x70],
};

pub const MEDIASUBTYPE_RGB565: Guid = Guid {
    data1: 0xe436_eb7b,
    data2: 0x524f,
    data3: 0x11ce,
    data4: [0x9f, 0x53, 0x00, 0x20, 0xaf, 0x0b, 0xa7, 0x70],
};

pub const MEDIASUBTYPE_RGB24: Guid = Guid {
    data1: 0xe436_eb7d,
    data2: 0x524f,
    data3: 0x11ce,
    data4: [0x9f, 0x53, 0x00, 0x20, 0xaf, 0x0b, 0xa7, 0x70],
};

pub const MEDIASUBTYPE_RGB32: Guid = Guid {
    data1: 0xe436_eb7e,
    data2: 0x524f,
    data3: 0x11ce,
    data4: [0x9f, 0x53, 0x00, 0x20, 0xaf, 0x0b, 0xa7, 0x70],
};

/// Validates a PCM format tag through the crate's primary audio API.
pub fn validate_audio_format(format_tag: Option<u16>) -> Hresult {
    audio::check_set_format(format_tag)
}

#[cfg(test)]
mod root_api_checks {
    #[test]
    fn audio_format_validation_matches_audio_module() {
        assert_eq!(
            super::validate_audio_format(Some(1)),
            super::audio::check_set_format(Some(1))
        );
    }
}
