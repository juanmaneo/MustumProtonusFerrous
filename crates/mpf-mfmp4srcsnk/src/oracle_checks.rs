use super::*;

#[test]
fn dll_get_class_object_resolves_all_mp4_factories() {
    assert_eq!(
        dll_get_class_object(&CLSID_MPEG4_BYTE_STREAM_HANDLER, &IID_ICLASSFACTORY),
        Ok(Factory::Mpeg4ByteStreamHandler)
    );
    assert_eq!(
        dll_get_class_object(&CLSID_MP3_SINK_CLASS_FACTORY, &IID_ICLASSFACTORY),
        Ok(Factory::Mp3Sink)
    );
    assert_eq!(
        dll_get_class_object(&CLSID_MPEG4_SINK_CLASS_FACTORY, &IID_ICLASSFACTORY),
        Ok(Factory::Mpeg4Sink)
    );
    assert_eq!(
        dll_get_class_object(&CLSID_MPEG4_BYTE_STREAM_HANDLER, &IID_IUNKNOWN),
        Ok(Factory::Mpeg4ByteStreamHandler)
    );
}

#[test]
fn dll_get_class_object_rejects_unknown_class_and_interface() {
    let unknown = Guid {
        data1: u32::MAX,
        data2: u16::MAX,
        data3: u16::MAX,
        data4: [u8::MAX; 8],
    };
    assert_eq!(
        dll_get_class_object(&unknown, &IID_ICLASSFACTORY),
        Err(CLASS_E_CLASSNOTAVAILABLE)
    );
    assert_eq!(
        dll_get_class_object(&CLSID_MPEG4_BYTE_STREAM_HANDLER, &unknown),
        Err(E_NOINTERFACE)
    );
}

#[test]
fn registry_resource_contains_all_mpeg4_handler_keys() {
    assert_eq!(BYTE_STREAM_HANDLER_KEYS.len(), 20);
    assert_eq!(BYTE_STREAM_HANDLER_KEYS[0], ".3g2");
    assert_eq!(BYTE_STREAM_HANDLER_KEYS[19], "video/x-m4v");
    assert_eq!(dll_register_server(), S_OK);
    assert_eq!(dll_unregister_server(), S_OK);
}
