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
    assert_eq!(mask_guide_button(0xFFFF), !XINPUT_GAMEPAD_GUIDE);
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

fn sample_state(packet_number: u32, buttons: u16) -> XInputState {
    XInputState {
        packet_number,
        buttons,
        left_trigger: 10,
        right_trigger: 20,
        left_thumb_x: -1,
        left_thumb_y: 2,
        right_thumb_x: 3,
        right_thumb_y: -4,
    }
}

#[test]
fn publish_increments_packet_number_and_copies_fields() {
    let mut current = XInputState::default();
    publish_current_state(&mut current, Some(&sample_state(41, 0x1001)));
    assert_eq!(
        current,
        XInputState {
            packet_number: 42,
            ..sample_state(0, 0x1001)
        },
        "publishing must copy fields and increment the packet number"
    );
}

#[test]
fn publish_skips_zero_packet_number_on_wrap() {
    let mut current = XInputState::default();
    publish_current_state(&mut current, Some(&sample_state(u32::MAX, 0)));
    assert_eq!(current.packet_number, 1, "wrap must skip the zero sentinel");
}

#[test]
fn publish_none_clears_cached_state() {
    let mut current = sample_state(7, 0xFFFF);
    publish_current_state(&mut current, None);
    assert_eq!(
        current,
        XInputState::default(),
        "null state must clear the cache"
    );
}

#[test]
fn get_state_rejects_null_or_invalid_index_without_touching_output() {
    let sampled = sample_state(5, 0x0400);
    let mut out = sample_state(9, 0x0001);
    assert_eq!(get_state(0, None, sampled), ERROR_BAD_ARGUMENTS);
    assert_eq!(
        get_state(XUSER_MAX_COUNT, Some(&mut out), sampled),
        ERROR_BAD_ARGUMENTS
    );
    assert_eq!(out, sample_state(9, 0x0001), "output must be untouched");
}

#[test]
fn get_state_zero_packet_is_not_connected_but_copies_state() {
    let mut out = XInputState::default();
    let sampled = sample_state(0, 0x0400);
    assert_eq!(
        get_state(0, Some(&mut out), sampled),
        ERROR_DEVICE_NOT_CONNECTED
    );
    assert_eq!(
        out, sampled,
        "Wine copies cached state before checking the packet"
    );
}

#[test]
fn get_state_success_clears_only_guide_bit() {
    let mut out = XInputState::default();
    let sampled = sample_state(3, 0x0400 | 0x1000);
    assert_eq!(get_state(2, Some(&mut out), sampled), ERROR_SUCCESS);
    assert_eq!(out.buttons, 0x1000, "only the GUIDE bit should be cleared");
    assert_eq!(out.packet_number, 3);
    assert_eq!(out.left_thumb_x, -1);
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
