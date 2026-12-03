use mpf_xinputuap::{
    capabilities_from_device, registry_disables_device, Axes, AxisCaps, ControllerTable,
    GamepadState, HidDevice, HidInputReport, Keystroke, OutputReport, ReadFailure,
    XInputCapabilities, XInputState, XInputVibration, ERROR_BAD_ARGUMENTS,
    ERROR_DEVICE_NOT_CONNECTED, ERROR_EMPTY, ERROR_NOT_SUPPORTED, ERROR_SUCCESS,
    HID_USAGE_GENERIC_GAMEPAD, HID_USAGE_GENERIC_JOYSTICK, HID_USAGE_GENERIC_MULTI_AXIS_CONTROLLER,
    HID_USAGE_PAGE_GENERIC, VK_PAD_A, XINPUT_CAPS_FFB_SUPPORTED, XINPUT_DEVSUBTYPE_GAMEPAD,
    XINPUT_DEVTYPE_GAMEPAD, XINPUT_FLAG_GAMEPAD, XINPUT_GAMEPAD_A, XINPUT_GAMEPAD_DPAD_UP,
    XINPUT_KEYSTROKE_KEYDOWN, XINPUT_KEYSTROKE_KEYUP, XUSER_INDEX_ANY,
};

const THUMB: AxisCaps = AxisCaps {
    logical_min: 0,
    logical_max: 65535,
    bit_size: 16,
};
const TRIGGER: AxisCaps = AxisCaps {
    logical_min: 0,
    logical_max: 255,
    bit_size: 8,
};

fn full_axes() -> Axes<Option<AxisCaps>> {
    Axes {
        x: Some(THUMB),
        y: Some(THUMB),
        rx: Some(THUMB),
        ry: Some(THUMB),
        z: Some(TRIGGER),
        rz: Some(TRIGGER),
    }
}

fn pad() -> HidDevice {
    HidDevice {
        usage_page: HID_USAGE_PAGE_GENERIC,
        usage: HID_USAGE_GENERIC_GAMEPAD,
        disabled_by_registry: false,
        axes: full_axes(),
        has_rumble: false,
        has_buzz: false,
    }
}

fn rumble() -> HidDevice {
    HidDevice {
        has_rumble: true,
        ..pad()
    }
}

fn vibration(left_motor_speed: u16, right_motor_speed: u16) -> XInputVibration {
    XInputVibration {
        left_motor_speed,
        right_motor_speed,
    }
}

fn output(index: u32, left_motor_speed: u16, right_motor_speed: u16) -> OutputReport {
    OutputReport {
        index,
        vibration: vibration(left_motor_speed, right_motor_speed),
    }
}

fn key(virtual_key: u16, flags: u16, user_index: u8) -> Keystroke {
    Keystroke {
        virtual_key,
        unicode: 0,
        flags,
        user_index,
        hid_code: 0,
    }
}

fn pressed_a() -> HidInputReport {
    HidInputReport {
        button_usages: vec![1],
        ..HidInputReport::default()
    }
}

fn connected(table: &ControllerTable, index: u32) -> bool {
    table.get_state(index).0 == ERROR_SUCCESS
}

fn packet(table: &ControllerTable, index: u32) -> Option<u32> {
    match table.get_state(index) {
        (ERROR_SUCCESS, Some(state)) => Some(state.packet_number),
        _ => None,
    }
}

fn full_caps() -> XInputCapabilities {
    XInputCapabilities {
        device_type: XINPUT_DEVTYPE_GAMEPAD,
        subtype: XINPUT_DEVSUBTYPE_GAMEPAD,
        flags: 0,
        gamepad: GamepadState {
            buttons: 0xFFFF,
            left_trigger: 3,
            right_trigger: 3,
            left_thumb_x: 7,
            left_thumb_y: 7,
            right_thumb_x: 7,
            right_thumb_y: 7,
        },
        vibration: XInputVibration::default(),
    }
}

// Wine `dlls/xinput1_3/main.c` supports Generic Desktop gamepad, joystick and multi-axis usages.
#[test]
fn supported_usages_take_the_first_slot() {
    for usage in [
        HID_USAGE_GENERIC_GAMEPAD,
        HID_USAGE_GENERIC_JOYSTICK,
        HID_USAGE_GENERIC_MULTI_AXIS_CONTROLLER,
    ] {
        let mut table = ControllerTable::default();
        assert!(table.add_device("pad", &HidDevice { usage, ..pad() }));
        assert!(connected(&table, 0), "usage {usage:#x} should be admitted");
    }
}

#[test]
fn unsupported_pages_and_usages_do_not_consume_a_slot() {
    let mut table = ControllerTable::default();
    assert!(table.add_device(
        "vendor",
        &HidDevice {
            usage_page: 0x0C,
            ..pad()
        }
    ));
    assert!(table.add_device(
        "keyboard",
        &HidDevice {
            usage: 0x06,
            ..pad()
        }
    ));
    assert!(!connected(&table, 0));

    assert!(table.add_device("gamepad", &pad()));
    assert!(connected(&table, 0));
}

#[test]
fn registry_disabled_devices_are_ignored() {
    let mut table = ControllerTable::default();
    assert!(table.add_device(
        "disabled",
        &HidDevice {
            disabled_by_registry: true,
            ..pad()
        }
    ));
    assert!(!connected(&table, 0));
}

// Wine `dlls/xinput1_3/main.c` find_opened_device uses wcsicmp for paths.
#[test]
fn reopening_a_path_is_ascii_case_insensitive() {
    let mut table = ControllerTable::default();
    assert!(table.add_device("Pad", &pad()));
    assert!(table.add_device("PAD", &pad()));
    assert!(connected(&table, 0));
    assert!(!connected(&table, 1));

    table.remove_device("pad");
    assert!(!connected(&table, 0));
}

#[test]
fn full_table_rejects_new_paths_even_when_unsupported() {
    let mut table = ControllerTable::default();
    for path in ["P0", "P1", "P2", "P3"] {
        assert!(table.add_device(path, &pad()));
    }
    assert!(!table.add_device("P4", &pad()));
    assert!(!table.add_device(
        "U",
        &HidDevice {
            usage: 0x06,
            ..pad()
        }
    ));
    assert!(table.add_device("P2", &pad()));
    for index in 0..4 {
        assert!(connected(&table, index), "slot {index}");
    }
}

#[test]
fn removed_slot_is_reused_lowest_first() {
    let mut table = ControllerTable::default();
    table.add_device("a", &pad());
    table.add_device("b", &pad());
    table.add_device("c", &pad());
    table.remove_device("a");
    table.remove_device("c");
    assert!(!connected(&table, 0));
    assert!(connected(&table, 1));
    assert!(!connected(&table, 2));

    table.add_device("d", &pad());
    assert!(connected(&table, 0));
    assert!(!connected(&table, 2));
}

#[test]
fn removing_an_unknown_path_is_a_no_op() {
    let mut table = ControllerTable::default();
    table.add_device("pad", &pad());
    table.remove_device("missing");
    assert!(connected(&table, 0));
}

// Wine `dlls/xinput1_3/main.c` set_current_state increments the packet number on every
// stored report while the controller is enabled.
#[test]
fn packet_number_advances_only_while_enabled() {
    let mut table = ControllerTable::default();
    table.add_device("pad", &pad());
    assert_eq!(packet(&table, 0), Some(1));

    table.apply_report(0, &pressed_a());
    assert_eq!(packet(&table, 0), Some(2));

    table.set_enabled(false);
    table.apply_report(0, &pressed_a());
    assert_eq!(packet(&table, 0), Some(2));

    table.set_enabled(true);
    table.apply_report(0, &HidInputReport::default());
    assert_eq!(packet(&table, 0), Some(3));
}

// Wine `dlls/xinput1_3/main.c` HID_set_state: a report is written only when the stored
// motor speeds change while the controller is enabled.
#[test]
fn rumble_output_is_written_only_on_change_while_enabled() {
    let mut table = ControllerTable::default();
    table.add_device("pad", &rumble());
    assert_eq!(table.set_state(0, vibration(100, 200)), ERROR_SUCCESS);
    assert_eq!(table.set_state(0, vibration(100, 200)), ERROR_SUCCESS);
    assert_eq!(table.set_state(0, vibration(100, 201)), ERROR_SUCCESS);
    assert_eq!(
        table.take_output_reports(),
        vec![output(0, 100, 200), output(0, 100, 201)]
    );
}

#[test]
fn non_rumble_device_accepts_vibration_without_output() {
    let mut table = ControllerTable::default();
    table.add_device("plain", &pad());
    assert_eq!(table.set_state(0, vibration(1, 2)), ERROR_SUCCESS);
    assert!(table.take_output_reports().is_empty());
}

// Wine `dlls/xinput1_3/main.c` controller_disable: the stored vibration is zeroed while the
// controller is still enabled, so the zero report is written only when it changes.
#[test]
fn disabling_writes_one_zero_report_when_motors_were_running() {
    let mut table = ControllerTable::default();
    table.add_device("pad", &rumble());
    table.set_enabled(false);
    assert!(table.take_output_reports().is_empty());

    table.set_enabled(true);
    table.set_state(0, vibration(1, 2));
    assert_eq!(table.take_output_reports(), vec![output(0, 1, 2)]);

    table.set_enabled(false);
    assert_eq!(table.take_output_reports(), vec![output(0, 0, 0)]);

    table.set_enabled(false);
    assert!(table.take_output_reports().is_empty());
}

// Wine `dlls/xinput1_3/main.c` XInputSetState stores vibration while disabled without
// writing it, and controller_enable does not replay it.
#[test]
fn vibration_set_while_disabled_is_stored_without_output() {
    let mut table = ControllerTable::default();
    table.add_device("pad", &rumble());
    table.set_enabled(false);
    assert_eq!(table.set_state(0, vibration(5, 6)), ERROR_SUCCESS);
    assert!(table.take_output_reports().is_empty());

    table.set_enabled(true);
    assert!(table.take_output_reports().is_empty());

    assert_eq!(table.set_state(0, vibration(5, 6)), ERROR_SUCCESS);
    assert!(table.take_output_reports().is_empty());

    assert_eq!(table.set_state(0, vibration(0, 0)), ERROR_SUCCESS);
    assert_eq!(table.take_output_reports(), vec![output(0, 0, 0)]);
}

// Wine `dlls/xinput1_3/main.c` controller_disable returns early when already disabled, so
// the stored vibration is not zeroed by a second disable.
#[test]
fn disabling_an_already_disabled_device_keeps_stored_vibration() {
    let mut table = ControllerTable::default();
    table.add_device("pad", &rumble());
    table.set_state(0, vibration(5, 6));
    table.set_enabled(false);
    assert_eq!(
        table.take_output_reports(),
        vec![output(0, 5, 6), output(0, 0, 0)]
    );

    assert_eq!(table.set_state(0, vibration(5, 6)), ERROR_SUCCESS);
    table.set_enabled(false);
    assert!(table.take_output_reports().is_empty());

    table.set_enabled(true);
    assert_eq!(table.set_state(0, vibration(5, 6)), ERROR_SUCCESS);
    assert!(table.take_output_reports().is_empty());
}

// Wine `dlls/xinput1_3/main.c` destroy_controller: a disabled controller has nothing to zero.
#[test]
fn removing_a_disabled_device_writes_nothing() {
    let mut table = ControllerTable::default();
    table.add_device("pad", &rumble());
    table.set_state(0, vibration(1, 2));
    table.set_enabled(false);
    table.take_output_reports();

    table.remove_device("pad");
    assert!(table.take_output_reports().is_empty());
    assert!(!connected(&table, 0));
}

#[test]
fn removing_an_enabled_rumble_device_zeroes_motors_and_disconnects() {
    let mut table = ControllerTable::default();
    table.add_device("pad", &rumble());
    table.set_state(0, vibration(1, 2));
    table.take_output_reports();

    table.remove_device("pad");
    assert_eq!(table.take_output_reports(), vec![output(0, 0, 0)]);
    assert!(!connected(&table, 0));
}

#[test]
fn read_failure_codes_map_to_removal_or_abort() {
    assert_eq!(ReadFailure::from_win32(995), ReadFailure::Aborted);
    assert_eq!(ReadFailure::from_win32(5), ReadFailure::Removed);
    assert_eq!(ReadFailure::from_win32(6), ReadFailure::Removed);
    assert_eq!(ReadFailure::from_win32(1167), ReadFailure::Removed);
    assert_eq!(ReadFailure::from_win32(31), ReadFailure::Other(31));
}

// Wine `dlls/xinput1_3/main.c` read_controller_state: ERROR_OPERATION_ABORTED and other
// errors keep the device connected.
#[test]
fn aborted_and_other_read_failures_keep_the_device() {
    let mut table = ControllerTable::default();
    table.add_device("pad", &pad());
    table.read_failed(0, ReadFailure::Aborted);
    table.read_failed(0, ReadFailure::Other(31));
    assert!(connected(&table, 0));
}

#[test]
fn removed_read_failure_disconnects_without_zero_report() {
    let mut table = ControllerTable::default();
    table.add_device("pad", &rumble());
    table.set_state(0, vibration(1, 2));
    table.take_output_reports();

    table.read_failed(0, ReadFailure::Removed);
    assert!(!connected(&table, 0));
    assert!(table.take_output_reports().is_empty());
}

#[test]
fn io_failure_disconnects_without_zero_report() {
    let mut table = ControllerTable::default();
    table.add_device("pad", &rumble());
    table.set_state(0, vibration(1, 2));
    table.take_output_reports();

    table.io_failed(0);
    assert!(!connected(&table, 0));
    assert!(table.take_output_reports().is_empty());
}

#[test]
fn out_of_range_index_is_rejected_without_panicking() {
    let mut table = ControllerTable::default();
    table.add_device("pad", &rumble());
    assert_eq!(table.set_state(4, vibration(1, 2)), ERROR_BAD_ARGUMENTS);
    assert_eq!(table.get_state(4), (ERROR_BAD_ARGUMENTS, None));
    assert_eq!(table.keystroke(4), (ERROR_BAD_ARGUMENTS, None));
    assert_eq!(
        table.capabilities(4, XINPUT_FLAG_GAMEPAD),
        (ERROR_BAD_ARGUMENTS, None)
    );
    assert_eq!(table.battery_information(4), ERROR_BAD_ARGUMENTS);

    table.apply_report(4, &pressed_a());
    table.read_failed(4, ReadFailure::Removed);
    table.io_failed(4);
    assert!(connected(&table, 0));
    assert!(table.take_output_reports().is_empty());
}

// Wine `dlls/xinput1_3/main.c` keeps the static `last_state` of `check_for_keystroke` across
// controller removal, so the release edge is reported after the device returns.
#[test]
fn keystroke_edge_state_persists_across_reconnection() {
    let mut table = ControllerTable::default();
    table.add_device("pad", &pad());
    table.apply_report(0, &pressed_a());
    assert_eq!(
        table.keystroke(0),
        (
            ERROR_SUCCESS,
            Some(key(VK_PAD_A, XINPUT_KEYSTROKE_KEYDOWN, 0))
        )
    );
    assert_eq!(table.keystroke(0), (ERROR_EMPTY, None));

    table.remove_device("pad");
    table.add_device("pad", &pad());
    assert_eq!(
        table.keystroke(0),
        (
            ERROR_SUCCESS,
            Some(key(VK_PAD_A, XINPUT_KEYSTROKE_KEYUP, 0))
        )
    );
}

#[test]
fn keystroke_any_skips_empty_slots() {
    let mut table = ControllerTable::default();
    table.add_device("a", &pad());
    table.add_device("b", &pad());
    table.remove_device("a");
    assert_eq!(table.keystroke(XUSER_INDEX_ANY), (ERROR_EMPTY, None));

    table.apply_report(1, &pressed_a());
    assert_eq!(
        table.keystroke(XUSER_INDEX_ANY),
        (
            ERROR_SUCCESS,
            Some(key(VK_PAD_A, XINPUT_KEYSTROKE_KEYDOWN, 1))
        )
    );
}

// Wine `dlls/xinput1_3/main.c` XInputGetState clears the guide bit, and the keystroke
// button list never includes it.
#[test]
fn guide_button_is_hidden_from_state_and_keystrokes() {
    let mut table = ControllerTable::default();
    table.add_device("pad", &pad());
    table.apply_report(
        0,
        &HidInputReport {
            has_vendor_usage: true,
            ..HidInputReport::default()
        },
    );
    assert_eq!(
        table.get_state(0),
        (
            ERROR_SUCCESS,
            Some(XInputState {
                packet_number: 2,
                gamepad: GamepadState::default(),
            })
        )
    );
    assert_eq!(table.keystroke(0), (ERROR_EMPTY, None));

    table.apply_report(
        0,
        &HidInputReport {
            button_usages: vec![1],
            has_vendor_usage: true,
            ..HidInputReport::default()
        },
    );
    let (status, state) = table.get_state(0);
    assert_eq!(status, ERROR_SUCCESS);
    assert_eq!(
        state.map(|state| state.gamepad.buttons),
        Some(XINPUT_GAMEPAD_A)
    );
}

#[test]
fn report_maps_buttons_hat_triggers_and_thumbsticks() {
    let mut table = ControllerTable::default();
    table.add_device("pad", &pad());
    table.apply_report(
        0,
        &HidInputReport {
            button_usages: vec![1],
            hat: Some(1),
            axes: Axes {
                x: Some(0),
                y: Some(65535),
                rx: Some(32768),
                ry: None,
                z: Some(255),
                rz: Some(0),
            },
            ..HidInputReport::default()
        },
    );
    let (status, state) = table.get_state(0);
    assert_eq!(status, ERROR_SUCCESS);
    assert_eq!(
        state.map(|state| state.gamepad),
        Some(GamepadState {
            buttons: XINPUT_GAMEPAD_A | XINPUT_GAMEPAD_DPAD_UP,
            left_trigger: 255,
            right_trigger: 0,
            left_thumb_x: -32768,
            left_thumb_y: 32767,
            right_thumb_x: 0,
            right_thumb_y: 0,
        })
    );
}

// Wine `dlls/xinput1_3/main.c` controller_check_caps: buttons 0xFFFF, trigger range 3,
// thumbstick range 7, and no feedback flag without rumble or buzz support.
#[test]
fn capabilities_report_full_gamepad_for_each_flag_argument() {
    let mut table = ControllerTable::default();
    table.add_device("pad", &pad());
    assert_eq!(
        table.capabilities(0, XINPUT_FLAG_GAMEPAD),
        (ERROR_SUCCESS, Some(full_caps()))
    );
    assert_eq!(table.capabilities(0, 0), (ERROR_SUCCESS, Some(full_caps())));
}

#[test]
fn capabilities_without_axes_report_only_buttons() {
    let mut table = ControllerTable::default();
    table.add_device(
        "pad",
        &HidDevice {
            axes: Axes::default(),
            ..pad()
        },
    );
    let (status, caps) = table.capabilities(0, 0);
    assert_eq!(status, ERROR_SUCCESS);
    assert_eq!(
        caps.map(|caps| caps.gamepad),
        Some(GamepadState {
            buttons: 0xFFFF,
            ..GamepadState::default()
        })
    );
}

#[test]
fn capabilities_report_only_present_trigger_axes() {
    let mut table = ControllerTable::default();
    table.add_device(
        "pad",
        &HidDevice {
            axes: Axes {
                z: Some(TRIGGER),
                ..Axes::default()
            },
            ..pad()
        },
    );
    let (status, caps) = table.capabilities(0, 0);
    assert_eq!(status, ERROR_SUCCESS);
    assert_eq!(
        caps.map(|caps| (caps.gamepad.left_trigger, caps.gamepad.right_trigger)),
        Some((3, 0))
    );
}

#[test]
fn capabilities_advertise_feedback_for_rumble_or_buzz() {
    let expected = XInputCapabilities {
        flags: XINPUT_CAPS_FFB_SUPPORTED,
        vibration: vibration(255, 255),
        ..full_caps()
    };
    let mut table = ControllerTable::default();
    table.add_device("rumble", &rumble());
    assert_eq!(
        table.capabilities(0, XINPUT_FLAG_GAMEPAD),
        (ERROR_SUCCESS, Some(expected))
    );

    let mut table = ControllerTable::default();
    table.add_device(
        "buzz",
        &HidDevice {
            has_buzz: true,
            ..pad()
        },
    );
    assert_eq!(
        table.capabilities(0, XINPUT_FLAG_GAMEPAD),
        (ERROR_SUCCESS, Some(expected))
    );
}

#[test]
fn capabilities_from_device_match_the_table_entry() {
    let device = pad();
    assert_eq!(capabilities_from_device(&device), full_caps());
    assert_eq!(
        capabilities_from_device(&HidDevice {
            has_rumble: true,
            ..pad()
        })
        .flags,
        XINPUT_CAPS_FFB_SUPPORTED
    );
}

#[test]
fn disconnected_entry_points_report_not_connected() {
    let mut table = ControllerTable::default();
    assert_eq!(
        table.set_state(0, vibration(1, 2)),
        ERROR_DEVICE_NOT_CONNECTED
    );
    assert_eq!(table.get_state(0), (ERROR_DEVICE_NOT_CONNECTED, None));
    assert_eq!(table.keystroke(0), (ERROR_DEVICE_NOT_CONNECTED, None));
    assert_eq!(
        table.capabilities(0, XINPUT_FLAG_GAMEPAD),
        (ERROR_DEVICE_NOT_CONNECTED, None)
    );
    assert_eq!(table.keystroke(XUSER_INDEX_ANY), (ERROR_EMPTY, None));
}

#[test]
fn battery_information_is_not_supported_for_connected_pad() {
    let mut table = ControllerTable::default();
    table.add_device("pad", &pad());
    assert_eq!(table.battery_information(0), ERROR_NOT_SUPPORTED);
}

// Wine `dlls/xinput1_3/main.c` registry lookup: `override` and `disabled` are compared
// case-sensitively, and the application key takes precedence over the default key.
#[test]
fn registry_values_decide_whether_a_device_is_disabled() {
    assert!(registry_disables_device(Some("override"), None));
    assert!(registry_disables_device(None, Some("disabled")));
    assert!(!registry_disables_device(Some("normal"), Some("override")));
    assert!(!registry_disables_device(Some("Override"), None));
    assert!(!registry_disables_device(None, None));
}
