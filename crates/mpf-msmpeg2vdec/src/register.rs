//! Port of `DllRegisterServer` and `DllUnregisterServer` in `dlls/msmpeg2vdec/msmpeg2vdec.c`.

use crate::guid::{
    Guid, CLSID_MSH264_DECODER_MFT, MFT_CATEGORY_VIDEO_DECODER, MF_MEDIA_TYPE_VIDEO,
    MF_VIDEO_FORMAT_H264, MF_VIDEO_FORMAT_H264_ES, MF_VIDEO_FORMAT_I420, MF_VIDEO_FORMAT_IYUV,
    MF_VIDEO_FORMAT_NV12, MF_VIDEO_FORMAT_YUY2, MF_VIDEO_FORMAT_YV12,
};
use crate::hresult::{failed, Hresult, S_OK};

/// `MFT_ENUM_FLAG_SYNCMFT`, from `include/mfapi.h`.
pub const MFT_ENUM_FLAG_SYNCMFT: u32 = 0x0000_0001;

/// Friendly name passed to `MFTRegister` in `DllRegisterServer`.
pub const MFT_NAME: &str = "Microsoft H264 Video Decoder MFT";

/// `MFT_REGISTER_TYPE_INFO`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MediaType {
    pub major: Guid,
    pub subtype: Guid,
}

/// `h264_decoder_mft_inputs`, in C order.
pub const MFT_INPUT_TYPES: [MediaType; 2] = [
    MediaType {
        major: MF_MEDIA_TYPE_VIDEO,
        subtype: MF_VIDEO_FORMAT_H264,
    },
    MediaType {
        major: MF_MEDIA_TYPE_VIDEO,
        subtype: MF_VIDEO_FORMAT_H264_ES,
    },
];

/// `h264_decoder_mft_outputs`, in C order.
pub const MFT_OUTPUT_TYPES: [MediaType; 5] = [
    MediaType {
        major: MF_MEDIA_TYPE_VIDEO,
        subtype: MF_VIDEO_FORMAT_NV12,
    },
    MediaType {
        major: MF_MEDIA_TYPE_VIDEO,
        subtype: MF_VIDEO_FORMAT_YV12,
    },
    MediaType {
        major: MF_MEDIA_TYPE_VIDEO,
        subtype: MF_VIDEO_FORMAT_IYUV,
    },
    MediaType {
        major: MF_MEDIA_TYPE_VIDEO,
        subtype: MF_VIDEO_FORMAT_I420,
    },
    MediaType {
        major: MF_MEDIA_TYPE_VIDEO,
        subtype: MF_VIDEO_FORMAT_YUY2,
    },
];

/// OS registration calls invoked by `DllRegisterServer` and `DllUnregisterServer`.
pub trait Registrar {
    fn register_resources(&mut self) -> Hresult;
    fn unregister_resources(&mut self) -> Hresult;
    fn mft_register(
        &mut self,
        clsid: &Guid,
        category: &Guid,
        name: &str,
        flags: u32,
        inputs: &[MediaType],
        outputs: &[MediaType],
    ) -> Hresult;
    fn mft_unregister(&mut self, clsid: &Guid) -> Hresult;
}

/// `DllRegisterServer`: registers resources, then registers the H.264 decoder MFT.
pub fn dll_register_server(registrar: &mut impl Registrar) -> Hresult {
    let hr = registrar.register_resources();
    if failed(hr) {
        return hr;
    }
    let hr = registrar.mft_register(
        &CLSID_MSH264_DECODER_MFT,
        &MFT_CATEGORY_VIDEO_DECODER,
        MFT_NAME,
        MFT_ENUM_FLAG_SYNCMFT,
        &MFT_INPUT_TYPES,
        &MFT_OUTPUT_TYPES,
    );
    if failed(hr) {
        return hr;
    }
    S_OK
}

/// `DllUnregisterServer`: unregisters resources, then unregisters the H.264 decoder MFT.
pub fn dll_unregister_server(registrar: &mut impl Registrar) -> Hresult {
    let hr = registrar.unregister_resources();
    if failed(hr) {
        return hr;
    }
    let hr = registrar.mft_unregister(&CLSID_MSH264_DECODER_MFT);
    if failed(hr) {
        return hr;
    }
    S_OK
}
