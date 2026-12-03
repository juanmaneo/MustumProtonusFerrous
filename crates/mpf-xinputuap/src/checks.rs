use super::*;

#[test]
fn keystroke_poll_emits_ordered_button_edges_and_ignores_unlisted_bits() {
    let mut tracker = KeystrokeTracker::default();
    let state = GamepadState {
        buttons: XINPUT_GAMEPAD_A | XINPUT_GAMEPAD_DPAD_UP | XINPUT_GAMEPAD_GUIDE,
        ..GamepadState::default()
    };

    let (status, event) = tracker.poll(0, Some(state));
    assert_eq!(
        status, ERROR_SUCCESS,
        "a newly pressed button should emit an event"
    );
    assert_eq!(
        event.map(|event| (event.virtual_key, event.flags)),
        Some((VK_PAD_DPAD_UP, XINPUT_KEYSTROKE_KEYDOWN)),
        "the first button in Wine's list should win"
    );

    let (status, event) = tracker.poll(0, Some(state));
    assert_eq!(
        status, ERROR_SUCCESS,
        "the second changed button should emit on the next poll"
    );
    assert_eq!(
        event.map(|event| (event.virtual_key, event.flags)),
        Some((VK_PAD_A, XINPUT_KEYSTROKE_KEYDOWN)),
        "buttons should be emitted in Wine's declared priority order"
    );

    let (status, event) = tracker.poll(0, Some(state));
    assert_eq!(
        status, ERROR_EMPTY,
        "unlisted bits should not generate button events"
    );
    assert_eq!(event, None, "the guide bit should not generate a keystroke");

    let (status, event) = tracker.poll(
        0,
        Some(GamepadState {
            buttons: XINPUT_GAMEPAD_A | XINPUT_GAMEPAD_GUIDE,
            ..GamepadState::default()
        }),
    );
    assert_eq!(status, ERROR_SUCCESS, "button release should emit an event");
    assert_eq!(
        event.map(|event| (event.virtual_key, event.flags)),
        Some((VK_PAD_DPAD_UP, XINPUT_KEYSTROKE_KEYUP)),
        "the first released button should be reported"
    );
}

#[test]
fn keystroke_poll_uses_strict_trigger_threshold_and_tracks_each_user() {
    let mut tracker = KeystrokeTracker::default();
    let at_threshold = GamepadState {
        left_trigger: 30,
        ..GamepadState::default()
    };
    let (status, event) = tracker.poll(0, Some(at_threshold));
    assert_eq!(
        status, ERROR_EMPTY,
        "a trigger at the threshold should be off"
    );
    assert_eq!(event, None, "no transition should produce no keystroke");

    let above_threshold = GamepadState {
        left_trigger: 31,
        ..GamepadState::default()
    };
    let (status, event) = tracker.poll(0, Some(above_threshold));
    assert_eq!(
        status, ERROR_SUCCESS,
        "crossing above the trigger threshold should emit keydown"
    );
    assert_eq!(
        event.map(|event| (event.virtual_key, event.flags, event.user_index)),
        Some((VK_PAD_LTRIGGER, XINPUT_KEYSTROKE_KEYDOWN, 0)),
        "the left trigger event should identify its controller"
    );

    let (status, event) = tracker.poll(
        1,
        Some(GamepadState {
            right_trigger: 255,
            ..GamepadState::default()
        }),
    );
    assert_eq!(
        status, ERROR_SUCCESS,
        "controller state should be tracked independently"
    );
    assert_eq!(
        event.map(|event| (event.virtual_key, event.flags, event.user_index)),
        Some((VK_PAD_RTRIGGER, XINPUT_KEYSTROKE_KEYDOWN, 1)),
        "the event should retain the polled user index"
    );
}

#[test]
fn keystroke_poll_sticks_emit_keyup_before_new_direction_keydown() {
    let mut tracker = KeystrokeTracker::default();
    let left = GamepadState {
        left_thumb_x: -20_001,
        ..GamepadState::default()
    };
    let right = GamepadState {
        left_thumb_x: 20_001,
        ..GamepadState::default()
    };

    let (status, event) = tracker.poll(0, Some(left));
    assert_eq!(
        status, ERROR_SUCCESS,
        "moving beyond the thumb threshold should emit keydown"
    );
    assert_eq!(
        event.map(|event| (event.virtual_key, event.flags)),
        Some((VK_PAD_LTHUMB_LEFT, XINPUT_KEYSTROKE_KEYDOWN)),
        "leftward movement should map to the left thumb virtual key"
    );

    let (status, event) = tracker.poll(0, Some(right));
    assert_eq!(
        status, ERROR_SUCCESS,
        "changing direction should first release the old direction"
    );
    assert_eq!(
        event.map(|event| (event.virtual_key, event.flags)),
        Some((VK_PAD_LTHUMB_LEFT, XINPUT_KEYSTROKE_KEYUP)),
        "Wine emits keyup before a changed stick direction"
    );

    let (status, event) = tracker.poll(0, Some(right));
    assert_eq!(
        status, ERROR_SUCCESS,
        "the new direction should emit after the old direction is released"
    );
    assert_eq!(
        event.map(|event| (event.virtual_key, event.flags)),
        Some((VK_PAD_LTHUMB_RIGHT, XINPUT_KEYSTROKE_KEYDOWN)),
        "the following poll should emit the new direction keydown"
    );
}

fn stick_state(right: bool, x: i16, y: i16) -> GamepadState {
    if right {
        GamepadState {
            right_thumb_x: x,
            right_thumb_y: y,
            ..GamepadState::default()
        }
    } else {
        GamepadState {
            left_thumb_x: x,
            left_thumb_y: y,
            ..GamepadState::default()
        }
    }
}

// `js_vk_offs` in `dlls/xinput1_3/main.c`: each deflected direction maps to one virtual key
// per thumbstick, pressed on the first poll and released on the next centred poll.
#[test]
fn keystroke_poll_sticks_map_all_eight_directions_on_both_thumbsticks() {
    let directions: [(i16, i16, u16, u16); 8] = [
        (0, 1, VK_PAD_LTHUMB_UP, VK_PAD_RTHUMB_UP),
        (0, -1, VK_PAD_LTHUMB_DOWN, VK_PAD_RTHUMB_DOWN),
        (-1, 0, VK_PAD_LTHUMB_LEFT, VK_PAD_RTHUMB_LEFT),
        (1, 0, VK_PAD_LTHUMB_RIGHT, VK_PAD_RTHUMB_RIGHT),
        (-1, 1, VK_PAD_LTHUMB_UPLEFT, VK_PAD_RTHUMB_UPLEFT),
        (1, 1, VK_PAD_LTHUMB_UPRIGHT, VK_PAD_RTHUMB_UPRIGHT),
        (1, -1, VK_PAD_LTHUMB_DOWNRIGHT, VK_PAD_RTHUMB_DOWNRIGHT),
        (-1, -1, VK_PAD_LTHUMB_DOWNLEFT, VK_PAD_RTHUMB_DOWNLEFT),
    ];
    for (x, y, left_key, right_key) in directions {
        for (right, virtual_key) in [(false, left_key), (true, right_key)] {
            let mut tracker = KeystrokeTracker::default();
            let pushed = stick_state(right, x * 20_001, y * 20_001);
            let (status, event) = tracker.poll(0, Some(pushed));
            assert_eq!(status, ERROR_SUCCESS, "virtual key {virtual_key:#x}");
            assert_eq!(
                event.map(|event| (event.virtual_key, event.flags)),
                Some((virtual_key, XINPUT_KEYSTROKE_KEYDOWN)),
            );

            let (status, event) = tracker.poll(0, Some(GamepadState::default()));
            assert_eq!(status, ERROR_SUCCESS, "virtual key {virtual_key:#x}");
            assert_eq!(
                event.map(|event| (event.virtual_key, event.flags)),
                Some((virtual_key, XINPUT_KEYSTROKE_KEYUP)),
            );

            let (status, _) = tracker.poll(0, Some(GamepadState::default()));
            assert_eq!(status, ERROR_EMPTY);
        }
    }
}

#[test]
fn keystroke_poll_rejects_bad_indices_and_returns_connection_errors() {
    let mut tracker = KeystrokeTracker::default();
    let (status, event) = tracker.poll(XUSER_MAX_COUNT, Some(GamepadState::default()));
    assert_eq!(
        status, ERROR_BAD_ARGUMENTS,
        "an out-of-range index should be rejected"
    );
    assert_eq!(event, None, "invalid input should not produce an event");

    let (status, event) = tracker.poll(0, None);
    assert_eq!(
        status, ERROR_DEVICE_NOT_CONNECTED,
        "a missing controller should report disconnected"
    );
    assert_eq!(
        event, None,
        "a disconnected controller should not produce an event"
    );
}

#[test]
fn keystroke_poll_any_returns_first_controller_event() {
    let mut tracker = KeystrokeTracker::default();
    let mut current = [None; XUSER_MAX_COUNT as usize];
    current[1] = Some(GamepadState {
        buttons: XINPUT_GAMEPAD_B,
        ..GamepadState::default()
    });
    current[3] = Some(GamepadState {
        buttons: XINPUT_GAMEPAD_A,
        ..GamepadState::default()
    });

    let (status, event) = tracker.poll_any(current);
    assert_eq!(
        status, ERROR_SUCCESS,
        "any-user polling should return when a controller has an event"
    );
    assert_eq!(
        event.map(|event| (event.virtual_key, event.user_index)),
        Some((VK_PAD_B, 1)),
        "any-user polling should choose the first controller in index order"
    );
}

#[test]
fn exports_match_spec() {
    assert_eq!(MODULE_NAME, "xinputuap.dll");
    assert_eq!(EXPORTS.len(), 8);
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
        find_by_ordinal(3),
        Some(ExportEntry {
            ordinal: 3,
            kind: ExportKind::Stub,
            name: "XInputGetAudioDeviceIds",
        })
    );
    assert_eq!(find_by_name("XInputGetStateEx"), None);
    assert_eq!(find_by_name("XInputGetCapabilitiesEx"), None);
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
            module: "xinputuap.dll",
            function: "XInputGetAudioDeviceIds",
        }
    );
}

#[test]
fn portable_validation_and_masking() {
    assert_eq!(mask_guide_button(0xFFFF), !XINPUT_GAMEPAD_GUIDE);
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
