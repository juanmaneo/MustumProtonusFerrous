use super::*;

#[test]
fn exports_match_spec() {
    assert_eq!(MODULE_NAME, "xinput1_1.dll");
    assert_eq!(
        EXPORTS,
        [
            "XInputEnable",
            "XInputGetCapabilities",
            "XInputGetDSoundAudioDeviceGuids",
            "XInputSetState",
            "XInputGetState",
        ]
    );
    for name in EXPORTS {
        assert!(is_export(name), "{name}");
    }
    for name in [
        "DllMain",
        "XInputGetStateEx",
        "XInputGetBatteryInformation",
        "XInputGetKeystroke",
        "xinputgetstate",
        "",
    ] {
        assert!(!is_export(name), "{name}");
    }
}

#[test]
fn mask_guide_button_clears_only_guide_bit() {
    assert_eq!(mask_guide_button(0), 0);
    assert_eq!(mask_guide_button(XINPUT_GAMEPAD_GUIDE), 0);
    assert_eq!(mask_guide_button(0xFFFF), 0xFFFF & !XINPUT_GAMEPAD_GUIDE);
    assert_eq!(mask_guide_button(0x1001), 0x1001);
}

#[test]
fn state_and_set_state_validation() {
    for i in 0..XUSER_MAX_COUNT {
        assert_eq!(validate_state_call(i, true), ERROR_SUCCESS);
        assert_eq!(validate_state_call(i, false), ERROR_BAD_ARGUMENTS);
        assert_eq!(validate_set_state_index(i), ERROR_SUCCESS);
    }
    assert_eq!(
        validate_state_call(XUSER_MAX_COUNT, true),
        ERROR_BAD_ARGUMENTS
    );
    assert_eq!(
        validate_state_call(XUSER_MAX_COUNT, false),
        ERROR_BAD_ARGUMENTS
    );
    assert_eq!(
        validate_set_state_index(XUSER_MAX_COUNT),
        ERROR_BAD_ARGUMENTS
    );
    assert_eq!(validate_set_state_index(u32::MAX), ERROR_BAD_ARGUMENTS);
}

#[test]
fn capabilities_checks() {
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
    assert_eq!(check_capabilities_args(3, 0, true, 0x02), ERROR_SUCCESS);
}

#[test]
fn dsound_audio_device_guids_checks() {
    assert_eq!(
        get_dsound_audio_device_guids(XUSER_MAX_COUNT, true, true, true),
        ERROR_BAD_ARGUMENTS
    );
    assert_eq!(
        get_dsound_audio_device_guids(0, false, true, true),
        ERROR_BAD_ARGUMENTS
    );
    assert_eq!(
        get_dsound_audio_device_guids(0, true, false, true),
        ERROR_BAD_ARGUMENTS
    );
    assert_eq!(
        get_dsound_audio_device_guids(0, true, true, false),
        ERROR_DEVICE_NOT_CONNECTED
    );
    assert_eq!(
        get_dsound_audio_device_guids(3, true, true, true),
        ERROR_NOT_SUPPORTED
    );
}
