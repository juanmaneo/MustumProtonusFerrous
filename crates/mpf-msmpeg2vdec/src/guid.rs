//! `GUID` values from `include/guiddef.h`, `include/mfapi.h`, `include/mfidl.idl`,
//! `include/unknwn.idl`, `dlls/msmpeg2vdec/msmpeg2vdec.idl`, and `dlls/wmvdecod/video_decoder.c`.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Guid {
        Guid {
            data1,
            data2,
            data3,
            data4,
        }
    }
}

/// `IsEqualGUID`: all 16 bytes must match.
pub fn is_equal_guid(a: &Guid, b: &Guid) -> bool {
    a == b
}

/// `DEFINE_MEDIATYPE_GUID`: a FOURCC in the Media Foundation base GUID.
pub const fn media_type_guid(fourcc: u32) -> Guid {
    Guid::new(
        fourcc,
        0x0000,
        0x0010,
        [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71],
    )
}

/// `IClassFactory`, from `include/unknwn.idl`.
pub const IID_ICLASSFACTORY: Guid = Guid::new(
    0x0000_0001,
    0x0000,
    0x0000,
    [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
);

/// `IUnknown`, from `include/unknwn.idl`.
pub const IID_IUNKNOWN: Guid = Guid::new(
    0x0000_0000,
    0x0000,
    0x0000,
    [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
);

/// `CLSID_MSH264DecoderMFT`, from `include/mfidl.idl` and `msmpeg2vdec.idl`.
pub const CLSID_MSH264_DECODER_MFT: Guid = Guid::new(
    0x62ce_7e72,
    0x4c71,
    0x4d20,
    [0xb1, 0x5d, 0x45, 0x28, 0x31, 0xa8, 0x7d, 0x9d],
);

/// `CLSID_wg_h264_decoder`, from `dlls/wmvdecod/video_decoder.c`.
pub const CLSID_WG_H264_DECODER: Guid = Guid::new(
    0x1f1e_273d,
    0x12c0,
    0x4b3a,
    [0x8e, 0x9b, 0x19, 0x33, 0xc2, 0x49, 0x8a, 0xea],
);

/// `MFT_CATEGORY_VIDEO_DECODER`, from `include/mfapi.h`.
pub const MFT_CATEGORY_VIDEO_DECODER: Guid = Guid::new(
    0xd6c0_2d4b,
    0x6833,
    0x45b4,
    [0x97, 0x1a, 0x05, 0xa4, 0xb0, 0x4b, 0xab, 0x91],
);

/// `MFMediaType_Video` (`MAKEFOURCC('v','i','d','s')`), from `include/mfapi.h`.
pub const MF_MEDIA_TYPE_VIDEO: Guid = media_type_guid(0x7364_6976);

/// `MFVideoFormat_H264` (`MAKEFOURCC('H','2','6','4')`), from `include/mfapi.h`.
pub const MF_VIDEO_FORMAT_H264: Guid = media_type_guid(0x3436_3248);

/// `MFVideoFormat_H264_ES`, from `include/mfapi.h`.
pub const MF_VIDEO_FORMAT_H264_ES: Guid = Guid::new(
    0x3f40_f4f0,
    0x5622,
    0x4ff8,
    [0xb6, 0xd8, 0xa1, 0x7a, 0x58, 0x4b, 0xee, 0x5e],
);

/// `MFVideoFormat_NV12` (`MAKEFOURCC('N','V','1','2')`), from `include/mfapi.h`.
pub const MF_VIDEO_FORMAT_NV12: Guid = media_type_guid(0x3231_564e);

/// `MFVideoFormat_YV12` (`MAKEFOURCC('Y','V','1','2')`), from `include/mfapi.h`.
pub const MF_VIDEO_FORMAT_YV12: Guid = media_type_guid(0x3231_5659);

/// `MFVideoFormat_IYUV` (`MAKEFOURCC('I','Y','U','V')`), from `include/mfapi.h`.
pub const MF_VIDEO_FORMAT_IYUV: Guid = media_type_guid(0x5655_5949);

/// `MFVideoFormat_I420` (`MAKEFOURCC('I','4','2','0')`), from `include/mfapi.h`.
pub const MF_VIDEO_FORMAT_I420: Guid = media_type_guid(0x3032_3449);

/// `MFVideoFormat_YUY2` (`MAKEFOURCC('Y','U','Y','2')`), from `include/mfapi.h`.
pub const MF_VIDEO_FORMAT_YUY2: Guid = media_type_guid(0x3259_5559);
