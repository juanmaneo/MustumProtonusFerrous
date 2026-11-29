//! Reference checks for the ported `msmpeg2vdec` logic.

use super::*;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Call {
    RegisterResources,
    UnregisterResources,
    MftRegister {
        clsid: Guid,
        category: Guid,
        name: String,
        flags: u32,
        inputs: Vec<MediaType>,
        outputs: Vec<MediaType>,
    },
    MftUnregister {
        clsid: Guid,
    },
}

pub(crate) struct Recorder {
    pub(crate) calls: Vec<Call>,
    pub(crate) ret_register_resources: Hresult,
    pub(crate) ret_unregister_resources: Hresult,
    pub(crate) ret_mft_register: Hresult,
    pub(crate) ret_mft_unregister: Hresult,
}

impl Recorder {
    pub(crate) fn new() -> Self {
        Self {
            calls: Vec::new(),
            ret_register_resources: S_OK,
            ret_unregister_resources: S_OK,
            ret_mft_register: S_OK,
            ret_mft_unregister: S_OK,
        }
    }
}

impl Registrar for Recorder {
    fn register_resources(&mut self) -> Hresult {
        self.calls.push(Call::RegisterResources);
        self.ret_register_resources
    }

    fn unregister_resources(&mut self) -> Hresult {
        self.calls.push(Call::UnregisterResources);
        self.ret_unregister_resources
    }

    fn mft_register(
        &mut self,
        clsid: &Guid,
        category: &Guid,
        name: &str,
        flags: u32,
        inputs: &[MediaType],
        outputs: &[MediaType],
    ) -> Hresult {
        self.calls.push(Call::MftRegister {
            clsid: *clsid,
            category: *category,
            name: name.to_string(),
            flags,
            inputs: inputs.to_vec(),
            outputs: outputs.to_vec(),
        });
        self.ret_mft_register
    }

    fn mft_unregister(&mut self, clsid: &Guid) -> Hresult {
        self.calls.push(Call::MftUnregister { clsid: *clsid });
        self.ret_mft_unregister
    }
}

pub(crate) fn mft_register_call() -> Call {
    Call::MftRegister {
        clsid: CLSID_MSH264_DECODER_MFT,
        category: MFT_CATEGORY_VIDEO_DECODER,
        name: MFT_NAME.to_string(),
        flags: MFT_ENUM_FLAG_SYNCMFT,
        inputs: MFT_INPUT_TYPES.to_vec(),
        outputs: MFT_OUTPUT_TYPES.to_vec(),
    }
}

#[test]
fn class_object_and_factory_behavior() {
    assert_eq!(
        dll_get_class_object(&CLSID_MSH264_DECODER_MFT, &IID_ICLASSFACTORY),
        Ok(ClassFactory::H264)
    );
    assert_eq!(
        dll_get_class_object(&CLSID_MSH264_DECODER_MFT, &IID_IUNKNOWN),
        Ok(ClassFactory::H264)
    );
    assert_eq!(
        dll_get_class_object(&CLSID_WG_H264_DECODER, &IID_ICLASSFACTORY),
        Err(CLASS_E_CLASSNOTAVAILABLE)
    );
    assert_eq!(
        factory_query_interface(ClassFactory::H264, &IID_ICLASSFACTORY),
        Ok(ClassFactory::H264)
    );
    assert_eq!(
        factory_query_interface(ClassFactory::H264, &IID_IUNKNOWN),
        Ok(ClassFactory::H264)
    );
    assert_eq!(factory_add_ref(), 2);
    assert_eq!(factory_release(), 1);
    assert_eq!(factory_lock_server(true), S_OK);
    assert_eq!(
        create_instance_request(ClassFactory::H264),
        CoCreateRequest {
            clsid: CLSID_WG_H264_DECODER,
            clsctx: CLSCTX_INPROC_SERVER,
        }
    );
    assert_eq!(dll_can_unload_now(), S_FALSE);
}

#[test]
fn register_and_unregister_sequences() {
    let mut rec = Recorder::new();
    assert_eq!(dll_register_server(&mut rec), S_OK);
    assert_eq!(rec.calls, [Call::RegisterResources, mft_register_call()]);

    let mut rec = Recorder::new();
    rec.ret_register_resources = E_FAIL;
    assert_eq!(dll_register_server(&mut rec), E_FAIL);
    assert_eq!(rec.calls, [Call::RegisterResources]);

    let mut rec = Recorder::new();
    rec.ret_mft_register = E_OUTOFMEMORY;
    assert_eq!(dll_register_server(&mut rec), E_OUTOFMEMORY);
    assert_eq!(rec.calls, [Call::RegisterResources, mft_register_call()]);

    let mut rec = Recorder::new();
    assert_eq!(dll_unregister_server(&mut rec), S_OK);
    assert_eq!(
        rec.calls,
        [
            Call::UnregisterResources,
            Call::MftUnregister {
                clsid: CLSID_MSH264_DECODER_MFT,
            },
        ]
    );

    let mut rec = Recorder::new();
    rec.ret_unregister_resources = E_FAIL;
    assert_eq!(dll_unregister_server(&mut rec), E_FAIL);
    assert_eq!(rec.calls, [Call::UnregisterResources]);

    let mut rec = Recorder::new();
    rec.ret_mft_unregister = E_FAIL;
    assert_eq!(dll_unregister_server(&mut rec), E_FAIL);
    assert_eq!(
        rec.calls,
        [
            Call::UnregisterResources,
            Call::MftUnregister {
                clsid: CLSID_MSH264_DECODER_MFT,
            },
        ]
    );
}

#[test]
fn exports_and_stub_records() {
    assert_eq!(EXPORTS.len(), 8);
    assert_eq!(
        export_kind("DllCanUnloadNow"),
        Some(ExportKind::Implemented)
    );
    assert_eq!(
        export_kind("DllGetClassObject"),
        Some(ExportKind::Implemented)
    );
    assert_eq!(
        export_kind("DllRegisterServer"),
        Some(ExportKind::Implemented)
    );
    assert_eq!(
        export_kind("DllUnregisterServer"),
        Some(ExportKind::Implemented)
    );
    assert_eq!(
        export_kind("GetH264DecoderFunctionTable"),
        Some(ExportKind::Stub)
    );
    assert_eq!(
        export_kind("?GetSurface@CVIDEOfilter@@QEAAJHPEAEJ@Z"),
        Some(ExportKind::Stub)
    );
    assert_eq!(
        export_kind("?GetSurfaceSize@CVIDEOfilter@@QEAAJHPEAJ@Z"),
        Some(ExportKind::Stub)
    );
    assert_eq!(
        export_kind("?LoadSurface@CVIDEOfilter@@QEAAJHPEAEK@Z"),
        Some(ExportKind::Stub)
    );
    assert_eq!(export_kind("NonExistentExport"), None);

    assert_eq!(
        get_h264_decoder_function_table(),
        StubException {
            code: EXCEPTION_WINE_STUB,
            flags: EXCEPTION_NONCONTINUABLE,
            module: "msmpeg2vdec.dll",
            function: "GetH264DecoderFunctionTable",
        }
    );
    assert_eq!(
        get_surface_cvideo_filter().function,
        "?GetSurface@CVIDEOfilter@@QEAAJHPEAEJ@Z"
    );
    assert_eq!(
        get_surface_size_cvideo_filter().function,
        "?GetSurfaceSize@CVIDEOfilter@@QEAAJHPEAJ@Z"
    );
    assert_eq!(
        load_surface_cvideo_filter().function,
        "?LoadSurface@CVIDEOfilter@@QEAAJHPEAEK@Z"
    );
}
