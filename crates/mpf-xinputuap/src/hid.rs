use crate::{
    GamepadState, XINPUT_GAMEPAD_A, XINPUT_GAMEPAD_B, XINPUT_GAMEPAD_BACK,
    XINPUT_GAMEPAD_DPAD_DOWN, XINPUT_GAMEPAD_DPAD_LEFT, XINPUT_GAMEPAD_DPAD_RIGHT,
    XINPUT_GAMEPAD_DPAD_UP, XINPUT_GAMEPAD_GUIDE, XINPUT_GAMEPAD_LEFT_SHOULDER,
    XINPUT_GAMEPAD_LEFT_THUMB, XINPUT_GAMEPAD_RIGHT_SHOULDER, XINPUT_GAMEPAD_RIGHT_THUMB,
    XINPUT_GAMEPAD_START, XINPUT_GAMEPAD_X, XINPUT_GAMEPAD_Y,
};

/// `HID_USAGE_PAGE_GENERIC` from `include/hidusage.h`.
pub const HID_USAGE_PAGE_GENERIC: u16 = 0x01;
/// `HID_USAGE_GENERIC_JOYSTICK` from `include/hidusage.h`.
pub const HID_USAGE_GENERIC_JOYSTICK: u16 = 0x04;
/// `HID_USAGE_GENERIC_GAMEPAD` from `include/hidusage.h`.
pub const HID_USAGE_GENERIC_GAMEPAD: u16 = 0x05;
/// `HID_USAGE_GENERIC_MULTI_AXIS_CONTROLLER` from `include/hidusage.h`.
pub const HID_USAGE_GENERIC_MULTI_AXIS_CONTROLLER: u16 = 0x08;

/// Logical range and bit width of one HID input axis, as reported by `HidP_GetCaps` and
/// `HidP_GetValueCaps` in `dlls/xinput1_3/main.c`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AxisCaps {
    pub logical_min: i32,
    pub logical_max: i32,
    pub bit_size: u16,
}

/// One value per axis that `read_controller_state` reads. `z` is the left trigger and `rz`
/// the right trigger, as in `dlls/xinput1_3/main.c`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Axes<T> {
    pub x: T,
    pub y: T,
    pub rx: T,
    pub ry: T,
    pub z: T,
    pub rz: T,
}

/// The decoded fields of one HID input report that `read_controller_state` consumes.
///
/// `button_usages` holds the Button-page usages in report order, `has_vendor_usage` is
/// whether the vendor-defined guide usage is set, and `hat` is the Generic Desktop hat
/// switch value. Raw HID report byte layout is not modeled.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HidInputReport {
    pub button_usages: Vec<u16>,
    pub has_vendor_usage: bool,
    pub hat: Option<u32>,
    pub axes: Axes<Option<u32>>,
}

const BUTTON_USAGE_LIMIT: usize = 11;

fn sign_bit(bit_size: u16) -> Option<u32> {
    1u32.checked_shl(u32::from(bit_size.checked_sub(1)?))
}

/// Sign-extends a raw axis value when the logical range is signed and the sign bit is wider
/// than one bit. Other values are returned unchanged.
pub fn sign_extend(value: u32, caps: AxisCaps) -> i32 {
    match sign_bit(caps.bit_size) {
        Some(sign) if sign > 1 && caps.logical_min < 0 => {
            value.wrapping_sub((value & sign) << 1) as i32
        }
        _ => value as i32,
    }
}

/// `scale_value` from `dlls/xinput1_3/main.c`: maps a raw reading from the logical range
/// onto `[min, max]`. A reading outside an empty or inverted range maps to zero.
pub fn scale_value(value: u32, caps: AxisCaps, min: i32, max: i32) -> i32 {
    let tmp = sign_extend(value, caps);
    if caps.logical_min > caps.logical_max || tmp < caps.logical_min || tmp > caps.logical_max {
        return 0;
    }
    min.wrapping_add(mul_div(
        tmp.wrapping_sub(caps.logical_min),
        max.wrapping_sub(min),
        caps.logical_max.wrapping_sub(caps.logical_min),
    ))
}

/// `MulDiv` from `dlls/kernelbase/main.c`: `a * b / c` rounded half away from zero, or `-1`
/// when `c` is zero or the result lies outside `[-2147483647, 2147483647]`.
pub fn mul_div(a: i32, b: i32, c: i32) -> i32 {
    if c == 0 {
        return -1;
    }
    let (a, c) = if c < 0 {
        (-i64::from(a), -i64::from(c))
    } else {
        (i64::from(a), i64::from(c))
    };
    let b = i64::from(b);
    let bias = c / 2;
    let ret = if (a < 0 && b < 0) || (a >= 0 && b >= 0) {
        (a * b + bias) / c
    } else {
        (a * b - bias) / c
    };
    match i32::try_from(ret) {
        Ok(value) if value != i32::MIN => value,
        _ => -1,
    }
}

fn scaled(reading: Option<u32>, caps: Option<AxisCaps>, min: i32, max: i32) -> Option<i32> {
    match (reading, caps) {
        (Some(value), Some(caps)) => Some(scale_value(value, caps, min, max)),
        _ => None,
    }
}

fn trigger(reading: Option<u32>, caps: Option<AxisCaps>, previous: u8) -> u8 {
    match scaled(reading, caps, 0, 255) {
        Some(value) => value as u8,
        None => previous,
    }
}

fn thumb(reading: Option<u32>, caps: Option<AxisCaps>, previous: i16) -> i16 {
    match scaled(reading, caps, -32768, 32767) {
        Some(value) => value as i16,
        None => previous,
    }
}

fn button_for_usage(usage: u16) -> u16 {
    match usage {
        1 => XINPUT_GAMEPAD_A,
        2 => XINPUT_GAMEPAD_B,
        3 => XINPUT_GAMEPAD_X,
        4 => XINPUT_GAMEPAD_Y,
        5 => XINPUT_GAMEPAD_LEFT_SHOULDER,
        6 => XINPUT_GAMEPAD_RIGHT_SHOULDER,
        7 => XINPUT_GAMEPAD_BACK,
        8 => XINPUT_GAMEPAD_START,
        9 => XINPUT_GAMEPAD_LEFT_THUMB,
        10 => XINPUT_GAMEPAD_RIGHT_THUMB,
        _ => 0,
    }
}

fn hat_buttons(hat: Option<u32>) -> u16 {
    match hat {
        Some(1) => XINPUT_GAMEPAD_DPAD_UP,
        Some(2) => XINPUT_GAMEPAD_DPAD_UP | XINPUT_GAMEPAD_DPAD_RIGHT,
        Some(3) => XINPUT_GAMEPAD_DPAD_RIGHT,
        Some(4) => XINPUT_GAMEPAD_DPAD_RIGHT | XINPUT_GAMEPAD_DPAD_DOWN,
        Some(5) => XINPUT_GAMEPAD_DPAD_DOWN,
        Some(6) => XINPUT_GAMEPAD_DPAD_DOWN | XINPUT_GAMEPAD_DPAD_LEFT,
        Some(7) => XINPUT_GAMEPAD_DPAD_LEFT,
        Some(8) => XINPUT_GAMEPAD_DPAD_LEFT | XINPUT_GAMEPAD_DPAD_UP,
        _ => 0,
    }
}

fn buttons_from_report(report: &HidInputReport) -> u16 {
    let mut buttons = hat_buttons(report.hat);
    for usage in report.button_usages.iter().take(BUTTON_USAGE_LIMIT) {
        buttons |= button_for_usage(*usage);
    }
    if report.has_vendor_usage {
        buttons |= XINPUT_GAMEPAD_GUIDE;
    }
    buttons
}

/// `read_controller_state` from `dlls/xinput1_3/main.c`: rebuilds the buttons from the
/// report, and maps each axis that has both a reading and capabilities. Missing values
/// keep the previous state.
pub fn gamepad_from_report(
    caps: &Axes<Option<AxisCaps>>,
    report: &HidInputReport,
    previous: &GamepadState,
) -> GamepadState {
    let axes = &report.axes;
    GamepadState {
        buttons: buttons_from_report(report),
        left_trigger: trigger(axes.z, caps.z, previous.left_trigger),
        right_trigger: trigger(axes.rz, caps.rz, previous.right_trigger),
        left_thumb_x: thumb(axes.x, caps.x, previous.left_thumb_x),
        left_thumb_y: thumb(axes.y, caps.y, previous.left_thumb_y),
        right_thumb_x: thumb(axes.rx, caps.rx, previous.right_thumb_x),
        right_thumb_y: thumb(axes.ry, caps.ry, previous.right_thumb_y),
    }
}
