use super::*;

const ALL_NOTIFY: u32 = NOTIFY_SOUND_BANK
    | NOTIFY_WAVE_BANK
    | NOTIFY_CUE
    | NOTIFY_WAVE
    | NOTIFY_CUE_INDEX
    | NOTIFY_WAVE_INDEX;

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
    assert_eq!(std::hint::black_box(XACT3_VER), 0x0305);
    assert_eq!(std::hint::black_box(XACTNOTIFICATIONTYPE_MAX), 19);
    assert!(std::hint::black_box(HAS_CUE_OUTPUT_VOICES));
    assert_eq!(std::hint::black_box(CUE_VTBL_METHOD_COUNT), 12);

    assert!(
        CLSID_XACTENGINE
            == Guid {
                data1: 0x074b_110f,
                data2: 0x7f58,
                data3: 0x4743,
                data4: [0xae, 0xa5, 0x12, 0xf1, 0x5b, 0x50, 0x74, 0xed],
            }
    );
    assert!(
        IID_IXACT3ENGINE
            == Guid {
                data1: 0xb1ee_676a,
                data2: 0xd9cd,
                data3: 0x4d2a,
                data4: [0x89, 0xa8, 0xfa, 0x53, 0xeb, 0x9e, 0x48, 0x0b],
            }
    );
    assert!(
        IID_IUNKNOWN
            == Guid {
                data1: 0x0000_0000,
                data2: 0x0000,
                data3: 0x0000,
                data4: [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
            }
    );
    assert!(
        IID_ICLASSFACTORY
            == Guid {
                data1: 0x0000_0001,
                data2: 0x0000,
                data3: 0x0000,
                data4: [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
            }
    );
}

#[test]
fn export_table_matches_spec() {
    assert!(MODULE_NAME == "xactengine3_5.dll");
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

    let base = ExportEntry {
        name: "DllCanUnloadNow",
        calling_convention: "stdcall",
        arg_count: 0,
        private: true,
    };
    assert!(base == EXPORTS[0]);
    assert!(
        base != ExportEntry {
            name: "Other",
            ..base
        }
    );
    assert!(
        base != ExportEntry {
            calling_convention: "cdecl",
            ..base
        }
    );
    assert!(
        base != ExportEntry {
            arg_count: 1,
            ..base
        }
    );
    assert!(
        base != ExportEntry {
            private: false,
            ..base
        }
    );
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
fn notify_bits_are_distinct_and_cover_six_bits() {
    assert_eq!(std::hint::black_box(ALL_NOTIFY), 0x3f);
    assert!(NOTIFY_SOUND_BANK.count_ones() == 1);
    assert!(NOTIFY_WAVE_BANK.count_ones() == 1);
    assert!(NOTIFY_CUE.count_ones() == 1);
    assert!(NOTIFY_WAVE.count_ones() == 1);
    assert!(NOTIFY_CUE_INDEX.count_ones() == 1);
    assert!(NOTIFY_WAVE_INDEX.count_ones() == 1);
}

#[test]
fn notification_maps_are_identity_on_one_to_eighteen() {
    for ty in 0..=255u8 {
        let expected = if (1..=18).contains(&ty) { ty } else { 0 };
        assert!(xact_notification_type_from_fact(ty) == expected);
        assert!(fact_notification_type_from_xact(ty) == expected);
    }
}

#[test]
fn notify_flags_match_wine_chain() {
    for ty in 0..=255u8 {
        assert!(notify_flags(ty) & !ALL_NOTIFY == 0);
    }

    for ty in [
        XACTNOTIFICATIONTYPE_CUEPREPARED,
        XACTNOTIFICATIONTYPE_CUEPLAY,
        XACTNOTIFICATIONTYPE_CUESTOP,
        XACTNOTIFICATIONTYPE_CUEDESTROYED,
        XACTNOTIFICATIONTYPE_MARKER,
        XACTNOTIFICATIONTYPE_LOCALVARIABLECHANGED,
    ] {
        assert!(notify_flags(ty) == (NOTIFY_SOUND_BANK | NOTIFY_CUE_INDEX | NOTIFY_CUE));
    }

    for ty in [
        XACTNOTIFICATIONTYPE_WAVEBANKDESTROYED,
        XACTNOTIFICATIONTYPE_WAVEBANKPREPARED,
        XACTNOTIFICATIONTYPE_WAVEBANKSTREAMING_INVALIDCONTENT,
    ] {
        assert!(notify_flags(ty) == NOTIFY_WAVE_BANK);
    }

    assert!(notify_flags(XACTNOTIFICATIONTYPE_SOUNDBANKDESTROYED) == NOTIFY_SOUND_BANK);

    for ty in [
        XACTNOTIFICATIONTYPE_WAVEPLAY,
        XACTNOTIFICATIONTYPE_WAVESTOP,
        XACTNOTIFICATIONTYPE_WAVELOOPED,
    ] {
        assert!(notify_flags(ty) == (ALL_NOTIFY & !NOTIFY_WAVE_INDEX));
    }

    for ty in [
        XACTNOTIFICATIONTYPE_WAVEPREPARED,
        XACTNOTIFICATIONTYPE_WAVEDESTROYED,
    ] {
        assert!(notify_flags(ty) == (NOTIFY_WAVE_BANK | NOTIFY_WAVE_INDEX | NOTIFY_WAVE));
    }

    for ty in [
        0u8,
        XACTNOTIFICATIONTYPE_GLOBALVARIABLECHANGED,
        XACTNOTIFICATIONTYPE_GUICONNECTED,
        XACTNOTIFICATIONTYPE_GUIDISCONNECTED,
    ]
    .into_iter()
    .chain(19..=255)
    {
        assert!(notify_flags(ty) == 0);
    }
}

#[test]
fn callback_notification_kind_matches_fact_notification_cb() {
    assert!(
        callback_notification_kind(XACTNOTIFICATIONTYPE_WAVEBANKPREPARED)
            == Some(CallbackNotificationKind::WaveBank)
    );
    assert!(
        callback_notification_kind(XACTNOTIFICATIONTYPE_WAVEBANKDESTROYED)
            == Some(CallbackNotificationKind::WaveBank)
    );
    assert!(
        callback_notification_kind(XACTNOTIFICATIONTYPE_SOUNDBANKDESTROYED)
            == Some(CallbackNotificationKind::SoundBank)
    );

    for ty in [
        XACTNOTIFICATIONTYPE_WAVEPREPARED,
        XACTNOTIFICATIONTYPE_WAVEPLAY,
        XACTNOTIFICATIONTYPE_WAVESTOP,
        XACTNOTIFICATIONTYPE_WAVELOOPED,
        XACTNOTIFICATIONTYPE_WAVEDESTROYED,
    ] {
        assert!(callback_notification_kind(ty) == Some(CallbackNotificationKind::Wave));
    }

    for ty in [
        XACTNOTIFICATIONTYPE_CUEPREPARED,
        XACTNOTIFICATIONTYPE_CUEPLAY,
        XACTNOTIFICATIONTYPE_CUESTOP,
        XACTNOTIFICATIONTYPE_CUEDESTROYED,
    ] {
        assert!(callback_notification_kind(ty) == Some(CallbackNotificationKind::Cue));
    }

    for ty in [
        0u8,
        XACTNOTIFICATIONTYPE_MARKER,
        XACTNOTIFICATIONTYPE_LOCALVARIABLECHANGED,
        XACTNOTIFICATIONTYPE_GLOBALVARIABLECHANGED,
        XACTNOTIFICATIONTYPE_GUICONNECTED,
        XACTNOTIFICATIONTYPE_GUIDISCONNECTED,
        XACTNOTIFICATIONTYPE_WAVEBANKSTREAMING_INVALIDCONTENT,
        19,
        255,
    ] {
        assert!(callback_notification_kind(ty).is_none());
    }

    assert!(CallbackNotificationKind::WaveBank != CallbackNotificationKind::SoundBank);
    assert!(CallbackNotificationKind::Wave != CallbackNotificationKind::Cue);
}

#[test]
fn notification_registration_gates_match_bounds() {
    for ty in 0..=255u8 {
        if (1..=18).contains(&ty) {
            assert!(register_notification_type(ty) == Ok(ty));
            assert!(unregister_notification_type(ty) == Some(ty));
        } else {
            assert!(register_notification_type(ty) == Err(E_INVALIDARG));
            assert!(unregister_notification_type(ty).is_none());
        }
    }
}

#[test]
fn com_class_factory_engine_and_stubs_match_wine() {
    assert!(dll_get_class_object(&CLSID_XACTENGINE, &IID_IUNKNOWN) == Ok(()));
    assert!(dll_get_class_object(&CLSID_XACTENGINE, &IID_ICLASSFACTORY) == Ok(()));
    assert!(dll_get_class_object(&CLSID_XACTENGINE, &IID_IXACT3ENGINE) == Err(E_NOINTERFACE));
    assert!(
        dll_get_class_object(&IID_IUNKNOWN, &IID_ICLASSFACTORY) == Err(CLASS_E_CLASSNOTAVAILABLE)
    );

    assert!(class_factory_add_ref() == 2);
    assert!(class_factory_release() == 1);
    assert!(class_factory_create_instance_gate(false) == Ok(()));
    assert!(class_factory_create_instance_gate(true) == Err(CLASS_E_NOAGGREGATION));
    assert!(class_factory_lock_server(false) == S_OK);
    assert!(class_factory_lock_server(true) == S_OK);

    assert!(engine_query_interface(&IID_IUNKNOWN) == Ok(()));
    assert!(engine_query_interface(&IID_IXACT3ENGINE) == Ok(()));
    assert!(engine_query_interface(&IID_ICLASSFACTORY) == Err(E_NOINTERFACE));

    assert!(prepare_in_memory_wave_stub() == E_NOTIMPL);
    assert!(prepare_streaming_wave_stub() == E_NOTIMPL);
    assert!(cue_set_output_voices_stub() == S_OK);
    assert!(cue_set_output_voice_matrix_stub() == S_OK);
}
