use crate::hid::{Axis, HapticRole};
use crate::rumble::{Controllers, Vibration};
use crate::state::Gamepad;
use crate::xinput::{
    check_capabilities_args, controller_slot, ERROR_DEVICE_NOT_CONNECTED, ERROR_SUCCESS,
    XINPUT_CAPS_FFB_SUPPORTED, XINPUT_DEVSUBTYPE_GAMEPAD, XINPUT_DEVTYPE_GAMEPAD,
};

/// `XINPUT_CAPABILITIES` from `include/xinput.h`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capabilities {
    pub kind: u8,
    pub subtype: u8,
    pub flags: u16,
    pub gamepad: Gamepad,
    pub vibration: Vibration,
}

/// `(1 << (sizeof(BYTE) + 1)) - 1` from `controller_check_caps()`: the sizeof is taken from the
/// field, so the advertised trigger maximum is 3 rather than 255.
const TRIGGER_CAPS: u8 = ((1u32 << (std::mem::size_of::<u8>() + 1)) - 1) as u8;
/// `(1 << (sizeof(SHORT) + 1)) - 1` from `controller_check_caps()`: the thumb maximum is 7.
const THUMB_CAPS: i16 = ((1u32 << (std::mem::size_of::<i16>() + 1)) - 1) as i16;

/// Builds the capabilities that `controller_check_caps()` and `controller_init()` in
/// `dlls/xinput1_3/main.c` derive from the HID report descriptor. Each present axis is advertised
/// with the sizeof-based maximum, and any rumble or buzz haptic enables force feedback with both
/// motors at full range.
pub fn gamepad_capabilities(axes: &[Axis], haptics: &[HapticRole]) -> Capabilities {
    let mut caps = Capabilities {
        kind: XINPUT_DEVTYPE_GAMEPAD,
        subtype: XINPUT_DEVSUBTYPE_GAMEPAD,
        gamepad: Gamepad {
            buttons: 0xffff,
            ..Gamepad::default()
        },
        ..Capabilities::default()
    };

    for axis in axes {
        match axis {
            Axis::LeftTrigger => caps.gamepad.left_trigger = TRIGGER_CAPS,
            Axis::RightTrigger => caps.gamepad.right_trigger = TRIGGER_CAPS,
            Axis::LeftThumbX => caps.gamepad.thumb_lx = THUMB_CAPS,
            Axis::LeftThumbY => caps.gamepad.thumb_ly = THUMB_CAPS,
            Axis::RightThumbX => caps.gamepad.thumb_rx = THUMB_CAPS,
            Axis::RightThumbY => caps.gamepad.thumb_ry = THUMB_CAPS,
        }
    }

    if haptics
        .iter()
        .any(|haptic| matches!(haptic, HapticRole::Rumble | HapticRole::Buzz))
    {
        caps.flags |= XINPUT_CAPS_FFB_SUPPORTED;
        caps.vibration = Vibration {
            left_motor_speed: 255,
            right_motor_speed: 255,
        };
    }
    caps
}

/// `XInputGetCapabilities()` / `XInputGetCapabilitiesEx()` in `dlls/xinput1_3/main.c`. An empty
/// slot is refreshed once. Argument and subtype checks run before the capabilities are copied out.
pub fn get_capabilities(
    controllers: &mut Controllers,
    index: u32,
    flags: u32,
    refresh: &mut dyn FnMut(&mut Controllers),
) -> Result<Capabilities, u32> {
    let slot = controller_slot(index)?;
    if controllers[slot].is_none() {
        refresh(controllers);
    }
    let subtype = controllers[slot]
        .as_ref()
        .map_or(0, |controller| controller.capabilities().subtype);
    let status = check_capabilities_args(index, flags, controllers[slot].is_some(), subtype);
    if status != ERROR_SUCCESS {
        return Err(status);
    }
    controllers[slot]
        .as_ref()
        .map(|controller| controller.capabilities())
        .ok_or(ERROR_DEVICE_NOT_CONNECTED)
}
