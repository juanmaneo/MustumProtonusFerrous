use crate::hid::{
    gamepad_from_report, Axes, AxisCaps, HidInputReport, HID_USAGE_GENERIC_GAMEPAD,
    HID_USAGE_GENERIC_JOYSTICK, HID_USAGE_GENERIC_MULTI_AXIS_CONTROLLER, HID_USAGE_PAGE_GENERIC,
};
use crate::keystroke::{GamepadState, Keystroke, KeystrokeTracker};
use crate::{
    check_capabilities_args, get_battery_information, mask_guide_button, validate_keystroke_index,
    validate_set_state_index, validate_state_call, ERROR_DEVICE_NOT_CONNECTED, ERROR_SUCCESS,
    XINPUT_DEVSUBTYPE_GAMEPAD, XUSER_INDEX_ANY, XUSER_MAX_COUNT,
};

/// `XINPUT_CAPS_FFB_SUPPORTED` from `include/xinput.h`.
pub const XINPUT_CAPS_FFB_SUPPORTED: u16 = 0x0001;
/// `XINPUT_DEVTYPE_GAMEPAD` from `include/xinput.h`.
pub const XINPUT_DEVTYPE_GAMEPAD: u8 = 0x01;

const ERROR_ACCESS_DENIED: u32 = 5;
const ERROR_INVALID_HANDLE: u32 = 6;
const ERROR_OPERATION_ABORTED: u32 = 995;

const TRIGGER_CAP: u8 = 3;
const THUMB_CAP: i16 = 7;
const MOTOR_MAX: u16 = 255;

/// `XINPUT_VIBRATION`: the motor speeds last passed to `XInputSetState`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct XInputVibration {
    pub left_motor_speed: u16,
    pub right_motor_speed: u16,
}

/// `XINPUT_STATE` as returned by `XInputGetState`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct XInputState {
    pub packet_number: u32,
    pub gamepad: GamepadState,
}

/// `XINPUT_CAPABILITIES` as built by `controller_check_caps` in `dlls/xinput1_3/main.c`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct XInputCapabilities {
    pub device_type: u8,
    pub subtype: u8,
    pub flags: u16,
    pub gamepad: GamepadState,
    pub vibration: XInputVibration,
}

/// A motor-speed report that Wine writes to the device's output report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutputReport {
    pub index: u32,
    pub vibration: XInputVibration,
}

/// The HID facts about one candidate device that `controller_check_caps` and
/// `open_device_at_index` in `dlls/xinput1_3/main.c` consult. Parsing the HID descriptor
/// and checking rumble or buzz output support are done by the caller.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HidDevice {
    pub usage_page: u16,
    pub usage: u16,
    pub disabled_by_registry: bool,
    pub axes: Axes<Option<AxisCaps>>,
    pub has_rumble: bool,
    pub has_buzz: bool,
}

impl HidDevice {
    fn is_supported(&self) -> bool {
        self.usage_page == HID_USAGE_PAGE_GENERIC
            && matches!(
                self.usage,
                HID_USAGE_GENERIC_GAMEPAD
                    | HID_USAGE_GENERIC_JOYSTICK
                    | HID_USAGE_GENERIC_MULTI_AXIS_CONTROLLER
            )
            && !self.disabled_by_registry
    }
}

/// The `XINPUT_CAPABILITIES` that `controller_check_caps` reports for a device.
pub fn capabilities_from_device(device: &HidDevice) -> XInputCapabilities {
    let feedback = device.has_rumble || device.has_buzz;
    XInputCapabilities {
        device_type: XINPUT_DEVTYPE_GAMEPAD,
        subtype: XINPUT_DEVSUBTYPE_GAMEPAD,
        flags: if feedback {
            XINPUT_CAPS_FFB_SUPPORTED
        } else {
            0
        },
        gamepad: gamepad_caps(&device.axes),
        vibration: if feedback {
            XInputVibration {
                left_motor_speed: MOTOR_MAX,
                right_motor_speed: MOTOR_MAX,
            }
        } else {
            XInputVibration::default()
        },
    }
}

fn gamepad_caps(axes: &Axes<Option<AxisCaps>>) -> GamepadState {
    GamepadState {
        buttons: u16::MAX,
        left_trigger: axes.z.map_or(0, |_| TRIGGER_CAP),
        right_trigger: axes.rz.map_or(0, |_| TRIGGER_CAP),
        left_thumb_x: axes.x.map_or(0, |_| THUMB_CAP),
        left_thumb_y: axes.y.map_or(0, |_| THUMB_CAP),
        right_thumb_x: axes.rx.map_or(0, |_| THUMB_CAP),
        right_thumb_y: axes.ry.map_or(0, |_| THUMB_CAP),
    }
}

/// `open_device_at_index` treats a device as disabled when the application registry key, or
/// else the default key, holds `override` or `disabled`. Values are compared case-sensitively.
pub fn registry_disables_device(app: Option<&str>, default: Option<&str>) -> bool {
    matches!(app.or(default), Some("override" | "disabled"))
}

/// The Win32 error that `GetOverlappedResult` reports when `read_controller_state` fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadFailure {
    Aborted,
    Removed,
    Other(u32),
}

impl ReadFailure {
    /// Classifies a Win32 error code the way `read_controller_state` does.
    pub fn from_win32(code: u32) -> Self {
        match code {
            ERROR_OPERATION_ABORTED => Self::Aborted,
            ERROR_ACCESS_DENIED | ERROR_INVALID_HANDLE | ERROR_DEVICE_NOT_CONNECTED => {
                Self::Removed
            }
            other => Self::Other(other),
        }
    }
}

/// `set_current_state` skips zero on wraparound, because a zero packet number marks a
/// disconnected controller in `XInputGetState`.
fn next_packet(packet: u32) -> u32 {
    packet.wrapping_add(1).max(1)
}

#[derive(Debug)]
struct OpenDevice {
    path: String,
    caps: XInputCapabilities,
    axes: Axes<Option<AxisCaps>>,
    enabled: bool,
    vibration: XInputVibration,
    state: XInputState,
}

impl OpenDevice {
    fn open(path: &str, device: &HidDevice) -> Self {
        Self {
            path: path.to_owned(),
            caps: capabilities_from_device(device),
            axes: device.axes,
            enabled: true,
            vibration: XInputVibration::default(),
            state: XInputState {
                packet_number: 1,
                gamepad: GamepadState::default(),
            },
        }
    }

    fn gamepad(&self) -> GamepadState {
        self.state.gamepad
    }
}

/// `HID_set_state`: stores the motor speeds, and writes a report only when they change while
/// the controller is enabled.
fn set_vibration(
    index: u32,
    device: &mut OpenDevice,
    vibration: XInputVibration,
    outbox: &mut Vec<OutputReport>,
) {
    if device.caps.flags & XINPUT_CAPS_FFB_SUPPORTED == 0 {
        return;
    }
    let changed = device.vibration != vibration;
    device.vibration = vibration;
    if device.enabled && changed {
        outbox.push(OutputReport { index, vibration });
    }
}

/// `controller_disable`: zeroes the motors while still enabled, then disables.
fn disable(index: u32, device: &mut OpenDevice, outbox: &mut Vec<OutputReport>) {
    if !device.enabled {
        return;
    }
    set_vibration(index, device, XInputVibration::default(), outbox);
    device.enabled = false;
}

fn slot_gamepad(slot: &Option<OpenDevice>) -> Option<GamepadState> {
    slot.as_ref().map(OpenDevice::gamepad)
}

/// The `controllers[XUSER_MAX_COUNT]` table of `dlls/xinput1_3/main.c`, with the HID I/O
/// replaced by explicit calls: `add_device` and `remove_device` for arrival and removal,
/// `apply_report` for a decoded input report, and `read_failed` or `io_failed` for errors.
/// Output reports are collected and retrieved with `take_output_reports`.
#[derive(Debug, Default)]
pub struct ControllerTable {
    slots: [Option<OpenDevice>; XUSER_MAX_COUNT as usize],
    keystrokes: KeystrokeTracker,
    outbox: Vec<OutputReport>,
}

impl ControllerTable {
    fn device(&self, index: u32) -> Option<&OpenDevice> {
        self.slots.get(index as usize).and_then(Option::as_ref)
    }

    fn slot_of(&self, path: &str) -> Option<u32> {
        self.slots
            .iter()
            .zip(0..XUSER_MAX_COUNT)
            .find_map(|(slot, index)| {
                slot.as_ref()
                    .filter(|device| device.path.eq_ignore_ascii_case(path))
                    .map(|_| index)
            })
    }

    /// `try_add_device`: an already opened path succeeds, a full table fails, and an
    /// unsupported device succeeds without taking a slot.
    pub fn add_device(&mut self, path: &str, device: &HidDevice) -> bool {
        if self.slot_of(path).is_some() {
            return true;
        }
        let Some(slot) = self.slots.iter_mut().find(|slot| slot.is_none()) else {
            return false;
        };
        if !device.is_supported() {
            return true;
        }
        *slot = Some(OpenDevice::open(path, device));
        true
    }

    /// `try_remove_device`: closes the slot opened for `path`, zeroing its motors.
    pub fn remove_device(&mut self, path: &str) {
        if let Some(index) = self.slot_of(path) {
            self.destroy(index, false);
        }
    }

    /// `XInputEnable`: enables or disables every connected controller.
    ///
    /// Enabling does not replay the stored motor speeds, since `controller_enable` stores
    /// them while the controller is still disabled.
    pub fn set_enabled(&mut self, enabled: bool) {
        for (slot, index) in self.slots.iter_mut().zip(0..XUSER_MAX_COUNT) {
            match (slot.as_mut(), enabled) {
                (Some(device), true) => device.enabled = true,
                (Some(device), false) => disable(index, device, &mut self.outbox),
                (None, _) => {}
            }
        }
    }

    /// `XInputSetState`.
    pub fn set_state(&mut self, index: u32, vibration: XInputVibration) -> u32 {
        let status = validate_set_state_index(index);
        if status != ERROR_SUCCESS {
            return status;
        }
        match self.slots.get_mut(index as usize).and_then(Option::as_mut) {
            Some(device) => {
                set_vibration(index, device, vibration, &mut self.outbox);
                ERROR_SUCCESS
            }
            None => ERROR_DEVICE_NOT_CONNECTED,
        }
    }

    /// `XInputGetState`, with the guide button hidden.
    pub fn get_state(&self, index: u32) -> (u32, Option<XInputState>) {
        let status = validate_state_call(index, true);
        if status != ERROR_SUCCESS {
            return (status, None);
        }
        match self.device(index) {
            Some(device) => {
                let gamepad = device.gamepad();
                (
                    ERROR_SUCCESS,
                    Some(XInputState {
                        packet_number: device.state.packet_number,
                        gamepad: GamepadState {
                            buttons: mask_guide_button(gamepad.buttons),
                            ..gamepad
                        },
                    }),
                )
            }
            None => (ERROR_DEVICE_NOT_CONNECTED, None),
        }
    }

    /// `XInputGetCapabilities`.
    pub fn capabilities(&self, index: u32, flags: u32) -> (u32, Option<XInputCapabilities>) {
        let device = self.device(index);
        let subtype = device.map_or(XINPUT_DEVSUBTYPE_GAMEPAD, |device| device.caps.subtype);
        let status = check_capabilities_args(index, flags, device.is_some(), subtype);
        if status == ERROR_SUCCESS {
            (status, device.map(|device| device.caps))
        } else {
            (status, None)
        }
    }

    /// `XInputGetBatteryInformation`.
    pub fn battery_information(&self, index: u32) -> u32 {
        get_battery_information(index, self.device(index).is_some())
    }

    /// `XInputGetKeystroke`. Edge state persists across removal and reconnection, as the
    /// static `last_state` in `dlls/xinput1_3/main.c` does.
    pub fn keystroke(&mut self, index: u32) -> (u32, Option<Keystroke>) {
        let status = validate_keystroke_index(index);
        if status != ERROR_SUCCESS {
            return (status, None);
        }
        if index == XUSER_INDEX_ANY {
            return self
                .keystrokes
                .poll_any(self.slots.each_ref().map(slot_gamepad));
        }
        let current = self.device(index).map(OpenDevice::gamepad);
        self.keystrokes.poll(index, current)
    }

    /// `read_controller_state` after a successful read: stores the decoded report while the
    /// controller is enabled.
    pub fn apply_report(&mut self, index: u32, report: &HidInputReport) {
        let Some(device) = self.slots.get_mut(index as usize).and_then(Option::as_mut) else {
            return;
        };
        if !device.enabled {
            return;
        }
        let gamepad = gamepad_from_report(&device.axes, report, &device.state.gamepad);
        device.state = XInputState {
            packet_number: next_packet(device.state.packet_number),
            gamepad,
        };
    }

    /// A failed `GetOverlappedResult` in `read_controller_state`.
    pub fn read_failed(&mut self, index: u32, failure: ReadFailure) {
        match failure {
            ReadFailure::Removed => self.destroy(index, true),
            ReadFailure::Aborted | ReadFailure::Other(_) => {}
        }
    }

    /// A failed `ReadFile` in `controller_enable` or `read_controller_state`.
    pub fn io_failed(&mut self, index: u32) {
        self.destroy(index, true);
    }

    /// Returns and clears the output reports written since the last call.
    pub fn take_output_reports(&mut self) -> Vec<OutputReport> {
        std::mem::take(&mut self.outbox)
    }

    /// `controller_destroy`: frees the slot. The motors are zeroed only when the device is
    /// still present, that is when `already_removed` is false.
    fn destroy(&mut self, index: u32, already_removed: bool) {
        let Some(mut device) = self.slots.get_mut(index as usize).and_then(Option::take) else {
            return;
        };
        if !already_removed {
            disable(index, &mut device, &mut self.outbox);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::next_packet;

    #[test]
    fn packet_number_skips_zero_on_wraparound() {
        assert_eq!(next_packet(u32::MAX), 1);
        assert_eq!(next_packet(1), 2);
    }
}
