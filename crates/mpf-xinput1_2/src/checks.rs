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
fn one_bit_hid_values_are_not_sign_extended() {
    assert_eq!(
        scale_hid_value(1, 1, -1, 1, 0, 255),
        255,
        "a one-bit value should not be sign-extended, matching sign_extend() in xinput1_3"
    );
}

#[test]
fn zero_logical_span_yields_target_minimum_minus_one() {
    assert_eq!(
        scale_hid_value(5, 8, 5, 5, 0, 255),
        -1,
        "MulDiv with a zero divisor returns -1, so scale_value returns target_min - 1"
    );
    assert_eq!(
        scale_hid_value(5, 8, 5, 5, -32768, 32767),
        -32769,
        "thumb minimum minus one is the value Wine truncates to SHORT"
    );
}

#[test]
fn scaled_result_outside_muldiv_range_yields_minus_one() {
    assert_eq!(
        scale_hid_value(255, 8, 0, 255, -1, i32::MAX),
        -2,
        "a quotient above i32::MAX makes MulDiv return -1, so the result is target_min - 1"
    );
    assert_eq!(
        scale_hid_value(255, 8, 0, 255, i32::MAX, i32::MIN),
        i32::MAX - 1,
        "a quotient below -i32::MAX also makes MulDiv return -1"
    );
}

#[test]
fn muldiv_rounds_halves_away_from_zero() {
    assert_eq!(
        scale_hid_value(1, 8, 0, 2, 0, 1),
        1,
        "0.5 should round up when the product is positive"
    );
    assert_eq!(
        scale_hid_value(1, 8, 0, 2, 1, 0),
        0,
        "-0.5 should round away from zero to -1 before adding target_min"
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
