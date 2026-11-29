use super::*;

fn guid(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Guid {
    Guid {
        data1,
        data2,
        data3,
        data4,
    }
}

#[test]
fn version_and_guid_constants_match_xaudio2_0() {
    assert_eq!(XAUDIO2_VER, 0);
    assert_eq!(XAUDIO2_MAX_LOOP_COUNT, 0x10_0000);
    assert_eq!(XAUDIO2_LOOP_INFINITE, u32::MAX);
    assert!(is_equal_guid(
        &CLSID_XAUDIO2,
        &guid(
            0xfac2_3f48,
            0x31f5,
            0x45a8,
            [0xb4, 0x9b, 0x52, 0x25, 0xd6, 0x14, 0x01, 0xaa]
        )
    ));
    assert!(is_equal_guid(
        &CLSID_AUDIO_VOLUME_METER,
        &guid(
            0xc0c5_6f46,
            0x29b1,
            0x44e9,
            [0x99, 0x39, 0xa3, 0x2c, 0xe8, 0x68, 0x67, 0xe2]
        )
    ));
    assert!(is_equal_guid(
        &CLSID_AUDIO_REVERB,
        &guid(
            0x6f6e_a3a9,
            0x2cf5,
            0x41cf,
            [0x91, 0xc1, 0x21, 0x70, 0xb1, 0x54, 0x00, 0x63]
        )
    ));
    assert!(is_equal_guid(
        &CLSID_FX_REVERB,
        &guid(
            0x7d9a_ca56,
            0xcb68,
            0x4807,
            [0xb6, 0x32, 0xb1, 0x37, 0x35, 0x2e, 0x85, 0x96]
        )
    ));
}

#[test]
fn guid_equality_checks_every_field() {
    let original = guid(
        CLSID_XAUDIO2.data1,
        CLSID_XAUDIO2.data2,
        CLSID_XAUDIO2.data3,
        CLSID_XAUDIO2.data4,
    );
    assert!(is_equal_guid(&CLSID_XAUDIO2, &original));
    let mut different = guid(
        original.data1,
        original.data2,
        original.data3,
        original.data4,
    );
    different.data1 ^= 1;
    assert!(!is_equal_guid(&CLSID_XAUDIO2, &different));
    let mut different = guid(
        original.data1,
        original.data2,
        original.data3,
        original.data4,
    );
    different.data2 ^= 1;
    assert!(!is_equal_guid(&CLSID_XAUDIO2, &different));
    let mut different = guid(
        original.data1,
        original.data2,
        original.data3,
        original.data4,
    );
    different.data3 ^= 1;
    assert!(!is_equal_guid(&CLSID_XAUDIO2, &different));
    let mut different = guid(
        original.data1,
        original.data2,
        original.data3,
        original.data4,
    );
    different.data4[0] ^= 1;
    assert!(!is_equal_guid(&CLSID_XAUDIO2, &different));
    let mut different = guid(
        original.data1,
        original.data2,
        original.data3,
        original.data4,
    );
    different.data4[7] ^= 1;
    assert!(!is_equal_guid(&CLSID_XAUDIO2, &different));
}

#[test]
fn export_table_matches_spec_and_name_lookup() {
    assert_eq!(MODULE_NAME, "xaudio2_0.dll");
    assert_eq!(EXPORTS.len(), 4);
    let expected = [
        ("DllCanUnloadNow", 0),
        ("DllGetClassObject", 3),
        ("DllRegisterServer", 0),
        ("DllUnregisterServer", 0),
    ];
    for (index, (name, args)) in expected.iter().enumerate() {
        let entry = &EXPORTS[index];
        assert_eq!(entry.name, *name);
        assert_eq!(entry.calling_convention, "stdcall");
        assert_eq!(entry.arg_count, *args);
        assert!(entry.private);
        let found = find_by_name(name);
        assert!(found.is_some());
        let found = found.unwrap();
        assert_eq!(found.name, *name);
        assert_eq!(found.arg_count, *args);
    }
    assert!(find_by_name("MissingExport").is_none());
}

#[test]
fn status_helpers_and_frame_calculations_cover_success_and_failure() {
    assert_eq!(S_OK, 0);
    assert_eq!(S_FALSE, 1);
    assert_eq!(E_NOTIMPL, 0x8000_4001);
    assert_eq!(E_NOINTERFACE, 0x8000_4002);
    assert_eq!(E_INVALIDARG, 0x8007_0057);
    assert_eq!(CLASS_E_NOAGGREGATION, 0x8004_0110);
    assert_eq!(CLASS_E_CLASSNOTAVAILABLE, 0x8004_0111);
    assert_eq!(XAUDIO2_E_INVALID_CALL, 0x8896_0001);
    assert!(!failed(S_OK));
    assert!(!failed(S_FALSE));
    assert!(!failed(0x7fff_ffff));
    assert!(failed(0x8000_0000));
    assert!(failed(E_NOTIMPL));
    assert!(failed(u32::MAX));
    assert_eq!(calc_input_frames(0), 0);
    assert_eq!(calc_input_frames(u32::MAX), 0);
    assert_eq!(calc_output_frames(0), 0);
    assert_eq!(calc_output_frames(u32::MAX), 0);
    assert_eq!(get_registration_properties_status(S_OK), 0);
    assert_eq!(get_registration_properties_status(S_FALSE), 0);
    assert_eq!(get_registration_properties_status(0x7fff_ffff), 0);
    assert_eq!(get_registration_properties_status(E_NOTIMPL), E_NOTIMPL);
    assert_eq!(get_registration_properties_status(0x8000_1234), 0x8000_1234);
}

#[test]
fn class_factories_and_aggregation_gates_cover_every_route() {
    assert!(class_object(&CLSID_XAUDIO2) == Ok(ClassObject::XAudio2));
    assert!(
        class_object(&CLSID_AUDIO_VOLUME_METER) == Ok(ClassObject::Xapo(XapoClass::VolumeMeter))
    );
    assert!(class_object(&CLSID_AUDIO_REVERB) == Ok(ClassObject::Xapo(XapoClass::Reverb)));
    let unknown = guid(0, 0, 0, [0; 8]);
    assert!(class_object(&unknown) == Err(CLASS_E_CLASSNOTAVAILABLE));
    assert!(aggregation_gate(false) == Ok(()));
    assert!(aggregation_gate(true) == Err(CLASS_E_NOAGGREGATION));
    assert!(xaudio2_create_instance_gate(false) == Ok(()));
    assert!(xaudio2_create_instance_gate(true) == Err(CLASS_E_NOAGGREGATION));
    assert!(
        xapo_create_instance_class(&CLSID_AUDIO_VOLUME_METER, false) == Ok(XapoClass::VolumeMeter)
    );
    assert!(xapo_create_instance_class(&CLSID_AUDIO_REVERB, false) == Ok(XapoClass::Reverb));
    assert!(xapo_create_instance_class(&CLSID_XAUDIO2, false) == Err(E_INVALIDARG));
    assert!(xapo_create_instance_class(&CLSID_FX_REVERB, true) == Err(CLASS_E_NOAGGREGATION));
    assert!(xapo_create_instance_class(&CLSID_FX_REVERB, false) == Err(E_INVALIDARG));
    assert_eq!(xaudio2_cf_lock_server(false), S_OK);
    assert_eq!(xaudio2_cf_lock_server(true), S_OK);
    assert_eq!(xapo_cf_lock_server(false), S_OK);
    assert_eq!(xapo_cf_lock_server(true), S_OK);
}

#[test]
fn interface_constants_and_dispatch_cover_all_supported_iids() {
    assert!(is_equal_guid(
        &IID_IUNKNOWN,
        &guid(0, 0, 0, [0xc0, 0, 0, 0, 0, 0, 0, 0x46])
    ));
    assert!(is_equal_guid(
        &IID_IXAUDIO2,
        &guid(
            0x8bcf_1f58,
            0x9fe7,
            0x4583,
            [0x8a, 0xc6, 0xe2, 0xad, 0xc4, 0x65, 0xc8, 0xbb]
        )
    ));
    assert!(is_equal_guid(
        &IID_IXAPO,
        &guid(
            0xa410_b984,
            0x9839,
            0x4819,
            [0xa0, 0xbe, 0x28, 0x56, 0xae, 0x6b, 0x3a, 0xdb]
        )
    ));
    assert!(is_equal_guid(
        &IID_IXAPO_PARAMETERS,
        &guid(
            0x26d9_5c66,
            0x80f2,
            0x499a,
            [0xad, 0x54, 0x5a, 0xe7, 0xf0, 0x1c, 0x6d, 0x98]
        )
    ));
    assert!(is_equal_guid(
        &IID_IXAPO27,
        &guid(
            0xa90b_c001,
            0xe897,
            0xe897,
            [0x55, 0xe4, 0x9e, 0x47, 0, 0, 0, 0]
        )
    ));
    assert!(is_equal_guid(
        &IID_IXAPO27_PARAMETERS,
        &guid(
            0xa90b_c001,
            0xe897,
            0xe897,
            [0x55, 0xe4, 0x9e, 0x47, 0, 0, 0, 1]
        )
    ));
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
fn engine_callback_table_and_mastering_latch_cover_all_transitions() {
    let mut engine = Engine::default();
    assert!(engine.callbacks().is_empty());
    assert!(!engine.mastering_in_use());
    assert_eq!(engine.register_for_callbacks(Some(1)), S_OK);
    assert_eq!(engine.register_for_callbacks(Some(1)), S_OK);
    assert!(engine.callbacks() == &[Some(1)]);
    assert_eq!(engine.register_for_callbacks(Some(2)), S_OK);
    assert_eq!(engine.register_for_callbacks(Some(3)), S_OK);
    assert!(engine.callbacks() == &[Some(1), Some(2), Some(3)]);
    assert_eq!(engine.register_for_callbacks(None), S_OK);
    assert!(engine.callbacks() == &[Some(1), Some(2), Some(3), None]);
    engine.unregister_for_callbacks(Some(2));
    assert!(engine.callbacks() == &[Some(1), Some(3), None, None]);
    assert_eq!(engine.register_for_callbacks(Some(4)), S_OK);
    assert!(engine.callbacks() == &[Some(1), Some(3), Some(4), None]);
    engine.unregister_for_callbacks(Some(99));
    assert!(engine.callbacks() == &[Some(1), Some(3), Some(4), None]);
    engine.unregister_for_callbacks(None);
    assert!(engine.callbacks() == &[Some(1), Some(3), Some(4), None]);
    engine.unregister_for_callbacks(Some(1));
    assert!(engine.callbacks() == &[Some(3), Some(4), None, None]);
    engine.unregister_for_callbacks(Some(4));
    assert!(engine.callbacks() == &[Some(3), None, None, None]);
    let mut empty = Engine::default();
    empty.unregister_for_callbacks(Some(1));
    empty.unregister_for_callbacks(None);
    assert!(empty.callbacks().is_empty());
    assert_eq!(engine.create_mastering_voice(), S_OK);
    assert!(engine.mastering_in_use());
    assert_eq!(engine.create_mastering_voice(), XAUDIO2_E_INVALID_CALL);
    let mut fresh = Engine::default();
    assert_eq!(fresh.create_mastering_voice(), S_OK);
}
