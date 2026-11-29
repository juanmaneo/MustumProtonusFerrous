//! Edge-case tests for the ported `msmpeg2vdec` logic.

use super::*;
use crate::oracle_checks::{mft_register_call, Call, Recorder};

#[test]
fn failed_and_hresult_boundaries() {
    assert!(!failed(i32::MAX));
    assert!(!failed(S_FALSE));
    assert!(!failed(S_OK));
    assert!(failed(-1));
    assert!(failed(i32::MIN));
    assert!(failed(E_FAIL));
    assert!(failed(E_NOINTERFACE));
    assert!(failed(E_OUTOFMEMORY));
    assert!(failed(CLASS_E_CLASSNOTAVAILABLE));
}

#[test]
fn guid_helpers_and_single_field_differences() {
    let base = CLSID_MSH264_DECODER_MFT;
    assert!(is_equal_guid(&base, &base));

    let mut other = base;
    other.data1 ^= 1;
    assert!(!is_equal_guid(&base, &other));

    let mut other = base;
    other.data2 ^= 1;
    assert!(!is_equal_guid(&base, &other));

    let mut other = base;
    other.data3 ^= 1;
    assert!(!is_equal_guid(&base, &other));

    let mut other = base;
    other.data4[0] ^= 1;
    assert!(!is_equal_guid(&base, &other));

    assert_eq!(
        media_type_guid(0x3436_3248),
        Guid::new(
            0x3436_3248,
            0x0000,
            0x0010,
            [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71],
        )
    );
    assert_eq!(media_type_guid(0x3436_3248), MF_VIDEO_FORMAT_H264);
    assert_eq!(media_type_guid(0x3231_564e), MF_VIDEO_FORMAT_NV12);
    assert_eq!(media_type_guid(0x3231_5659), MF_VIDEO_FORMAT_YV12);
    assert_eq!(media_type_guid(0x5655_5949), MF_VIDEO_FORMAT_IYUV);
    assert_eq!(media_type_guid(0x3032_3449), MF_VIDEO_FORMAT_I420);
    assert_eq!(media_type_guid(0x3259_5559), MF_VIDEO_FORMAT_YUY2);
    assert_eq!(MFT_INPUT_TYPES[1].subtype, MF_VIDEO_FORMAT_H264_ES);
}

#[test]
fn class_object_edge_cases() {
    let mut bad_riid = IID_ICLASSFACTORY;
    bad_riid.data1 = 2;
    assert_eq!(
        dll_get_class_object(&CLSID_MSH264_DECODER_MFT, &bad_riid),
        Err(E_NOINTERFACE)
    );
    assert_eq!(
        factory_query_interface(ClassFactory::H264, &bad_riid),
        Err(E_NOINTERFACE)
    );
    assert_eq!(factory_lock_server(false), S_OK);
}

#[test]
fn register_and_unregister_continue_on_s_false() {
    let mut rec = Recorder::new();
    rec.ret_register_resources = S_FALSE;
    rec.ret_mft_register = S_FALSE;
    assert_eq!(dll_register_server(&mut rec), S_OK);
    assert_eq!(rec.calls, [Call::RegisterResources, mft_register_call()]);

    let mut rec = Recorder::new();
    rec.ret_unregister_resources = S_FALSE;
    rec.ret_mft_unregister = S_FALSE;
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
}

#[test]
fn stub_helper_runtime_call() {
    let stub = wine_spec_unimplemented_stub("msmpeg2vdec.dll", "TestFn");
    assert_eq!(stub.code, EXCEPTION_WINE_STUB);
    assert_eq!(stub.flags, EXCEPTION_NONCONTINUABLE);
    assert_eq!(stub.module, "msmpeg2vdec.dll");
    assert_eq!(stub.function, "TestFn");
}
