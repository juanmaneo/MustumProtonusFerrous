//! Partial port of Wine's `dlls/xinput1_2`.
//!
//! `dlls/xinput1_2/Makefile.in` sets `MODULE = xinput1_2.dll` and `PARENTSRC = ../xinput1_3`,
//! compiling `dlls/xinput1_3/main.c` with the 5 `@ stdcall` exports declared in `xinput1_2.spec`.
//!
//! Ported (headless model, no HID device or threads):
//! - `xinput1_2.spec` export table and module name: [`MODULE_NAME`], [`EXPORTS`], [`is_export`].
//! - `sign_extend`/`scale_value`/`MulDiv` scaling and hat-switch mapping:
//!   [`scale_hid_value`], [`hat_switch_buttons`].
//! - Argument checks and guide masking of `xinput_get_state`, `XInputSetState`,
//!   `XInputGetCapabilitiesEx`, and `XInputGetDSoundAudioDeviceGuids`: [`validate_state_call`],
//!   [`validate_set_state_index`], [`check_capabilities_args`], [`get_dsound_audio_device_guids`],
//!   [`mask_guide_button`].
//! - Device selection: [`is_supported_device`], [`is_overridden`], [`find_device_slot`],
//!   [`axis_for_usage`].
//! - Capability construction and haptic classification: [`gamepad_capabilities`],
//!   [`classify_haptic`], [`get_capabilities`].
//! - Per-index state cache and packet numbers: [`StateCache`], [`get_state`], [`publish_report`].
//! - Input report reading: [`read_gamepad`] and [`AxisValue`].
//! - Controller enable/disable and rumble state machine: [`Controller`], [`enable_controllers`],
//!   [`set_state`].
//!
//! Skipped (see `PORTING.md`): HID enumeration and I/O, the update thread, critical sections,
//! registry reads, device change notifications, device open/destroy, read error paths,
//! `HidD_GetAttributes`, output-report encoding, and `XInputGetStateEx`/`XInputGetBatteryInformation`/
//! `XInputGetKeystroke`, which `xinput1_2.spec` does not export.

mod capabilities;
mod exports;
mod hid;
mod rumble;
mod state;
mod xinput;

pub use capabilities::{gamepad_capabilities, get_capabilities, Capabilities};
pub use exports::{is_export, EXPORTS, MODULE_NAME};
pub use hid::{
    axis_for_usage, classify_haptic, find_device_slot, is_overridden, is_supported_device,
    read_gamepad, Axis, AxisValue, DeviceSlot, HapticRole, HID_USAGE_GENERIC_GAMEPAD,
    HID_USAGE_GENERIC_HATSWITCH, HID_USAGE_GENERIC_JOYSTICK,
    HID_USAGE_GENERIC_MULTI_AXIS_CONTROLLER, HID_USAGE_GENERIC_RX, HID_USAGE_GENERIC_RY,
    HID_USAGE_GENERIC_RZ, HID_USAGE_GENERIC_X, HID_USAGE_GENERIC_Y, HID_USAGE_GENERIC_Z,
    HID_USAGE_HAPTICS_INTENSITY, HID_USAGE_HAPTICS_WAVEFORM_BUZZ, HID_USAGE_HAPTICS_WAVEFORM_CLICK,
    HID_USAGE_HAPTICS_WAVEFORM_RUMBLE, HID_USAGE_PAGE_BUTTON, HID_USAGE_PAGE_GENERIC,
    HID_USAGE_PAGE_HAPTICS, HID_USAGE_PAGE_VENDOR_DEFINED_BEGIN,
};
pub use rumble::{enable_controllers, set_state, Controller, Controllers, Vibration};
pub use state::{get_state, next_packet_number, publish_report, Gamepad, StateCache, XInputState};
pub use xinput::{
    check_capabilities_args, get_dsound_audio_device_guids, hat_switch_buttons, mask_guide_button,
    scale_hid_value, validate_set_state_index, validate_state_call, ERROR_BAD_ARGUMENTS,
    ERROR_DEVICE_NOT_CONNECTED, ERROR_NOT_SUPPORTED, ERROR_SUCCESS, XINPUT_CAPS_FFB_SUPPORTED,
    XINPUT_DEVSUBTYPE_GAMEPAD, XINPUT_DEVTYPE_GAMEPAD, XINPUT_FLAG_GAMEPAD, XINPUT_GAMEPAD_A,
    XINPUT_GAMEPAD_B, XINPUT_GAMEPAD_BACK, XINPUT_GAMEPAD_DPAD_DOWN, XINPUT_GAMEPAD_DPAD_LEFT,
    XINPUT_GAMEPAD_DPAD_RIGHT, XINPUT_GAMEPAD_DPAD_UP, XINPUT_GAMEPAD_GUIDE,
    XINPUT_GAMEPAD_LEFT_SHOULDER, XINPUT_GAMEPAD_LEFT_THUMB, XINPUT_GAMEPAD_RIGHT_SHOULDER,
    XINPUT_GAMEPAD_RIGHT_THUMB, XINPUT_GAMEPAD_START, XINPUT_GAMEPAD_X, XINPUT_GAMEPAD_Y,
    XUSER_MAX_COUNT,
};

#[cfg(test)]
mod checks;
