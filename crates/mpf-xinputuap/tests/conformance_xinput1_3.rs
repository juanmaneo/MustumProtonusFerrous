//! Cases seeded from `dlls/xinput1_3/tests/xinput.c`. `dlls/xinputuap` has no tests directory,
//! and `PARENTSRC = ../xinput1_3` compiles the same `main.c`.

use mpf_xinputuap::{
    Axes, AxisCaps, ControllerTable, GamepadState, HidDevice, HidInputReport, Keystroke,
    OutputReport, XInputVibration, ERROR_BAD_ARGUMENTS, ERROR_DEVICE_NOT_CONNECTED, ERROR_EMPTY,
    ERROR_NOT_SUPPORTED, ERROR_SUCCESS, HID_USAGE_GENERIC_GAMEPAD, HID_USAGE_PAGE_GENERIC,
    VK_PAD_A, XINPUT_FLAG_GAMEPAD, XINPUT_KEYSTROKE_KEYDOWN, XUSER_INDEX_ANY, XUSER_MAX_COUNT,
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

fn pad(has_rumble: bool) -> HidDevice {
    HidDevice {
        usage_page: HID_USAGE_PAGE_GENERIC,
        usage: HID_USAGE_GENERIC_GAMEPAD,
        disabled_by_registry: false,
        axes: Axes {
            x: Some(THUMB),
            y: Some(THUMB),
            rx: Some(THUMB),
            ry: Some(THUMB),
            z: Some(TRIGGER),
            rz: Some(TRIGGER),
        },
        has_rumble,
        has_buzz: false,
    }
}

fn vibration(left_motor_speed: u16, right_motor_speed: u16) -> XInputVibration {
    XInputVibration {
        left_motor_speed,
        right_motor_speed,
    }
}

fn output(left_motor_speed: u16, right_motor_speed: u16) -> OutputReport {
    OutputReport {
        index: 0,
        vibration: vibration(left_motor_speed, right_motor_speed),
    }
}

// `test_set_state`: index 5 is rejected, and a disconnected index reports not connected.
#[test]
fn test_set_state_rejects_bad_index_and_reports_disconnected_slots() {
    let mut table = ControllerTable::default();
    assert_eq!(
        table.set_state(XUSER_MAX_COUNT + 1, vibration(0, 0)),
        ERROR_BAD_ARGUMENTS
    );
    for index in 0..XUSER_MAX_COUNT {
        assert_eq!(
            table.set_state(index, vibration(0, 0)),
            ERROR_DEVICE_NOT_CONNECTED,
            "index {index}"
        );
    }
}

// `test_set_state` vibration sequence. The Wine test comment expects the 65535 value set while
// disabled to play after `XInputEnable(1)`. `main.c` stores it without writing, and
// `controller_enable` does not replay it, so this port follows `main.c`.
#[test]
fn test_set_state_vibration_sequence_on_rumble_pad() {
    let mut table = ControllerTable::default();
    table.add_device("pad", &pad(true));

    assert_eq!(table.set_state(0, vibration(32767, 32767)), ERROR_SUCCESS);
    assert_eq!(table.set_state(0, vibration(0, 0)), ERROR_SUCCESS);
    table.set_enabled(false);
    assert_eq!(table.set_state(0, vibration(65535, 65535)), ERROR_SUCCESS);
    table.set_enabled(true);
    assert_eq!(
        table.take_output_reports(),
        vec![output(32767, 32767), output(0, 0)]
    );

    assert_eq!(table.set_state(0, vibration(0, 0)), ERROR_SUCCESS);
    assert_eq!(table.take_output_reports(), vec![output(0, 0)]);
}

// `test_get_state`: a NULL state pointer, index 4 and index 5 are rejected; empty slots are
// not connected.
#[test]
fn test_get_state_checks_arguments_and_connection() {
    let mut table = ControllerTable::default();
    assert_eq!(
        mpf_xinputuap::validate_state_call(0, false),
        ERROR_BAD_ARGUMENTS
    );
    assert_eq!(table.get_state(4), (ERROR_BAD_ARGUMENTS, None));
    assert_eq!(table.get_state(5), (ERROR_BAD_ARGUMENTS, None));
    for index in 0..XUSER_MAX_COUNT {
        assert_eq!(
            table.get_state(index),
            (ERROR_DEVICE_NOT_CONNECTED, None),
            "index {index}"
        );
    }

    table.add_device("pad", &pad(false));
    let (status, state) = table.get_state(0);
    assert_eq!(status, ERROR_SUCCESS);
    assert_eq!(
        state.map(|state| state.gamepad),
        Some(GamepadState::default())
    );
}

// `test_get_keystroke`: each index is EMPTY, SUCCESS or NOT_CONNECTED; index 5 is rejected.
#[test]
fn test_get_keystroke_statuses_per_index() {
    let mut table = ControllerTable::default();
    table.add_device("pad", &pad(false));
    table.apply_report(
        0,
        &HidInputReport {
            button_usages: vec![1],
            ..HidInputReport::default()
        },
    );
    assert_eq!(
        table.keystroke(0),
        (
            ERROR_SUCCESS,
            Some(Keystroke {
                virtual_key: VK_PAD_A,
                unicode: 0,
                flags: XINPUT_KEYSTROKE_KEYDOWN,
                user_index: 0,
                hid_code: 0,
            })
        )
    );
    for index in 0..XUSER_MAX_COUNT {
        let (status, _) = table.keystroke(index);
        assert!(
            [ERROR_EMPTY, ERROR_SUCCESS, ERROR_DEVICE_NOT_CONNECTED].contains(&status),
            "index {index} gave {status}"
        );
    }
    assert_eq!(table.keystroke(5), (ERROR_BAD_ARGUMENTS, None));
}

#[test]
fn test_get_keystroke_any_on_empty_table_is_empty() {
    let mut table = ControllerTable::default();
    assert_eq!(table.keystroke(XUSER_INDEX_ANY), (ERROR_EMPTY, None));
}

// `test_get_capabilities`: a disconnected index is NOT_CONNECTED, index 5 is rejected, and a
// connected gamepad reports SUCCESS.
#[test]
fn test_get_capabilities_statuses() {
    let mut table = ControllerTable::default();
    assert_eq!(
        table.capabilities(0, XINPUT_FLAG_GAMEPAD),
        (ERROR_DEVICE_NOT_CONNECTED, None)
    );
    assert_eq!(
        table.capabilities(5, XINPUT_FLAG_GAMEPAD),
        (ERROR_BAD_ARGUMENTS, None)
    );

    table.add_device("pad", &pad(false));
    let (status, caps) = table.capabilities(0, XINPUT_FLAG_GAMEPAD);
    assert_eq!(status, ERROR_SUCCESS);
    assert!(caps.is_some());
}

// `test_get_batteryinformation`: the Wine test accepts SUCCESS or NOT_CONNECTED for a connected
// pad, while `main.c` returns ERROR_NOT_SUPPORTED. This port follows `main.c`.
#[test]
fn test_get_batteryinformation_statuses() {
    let mut table = ControllerTable::default();
    assert_eq!(table.battery_information(0), ERROR_DEVICE_NOT_CONNECTED);
    assert_eq!(table.battery_information(5), ERROR_BAD_ARGUMENTS);

    table.add_device("pad", &pad(false));
    assert_eq!(table.battery_information(0), ERROR_NOT_SUPPORTED);
    assert_eq!(table.battery_information(5), ERROR_BAD_ARGUMENTS);
}
