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
fn version_and_export_table_match_wine_spec() {
    assert_eq!(XAUDIO2_VER, 9);
    assert_eq!(MODULE_NAME, "xaudio2_9.dll");
    assert_eq!(EXPORTS.len(), 7);

    let expected = [
        (1, "XAudio2Create", "stdcall", 3),
        (2, "CreateAudioReverb", "stdcall", 1),
        (3, "CreateAudioVolumeMeter", "stdcall", 1),
        (4, "CreateFX", "cdecl", 4),
        (5, "X3DAudioCalculate", "cdecl", 5),
        (6, "X3DAudioInitialize", "cdecl", 3),
        (7, "XAudio2CreateWithVersionInfo", "stdcall", 4),
    ];

    for (ordinal, name, calling_convention, arg_count) in expected {
        let by_name = find_by_name(name).unwrap();
        let by_ordinal = find_by_ordinal(ordinal).unwrap();
        assert!(by_name == by_ordinal);
        assert!(
            by_name
                == &ExportEntry {
                    ordinal,
                    name,
                    calling_convention,
                    arg_count,
                }
        );
    }
    assert!(find_by_name("Missing").is_none());
    assert!(find_by_ordinal(0).is_none());
    assert!(find_by_ordinal(8).is_none());
}

#[test]
fn constants_and_guid_layout_are_pinned() {
    assert_eq!(S_OK, 0);
    assert_eq!(S_FALSE, 1);
    assert_eq!(E_NOTIMPL, 0x8000_4001);
    assert_eq!(E_NOINTERFACE, 0x8000_4002);
    assert_eq!(E_INVALIDARG, 0x8007_0057);
    assert_eq!(CLASS_E_NOAGGREGATION, 0x8004_0110);
    assert_eq!(CLASS_E_CLASSNOTAVAILABLE, 0x8004_0111);
    assert_eq!(XAUDIO2_E_INVALID_CALL, 0x8896_0001);

    assert!(
        IID_IXAUDIO2
            == Guid {
                data1: 0x2b02_e3cf,
                data2: 0x2e0b,
                data3: 0x4ec3,
                data4: [0xbe, 0x45, 0x1b, 0x2a, 0x3f, 0xe7, 0x21, 0x0d],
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
        CLSID_FX_EQ27
            == Guid {
                data1: 0xa90b_c001,
                data2: 0xe897,
                data3: 0xe897,
                data4: [0x74, 0x39, 0x43, 0x55, 0, 0, 0, 0],
            }
    );
    assert!(
        CLSID_FX_EQ
            == Guid {
                data1: 0xf5e0_1117,
                data2: 0xd6c4,
                data3: 0x485a,
                data4: [0xa3, 0xf5, 0x69, 0x51, 0x96, 0xf3, 0xdb, 0xfa],
            }
    );
    assert!(
        CLSID_FX_MASTERING_LIMITER27
            == Guid {
                data1: 0xa90b_c001,
                data2: 0xe897,
                data3: 0xe897,
                data4: [0x74, 0x39, 0x43, 0x55, 0, 0, 0, 1],
            }
    );
    assert!(
        CLSID_FX_MASTERING_LIMITER
            == Guid {
                data1: 0xc413_7916,
                data2: 0x2be1,
                data3: 0x46fd,
                data4: [0x85, 0x99, 0x44, 0x15, 0x36, 0xf4, 0x98, 0x56],
            }
    );
    assert!(
        CLSID_FX_REVERB27
            == Guid {
                data1: 0xa90b_c001,
                data2: 0xe897,
                data3: 0xe897,
                data4: [0x74, 0x39, 0x43, 0x55, 0, 0, 0, 2],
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
        CLSID_FX_ECHO27
            == Guid {
                data1: 0xa90b_c001,
                data2: 0xe897,
                data3: 0xe897,
                data4: [0x74, 0x39, 0x43, 0x55, 0, 0, 0, 3],
            }
    );
    assert!(
        CLSID_FX_ECHO
            == Guid {
                data1: 0x5039_d740,
                data2: 0xf736,
                data3: 0x449a,
                data4: [0x84, 0xd3, 0xa5, 0x62, 0x02, 0x55, 0x7b, 0x87],
            }
    );
}

#[test]
fn hresult_and_guid_helpers_cover_both_sides() {
    assert!(!failed(0));
    assert!(!failed(0x7fff_ffff));
    assert!(failed(0x8000_0000));
    assert!(failed(0xffff_ffff));

    let same = guid_copy(&CLSID_FX_REVERB);
    assert!(is_equal_guid(&same, &CLSID_FX_REVERB));
    let mut different = guid_copy(&CLSID_FX_REVERB);
    different.data1 ^= 1;
    assert!(!is_equal_guid(&different, &CLSID_FX_REVERB));
    different = guid_copy(&CLSID_FX_REVERB);
    different.data2 ^= 1;
    assert!(!is_equal_guid(&different, &CLSID_FX_REVERB));
    different = guid_copy(&CLSID_FX_REVERB);
    different.data3 ^= 1;
    assert!(!is_equal_guid(&different, &CLSID_FX_REVERB));
    different = guid_copy(&CLSID_FX_REVERB);
    different.data4[0] ^= 1;
    assert!(!is_equal_guid(&different, &CLSID_FX_REVERB));
    different = guid_copy(&CLSID_FX_REVERB);
    different.data4[7] ^= 1;
    assert!(!is_equal_guid(&different, &CLSID_FX_REVERB));
}

#[test]
fn create_fx_maps_legacy_and_modern_classes_and_falls_back() {
    assert!(resolve_fx_class(&CLSID_FX_REVERB27) == CreateFxTarget::BuiltIn(FxClass::Reverb));
    assert!(resolve_fx_class(&CLSID_FX_REVERB) == CreateFxTarget::BuiltIn(FxClass::Reverb));
    assert!(resolve_fx_class(&CLSID_FX_EQ27) == CreateFxTarget::BuiltIn(FxClass::Eq));
    assert!(resolve_fx_class(&CLSID_FX_EQ) == CreateFxTarget::BuiltIn(FxClass::Eq));
    assert!(resolve_fx_class(&CLSID_FX_ECHO27) == CreateFxTarget::BuiltIn(FxClass::Echo));
    assert!(resolve_fx_class(&CLSID_FX_ECHO) == CreateFxTarget::BuiltIn(FxClass::Echo));
    assert!(
        resolve_fx_class(&CLSID_FX_MASTERING_LIMITER27)
            == CreateFxTarget::BuiltIn(FxClass::MasteringLimiter)
    );
    assert!(
        resolve_fx_class(&CLSID_FX_MASTERING_LIMITER)
            == CreateFxTarget::BuiltIn(FxClass::MasteringLimiter)
    );
    assert!(resolve_fx_class(&IID_IUNKNOWN) == CreateFxTarget::ExternalCoCreate);
}

#[test]
fn factory_gates_dispatch_and_lock_server_results() {
    assert!(aggregation_gate(false) == Ok(()));
    assert!(aggregation_gate(true) == Err(CLASS_E_NOAGGREGATION));
    assert!(xaudio2_create_instance_gate(false) == Ok(()));
    assert!(xaudio2_create_instance_gate(true) == Err(CLASS_E_NOAGGREGATION));

    assert!(xapo_create_instance_class(&CLSID_FX_REVERB, false) == Ok(FxClass::Reverb));
    assert!(xapo_create_instance_class(&CLSID_FX_EQ, false) == Ok(FxClass::Eq));
    assert!(xapo_create_instance_class(&CLSID_FX_ECHO, false) == Ok(FxClass::Echo));
    assert!(
        xapo_create_instance_class(&CLSID_FX_MASTERING_LIMITER, false)
            == Ok(FxClass::MasteringLimiter)
    );
    assert!(xapo_create_instance_class(&CLSID_FX_REVERB27, false) == Err(E_INVALIDARG));
    assert!(xapo_create_instance_class(&IID_IUNKNOWN, false) == Err(E_INVALIDARG));
    assert!(xapo_create_instance_class(&IID_IUNKNOWN, true) == Err(CLASS_E_NOAGGREGATION));

    assert_eq!(xaudio2_cf_lock_server(false), S_OK);
    assert_eq!(xaudio2_cf_lock_server(true), S_OK);
    assert_eq!(xapo_cf_lock_server(false), S_OK);
    assert_eq!(xapo_cf_lock_server(true), S_OK);
}

#[test]
fn query_interface_dispatch_accepts_only_documented_ids() {
    assert!(xapo_query_interface(&IID_IUNKNOWN) == Ok(XapoInterface::Xapo));
    assert!(xapo_query_interface(&IID_IXAPO) == Ok(XapoInterface::Xapo));
    assert!(xapo_query_interface(&IID_IXAPO27) == Ok(XapoInterface::Xapo));
    assert!(xapo_query_interface(&IID_IXAPO_PARAMETERS) == Ok(XapoInterface::Parameters));
    assert!(xapo_query_interface(&IID_IXAPO27_PARAMETERS) == Ok(XapoInterface::Parameters));
    assert!(xapo_query_interface(&CLSID_FX_REVERB) == Err(E_NOINTERFACE));

    assert!(xaudio2_query_interface(&IID_IUNKNOWN) == Ok(()));
    assert!(xaudio2_query_interface(&IID_IXAUDIO2) == Ok(()));
    assert!(xaudio2_query_interface(&IID_IXAPO) == Err(E_NOINTERFACE));
}

#[test]
fn xapo_frame_counts_and_registration_status_match_wine() {
    assert_eq!(calc_input_frames(0), 0);
    assert_eq!(calc_input_frames(480), 0);
    assert_eq!(calc_input_frames(u32::MAX), 0);
    assert_eq!(calc_output_frames(0), 0);
    assert_eq!(calc_output_frames(480), 0);
    assert_eq!(calc_output_frames(u32::MAX), 0);

    assert_eq!(get_registration_properties_status(S_OK), 0);
    assert_eq!(get_registration_properties_status(S_FALSE), 0);
    assert_eq!(get_registration_properties_status(0x7fff_ffff), 0);
    assert_eq!(get_registration_properties_status(E_NOTIMPL), E_NOTIMPL);
    assert_eq!(get_registration_properties_status(0x8000_1234), 0x8000_1234);
}

#[test]
fn create_fx_initializes_only_for_nonempty_nonnull_data() {
    assert!(!should_initialize_fx(false, 0));
    assert!(!should_initialize_fx(false, 1));
    assert!(!should_initialize_fx(false, u32::MAX));
    assert!(!should_initialize_fx(true, 0));
    assert!(should_initialize_fx(true, 1));
    assert!(should_initialize_fx(true, u32::MAX));
}

#[test]
fn engine_callback_registration_and_removal_cover_slot_shapes() {
    let mut engine = Engine::default();
    assert!(engine.callbacks().is_empty());
    assert!(!engine.mastering_in_use());

    assert_eq!(engine.register_for_callbacks(Some(1)), S_OK);
    assert!(engine.callbacks() == &[Some(1)]);
    assert_eq!(engine.register_for_callbacks(Some(2)), S_OK);
    assert!(engine.callbacks() == &[Some(1), Some(2)]);
    assert_eq!(engine.register_for_callbacks(Some(1)), S_OK);
    assert!(engine.callbacks() == &[Some(1), Some(2)]);
    assert_eq!(engine.register_for_callbacks(None), S_OK);
    assert!(engine.callbacks() == &[Some(1), Some(2), None]);
    assert_eq!(engine.register_for_callbacks(Some(3)), S_OK);
    assert!(engine.callbacks() == &[Some(1), Some(2), Some(3)]);

    engine.unregister_for_callbacks(Some(1));
    assert!(engine.callbacks() == &[Some(2), Some(3), None]);
    engine.unregister_for_callbacks(Some(9));
    assert!(engine.callbacks() == &[Some(2), Some(3), None]);
    assert_eq!(engine.register_for_callbacks(Some(4)), S_OK);
    assert!(engine.callbacks() == &[Some(2), Some(3), Some(4)]);
    engine.unregister_for_callbacks(Some(3));
    assert!(engine.callbacks() == &[Some(2), Some(4), None]);
    engine.unregister_for_callbacks(Some(4));
    assert!(engine.callbacks() == &[Some(2), None, None]);
    engine.unregister_for_callbacks(Some(2));
    assert!(engine.callbacks() == &[None, None, None]);
    engine.unregister_for_callbacks(Some(2));
    assert!(engine.callbacks() == &[None, None, None]);
    engine.unregister_for_callbacks(None);
    assert!(engine.callbacks() == &[None, None, None]);

    let mut empty = Engine::default();
    empty.unregister_for_callbacks(Some(7));
    empty.unregister_for_callbacks(None);
    assert!(empty.callbacks().is_empty());
}

#[test]
fn engine_registers_null_and_unregisters_the_null_tail() {
    let mut engine = Engine::default();
    engine.register_for_callbacks(Some(1));
    engine.register_for_callbacks(None);
    assert!(engine.callbacks() == &[Some(1), None]);
    engine.register_for_callbacks(None);
    assert!(engine.callbacks() == &[Some(1), None]);
    engine.unregister_for_callbacks(None);
    assert!(engine.callbacks() == &[Some(1), None]);

    engine.register_for_callbacks(Some(2));
    engine.register_for_callbacks(Some(3));
    engine.register_for_callbacks(Some(4));
    engine.unregister_for_callbacks(Some(2));
    assert!(engine.callbacks() == &[Some(1), Some(3), Some(4), None]);
}

#[test]
fn mastering_voice_latch_is_per_engine() {
    let mut first = Engine::default();
    assert!(!first.mastering_in_use());
    assert_eq!(first.create_mastering_voice(), S_OK);
    assert!(first.mastering_in_use());
    assert_eq!(first.create_mastering_voice(), XAUDIO2_E_INVALID_CALL);
    assert!(first.mastering_in_use());

    let mut second = Engine::default();
    assert!(!second.mastering_in_use());
    assert_eq!(second.create_mastering_voice(), S_OK);
    assert!(second.mastering_in_use());
}
