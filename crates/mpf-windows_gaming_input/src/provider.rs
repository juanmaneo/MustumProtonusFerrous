//! Portable parts of `provider.c` and `controller.c`.

use crate::{HResult, E_INVALIDARG};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControllerType {
    Joystick,
    Gamepad,
    RacingWheel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceFormat {
    Xusb,
    Hid,
}

/// `provider_create`: only HID interface paths are accepted; `&IG_` devices are skipped.
pub fn device_format(path: &str) -> Option<DeviceFormat> {
    if !path.get(..8)?.eq_ignore_ascii_case(r"\\?\HID#") {
        return None;
    }
    match marker_before_hash(path) {
        Some(marker) if marker.eq_ignore_ascii_case("&IG_") => None,
        Some(marker) if marker.eq_ignore_ascii_case("&XI_") => Some(DeviceFormat::Xusb),
        _ => Some(DeviceFormat::Hid),
    }
}

fn marker_before_hash(path: &str) -> Option<&str> {
    // `provider.c` searches from path + 8, then compares four characters at `# - 6`.
    let hash = path.get(8..)?.find('#')? + 8;
    path.get(hash.checked_sub(6)?..hash.checked_sub(2)?)
}

/// `provider.c` get_Type; the low byte of dwDevType is GET_DIDEVICE_TYPE.
pub fn controller_type(
    path: &str,
    device_type: u32,
    actuator_axes: Option<usize>,
) -> ControllerType {
    if marker_before_hash(path).is_some_and(|m| m.eq_ignore_ascii_case("&XI_")) {
        ControllerType::Gamepad
    } else if device_type & 0xff == 0x16 || actuator_axes == Some(1) {
        ControllerType::RacingWheel
    } else {
        ControllerType::Joystick
    }
}

/// `provider.c` HIWORD/LOWORD of the device VIDPID.
pub const fn product_vendor_id(vidpid: u32) -> (u16, u16) {
    ((vidpid >> 16) as u16, vidpid as u16)
}

/// `provider.c` uses a case-insensitive device-path identity.
pub fn same_device_path(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

#[derive(Clone, Debug, PartialEq)]
pub struct ControllerState {
    pub timestamp: u64,
    pub axes: [f64; 32],
    pub buttons: [bool; 128],
    /// `GameControllerSwitchPosition`: Center=0, Up=1, ..., UpLeft=8.
    pub switches: [u32; 4],
}

impl Default for ControllerState {
    fn default() -> Self {
        Self {
            timestamp: 0,
            axes: [0.0; 32],
            buttons: [false; 128],
            switches: [0; 4],
        }
    }
}

/// DIJOYSTATE2 fields in `provider_get_State` order; the caller supplies the timestamp.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JoystickState {
    pub axes: [i32; 32],
    pub buttons: [u8; 128],
    pub pov: [u32; 4],
}

impl Default for JoystickState {
    fn default() -> Self {
        Self {
            axes: [0; 32],
            buttons: [0; 128],
            pov: [u32::MAX; 4],
        }
    }
}

/// `provider_get_State`: a failed device-state read leaves the previous state unchanged.
pub fn update_state(state: &mut ControllerState, sample: Option<&JoystickState>, timestamp: u64) {
    if let Some(sample) = sample {
        state.timestamp = timestamp;
        for (out, input) in state.axes.iter_mut().zip(sample.axes) {
            *out = f64::from(input) / 65535.0;
        }
        for (out, input) in state.buttons.iter_mut().zip(sample.buttons) {
            *out = input != 0;
        }
        for (out, pov) in state.switches.iter_mut().zip(sample.pov) {
            *out = if pov == u32::MAX {
                0
            } else {
                pov.wrapping_mul(8) / 36000 + 1
            };
        }
    }
}

/// `controller.c` RawGameController_GetCurrentReading: fill each requested prefix.
pub fn raw_reading(
    state: &ControllerState,
    axes: &mut [f64],
    buttons: &mut [bool],
    switches: &mut [u32],
) -> Result<u64, HResult> {
    if axes.len() > 32 || buttons.len() > 128 || switches.len() > 4 {
        return Err(E_INVALIDARG);
    }
    axes.copy_from_slice(&state.axes[..axes.len()]);
    buttons.copy_from_slice(&state.buttons[..buttons.len()]);
    switches.copy_from_slice(&state.switches[..switches.len()]);
    Ok(state.timestamp)
}
