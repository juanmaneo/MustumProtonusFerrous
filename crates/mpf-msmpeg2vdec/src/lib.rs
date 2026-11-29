//! Port of the portable logic in Wine's `dlls/msmpeg2vdec/msmpeg2vdec.c`,
//! `dlls/msmpeg2vdec/msmpeg2vdec.spec`, `dlls/msmpeg2vdec/msmpeg2vdec.idl`,
//! `dlls/wmvdecod/video_decoder.c` / `video_decoder.h`, and `DllCanUnloadNow`
//! from `libs/winecrt0/dll_canunload.c`.
//!
//! Ported:
//! - `DllGetClassObject` CLSID dispatch (`CLSID_MSH264DecoderMFT`) and the
//!   `h264_decoder_factory` `IClassFactory` methods: [`dll_get_class_object`],
//!   [`factory_query_interface`], [`factory_add_ref`], [`factory_release`],
//!   [`factory_lock_server`], [`create_instance_request`], [`ClassFactory`],
//!   [`CoCreateRequest`], [`CLSCTX_INPROC_SERVER`]
//! - `DllRegisterServer` and `DllUnregisterServer` with the H.264 MFT
//!   registration tables: [`dll_register_server`], [`dll_unregister_server`],
//!   [`Registrar`], [`MediaType`], [`MFT_NAME`], [`MFT_ENUM_FLAG_SYNCMFT`],
//!   [`MFT_INPUT_TYPES`], [`MFT_OUTPUT_TYPES`]
//! - `DllCanUnloadNow`: [`dll_can_unload_now`]
//! - `msmpeg2vdec.spec` x86_64 export table and `@ stub` records: [`EXPORTS`],
//!   [`ExportKind`], [`export_kind`], [`wine_spec_unimplemented_stub`],
//!   [`StubException`], [`EXCEPTION_WINE_STUB`], [`EXCEPTION_NONCONTINUABLE`],
//!   and the stub helpers in [`stub`]
//! - GUID and `HRESULT` constants: [`Guid`], [`is_equal_guid`], [`media_type_guid`],
//!   [`Hresult`], [`failed`]
//!
//! Skipped:
//! - The `CoCreateInstance`, `__wine_register_resources`, `__wine_unregister_resources`,
//!   `MFTRegister`, and `MFTUnregister` OS calls (modelled via [`CoCreateRequest`] and
//!   [`Registrar`]).
//! - `TRACE` / `FIXME` debug logging and `WINE_DEFAULT_DEBUG_CHANNEL`.
//! - `-arch=arm` and `-arch=i386` C++ mangled stubs (x86_64 exports the
//!   unflagged and `-arch=win64` entries).

mod class_object;
mod exports;
mod guid;
mod hresult;
mod register;
mod stub;

pub use class_object::{
    create_instance_request, dll_can_unload_now, dll_get_class_object, factory_add_ref,
    factory_lock_server, factory_query_interface, factory_release, ClassFactory, CoCreateRequest,
    CLSCTX_INPROC_SERVER,
};
pub use exports::{export_kind, ExportKind, EXPORTS};
pub use guid::{
    is_equal_guid, media_type_guid, Guid, CLSID_MSH264_DECODER_MFT, CLSID_WG_H264_DECODER,
    IID_ICLASSFACTORY, IID_IUNKNOWN, MFT_CATEGORY_VIDEO_DECODER, MF_MEDIA_TYPE_VIDEO,
    MF_VIDEO_FORMAT_H264, MF_VIDEO_FORMAT_H264_ES, MF_VIDEO_FORMAT_I420, MF_VIDEO_FORMAT_IYUV,
    MF_VIDEO_FORMAT_NV12, MF_VIDEO_FORMAT_YUY2, MF_VIDEO_FORMAT_YV12,
};
pub use hresult::{
    failed, Hresult, CLASS_E_CLASSNOTAVAILABLE, E_FAIL, E_NOINTERFACE, E_OUTOFMEMORY, S_FALSE, S_OK,
};
pub use register::{
    dll_register_server, dll_unregister_server, MediaType, Registrar, MFT_ENUM_FLAG_SYNCMFT,
    MFT_INPUT_TYPES, MFT_NAME, MFT_OUTPUT_TYPES,
};
pub use stub::{
    get_h264_decoder_function_table, get_surface_cvideo_filter, get_surface_size_cvideo_filter,
    load_surface_cvideo_filter, wine_spec_unimplemented_stub, StubException,
    EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
