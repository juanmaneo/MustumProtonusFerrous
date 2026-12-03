use mpf_xinputuap::{
    gamepad_from_report, mul_div, scale_value, sign_extend, Axes, AxisCaps, GamepadState,
    HidInputReport, XINPUT_GAMEPAD_A, XINPUT_GAMEPAD_B, XINPUT_GAMEPAD_BACK,
    XINPUT_GAMEPAD_DPAD_DOWN, XINPUT_GAMEPAD_DPAD_LEFT, XINPUT_GAMEPAD_DPAD_RIGHT,
    XINPUT_GAMEPAD_DPAD_UP, XINPUT_GAMEPAD_GUIDE, XINPUT_GAMEPAD_LEFT_SHOULDER,
    XINPUT_GAMEPAD_LEFT_THUMB, XINPUT_GAMEPAD_RIGHT_SHOULDER, XINPUT_GAMEPAD_RIGHT_THUMB,
    XINPUT_GAMEPAD_START, XINPUT_GAMEPAD_X, XINPUT_GAMEPAD_Y,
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

fn caps(logical_min: i32, logical_max: i32, bit_size: u16) -> AxisCaps {
    AxisCaps {
        logical_min,
        logical_max,
        bit_size,
    }
}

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

fn usages(button_usages: &[u16]) -> HidInputReport {
    HidInputReport {
        button_usages: button_usages.to_vec(),
        ..HidInputReport::default()
    }
}

fn map(report: &HidInputReport) -> GamepadState {
    gamepad_from_report(&full_axes(), report, &GamepadState::default())
}

// Wine `kernelbase/main.c` MulDiv: rounding by the sign of a*b, truncating division,
// and -1 for a zero divisor or a result outside [-2147483647, 2147483647].
#[test]
fn mul_div_matches_kernelbase_rounding_and_failure_results() {
    let cases = [
        ((3, 1, 4), 1),
        ((-3, 1, 4), -1),
        ((3, -1, 4), -1),
        ((-3, -1, 4), 1),
        ((3, 1, -4), -1),
        ((-3, -1, -4), -1),
        ((7, 3, 2), 11),
        ((5, 5, 0), -1),
        ((i32::MIN, 1, 1), -1),
        ((i32::MAX, 2, 1), -1),
        ((i32::MIN, -1, 1), -1),
        ((-2_147_483_647, 1, 1), -2_147_483_647),
    ];
    for ((a, b, c), expected) in cases {
        assert_eq!(mul_div(a, b, c), expected, "MulDiv({a}, {b}, {c})");
    }
}

// Wine `dlls/xinput1_3/main.c` sign_extend: only signed axes with a sign bit wider than one
// bit are extended.
#[test]
fn sign_extend_follows_logical_minimum_and_bit_size() {
    assert_eq!(sign_extend(0xFF, caps(-128, 127, 8)), -1);
    assert_eq!(sign_extend(0x80, caps(-128, 127, 8)), -128);
    assert_eq!(sign_extend(0x7F, caps(-128, 127, 8)), 127);
    assert_eq!(sign_extend(0xFF, caps(0, 255, 8)), 255);
    assert_eq!(sign_extend(0xFFF0, caps(-32768, 32767, 16)), -16);
    assert_eq!(
        sign_extend(0x8000_0001, caps(-2_147_483_647, 2_147_483_647, 32)),
        -2_147_483_647
    );
    assert_eq!(sign_extend(1, caps(-1, 1, 1)), 1);
    assert_eq!(sign_extend(0xFF, caps(-1, 1, 0)), 255);
    assert_eq!(sign_extend(0xFF, caps(-1, 1, 33)), 255);
}

// Wine `dlls/xinput1_3/main.c` scale_value: the logical range maps linearly onto the output
// range, values outside it or with an inverted range map to zero.
#[test]
fn scale_value_maps_logical_range_and_rejects_out_of_range_readings() {
    assert_eq!(scale_value(0, THUMB, -32768, 32767), -32768);
    assert_eq!(scale_value(65535, THUMB, -32768, 32767), 32767);
    assert_eq!(scale_value(32768, THUMB, -32768, 32767), 0);
    assert_eq!(scale_value(128, TRIGGER, 0, 255), 128);
    assert_eq!(scale_value(256, TRIGGER, 0, 255), 0);
    assert_eq!(scale_value(5, caps(10, 20, 8), 0, 255), 0);
    assert_eq!(scale_value(25, caps(10, 20, 8), 0, 255), 0);
    assert_eq!(scale_value(15, caps(20, 10, 8), 0, 255), 0);
    assert_eq!(scale_value(5, caps(5, 5, 8), -32768, 32767), -32769);
}

// Wine `dlls/xinput1_3/main.c` gamepad_from_report: HID usages 1..=10 are the ten physical
// buttons, anything else (and anything past the eleventh usage) is ignored.
#[test]
fn button_usages_one_through_ten_map_to_xinput_buttons() {
    assert_eq!(
        map(&usages(&(1..=10).collect::<Vec<u16>>())).buttons,
        0xF3F0
    );
    assert_eq!(map(&usages(&[0, 11, 12])).buttons, 0);
    let mut eleven_usages = vec![0; 10];
    eleven_usages.extend([1, 2]);
    assert_eq!(map(&usages(&eleven_usages)).buttons, XINPUT_GAMEPAD_A);
}

#[test]
fn vendor_usage_maps_to_guide_button() {
    let report = HidInputReport {
        has_vendor_usage: true,
        ..HidInputReport::default()
    };
    assert_eq!(map(&report).buttons, XINPUT_GAMEPAD_GUIDE);
}

#[test]
fn hat_switch_values_map_to_dpad_directions() {
    let expected = [
        (0, 0),
        (1, XINPUT_GAMEPAD_DPAD_UP),
        (2, XINPUT_GAMEPAD_DPAD_UP | XINPUT_GAMEPAD_DPAD_RIGHT),
        (3, XINPUT_GAMEPAD_DPAD_RIGHT),
        (4, XINPUT_GAMEPAD_DPAD_RIGHT | XINPUT_GAMEPAD_DPAD_DOWN),
        (5, XINPUT_GAMEPAD_DPAD_DOWN),
        (6, XINPUT_GAMEPAD_DPAD_DOWN | XINPUT_GAMEPAD_DPAD_LEFT),
        (7, XINPUT_GAMEPAD_DPAD_LEFT),
        (8, XINPUT_GAMEPAD_DPAD_LEFT | XINPUT_GAMEPAD_DPAD_UP),
        (9, 0),
    ];
    for (hat, buttons) in expected {
        let report = HidInputReport {
            hat: Some(hat),
            ..HidInputReport::default()
        };
        assert_eq!(map(&report).buttons, buttons, "hat value {hat}");
    }
}

#[test]
fn buttons_are_rebuilt_from_each_report() {
    let previous = GamepadState {
        buttons: 0xFFFF,
        ..GamepadState::default()
    };
    let state = gamepad_from_report(&full_axes(), &HidInputReport::default(), &previous);
    assert_eq!(
        state.buttons, 0,
        "a report without buttons clears every button"
    );
}

#[test]
fn unread_axes_keep_previous_values() {
    let previous = GamepadState {
        buttons: 0,
        left_trigger: 9,
        right_trigger: 10,
        left_thumb_x: 11,
        left_thumb_y: 12,
        right_thumb_x: 13,
        right_thumb_y: 14,
    };
    let state = gamepad_from_report(&full_axes(), &HidInputReport::default(), &previous);
    assert_eq!(state, previous);
}

#[test]
fn axes_without_capabilities_keep_previous_values() {
    let previous = GamepadState {
        left_thumb_x: 11,
        right_trigger: 10,
        ..GamepadState::default()
    };
    let report = HidInputReport {
        axes: Axes {
            x: Some(0),
            rz: Some(255),
            ..Axes::default()
        },
        ..HidInputReport::default()
    };
    let caps: Axes<Option<AxisCaps>> = Axes::default();
    let state = gamepad_from_report(&caps, &report, &previous);
    assert_eq!(state, previous);
}

#[test]
fn out_of_range_trigger_reading_maps_to_zero_not_previous() {
    let axes = Axes {
        z: Some(caps(0, 100, 8)),
        ..Axes::default()
    };
    let report = HidInputReport {
        axes: Axes {
            z: Some(200),
            ..Axes::default()
        },
        ..HidInputReport::default()
    };
    let previous = GamepadState {
        left_trigger: 9,
        ..GamepadState::default()
    };
    let state = gamepad_from_report(&axes, &report, &previous);
    assert_eq!(state.left_trigger, 0);
}

#[test]
fn degenerate_axis_range_wraps_to_wine_result() {
    let axes = Axes {
        x: Some(caps(5, 5, 8)),
        z: Some(caps(5, 5, 8)),
        ..Axes::default()
    };
    let report = HidInputReport {
        axes: Axes {
            x: Some(5),
            z: Some(5),
            ..Axes::default()
        },
        ..HidInputReport::default()
    };
    let state = gamepad_from_report(&axes, &report, &GamepadState::default());
    assert_eq!(state.left_thumb_x, 32767);
    assert_eq!(state.left_trigger, 255);
}

#[test]
fn axis_readings_map_to_thumbsticks_and_triggers() {
    let previous = GamepadState {
        right_thumb_y: 1234,
        ..GamepadState::default()
    };
    let report = HidInputReport {
        axes: Axes {
            x: Some(0),
            y: Some(65535),
            rx: Some(32768),
            ry: None,
            z: Some(255),
            rz: Some(0),
        },
        ..HidInputReport::default()
    };
    let state = gamepad_from_report(&full_axes(), &report, &previous);
    assert_eq!(state.left_thumb_x, -32768);
    assert_eq!(state.left_thumb_y, 32767);
    assert_eq!(state.right_thumb_x, 0);
    assert_eq!(state.right_thumb_y, 1234);
    assert_eq!(state.left_trigger, 255);
    assert_eq!(state.right_trigger, 0);
}

// Wine `dlls/xinput1_3/tests/xinput.c` check_hid_caps (LX check, `HidP value == sThumbLX + 32768`):
// the 16-bit thumbstick value round-trips through the HID logical range.
#[test]
fn left_thumb_x_matches_wine_hid_value_offset() {
    for value in [0u32, 1, 32767, 32768, 65535] {
        let report = HidInputReport {
            axes: Axes {
                x: Some(value),
                ..Axes::default()
            },
            ..HidInputReport::default()
        };
        let state = gamepad_from_report(&full_axes(), &report, &GamepadState::default());
        assert_eq!(
            i64::from(state.left_thumb_x) + 32768,
            i64::from(value),
            "HID value {value}"
        );
    }
}

#[test]
fn button_constants_match_wine_bit_layout() {
    let expected = [
        (1, XINPUT_GAMEPAD_A),
        (2, XINPUT_GAMEPAD_B),
        (3, XINPUT_GAMEPAD_X),
        (4, XINPUT_GAMEPAD_Y),
        (5, XINPUT_GAMEPAD_LEFT_SHOULDER),
        (6, XINPUT_GAMEPAD_RIGHT_SHOULDER),
        (7, XINPUT_GAMEPAD_BACK),
        (8, XINPUT_GAMEPAD_START),
        (9, XINPUT_GAMEPAD_LEFT_THUMB),
        (10, XINPUT_GAMEPAD_RIGHT_THUMB),
    ];
    for (usage, button) in expected {
        assert_eq!(map(&usages(&[usage])).buttons, button, "usage {usage}");
    }
}
