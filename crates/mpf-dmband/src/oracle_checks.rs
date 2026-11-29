use super::*;

#[test]
fn dll_get_class_object_selects_each_band_factory() {
    assert_eq!(
        dll_get_class_object(&CLSID_DIRECT_MUSIC_BAND, &IID_ICLASSFACTORY),
        Ok(Factory::Band)
    );
    assert_eq!(
        dll_get_class_object(&CLSID_DIRECT_MUSIC_BAND_TRACK, &IID_ICLASSFACTORY),
        Ok(Factory::BandTrack)
    );
    assert_eq!(
        dll_get_class_object(&CLSID_DIRECT_MUSIC_BAND, &IID_IUNKNOWN),
        Ok(Factory::Band)
    );
}

#[test]
fn dll_get_class_object_returns_the_reference_errors() {
    let unsupported_iid = Guid {
        data1: u32::MAX,
        data2: u16::MAX,
        data3: u16::MAX,
        data4: [u8::MAX; 8],
    };
    let unknown_clsid = Guid {
        data1: u32::MAX,
        data2: u16::MAX,
        data3: u16::MAX,
        data4: [u8::MAX; 8],
    };
    assert_eq!(
        dll_get_class_object(&CLSID_DIRECT_MUSIC_BAND, &unsupported_iid),
        Err(E_NOINTERFACE)
    );
    assert_eq!(
        dll_get_class_object(&unknown_clsid, &IID_ICLASSFACTORY),
        Err(CLASS_E_CLASSNOTAVAILABLE)
    );
}

#[test]
fn winecrt0_and_registration_results_match_the_reference() {
    assert_eq!(dll_can_unload_now(), S_FALSE);
    assert_eq!(dll_register_server(), S_OK);
    assert_eq!(dll_unregister_server(), S_OK);
}
