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
    assert!(std::hint::black_box(XACT3_VER) == 0x0303);
    assert!(std::hint::black_box(XACT_CONTENT_VERSION) == 46);
    assert!(std::hint::black_box(XACT_ENGINE_LOOKAHEAD_DEFAULT) == 250);
    assert!(std::hint::black_box(XACTNOTIFICATIONTYPE_MAX) == 19);
    assert!(std::hint::black_box(SUPPORTS_WAVE_PROPERTIES));
    assert!(std::hint::black_box(USES_XACT3_INTERFACES));
    assert!(!std::hint::black_box(SUPPORTS_CUE_OUTPUT_VOICES));

    assert!(
        CLSID_XACTENGINE
            == Guid {
                data1: 0x94c1_affa,
                data2: 0x66e7,
                data3: 0x4961,
                data4: [0x95, 0x21, 0xcf, 0xde, 0xf3, 0x12, 0x8d, 0x4f],
            }
    );
    assert!(
        IID_IXACT3_ENGINE
            == Guid {
                data1: 0xe72c_1b9a,
                data2: 0xd717,
                data3: 0x41c0,
                data4: [0x81, 0xa6, 0x50, 0xeb, 0x56, 0xe8, 0x06, 0x49],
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
        IID_ICLASS_FACTORY
            == Guid {
                data1: 1,
                data2: 0,
                data3: 0,
                data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
            }
    );

    assert!(std::hint::black_box(S_OK) == 0);
    assert!(std::hint::black_box(E_NOTIMPL) == 0x8000_4001);
    assert!(std::hint::black_box(E_NOINTERFACE) == 0x8000_4002);
    assert!(std::hint::black_box(E_FAIL) == 0x8000_4005);
    assert!(std::hint::black_box(E_INVALIDARG) == 0x8007_0057);
    assert!(std::hint::black_box(CLASS_E_NOAGGREGATION) == 0x8004_0110);
    assert!(std::hint::black_box(CLASS_E_CLASSNOTAVAILABLE) == 0x8004_0111);
}

#[test]
fn export_table_matches_spec() {
    assert!(MODULE_NAME == "xactengine3_3.dll");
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
        assert!(find_by_name(name).unwrap() == entry);
    }
    assert!(find_by_name("DllMissing").is_none());
}

#[test]
fn guid_equality_compares_every_field() {
    assert!(is_equal_guid(&CLSID_XACTENGINE, &CLSID_XACTENGINE));

    let mut guid = copy_guid(&CLSID_XACTENGINE);
    guid.data1 ^= 1;
    assert!(!is_equal_guid(&guid, &CLSID_XACTENGINE));
    let mut guid = copy_guid(&CLSID_XACTENGINE);
    guid.data2 ^= 1;
    assert!(!is_equal_guid(&guid, &CLSID_XACTENGINE));
    let mut guid = copy_guid(&CLSID_XACTENGINE);
    guid.data3 ^= 1;
    assert!(!is_equal_guid(&guid, &CLSID_XACTENGINE));
    let mut guid = copy_guid(&CLSID_XACTENGINE);
    guid.data4[0] ^= 1;
    assert!(!is_equal_guid(&guid, &CLSID_XACTENGINE));
    let mut guid = copy_guid(&CLSID_XACTENGINE);
    guid.data4[7] ^= 1;
    assert!(!is_equal_guid(&guid, &CLSID_XACTENGINE));
}

#[test]
fn notification_maps_and_flags_match_wine() {
    let all_notify = NOTIFY_SOUND_BANK
        | NOTIFY_WAVE_BANK
        | NOTIFY_CUE
        | NOTIFY_WAVE
        | NOTIFY_CUE_INDEX
        | NOTIFY_WAVE_INDEX;
    assert!(all_notify == 0x3f);

    for ty in 0..=255u8 {
        let expected = if (1..=18).contains(&ty) { ty } else { 0 };
        assert!(xact_notification_type_from_fact(ty) == expected);
        assert!(fact_notification_type_from_xact(ty) == expected);
        assert!(notify_flags(ty) & !all_notify == 0);
    }

    for ty in [1u8, 2, 3, 4, 5, 8] {
        assert!(notify_flags(ty) == NOTIFY_SOUND_BANK | NOTIFY_CUE_INDEX | NOTIFY_CUE);
    }
    for ty in [7u8, 17, 18] {
        assert!(notify_flags(ty) == NOTIFY_WAVE_BANK);
    }
    assert!(notify_flags(6) == NOTIFY_SOUND_BANK);
    for ty in [13u8, 14, 15] {
        assert!(notify_flags(ty) == all_notify & !NOTIFY_WAVE_INDEX);
    }
    for ty in [12u8, 16] {
        assert!(notify_flags(ty) == NOTIFY_WAVE_BANK | NOTIFY_WAVE_INDEX | NOTIFY_WAVE);
    }
    for ty in [0u8, 9, 10, 11, 19, 255] {
        assert!(notify_flags(ty) == 0);
    }
}

#[test]
fn callback_payload_and_notification_contexts_behave_as_expected() {
    assert!(notification_callback_payload(7) == Some(NotificationPayload::WaveBank));
    assert!(notification_callback_payload(17) == Some(NotificationPayload::WaveBank));
    assert!(notification_callback_payload(6) == Some(NotificationPayload::SoundBank));
    for ty in 12u8..=16 {
        assert!(notification_callback_payload(ty) == Some(NotificationPayload::Wave));
    }
    for ty in 1u8..=4 {
        assert!(notification_callback_payload(ty) == Some(NotificationPayload::Cue));
    }
    for ty in [0u8, 5, 8, 9, 10, 11, 18, 19, 255] {
        assert!(notification_callback_payload(ty).is_none());
    }

    let mut contexts = NotificationContexts::new();
    let other = NotificationContexts::new();
    let defaulted = NotificationContexts::default();
    assert!(contexts == other);
    assert!(defaulted == other);
    assert!(contexts.register(0, Some(10)) == E_INVALIDARG);
    assert!(contexts.register(19, Some(10)) == E_INVALIDARG);
    assert!(contexts.register(1, Some(0x1234)) == S_OK);
    assert!(contexts.register(18, Some(0x5678)) == S_OK);
    assert!(contexts != other);
    assert!(contexts.context(1) == Some(0x1234));
    assert!(contexts.context(18) == Some(0x5678));
    assert!(contexts.context(2).is_none());
    assert!(contexts.context(19).is_none());

    assert!(!should_forward_unregister_notification(0));
    assert!(should_forward_unregister_notification(1));
    assert!(should_forward_unregister_notification(18));
    assert!(!should_forward_unregister_notification(19));
}

#[test]
fn com_gates_initialize_and_lookup_compare_work() {
    assert!(class_factory_add_ref() == 2);
    assert!(class_factory_release() == 1);
    assert!(class_factory_lock_server(false) == S_OK);
    assert!(class_factory_lock_server(true) == S_OK);

    assert!(class_factory_query_interface(&IID_IUNKNOWN) == Ok(()));
    assert!(class_factory_query_interface(&IID_ICLASS_FACTORY) == Ok(()));
    assert!(class_factory_query_interface(&IID_IXACT3_ENGINE) == Err(E_NOINTERFACE));

    assert!(engine_query_interface(&IID_IUNKNOWN) == Ok(()));
    assert!(engine_query_interface(&IID_IXACT3_ENGINE) == Ok(()));
    assert!(engine_query_interface(&IID_ICLASS_FACTORY) == Err(E_NOINTERFACE));

    assert!(create_instance_gate(true, &IID_IXACT3_ENGINE) == Err(CLASS_E_NOAGGREGATION));
    assert!(create_instance_gate(false, &IID_IXACT3_ENGINE) == Ok(()));
    assert!(create_instance_gate(false, &IID_ICLASS_FACTORY) == Err(E_NOINTERFACE));

    assert!(dll_get_class_object(&CLSID_XACTENGINE, &IID_ICLASS_FACTORY) == Ok(()));
    assert!(dll_get_class_object(&CLSID_XACTENGINE, &IID_IXACT3_ENGINE) == Err(E_NOINTERFACE));
    assert!(
        dll_get_class_object(&IID_IXACT3_ENGINE, &IID_ICLASS_FACTORY)
            == Err(CLASS_E_CLASSNOTAVAILABLE)
    );

    assert!(initialize_xaudio2_fixme_flags(false, false) == (false, false));
    assert!(initialize_xaudio2_fixme_flags(false, true) == (false, false));
    assert!(initialize_xaudio2_fixme_flags(true, false) == (true, false));
    assert!(initialize_xaudio2_fixme_flags(true, true) == (true, true));

    assert!(initialize_status(0) == S_OK);
    assert!(initialize_status(1) == E_FAIL);
    assert!(initialize_status(u32::MAX) == E_FAIL);

    assert!(wrapper_lookup_compare(1, 2) == -1);
    assert!(wrapper_lookup_compare(2, 2) == 0);
    assert!(wrapper_lookup_compare(3, 2) == 1);
}
