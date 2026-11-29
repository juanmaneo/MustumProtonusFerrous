//! Port of `DllGetClassObject` (`dlls/msmpeg2vdec/msmpeg2vdec.c`),
//! `h264_decoder_factory` (`dlls/wmvdecod/video_decoder.c` and `video_decoder.h`),
//! and `DllCanUnloadNow` (`libs/winecrt0/dll_canunload.c`).

use crate::guid::{
    is_equal_guid, Guid, CLSID_MSH264_DECODER_MFT, CLSID_WG_H264_DECODER, IID_ICLASSFACTORY,
    IID_IUNKNOWN,
};
use crate::hresult::{Hresult, CLASS_E_CLASSNOTAVAILABLE, E_NOINTERFACE, S_FALSE, S_OK};

/// `CLSCTX_INPROC_SERVER`, from `include/wtypesbase.idl`.
pub const CLSCTX_INPROC_SERVER: u32 = 0x0000_0001;

/// The `h264_decoder_factory` singleton used by `msmpeg2vdec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassFactory {
    H264,
}

/// The `CoCreateInstance` request made by `h264_decoder_factory_CreateInstance`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoCreateRequest {
    pub clsid: Guid,
    pub clsctx: u32,
}

/// `DllGetClassObject`.
pub fn dll_get_class_object(clsid: &Guid, riid: &Guid) -> Result<ClassFactory, Hresult> {
    if is_equal_guid(clsid, &CLSID_MSH264_DECODER_MFT) {
        return factory_query_interface(ClassFactory::H264, riid);
    }
    Err(CLASS_E_CLASSNOTAVAILABLE)
}

/// `class_factory_QueryInterface`: accepts `IID_IClassFactory` and `IID_IUnknown`.
pub fn factory_query_interface(
    factory: ClassFactory,
    riid: &Guid,
) -> Result<ClassFactory, Hresult> {
    if is_equal_guid(riid, &IID_ICLASSFACTORY) || is_equal_guid(riid, &IID_IUNKNOWN) {
        Ok(factory)
    } else {
        Err(E_NOINTERFACE)
    }
}

/// `class_factory_AddRef`: fixed reference count of 2.
pub const fn factory_add_ref() -> u32 {
    2
}

/// `class_factory_Release`: fixed reference count of 1.
pub const fn factory_release() -> u32 {
    1
}

/// `class_factory_LockServer`: always `S_OK`.
pub const fn factory_lock_server(_dolock: bool) -> Hresult {
    S_OK
}

/// `h264_decoder_factory_CreateInstance`: forwards to `CLSID_wg_h264_decoder`.
pub const fn create_instance_request(_factory: ClassFactory) -> CoCreateRequest {
    CoCreateRequest {
        clsid: CLSID_WG_H264_DECODER,
        clsctx: CLSCTX_INPROC_SERVER,
    }
}

/// `DllCanUnloadNow` from `libs/winecrt0/dll_canunload.c`: always `S_FALSE`.
pub const fn dll_can_unload_now() -> Hresult {
    S_FALSE
}
