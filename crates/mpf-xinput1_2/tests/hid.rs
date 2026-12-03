use mpf_xinput1_2::{
    axis_for_usage, classify_haptic, find_device_slot, is_overridden, is_supported_device,
    read_gamepad, Axis, AxisValue, DeviceSlot, Gamepad, HapticRole, HID_USAGE_GENERIC_GAMEPAD,
    HID_USAGE_GENERIC_HATSWITCH, HID_USAGE_GENERIC_JOYSTICK,
    HID_USAGE_GENERIC_MULTI_AXIS_CONTROLLER, HID_USAGE_GENERIC_RX, HID_USAGE_GENERIC_RY,
    HID_USAGE_GENERIC_RZ, HID_USAGE_GENERIC_X, HID_USAGE_GENERIC_Y, HID_USAGE_GENERIC_Z,
    HID_USAGE_HAPTICS_INTENSITY, HID_USAGE_HAPTICS_WAVEFORM_BUZZ, HID_USAGE_HAPTICS_WAVEFORM_CLICK,
    HID_USAGE_HAPTICS_WAVEFORM_RUMBLE, HID_USAGE_PAGE_BUTTON, HID_USAGE_PAGE_GENERIC,
    HID_USAGE_PAGE_VENDOR_DEFINED_BEGIN, XINPUT_GAMEPAD_A, XINPUT_GAMEPAD_B, XINPUT_GAMEPAD_BACK,
    XINPUT_GAMEPAD_DPAD_DOWN, XINPUT_GAMEPAD_DPAD_RIGHT, XINPUT_GAMEPAD_DPAD_UP,
    XINPUT_GAMEPAD_GUIDE, XINPUT_GAMEPAD_LEFT_SHOULDER, XINPUT_GAMEPAD_LEFT_THUMB,
    XINPUT_GAMEPAD_RIGHT_SHOULDER, XINPUT_GAMEPAD_RIGHT_THUMB, XINPUT_GAMEPAD_START,
    XINPUT_GAMEPAD_X, XINPUT_GAMEPAD_Y,
};

const MOUSE_USAGE: u16 = 0x02;

fn axis(axis: Axis, bit_size: u8, logical_min: i32, logical_max: i32, value: u32) -> AxisValue {
    AxisValue {
        axis,
        bit_size,
        logical_min,
        logical_max,
        value,
    }
}

fn previous_gamepad() -> Gamepad {
    Gamepad {
        buttons: XINPUT_GAMEPAD_A | XINPUT_GAMEPAD_DPAD_DOWN,
        left_trigger: 7,
        right_trigger: 8,
        thumb_lx: 1,
        thumb_ly: 2,
        thumb_rx: 3,
        thumb_ry: 4,
    }
}

#[test]
fn hid_usage_constants_match_wine_hidusage_header() {
    assert_eq!(HID_USAGE_PAGE_GENERIC, 0x01);
    assert_eq!(HID_USAGE_PAGE_BUTTON, 0x09);
    assert_eq!(HID_USAGE_PAGE_VENDOR_DEFINED_BEGIN, 0xff00);
    assert_eq!(HID_USAGE_GENERIC_JOYSTICK, 0x04);
    assert_eq!(HID_USAGE_GENERIC_GAMEPAD, 0x05);
    assert_eq!(HID_USAGE_GENERIC_MULTI_AXIS_CONTROLLER, 0x08);
    assert_eq!(HID_USAGE_GENERIC_X, 0x30);
    assert_eq!(HID_USAGE_GENERIC_Y, 0x31);
    assert_eq!(HID_USAGE_GENERIC_Z, 0x32);
    assert_eq!(HID_USAGE_GENERIC_RX, 0x33);
    assert_eq!(HID_USAGE_GENERIC_RY, 0x34);
    assert_eq!(HID_USAGE_GENERIC_RZ, 0x35);
    assert_eq!(HID_USAGE_GENERIC_HATSWITCH, 0x39);
    assert_eq!(HID_USAGE_HAPTICS_INTENSITY, 0x23);
    assert_eq!(HID_USAGE_HAPTICS_WAVEFORM_CLICK, 0x1003);
    assert_eq!(HID_USAGE_HAPTICS_WAVEFORM_BUZZ, 0x1004);
    assert_eq!(HID_USAGE_HAPTICS_WAVEFORM_RUMBLE, 0x1005);
}

#[test]
fn axis_mapping_uses_generic_page_with_z_as_left_trigger() {
    let generic = HID_USAGE_PAGE_GENERIC;
    assert_eq!(
        axis_for_usage(generic, HID_USAGE_GENERIC_X),
        Some(Axis::LeftThumbX)
    );
    assert_eq!(
        axis_for_usage(generic, HID_USAGE_GENERIC_Y),
        Some(Axis::LeftThumbY)
    );
    assert_eq!(
        axis_for_usage(generic, HID_USAGE_GENERIC_RX),
        Some(Axis::RightThumbX)
    );
    assert_eq!(
        axis_for_usage(generic, HID_USAGE_GENERIC_RY),
        Some(Axis::RightThumbY)
    );
    assert_eq!(
        axis_for_usage(generic, HID_USAGE_GENERIC_Z),
        Some(Axis::LeftTrigger),
        "Z is the left trigger in controller_check_caps()"
    );
    assert_eq!(
        axis_for_usage(generic, HID_USAGE_GENERIC_RZ),
        Some(Axis::RightTrigger)
    );
    assert_eq!(
        axis_for_usage(generic, HID_USAGE_GENERIC_HATSWITCH),
        None,
        "the hat switch is read separately, not as an axis"
    );
    assert_eq!(
        axis_for_usage(HID_USAGE_PAGE_BUTTON, HID_USAGE_GENERIC_X),
        None,
        "axis usages on other pages are ignored"
    );
}

#[test]
fn only_gamepad_joystick_and_multi_axis_generic_usages_are_opened() {
    assert!(is_supported_device(
        HID_USAGE_PAGE_GENERIC,
        HID_USAGE_GENERIC_GAMEPAD
    ));
    assert!(is_supported_device(
        HID_USAGE_PAGE_GENERIC,
        HID_USAGE_GENERIC_JOYSTICK
    ));
    assert!(is_supported_device(
        HID_USAGE_PAGE_GENERIC,
        HID_USAGE_GENERIC_MULTI_AXIS_CONTROLLER
    ));
    assert!(!is_supported_device(HID_USAGE_PAGE_GENERIC, MOUSE_USAGE));
    assert!(!is_supported_device(
        HID_USAGE_PAGE_BUTTON,
        HID_USAGE_GENERIC_GAMEPAD
    ));
}

#[test]
fn registry_override_takes_app_value_before_default_and_is_case_sensitive() {
    assert!(!is_overridden(None, None), "no registry values");
    assert!(is_overridden(Some("override"), None));
    assert!(is_overridden(None, Some("disabled")));
    assert!(!is_overridden(Some("enabled"), None));
    assert!(
        !is_overridden(Some("Override"), None),
        "wcscmp comparison is case-sensitive"
    );
    assert!(
        !is_overridden(Some("enabled"), Some("override")),
        "the application value takes precedence over the default value"
    );
    assert!(is_overridden(Some("disabled"), Some("enabled")));
}

#[test]
fn device_slot_scan_prefers_matching_device_then_lowest_free_slot() {
    let empty: [Option<&str>; 4] = [None; 4];
    assert_eq!(
        find_device_slot(&empty, r"\\?\hid#gamepad"),
        DeviceSlot::Free(0)
    );

    let sparse = [Some("a"), None, Some("c"), None];
    assert_eq!(
        find_device_slot(&sparse, "e"),
        DeviceSlot::Free(1),
        "the lowest free slot should be chosen"
    );

    let mixed = [Some("x"), None, Some("y"), Some("z")];
    assert_eq!(
        find_device_slot(&mixed, "X"),
        DeviceSlot::Opened(0),
        "an already-opened path matches case-insensitively, even when a free slot exists"
    );

    let full = [Some("a"), Some("b"), Some("c"), Some("d")];
    assert_eq!(find_device_slot(&full, "c"), DeviceSlot::Opened(2));
    assert_eq!(find_device_slot(&full, "e"), DeviceSlot::Full);
}

#[test]
fn haptic_classification_ignores_left_and_right_rumble_physical_axes() {
    assert_eq!(
        classify_haptic(
            false,
            HID_USAGE_PAGE_GENERIC,
            HID_USAGE_GENERIC_X,
            HID_USAGE_HAPTICS_WAVEFORM_RUMBLE
        ),
        None,
        "waveform caps without an intensity control are skipped"
    );
    assert_eq!(
        classify_haptic(
            true,
            HID_USAGE_PAGE_GENERIC,
            HID_USAGE_GENERIC_Z,
            HID_USAGE_HAPTICS_WAVEFORM_RUMBLE
        ),
        Some(HapticRole::Ignored),
        "physical Z is the left rumble motor and is ignored"
    );
    assert_eq!(
        classify_haptic(
            true,
            HID_USAGE_PAGE_GENERIC,
            HID_USAGE_GENERIC_RZ,
            HID_USAGE_HAPTICS_WAVEFORM_BUZZ
        ),
        Some(HapticRole::Ignored),
        "physical RZ is the right rumble motor and is ignored"
    );
    assert_eq!(
        classify_haptic(
            true,
            HID_USAGE_PAGE_BUTTON,
            HID_USAGE_GENERIC_Z,
            HID_USAGE_HAPTICS_WAVEFORM_RUMBLE
        ),
        Some(HapticRole::Rumble),
        "the physical-axis exclusion applies only to the generic page"
    );
    assert_eq!(
        classify_haptic(
            true,
            HID_USAGE_PAGE_GENERIC,
            HID_USAGE_GENERIC_X,
            HID_USAGE_HAPTICS_WAVEFORM_RUMBLE
        ),
        Some(HapticRole::Rumble)
    );
    assert_eq!(
        classify_haptic(
            true,
            HID_USAGE_PAGE_GENERIC,
            HID_USAGE_GENERIC_X,
            HID_USAGE_HAPTICS_WAVEFORM_BUZZ
        ),
        Some(HapticRole::Buzz)
    );
    assert_eq!(
        classify_haptic(
            true,
            HID_USAGE_PAGE_GENERIC,
            HID_USAGE_GENERIC_X,
            HID_USAGE_HAPTICS_WAVEFORM_CLICK
        ),
        Some(HapticRole::Unsupported),
        "click waveforms are reported as unsupported"
    );
    assert_eq!(
        classify_haptic(true, HID_USAGE_PAGE_GENERIC, HID_USAGE_GENERIC_X, 0),
        Some(HapticRole::Unsupported)
    );
}

#[test]
fn buttons_one_to_ten_map_to_xinput_buttons_in_wine_order() {
    let expected = [
        XINPUT_GAMEPAD_A,
        XINPUT_GAMEPAD_B,
        XINPUT_GAMEPAD_X,
        XINPUT_GAMEPAD_Y,
        XINPUT_GAMEPAD_LEFT_SHOULDER,
        XINPUT_GAMEPAD_RIGHT_SHOULDER,
        XINPUT_GAMEPAD_BACK,
        XINPUT_GAMEPAD_START,
        XINPUT_GAMEPAD_LEFT_THUMB,
        XINPUT_GAMEPAD_RIGHT_THUMB,
    ];
    for (usage, bit) in (1u16..=10).zip(expected) {
        let gamepad = read_gamepad(Gamepad::default(), &[usage], false, None, &[]);
        assert_eq!(gamepad.buttons, bit, "button usage {usage}");
    }
}

#[test]
fn unmapped_button_usages_are_ignored_and_only_eleven_usages_count() {
    assert_eq!(
        read_gamepad(Gamepad::default(), &[0, 11, 12], false, None, &[]).buttons,
        0,
        "usages without a mapping should add no bits"
    );

    let mut usages = [0u16; 12];
    usages[11] = 1;
    assert_eq!(
        read_gamepad(Gamepad::default(), &usages, false, None, &[]).buttons,
        0,
        "HidP_GetUsages fills at most 11 entries, so a twelfth usage is never read"
    );
    usages[10] = 1;
    assert_eq!(
        read_gamepad(Gamepad::default(), &usages, false, None, &[]).buttons,
        XINPUT_GAMEPAD_A,
        "the eleventh usage is read"
    );
}

#[test]
fn buttons_are_recomputed_while_axes_keep_previous_values_when_absent() {
    let gamepad = read_gamepad(previous_gamepad(), &[], false, None, &[]);
    assert_eq!(
        gamepad.buttons, 0,
        "buttons are rebuilt from this report only"
    );
    assert_eq!(
        (
            gamepad.left_trigger,
            gamepad.right_trigger,
            gamepad.thumb_lx,
            gamepad.thumb_ly,
            gamepad.thumb_rx,
            gamepad.thumb_ry,
        ),
        (7, 8, 1, 2, 3, 4),
        "axes without a value in this report keep their previous state"
    );
}

#[test]
fn guide_and_hat_switch_add_buttons_on_top_of_usages() {
    let guide = read_gamepad(Gamepad::default(), &[], true, None, &[]);
    assert_eq!(guide.buttons, XINPUT_GAMEPAD_GUIDE);

    let up_right = read_gamepad(Gamepad::default(), &[], false, Some(2), &[]);
    assert_eq!(
        up_right.buttons,
        XINPUT_GAMEPAD_DPAD_UP | XINPUT_GAMEPAD_DPAD_RIGHT
    );

    let neutral = read_gamepad(previous_gamepad(), &[], false, Some(0), &[]);
    assert_eq!(
        neutral.buttons, 0,
        "a neutral hat clears the previous D-pad bits"
    );
}

#[test]
fn axes_scale_into_xinput_ranges_by_usage() {
    let axes = [
        axis(Axis::LeftThumbX, 16, -32768, 32767, 0x7fff),
        axis(Axis::LeftThumbY, 16, -32768, 32767, 0x8000),
        axis(Axis::RightThumbX, 16, -32768, 32767, 0),
        axis(Axis::RightThumbY, 16, -32768, 32767, 0xffff),
        axis(Axis::LeftTrigger, 8, 0, 255, 255),
        axis(Axis::RightTrigger, 8, 0, 255, 127),
    ];
    let gamepad = read_gamepad(Gamepad::default(), &[], false, None, &axes);
    assert_eq!(gamepad.thumb_lx, 32767);
    assert_eq!(gamepad.thumb_ly, -32768);
    assert_eq!(gamepad.thumb_rx, 0);
    assert_eq!(
        gamepad.thumb_ry, -1,
        "0xffff is -1 with a 16-bit signed range"
    );
    assert_eq!(gamepad.left_trigger, 255);
    assert_eq!(gamepad.right_trigger, 127);
}

#[test]
fn out_of_range_axis_value_scales_to_zero() {
    let gamepad = read_gamepad(
        previous_gamepad(),
        &[],
        false,
        None,
        &[axis(Axis::RightTrigger, 8, 0, 100, 200)],
    );
    assert_eq!(
        gamepad.right_trigger, 0,
        "a value outside the logical range scales to zero"
    );
}

#[test]
fn zero_logical_span_axis_wraps_like_wine_truncation() {
    let gamepad = read_gamepad(
        Gamepad::default(),
        &[],
        false,
        None,
        &[
            axis(Axis::RightTrigger, 8, 5, 5, 5),
            axis(Axis::LeftThumbX, 8, 5, 5, 5),
        ],
    );
    assert_eq!(
        gamepad.right_trigger, 255,
        "-1 from MulDiv truncates to BYTE 255"
    );
    assert_eq!(
        gamepad.thumb_lx, 32767,
        "-32769 from MulDiv truncates to SHORT 32767"
    );
}

#[test]
fn one_bit_axis_reads_as_unsigned_bit() {
    let gamepad = read_gamepad(
        Gamepad::default(),
        &[],
        false,
        None,
        &[axis(Axis::LeftTrigger, 1, -1, 1, 1)],
    );
    assert_eq!(gamepad.left_trigger, 255);
}
