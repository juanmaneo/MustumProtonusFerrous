use super::*;

#[test]
fn exports_match_spec() {
    assert_eq!(MODULE_NAME, "xinput1_2.dll");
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
    assert_eq!(mask_guide_button(0xFFFF), !XINPUT_GAMEPAD_GUIDE);
    assert_eq!(mask_guide_button(0x1001), 0x1001);
}

#[test]
fn hat_switch_maps_all_directions_and_diagonals() {
    assert_eq!(
        hat_switch_buttons(0),
        0,
        "neutral hat should add no D-pad bits"
    );
    assert_eq!(
        hat_switch_buttons(1),
        XINPUT_GAMEPAD_DPAD_UP,
        "hat 1 should map up"
    );
    assert_eq!(
        hat_switch_buttons(2),
        XINPUT_GAMEPAD_DPAD_UP | XINPUT_GAMEPAD_DPAD_RIGHT,
        "hat 2 should map up-right"
    );
    assert_eq!(
        hat_switch_buttons(3),
        XINPUT_GAMEPAD_DPAD_RIGHT,
        "hat 3 should map right"
    );
    assert_eq!(
        hat_switch_buttons(4),
        XINPUT_GAMEPAD_DPAD_RIGHT | XINPUT_GAMEPAD_DPAD_DOWN,
        "hat 4 should map down-right"
    );
    assert_eq!(
        hat_switch_buttons(5),
        XINPUT_GAMEPAD_DPAD_DOWN,
        "hat 5 should map down"
    );
    assert_eq!(
        hat_switch_buttons(6),
        XINPUT_GAMEPAD_DPAD_DOWN | XINPUT_GAMEPAD_DPAD_LEFT,
        "hat 6 should map down-left"
    );
    assert_eq!(
        hat_switch_buttons(7),
        XINPUT_GAMEPAD_DPAD_LEFT,
        "hat 7 should map left"
    );
    assert_eq!(
        hat_switch_buttons(8),
        XINPUT_GAMEPAD_DPAD_LEFT | XINPUT_GAMEPAD_DPAD_UP,
        "hat 8 should map up-left"
    );
    assert_eq!(
        hat_switch_buttons(9),
        0,
        "unsupported hat value should add no D-pad bits"
    );
}

#[test]
fn hid_values_scale_and_sign_extend_like_wine() {
    assert_eq!(
        scale_hid_value(0x8000, 16, -32768, 32767, -32768, 32767),
        -32768,
        "signed-axis minimum should remain the XInput minimum"
    );
    assert_eq!(
        scale_hid_value(0x7fff, 16, -32768, 32767, -32768, 32767),
        32767,
        "signed-axis maximum should remain the XInput maximum"
    );
    assert_eq!(
        scale_hid_value(0, 16, -32768, 32767, -32768, 32767),
        0,
        "signed-axis zero should map to the center"
    );
    assert_eq!(
        scale_hid_value(0, 8, 0, 255, 0, 255),
        0,
        "unsigned-trigger minimum should remain zero"
    );
    assert_eq!(
        scale_hid_value(255, 8, 0, 255, 0, 255),
        255,
        "unsigned-trigger maximum should remain 255"
    );
    assert_eq!(
        scale_hid_value(127, 8, 0, 255, 0, 100),
        50,
        "intermediate values should scale into the target range"
    );
    assert_eq!(
        scale_hid_value(0x80, 8, -128, 127, -32768, 32767),
        -32768,
        "signed eight-bit minimum should sign-extend and scale"
    );
}

#[test]
fn hid_values_outside_or_without_a_valid_logical_range_map_to_zero() {
    assert_eq!(
        scale_hid_value(256, 8, 0, 255, 0, 255),
        0,
        "value above logical maximum should map to zero"
    );
    assert_eq!(
        scale_hid_value(0, 8, 10, 0, 0, 255),
        0,
        "inverted logical range should map to zero"
    );
    assert_eq!(
        scale_hid_value(u32::MAX, 8, 0, 255, 0, 255),
        0,
        "unsigned raw values beyond the logical range should map to zero"
    );
    assert_eq!(
        scale_hid_value(0, 0, 0, 255, 0, 255),
        0,
        "zero-bit HID value should map to zero"
    );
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
