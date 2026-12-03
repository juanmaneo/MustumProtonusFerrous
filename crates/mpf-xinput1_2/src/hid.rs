use crate::state::Gamepad;
use crate::xinput::{
    hat_switch_buttons, scale_hid_value, XINPUT_GAMEPAD_A, XINPUT_GAMEPAD_B, XINPUT_GAMEPAD_BACK,
    XINPUT_GAMEPAD_GUIDE, XINPUT_GAMEPAD_LEFT_SHOULDER, XINPUT_GAMEPAD_LEFT_THUMB,
    XINPUT_GAMEPAD_RIGHT_SHOULDER, XINPUT_GAMEPAD_RIGHT_THUMB, XINPUT_GAMEPAD_START,
    XINPUT_GAMEPAD_X, XINPUT_GAMEPAD_Y,
};

/// `HID_USAGE_PAGE_GENERIC` from `include/hidusage.h`.
pub const HID_USAGE_PAGE_GENERIC: u16 = 0x01;
/// `HID_USAGE_PAGE_BUTTON` from `include/hidusage.h`.
pub const HID_USAGE_PAGE_BUTTON: u16 = 0x09;
/// `HID_USAGE_PAGE_HAPTICS` from `include/hidusage.h`.
pub const HID_USAGE_PAGE_HAPTICS: u16 = 0x0e;
/// `HID_USAGE_PAGE_VENDOR_DEFINED_BEGIN` from `include/hidusage.h`; the guide button lives here.
pub const HID_USAGE_PAGE_VENDOR_DEFINED_BEGIN: u16 = 0xff00;

/// `HID_USAGE_GENERIC_*` values from `include/hidusage.h`.
pub const HID_USAGE_GENERIC_JOYSTICK: u16 = 0x04;
pub const HID_USAGE_GENERIC_GAMEPAD: u16 = 0x05;
pub const HID_USAGE_GENERIC_MULTI_AXIS_CONTROLLER: u16 = 0x08;
pub const HID_USAGE_GENERIC_X: u16 = 0x30;
pub const HID_USAGE_GENERIC_Y: u16 = 0x31;
pub const HID_USAGE_GENERIC_Z: u16 = 0x32;
pub const HID_USAGE_GENERIC_RX: u16 = 0x33;
pub const HID_USAGE_GENERIC_RY: u16 = 0x34;
pub const HID_USAGE_GENERIC_RZ: u16 = 0x35;
pub const HID_USAGE_GENERIC_HATSWITCH: u16 = 0x39;

/// `HID_USAGE_HAPTICS_*` values from `include/hidusage.h`.
pub const HID_USAGE_HAPTICS_INTENSITY: u16 = 0x23;
pub const HID_USAGE_HAPTICS_WAVEFORM_CLICK: u16 = 0x1003;
pub const HID_USAGE_HAPTICS_WAVEFORM_BUZZ: u16 = 0x1004;
pub const HID_USAGE_HAPTICS_WAVEFORM_RUMBLE: u16 = 0x1005;

const MAX_BUTTON_USAGES: usize = 11;

/// Logical axes that `controller_check_caps()` and `read_controller_state()` in
/// `dlls/xinput1_3/main.c` read from the generic desktop page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    LeftThumbX,
    LeftThumbY,
    RightThumbX,
    RightThumbY,
    LeftTrigger,
    RightTrigger,
}

/// Maps a generic-desktop usage to the XInput axis Wine reads for it. Z is the left trigger and
/// RZ is the right trigger, as in `check_value_caps()`.
pub fn axis_for_usage(page: u16, usage: u16) -> Option<Axis> {
    if page != HID_USAGE_PAGE_GENERIC {
        return None;
    }
    match usage {
        HID_USAGE_GENERIC_X => Some(Axis::LeftThumbX),
        HID_USAGE_GENERIC_Y => Some(Axis::LeftThumbY),
        HID_USAGE_GENERIC_Z => Some(Axis::LeftTrigger),
        HID_USAGE_GENERIC_RX => Some(Axis::RightThumbX),
        HID_USAGE_GENERIC_RY => Some(Axis::RightThumbY),
        HID_USAGE_GENERIC_RZ => Some(Axis::RightTrigger),
        _ => None,
    }
}

/// `open_device_at_index()` accepts only these generic-desktop top-level usages.
pub fn is_supported_device(page: u16, usage: u16) -> bool {
    page == HID_USAGE_PAGE_GENERIC
        && matches!(
            usage,
            HID_USAGE_GENERIC_GAMEPAD
                | HID_USAGE_GENERIC_JOYSTICK
                | HID_USAGE_GENERIC_MULTI_AXIS_CONTROLLER
        )
}

/// `device_is_overridden()` in `dlls/xinput1_3/main.c`. The application value takes precedence
/// over the default value, and only the exact strings `"override"` and `"disabled"` disable the
/// device. Registry lookups are the caller's job; the product-string gate is documented in
/// `PORTING.md`.
pub fn is_overridden(app_value: Option<&str>, default_value: Option<&str>) -> bool {
    matches!(app_value.or(default_value), Some("override" | "disabled"))
}

/// Result of `find_opened_device()` in `dlls/xinput1_3/main.c`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceSlot {
    /// The path is already open in this slot.
    Opened(usize),
    /// The path is not open; this is the lowest free slot.
    Free(usize),
    /// The path is not open and no slot is free.
    Full,
}

/// Scans slots from the highest index down, as `find_opened_device()` does. A path match
/// (compared case-insensitively, as `wcsicmp` does for ASCII) returns immediately; otherwise the
/// lowest free slot is reported.
pub fn find_device_slot(opened: &[Option<&str>], path: &str) -> DeviceSlot {
    let mut free = None;
    for (index, slot) in opened.iter().enumerate().rev() {
        match slot {
            None => free = Some(index),
            Some(opened_path) if opened_path.eq_ignore_ascii_case(path) => {
                return DeviceSlot::Opened(index)
            }
            Some(_) => {}
        }
    }
    free.map_or(DeviceSlot::Full, DeviceSlot::Free)
}

/// Haptic output role of a waveform value cap, as chosen by `check_waveform_caps()`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HapticRole {
    Rumble,
    Buzz,
    /// The physical link is one of the rumble motors (generic Z or RZ), which Wine skips.
    Ignored,
    /// A waveform that Wine reports as unsupported and does not map.
    Unsupported,
}

/// Classifies one waveform value cap in the order used by `check_waveform_caps()`. Caps without an
/// intensity control are skipped, which returns `None`.
pub fn classify_haptic(
    has_intensity: bool,
    physical_page: u16,
    physical_usage: u16,
    waveform: u16,
) -> Option<HapticRole> {
    if !has_intensity {
        return None;
    }
    if physical_page == HID_USAGE_PAGE_GENERIC
        && matches!(physical_usage, HID_USAGE_GENERIC_Z | HID_USAGE_GENERIC_RZ)
    {
        return Some(HapticRole::Ignored);
    }
    Some(match waveform {
        HID_USAGE_HAPTICS_WAVEFORM_RUMBLE => HapticRole::Rumble,
        HID_USAGE_HAPTICS_WAVEFORM_BUZZ => HapticRole::Buzz,
        _ => HapticRole::Unsupported,
    })
}

/// One axis value from an input report, with the capabilities Wine scales it against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AxisValue {
    pub axis: Axis,
    pub bit_size: u8,
    pub logical_min: i32,
    pub logical_max: i32,
    pub value: u32,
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

/// Builds the next gamepad state from one input report, as `read_controller_state()` does.
///
/// Buttons are rebuilt from this report only: the first 11 button usages, the guide bit when the
/// vendor page reports a usage, and the hat switch when it has a value. Axes absent from `axes`
/// keep their values from `previous`, as Wine starts from the cached state.
pub fn read_gamepad(
    previous: Gamepad,
    button_usages: &[u16],
    guide_pressed: bool,
    hat: Option<u32>,
    axes: &[AxisValue],
) -> Gamepad {
    let mut gamepad = previous;
    gamepad.buttons = button_usages
        .iter()
        .take(MAX_BUTTON_USAGES)
        .fold(0, |buttons, usage| buttons | button_for_usage(*usage));
    if guide_pressed {
        gamepad.buttons |= XINPUT_GAMEPAD_GUIDE;
    }
    if let Some(hat) = hat {
        gamepad.buttons |= hat_switch_buttons(hat);
    }

    for value in axes {
        match value.axis {
            Axis::LeftThumbX => gamepad.thumb_lx = scale_thumb(value),
            Axis::LeftThumbY => gamepad.thumb_ly = scale_thumb(value),
            Axis::RightThumbX => gamepad.thumb_rx = scale_thumb(value),
            Axis::RightThumbY => gamepad.thumb_ry = scale_thumb(value),
            Axis::LeftTrigger => gamepad.left_trigger = scale_trigger(value),
            Axis::RightTrigger => gamepad.right_trigger = scale_trigger(value),
        }
    }
    gamepad
}

fn scale_thumb(value: &AxisValue) -> i16 {
    scale_hid_value(
        value.value,
        value.bit_size,
        value.logical_min,
        value.logical_max,
        i32::from(i16::MIN),
        i32::from(i16::MAX),
    ) as i16
}

fn scale_trigger(value: &AxisValue) -> u8 {
    scale_hid_value(
        value.value,
        value.bit_size,
        value.logical_min,
        value.logical_max,
        0,
        i32::from(u8::MAX),
    ) as u8
}
