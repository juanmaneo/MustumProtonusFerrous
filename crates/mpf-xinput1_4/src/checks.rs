use super::*;

#[test]
fn exports_match_spec() {
    assert_eq!(MODULE_NAME, "xinput1_4.dll");
    assert_eq!(EXPORTS.len(), 10);
    for entry in EXPORTS {
        assert_eq!(find_by_name(entry.name), Some(entry));
        assert_eq!(find_by_ordinal(entry.ordinal), Some(entry));
    }
    assert_eq!(
        find_by_ordinal(1),
        Some(ExportEntry {
            ordinal: 1,
            kind: ExportKind::StdcallPrivate,
            name: "DllMain",
        })
    );
    assert_eq!(
        find_by_ordinal(10),
        Some(ExportEntry {
            ordinal: 10,
            kind: ExportKind::Stub,
            name: "XInputGetAudioDeviceIds",
        })
    );
    assert_eq!(
        find_by_ordinal(100),
        Some(ExportEntry {
            ordinal: 100,
            kind: ExportKind::Stdcall,
            name: "XInputGetStateEx",
        })
    );
    assert_eq!(
        find_by_ordinal(108),
        Some(ExportEntry {
            ordinal: 108,
            kind: ExportKind::Stdcall,
            name: "XInputGetCapabilitiesEx",
        })
    );
    assert_eq!(find_by_name("XInputGetDSoundAudioDeviceGuids"), None);
    assert_eq!(find_by_ordinal(6), None);
    assert_eq!(find_by_ordinal(9), None);
}

#[test]
fn stub_record_matches_module_and_name() {
    let record = xinput_get_audio_device_ids();
    assert_eq!(
        record,
        StubException {
            code: EXCEPTION_WINE_STUB,
            flags: EXCEPTION_NONCONTINUABLE,
            number_parameters: 2,
            module: "xinput1_4.dll",
            function: "XInputGetAudioDeviceIds",
        }
    );
}

#[test]
fn portable_validation_and_masking() {
    assert_eq!(mask_guide_button(0xFFFF), 0xFFFF & !XINPUT_GAMEPAD_GUIDE);
    assert_eq!(mask_guide_button(XINPUT_GAMEPAD_GUIDE), 0);

    for i in 0..XUSER_MAX_COUNT {
        assert_eq!(validate_state_call(i, true), ERROR_SUCCESS);
        assert_eq!(validate_state_call(i, false), ERROR_BAD_ARGUMENTS);
        assert_eq!(validate_set_state_index(i), ERROR_SUCCESS);
        assert_eq!(validate_keystroke_index(i), ERROR_SUCCESS);
        assert_eq!(get_battery_information(i, true), ERROR_NOT_SUPPORTED);
        assert_eq!(
            get_battery_information(i, false),
            ERROR_DEVICE_NOT_CONNECTED
        );
    }

    assert_eq!(
        validate_state_call(XUSER_MAX_COUNT, true),
        ERROR_BAD_ARGUMENTS
    );
    assert_eq!(
        validate_set_state_index(XUSER_MAX_COUNT),
        ERROR_BAD_ARGUMENTS
    );
    assert_eq!(validate_keystroke_index(XUSER_INDEX_ANY), ERROR_SUCCESS);
    assert_eq!(
        validate_keystroke_index(XUSER_MAX_COUNT),
        ERROR_BAD_ARGUMENTS
    );
    assert_eq!(
        get_battery_information(XUSER_MAX_COUNT, true),
        ERROR_BAD_ARGUMENTS
    );

    assert_eq!(
        check_capabilities_args(XUSER_MAX_COUNT, 0, true, XINPUT_DEVSUBTYPE_GAMEPAD),
        ERROR_BAD_ARGUMENTS
    );
    assert_eq!(
        check_capabilities_args(0, 0, false, XINPUT_DEVSUBTYPE_GAMEPAD),
        ERROR_DEVICE_NOT_CONNECTED
    );
    assert_eq!(
        check_capabilities_args(0, XINPUT_FLAG_GAMEPAD, true, 0x02),
        ERROR_DEVICE_NOT_CONNECTED
    );
    assert_eq!(
        check_capabilities_args(0, XINPUT_FLAG_GAMEPAD, true, XINPUT_DEVSUBTYPE_GAMEPAD),
        ERROR_SUCCESS
    );
    assert_eq!(check_capabilities_args(0, 0, true, 0x02), ERROR_SUCCESS);
}
