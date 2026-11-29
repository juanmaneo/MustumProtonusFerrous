use super::*;

#[test]
fn dll_get_class_object_selects_all_idl_factories() {
    let classes = [
        (CLSID_SCRIPT_AUTO_IMP_SEGMENT, Factory::Unimplemented),
        (CLSID_SCRIPT_TRACK, Factory::ScriptTrack),
        (CLSID_SCRIPT, Factory::Script),
        (CLSID_SCRIPT_AUTO_IMP_PERFORMANCE, Factory::Unimplemented),
        (CLSID_SCRIPT_SOURCE_CODE_LOADER, Factory::Unimplemented),
        (CLSID_SCRIPT_AUTO_IMP_SEGMENT_STATE, Factory::Unimplemented),
        (
            CLSID_SCRIPT_AUTO_IMP_AUDIO_PATH_CONFIG,
            Factory::Unimplemented,
        ),
        (CLSID_SCRIPT_AUTO_IMP_AUDIO_PATH, Factory::Unimplemented),
        (CLSID_SCRIPT_AUTO_IMP_SONG, Factory::Unimplemented),
        (CLSID_AUDIO_VB_SCRIPT, Factory::Unimplemented),
    ];
    for (clsid, expected) in classes {
        assert_eq!(
            dll_get_class_object(&clsid, &IID_ICLASSFACTORY),
            Ok(expected)
        );
    }
}

#[test]
fn dll_get_class_object_rejects_non_factory_iids_and_unknown_classes() {
    let unknown_iid = Guid {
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
        dll_get_class_object(&CLSID_SCRIPT, &unknown_iid),
        Err(CLASS_E_CLASSNOTAVAILABLE)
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
