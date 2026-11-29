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
    assert!(std::hint::black_box(XACT3_VER) == 0x0204);
    assert!(std::hint::black_box(XACTNOTIFICATIONTYPE_MAX) == 19);
    assert!(std::hint::black_box(LAST_XACT_NOTIFICATION_TYPE) == 15);
    assert!(std::hint::black_box(LAST_FACT_NOTIFICATION_TYPE) == 18);
    assert!(!std::hint::black_box(SUPPORTS_WAVE_APIS));

    assert!(
        CLSID_XACTENGINE
            == Guid {
                data1: 0xbc3e_0fc6,
                data2: 0x2e0d,
                data3: 0x4c45,
                data4: [0xbc, 0x61, 0xd9, 0xc3, 0x28, 0x31, 0x9b, 0xd8],
            }
    );
    assert!(
        IID_IXACTENGINE
            == Guid {
                data1: 0x43a0_d4a8,
                data2: 0x9387,
                data3: 0x4e06,
                data4: [0x94, 0x33, 0x65, 0x41, 0x8f, 0xe7, 0x0a, 0x67],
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
        IID_ICLASSFACTORY
            == Guid {
                data1: 1,
                data2: 0,
                data3: 0,
                data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
            }
    );
    assert!(CLSID_XACTENGINE != IID_IXACTENGINE);
}

#[test]
fn export_table_matches_spec() {
    assert!(MODULE_NAME == "xactengine2_4.dll");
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
    assert!(EXPORTS[0] != EXPORTS[1]);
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
fn notification_maps_cover_pre_0205_shift_and_unmapped_values() {
    for ty in 1..=11 {
        assert!(xact_notification_type_from_fact(ty) == ty);
        assert!(fact_notification_type_from_xact(ty) == ty);
    }

    assert!(xact_notification_type_from_fact(FACT_NOTIFICATION_WAVE_PREPARED) == 0);
    assert!(xact_notification_type_from_fact(FACT_NOTIFICATION_WAVE_PLAY) == 12);
    assert!(xact_notification_type_from_fact(FACT_NOTIFICATION_WAVE_STOP) == 13);
    assert!(xact_notification_type_from_fact(FACT_NOTIFICATION_WAVE_LOOPED) == 0);
    assert!(xact_notification_type_from_fact(FACT_NOTIFICATION_WAVE_DESTROYED) == 0);
    assert!(xact_notification_type_from_fact(FACT_NOTIFICATION_WAVE_BANK_PREPARED) == 14);
    assert!(
        xact_notification_type_from_fact(FACT_NOTIFICATION_WAVE_BANK_STREAMING_INVALID_CONTENT)
            == 15
    );

    assert!(fact_notification_type_from_xact(12) == FACT_NOTIFICATION_WAVE_PLAY);
    assert!(fact_notification_type_from_xact(13) == FACT_NOTIFICATION_WAVE_STOP);
    assert!(fact_notification_type_from_xact(14) == FACT_NOTIFICATION_WAVE_BANK_PREPARED);
    assert!(
        fact_notification_type_from_xact(15)
            == FACT_NOTIFICATION_WAVE_BANK_STREAMING_INVALID_CONTENT
    );

    for ty in 0..=u8::MAX {
        let mapped_fact = fact_notification_type_from_xact(ty);
        if (1..=15).contains(&ty) {
            assert!(xact_notification_type_from_fact(mapped_fact) == ty);
        } else {
            assert!(mapped_fact == 0);
        }

        let mapped_xact = xact_notification_type_from_fact(ty);
        if matches!(ty, 1..=11 | 13 | 14 | 17 | 18) {
            assert!(fact_notification_type_from_xact(mapped_xact) == ty);
        } else {
            assert!(mapped_xact == 0);
        }
    }
}

#[test]
fn notify_flags_and_copied_fields_cover_all_fact_types() {
    for ty in 0..=u8::MAX {
        let expected = match ty {
            1 | 2 | 3 | 4 | 5 | 8 => NOTIFY_SOUND_BANK | NOTIFY_CUE_INDEX | NOTIFY_CUE,
            6 => NOTIFY_SOUND_BANK,
            7 | 17 | 18 => NOTIFY_WAVE_BANK,
            13..=15 => {
                NOTIFY_SOUND_BANK | NOTIFY_CUE_INDEX | NOTIFY_CUE | NOTIFY_WAVE_BANK | NOTIFY_WAVE
            }
            12 | 16 => NOTIFY_WAVE_BANK | NOTIFY_WAVE_INDEX | NOTIFY_WAVE,
            _ => 0,
        };
        assert!(notify_flags(ty) == expected);
        assert!(copied_notify_flags(ty) == (expected & !(NOTIFY_WAVE_INDEX | NOTIFY_WAVE)));
    }
}

#[test]
fn notification_registration_gates_match_xact_ranges() {
    assert!(register_notification_gate(0) == Err(E_INVALIDARG));
    assert!(unregister_notification_gate(0).is_none());

    for ty in 1..=LAST_XACT_NOTIFICATION_TYPE {
        let expected = fact_notification_type_from_xact(ty);
        assert!(register_notification_gate(ty) == Ok(expected));
        assert!(unregister_notification_gate(ty) == Some(expected));
    }

    for ty in (LAST_XACT_NOTIFICATION_TYPE + 1)..=u8::MAX {
        assert!(register_notification_gate(ty) == Err(E_INVALIDARG));
        assert!(unregister_notification_gate(ty).is_none());
    }
}

#[test]
fn class_factory_and_engine_dispatch_match_wine() {
    assert!(dll_get_class_object(&CLSID_XACTENGINE, &IID_IUNKNOWN) == Ok(()));
    assert!(dll_get_class_object(&CLSID_XACTENGINE, &IID_ICLASSFACTORY) == Ok(()));
    assert!(dll_get_class_object(&CLSID_XACTENGINE, &IID_IXACTENGINE) == Err(E_NOINTERFACE));
    assert!(
        dll_get_class_object(&IID_IXACTENGINE, &IID_ICLASSFACTORY)
            == Err(CLASS_E_CLASSNOTAVAILABLE)
    );

    assert!(class_factory_add_ref() == 2);
    assert!(class_factory_release() == 1);
    assert!(class_factory_lock_server(false) == S_OK);
    assert!(class_factory_lock_server(true) == S_OK);

    assert!(
        class_factory_create_instance_gate(true, &IID_IXACTENGINE) == Err(CLASS_E_NOAGGREGATION)
    );
    assert!(class_factory_create_instance_gate(false, &IID_IUNKNOWN) == Ok(()));
    assert!(class_factory_create_instance_gate(false, &IID_IXACTENGINE) == Ok(()));
    assert!(class_factory_create_instance_gate(false, &IID_ICLASSFACTORY) == Err(E_NOINTERFACE));
}

#[test]
fn hresult_initialize_and_cue_stubs_match_wine() {
    assert!(!failed(S_OK));
    assert!(!failed(0x7fff_ffff));
    assert!(failed(E_NOTIMPL));
    assert!(failed(E_NOINTERFACE));
    assert!(failed(E_FAIL));
    assert!(failed(E_INVALIDARG));
    assert!(failed(CLASS_E_NOAGGREGATION));
    assert!(failed(CLASS_E_CLASSNOTAVAILABLE));

    assert!(initialize_status(0) == S_OK);
    assert!(initialize_status(1) == E_FAIL);
    assert!(initialize_status(u32::MAX) == E_FAIL);

    assert!(cue_get_channel_map_stub() == E_NOTIMPL);
    assert!(cue_set_channel_map_stub() == E_NOTIMPL);
    assert!(cue_get_channel_volume_stub() == E_NOTIMPL);
    assert!(cue_set_channel_volume_stub() == E_NOTIMPL);
}
