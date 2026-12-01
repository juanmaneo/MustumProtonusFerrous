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

#[test]
fn get_state_and_get_state_ex_differ_only_in_guide_button_masking() {
    let snapshot = XInputState {
        packet_number: 17,
        gamepad: XInputGamepad {
            buttons: XINPUT_GAMEPAD_GUIDE | 0x0005,
            left_trigger: 31,
            right_trigger: 7,
            left_thumb_x: -1234,
            left_thumb_y: 2345,
            right_thumb_x: i16::MIN,
            right_thumb_y: i16::MAX,
        },
    };
    let mut standard = XInputState::default();
    let mut extended = XInputState::default();

    assert_eq!(
        get_state(2, Some(&mut standard), Some(snapshot)),
        ERROR_SUCCESS
    );
    assert_eq!(
        get_state_ex(2, Some(&mut extended), Some(snapshot)),
        ERROR_SUCCESS
    );
    assert_eq!(standard.packet_number, snapshot.packet_number);
    assert_eq!(standard.gamepad.buttons, 0x0005);
    assert_eq!(extended, snapshot);
    assert_eq!(standard.gamepad.left_trigger, snapshot.gamepad.left_trigger);
    assert_eq!(
        standard.gamepad.right_trigger,
        snapshot.gamepad.right_trigger
    );
    assert_eq!(standard.gamepad.left_thumb_x, snapshot.gamepad.left_thumb_x);
    assert_eq!(standard.gamepad.left_thumb_y, snapshot.gamepad.left_thumb_y);
    assert_eq!(
        standard.gamepad.right_thumb_x,
        snapshot.gamepad.right_thumb_x
    );
    assert_eq!(
        standard.gamepad.right_thumb_y,
        snapshot.gamepad.right_thumb_y
    );
}

#[test]
fn get_state_rejects_null_output_and_out_of_range_index() {
    let snapshot = XInputState::default();
    let mut output = XInputState {
        packet_number: 99,
        ..XInputState::default()
    };

    assert_eq!(get_state(0, None, Some(snapshot)), ERROR_BAD_ARGUMENTS);
    assert_eq!(
        get_state(XUSER_MAX_COUNT, Some(&mut output), Some(snapshot)),
        ERROR_BAD_ARGUMENTS
    );
    assert_eq!(
        get_state(XUSER_MAX_COUNT + 1, Some(&mut output), Some(snapshot)),
        ERROR_BAD_ARGUMENTS
    );
    assert_eq!(output.packet_number, 99);
}

#[test]
fn get_state_returns_device_not_connected_when_snapshot_is_absent() {
    let mut output = XInputState {
        packet_number: 99,
        ..XInputState::default()
    };

    assert_eq!(
        get_state(0, Some(&mut output), None),
        ERROR_DEVICE_NOT_CONNECTED
    );
    assert_eq!(output.packet_number, 99);
}
