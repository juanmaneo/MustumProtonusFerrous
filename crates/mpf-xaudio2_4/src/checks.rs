use super::*;

fn copy_guid(guid: &Guid) -> Guid {
    Guid {
        data1: guid.data1,
        data2: guid.data2,
        data3: guid.data3,
        data4: guid.data4,
    }
}

#[test]
fn version_and_guid_constants_are_pinned() {
    assert!(std::hint::black_box(XAUDIO2_VER) == 4);
    assert!(std::hint::black_box(XAUDIO2_MAX_LOOP_COUNT) == 254);
    assert!(std::hint::black_box(XAUDIO2_LOOP_INFINITE) == 255);

    assert!(
        CLSID_XAUDIO2
            == Guid {
                data1: 0x0321_9e78,
                data2: 0x5bc3,
                data3: 0x44d1,
                data4: [0xb9, 0x2e, 0xf6, 0x3d, 0x89, 0xcc, 0x65, 0x26],
            }
    );
    assert!(
        CLSID_AUDIO_VOLUME_METER
            == Guid {
                data1: 0xc733_8b95,
                data2: 0x52b8,
                data3: 0x4542,
                data4: [0xaa, 0x79, 0x42, 0xeb, 0x01, 0x6c, 0x8c, 0x1c],
            }
    );
    assert!(
        CLSID_AUDIO_REVERB
            == Guid {
                data1: 0x8bb7_778b,
                data2: 0x645b,
                data3: 0x4475,
                data4: [0x9a, 0x73, 0x1d, 0xe3, 0x17, 0x0b, 0xd3, 0xaf],
            }
    );
    assert!(
        CLSID_FX_REVERB
            == Guid {
                data1: 0x7d9a_ca56,
                data2: 0xcb68,
                data3: 0x4807,
                data4: [0xb6, 0x32, 0xb1, 0x37, 0x35, 0x2e, 0x85, 0x96],
            }
    );
    assert!(
        IID_IUNKNOWN
            == Guid {
                data1: 0,
                data2: 0,
                data3: 0,
                data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
            }
    );
    assert!(
        IID_IXAUDIO2
            == Guid {
                data1: 0x8bcf_1f58,
                data2: 0x9fe7,
                data3: 0x4583,
                data4: [0x8a, 0xc6, 0xe2, 0xad, 0xc4, 0x65, 0xc8, 0xbb],
            }
    );
    assert!(
        IID_IXAPO
            == Guid {
                data1: 0xa410_b984,
                data2: 0x9839,
                data3: 0x4819,
                data4: [0xa0, 0xbe, 0x28, 0x56, 0xae, 0x6b, 0x3a, 0xdb],
            }
    );
    assert!(
        IID_IXAPO_PARAMETERS
            == Guid {
                data1: 0x26d9_5c66,
                data2: 0x80f2,
                data3: 0x499a,
                data4: [0xad, 0x54, 0x5a, 0xe7, 0xf0, 0x1c, 0x6d, 0x98],
            }
    );
    assert!(
        IID_IXAPO27
            == Guid {
                data1: 0xa90b_c001,
                data2: 0xe897,
                data3: 0xe897,
                data4: [0x55, 0xe4, 0x9e, 0x47, 0, 0, 0, 0],
            }
    );
    assert!(
        IID_IXAPO27_PARAMETERS
            == Guid {
                data1: 0xa90b_c001,
                data2: 0xe897,
                data3: 0xe897,
                data4: [0x55, 0xe4, 0x9e, 0x47, 0, 0, 0, 1],
            }
    );
}

#[test]
fn export_table_matches_spec() {
    assert!(MODULE_NAME == "xaudio2_4.dll");
    assert!(EXPORTS.len() == 4);
    let expected = [
        ("DllCanUnloadNow", 0),
        ("DllGetClassObject", 3),
        ("DllRegisterServer", 0),
        ("DllUnregisterServer", 0),
    ];
    for (entry, (name, arg_count)) in EXPORTS.iter().zip(expected) {
        assert!(entry.name == name);
        assert!(entry.calling_convention == "stdcall");
        assert!(entry.arg_count == arg_count);
        assert!(entry.private);
        assert!(find_by_name(name).unwrap().name == name);
    }
    assert!(find_by_name("DllMissing").is_none());
}

#[test]
fn guid_equality_compares_every_field() {
    assert!(is_equal_guid(&CLSID_XAUDIO2, &CLSID_XAUDIO2));

    let mut guid = copy_guid(&CLSID_XAUDIO2);
    guid.data1 ^= 1;
    assert!(!is_equal_guid(&guid, &CLSID_XAUDIO2));
    let mut guid = copy_guid(&CLSID_XAUDIO2);
    guid.data2 ^= 1;
    assert!(!is_equal_guid(&guid, &CLSID_XAUDIO2));
    let mut guid = copy_guid(&CLSID_XAUDIO2);
    guid.data3 ^= 1;
    assert!(!is_equal_guid(&guid, &CLSID_XAUDIO2));
    let mut guid = copy_guid(&CLSID_XAUDIO2);
    guid.data4[0] ^= 1;
    assert!(!is_equal_guid(&guid, &CLSID_XAUDIO2));
    let mut guid = copy_guid(&CLSID_XAUDIO2);
    guid.data4[7] ^= 1;
    assert!(!is_equal_guid(&guid, &CLSID_XAUDIO2));
}

#[test]
fn class_object_resolves_supported_classes_and_rejects_unknown() {
    assert!(class_object(&CLSID_XAUDIO2) == Ok(ClassObject::XAudio2));
    assert!(
        class_object(&CLSID_AUDIO_VOLUME_METER) == Ok(ClassObject::Xapo(XapoClass::VolumeMeter))
    );
    assert!(class_object(&CLSID_AUDIO_REVERB) == Ok(ClassObject::Xapo(XapoClass::Reverb)));
    assert!(class_object(&CLSID_FX_REVERB) == Err(CLASS_E_CLASSNOTAVAILABLE));
}

#[test]
fn aggregation_and_create_instance_gates() {
    assert!(aggregation_gate(false) == Ok(()));
    assert!(aggregation_gate(true) == Err(CLASS_E_NOAGGREGATION));
    assert!(xaudio2_create_instance_gate(false) == Ok(()));
    assert!(xaudio2_create_instance_gate(true) == Err(CLASS_E_NOAGGREGATION));

    assert!(
        xapo_create_instance_class(&CLSID_AUDIO_VOLUME_METER, false) == Ok(XapoClass::VolumeMeter)
    );
    assert!(xapo_create_instance_class(&CLSID_AUDIO_REVERB, false) == Ok(XapoClass::Reverb));
    assert!(xapo_create_instance_class(&CLSID_XAUDIO2, false) == Err(E_INVALIDARG));
    assert!(xapo_create_instance_class(&CLSID_FX_REVERB, false) == Err(E_INVALIDARG));
    assert!(xapo_create_instance_class(&CLSID_FX_REVERB, true) == Err(CLASS_E_NOAGGREGATION));
}

#[test]
fn class_factory_lock_server_stubs_return_success() {
    assert!(xaudio2_cf_lock_server(false) == S_OK);
    assert!(xaudio2_cf_lock_server(true) == S_OK);
    assert!(xapo_cf_lock_server(false) == S_OK);
    assert!(xapo_cf_lock_server(true) == S_OK);
}

#[test]
fn query_interface_dispatch_matches_supported_iids() {
    assert!(xapo_query_interface(&IID_IUNKNOWN) == Ok(XapoInterface::Xapo));
    assert!(xapo_query_interface(&IID_IXAPO) == Ok(XapoInterface::Xapo));
    assert!(xapo_query_interface(&IID_IXAPO27) == Ok(XapoInterface::Xapo));
    assert!(xapo_query_interface(&IID_IXAPO_PARAMETERS) == Ok(XapoInterface::Parameters));
    assert!(xapo_query_interface(&IID_IXAPO27_PARAMETERS) == Ok(XapoInterface::Parameters));
    assert!(xapo_query_interface(&IID_IXAUDIO2) == Err(E_NOINTERFACE));

    assert!(xaudio2_query_interface(&IID_IUNKNOWN) == Ok(()));
    assert!(xaudio2_query_interface(&IID_IXAUDIO2) == Ok(()));
    assert!(xaudio2_query_interface(&IID_IXAPO) == Err(E_NOINTERFACE));
}

#[test]
fn hresult_helpers_cover_success_and_failure_values() {
    assert!(std::hint::black_box(S_OK) == 0);
    assert!(std::hint::black_box(S_FALSE) == 1);
    assert!(std::hint::black_box(E_NOTIMPL) == 0x8000_4001);
    assert!(std::hint::black_box(E_NOINTERFACE) == 0x8000_4002);
    assert!(std::hint::black_box(E_INVALIDARG) == 0x8007_0057);
    assert!(std::hint::black_box(CLASS_E_NOAGGREGATION) == 0x8004_0110);
    assert!(std::hint::black_box(CLASS_E_CLASSNOTAVAILABLE) == 0x8004_0111);
    assert!(std::hint::black_box(XAUDIO2_E_INVALID_CALL) == 0x8896_0001);
    assert!(!failed(S_OK));
    assert!(!failed(S_FALSE));
    assert!(!failed(0x7fff_ffff));
    assert!(failed(0x8000_0000));
    assert!(failed(E_NOTIMPL));
    assert!(failed(u32::MAX));
}

#[test]
fn frame_calculations_and_registration_status_match_stubs() {
    assert!(calc_input_frames(0) == 0);
    assert!(calc_input_frames(480) == 0);
    assert!(calc_input_frames(u32::MAX) == 0);
    assert!(calc_output_frames(0) == 0);
    assert!(calc_output_frames(480) == 0);
    assert!(calc_output_frames(u32::MAX) == 0);

    assert!(get_registration_properties_status(S_OK) == 0);
    assert!(get_registration_properties_status(S_FALSE) == 0);
    assert!(get_registration_properties_status(0x7fff_ffff) == 0);
    assert!(get_registration_properties_status(E_NOTIMPL) == E_NOTIMPL);
    assert!(get_registration_properties_status(0x8000_1234) == 0x8000_1234);
}

#[test]
fn engine_callback_registration_and_removal_cover_table_shapes() {
    let mut engine = Engine::default();
    assert!(engine.callbacks().is_empty());
    assert!(!engine.mastering_in_use());

    assert!(engine.register_for_callbacks(Some(1)) == S_OK);
    assert!(engine.callbacks() == [Some(1)]);
    assert!(engine.register_for_callbacks(Some(2)) == S_OK);
    assert!(engine.callbacks() == [Some(1), Some(2)]);
    assert!(engine.register_for_callbacks(Some(1)) == S_OK);
    assert!(engine.callbacks() == [Some(1), Some(2)]);
    assert!(engine.register_for_callbacks(None) == S_OK);
    assert!(engine.callbacks() == [Some(1), Some(2), None]);
    assert!(engine.register_for_callbacks(Some(3)) == S_OK);
    assert!(engine.callbacks() == [Some(1), Some(2), Some(3)]);

    engine.unregister_for_callbacks(Some(2));
    assert!(engine.callbacks() == [Some(1), Some(3), None]);
    engine.unregister_for_callbacks(Some(99));
    assert!(engine.callbacks() == [Some(1), Some(3), None]);
    engine.unregister_for_callbacks(None);
    assert!(engine.callbacks() == [Some(1), Some(3), None]);
    engine.unregister_for_callbacks(Some(3));
    assert!(engine.callbacks() == [Some(1), None, None]);
    engine.unregister_for_callbacks(None);
    assert!(engine.callbacks() == [Some(1), None, None]);

    let mut empty = Engine::default();
    empty.unregister_for_callbacks(Some(1));
    empty.unregister_for_callbacks(None);
    assert!(empty.callbacks().is_empty());
}

#[test]
fn engine_mastering_voice_is_a_single_use_latch() {
    let mut engine = Engine::default();
    assert!(engine.create_mastering_voice() == S_OK);
    assert!(engine.mastering_in_use());
    assert!(engine.create_mastering_voice() == XAUDIO2_E_INVALID_CALL);
    assert!(engine.mastering_in_use());
}
