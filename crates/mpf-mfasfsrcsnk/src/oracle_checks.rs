use super::*;

#[test]
fn dll_get_class_object_resolves_the_asf_plugin_factory() {
    assert_eq!(
        dll_get_class_object(&CLSID_ASF_BYTE_STREAM_PLUGIN, &IID_ICLASSFACTORY),
        Ok(Factory::AsfByteStreamHandler)
    );
    assert_eq!(
        dll_get_class_object(&CLSID_ASF_BYTE_STREAM_PLUGIN, &IID_IUNKNOWN),
        Ok(Factory::AsfByteStreamHandler)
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
        dll_get_class_object(&CLSID_ASF_BYTE_STREAM_PLUGIN, &unknown),
        Err(E_NOINTERFACE)
    );
}

#[test]
fn registry_resource_contains_all_asf_handler_keys() {
    assert_eq!(BYTE_STREAM_HANDLER_KEYS.len(), 8);
    assert_eq!(BYTE_STREAM_HANDLER_KEYS[0], ".asf");
    assert_eq!(BYTE_STREAM_HANDLER_KEYS[7], "video/x-ms-wmv");
    assert_eq!(dll_register_server(), S_OK);
    assert_eq!(dll_unregister_server(), S_OK);
}
