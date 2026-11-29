use super::*;

fn guid_copy(guid: &Guid) -> Guid {
    Guid {
        data1: guid.data1,
        data2: guid.data2,
        data3: guid.data3,
        data4: guid.data4,
    }
}

#[test]
fn version_and_exports_match_spec() {
    assert_eq!(XAUDIO2_VER, 5);
    assert_eq!(XAUDIO2_MAX_LOOP_COUNT, 254);
    assert_eq!(XAUDIO2_LOOP_INFINITE, 255);
    assert_eq!(MODULE_NAME, "xaudio2_5.dll");
    assert_eq!(EXPORTS.len(), 4);

    assert!(
        EXPORTS[0]
            == ExportEntry {
                name: "DllCanUnloadNow",
                calling_convention: "stdcall",
                arg_count: 0,
                private: true,
            }
    );
    assert!(
        EXPORTS[1]
            == ExportEntry {
                name: "DllGetClassObject",
                calling_convention: "stdcall",
                arg_count: 3,
                private: true,
            }
    );
    assert!(
        EXPORTS[2]
            == ExportEntry {
                name: "DllRegisterServer",
                calling_convention: "stdcall",
                arg_count: 0,
                private: true,
            }
    );
    assert!(
        EXPORTS[3]
            == ExportEntry {
                name: "DllUnregisterServer",
                calling_convention: "stdcall",
                arg_count: 0,
                private: true,
            }
    );

    assert!(find_by_name("DllCanUnloadNow").unwrap() == &EXPORTS[0]);
    assert!(find_by_name("DllGetClassObject").unwrap() == &EXPORTS[1]);
    assert!(find_by_name("DllRegisterServer").unwrap() == &EXPORTS[2]);
    assert!(find_by_name("DllUnregisterServer").unwrap() == &EXPORTS[3]);
    assert!(find_by_name("missing").is_none());
}

#[test]
fn guid_constants_are_pinned() {
    assert!(
        CLSID_XAUDIO2
            == Guid {
                data1: 0x4c9b_6dde,
                data2: 0x6809,
                data3: 0x46e6,
                data4: [0xa2, 0x78, 0x9b, 0x6a, 0x97, 0x58, 0x86, 0x70],
            }
    );
    assert!(
        CLSID_AUDIO_VOLUME_METER
            == Guid {
                data1: 0x2139_e6da,
                data2: 0xc341,
                data3: 0x4774,
                data4: [0x9a, 0xc3, 0xb4, 0xe0, 0x26, 0x34, 0x7f, 0x64],
            }
    );
    assert!(
        CLSID_AUDIO_REVERB
            == Guid {
                data1: 0xd06d_f0d0,
                data2: 0x8518,
                data3: 0x441e,
                data4: [0x82, 0x2f, 0x54, 0x51, 0xd5, 0xc5, 0x95, 0xb8],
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
fn guid_equality_checks_all_fields() {
    assert!(is_equal_guid(&CLSID_XAUDIO2, &CLSID_XAUDIO2));

    let mut changed = guid_copy(&CLSID_XAUDIO2);
    changed.data1 ^= 1;
    assert!(!is_equal_guid(&changed, &CLSID_XAUDIO2));

    let mut changed = guid_copy(&CLSID_XAUDIO2);
    changed.data2 ^= 1;
    assert!(!is_equal_guid(&changed, &CLSID_XAUDIO2));

    let mut changed = guid_copy(&CLSID_XAUDIO2);
    changed.data3 ^= 1;
    assert!(!is_equal_guid(&changed, &CLSID_XAUDIO2));

    let mut changed = guid_copy(&CLSID_XAUDIO2);
    changed.data4[0] ^= 1;
    assert!(!is_equal_guid(&changed, &CLSID_XAUDIO2));

    let mut changed = guid_copy(&CLSID_XAUDIO2);
    changed.data4[7] ^= 1;
    assert!(!is_equal_guid(&changed, &CLSID_XAUDIO2));
}

#[test]
fn hresult_constants_and_sign_test_are_correct() {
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
    assert!(failed(0xffff_ffff));
}

#[test]
fn class_object_and_factory_dispatch_cover_known_and_unknown_ids() {
    assert!(class_object(&CLSID_XAUDIO2) == Ok(ClassObject::XAudio2));
    assert!(
        class_object(&CLSID_AUDIO_VOLUME_METER) == Ok(ClassObject::Xapo(XapoClass::VolumeMeter))
    );
    assert!(class_object(&CLSID_AUDIO_REVERB) == Ok(ClassObject::Xapo(XapoClass::Reverb)));

    let zero = Guid {
        data1: 0,
        data2: 0,
        data3: 0,
        data4: [0; 8],
    };
    assert!(class_object(&zero) == Err(CLASS_E_CLASSNOTAVAILABLE));
    assert!(class_object(&IID_IXAUDIO2) == Err(CLASS_E_CLASSNOTAVAILABLE));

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

    assert_eq!(xaudio2_cf_lock_server(false), S_OK);
    assert_eq!(xaudio2_cf_lock_server(true), S_OK);
    assert_eq!(xapo_cf_lock_server(false), S_OK);
    assert_eq!(xapo_cf_lock_server(true), S_OK);
}

#[test]
fn interface_dispatch_and_xapo_helpers_cover_success_and_failure() {
    assert!(xapo_query_interface(&IID_IUNKNOWN) == Ok(XapoInterface::Xapo));
    assert!(xapo_query_interface(&IID_IXAPO) == Ok(XapoInterface::Xapo));
    assert!(xapo_query_interface(&IID_IXAPO27) == Ok(XapoInterface::Xapo));
    assert!(xapo_query_interface(&IID_IXAPO_PARAMETERS) == Ok(XapoInterface::Parameters));
    assert!(xapo_query_interface(&IID_IXAPO27_PARAMETERS) == Ok(XapoInterface::Parameters));
    assert!(xapo_query_interface(&CLSID_XAUDIO2) == Err(E_NOINTERFACE));

    assert!(xaudio2_query_interface(&IID_IUNKNOWN) == Ok(()));
    assert!(xaudio2_query_interface(&IID_IXAUDIO2) == Ok(()));
    assert!(xaudio2_query_interface(&IID_IXAPO) == Err(E_NOINTERFACE));

    assert_eq!(calc_input_frames(0), 0);
    assert_eq!(calc_input_frames(480), 0);
    assert_eq!(calc_output_frames(u32::MAX), 0);
    assert_eq!(get_registration_properties_status(S_OK), 0);
    assert_eq!(get_registration_properties_status(S_FALSE), 0);
    assert_eq!(get_registration_properties_status(E_NOTIMPL), E_NOTIMPL);
    assert_eq!(get_registration_properties_status(0x8000_1234), 0x8000_1234);
}

#[test]
fn engine_registers_reuses_removes_and_shifts_callback_slots() {
    let mut engine = Engine::default();
    assert!(engine.callbacks().is_empty());
    assert!(!engine.mastering_in_use());

    assert_eq!(engine.register_for_callbacks(Some(1)), S_OK);
    assert_eq!(engine.register_for_callbacks(Some(2)), S_OK);
    assert_eq!(engine.register_for_callbacks(Some(1)), S_OK);
    assert_eq!(engine.callbacks(), &[Some(1), Some(2)]);

    engine.unregister_for_callbacks(Some(1));
    assert_eq!(engine.callbacks(), &[Some(2), None]);
    assert_eq!(engine.register_for_callbacks(Some(3)), S_OK);
    assert_eq!(engine.register_for_callbacks(Some(4)), S_OK);
    assert_eq!(engine.register_for_callbacks(None), S_OK);
    assert_eq!(engine.callbacks(), &[Some(2), Some(3), Some(4), None]);
    assert_eq!(engine.register_for_callbacks(Some(5)), S_OK);
    assert_eq!(engine.callbacks(), &[Some(2), Some(3), Some(4), Some(5)]);

    engine.unregister_for_callbacks(Some(3));
    assert_eq!(engine.callbacks(), &[Some(2), Some(4), Some(5), None]);
    engine.unregister_for_callbacks(Some(5));
    assert_eq!(engine.callbacks(), &[Some(2), Some(4), None, None]);
    engine.unregister_for_callbacks(None);
    assert_eq!(engine.callbacks(), &[Some(2), Some(4), None, None]);
    engine.unregister_for_callbacks(Some(99));
    assert_eq!(engine.callbacks(), &[Some(2), Some(4), None, None]);

    let mut empty = Engine::default();
    empty.unregister_for_callbacks(Some(1));
    empty.unregister_for_callbacks(None);
    assert!(empty.callbacks().is_empty());
}

#[test]
fn engine_mastering_voice_is_latched_per_instance() {
    let mut engine = Engine::default();
    assert!(!engine.mastering_in_use());
    assert_eq!(engine.create_mastering_voice(), S_OK);
    assert!(engine.mastering_in_use());
    assert_eq!(engine.create_mastering_voice(), XAUDIO2_E_INVALID_CALL);
    assert_eq!(Engine::default().create_mastering_voice(), S_OK);
}
