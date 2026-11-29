use super::*;

#[test]
fn dll_get_class_object_resolves_the_direct_sound_wave_factory() {
    assert_eq!(
        dll_get_class_object(&CLSID_DIRECT_SOUND_WAVE, &IID_ICLASSFACTORY),
        Ok(Factory::DirectSoundWave)
    );
    assert_eq!(factory_query_interface(&IID_IUNKNOWN), S_OK);
    assert_eq!(factory_query_interface(&IID_ICLASSFACTORY), S_OK);
}

#[test]
fn dll_get_class_object_and_factory_reject_unknown_values() {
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
        dll_get_class_object(&CLSID_DIRECT_SOUND_WAVE, &unknown),
        Err(CLASS_E_CLASSNOTAVAILABLE)
    );
    assert_eq!(factory_query_interface(&unknown), E_NOINTERFACE);
}

#[test]
fn winecrt0_and_registration_results_match_the_reference() {
    assert_eq!(dll_can_unload_now(), S_FALSE);
    assert_eq!(dll_register_server(), S_OK);
    assert_eq!(dll_unregister_server(), S_OK);
}
