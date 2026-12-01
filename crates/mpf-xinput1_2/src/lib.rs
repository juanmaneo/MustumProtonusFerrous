//! Partial port of Wine's `dlls/xinput1_2`.
//!
//! `dlls/xinput1_2/Makefile.in` sets `MODULE = xinput1_2.dll` and `PARENTSRC = ../xinput1_3`,
//! compiling `dlls/xinput1_3/main.c` with the 5 `@ stdcall` exports declared in `xinput1_2.spec`.
//!
//! Ported:
//! - `xinput1_2.spec` export table and module name: [`MODULE_NAME`], [`EXPORTS`], [`is_export`].
//! - Portable argument checks, guide-button masking, HID value scaling, and hat-switch mapping
//!   from `dlls/xinput1_3/main.c`: [`mask_guide_button`], [`scale_hid_value`],
//!   [`hat_switch_buttons`], [`validate_state_call`], [`validate_set_state_index`],
//!   [`check_capabilities_args`], and [`get_dsound_audio_device_guids`].
//!
//! Skipped:
//! - HID device enumeration, update thread, critical sections, and Win32 I/O in `xinput1_3/main.c`.
//! - `XInputEnable` device-enable loop (purely side-effecting on HID controllers).
//! - No `@ stub` exports exist in `xinput1_2.spec`.

mod exports;
mod xinput;

pub use exports::{is_export, EXPORTS, MODULE_NAME};
pub use xinput::{
    check_capabilities_args, get_dsound_audio_device_guids, hat_switch_buttons, mask_guide_button,
    scale_hid_value, validate_set_state_index, validate_state_call, ERROR_BAD_ARGUMENTS,
    ERROR_DEVICE_NOT_CONNECTED, ERROR_NOT_SUPPORTED, ERROR_SUCCESS, XINPUT_DEVSUBTYPE_GAMEPAD,
    XINPUT_FLAG_GAMEPAD, XINPUT_GAMEPAD_DPAD_DOWN, XINPUT_GAMEPAD_DPAD_LEFT,
    XINPUT_GAMEPAD_DPAD_RIGHT, XINPUT_GAMEPAD_DPAD_UP, XINPUT_GAMEPAD_GUIDE, XUSER_MAX_COUNT,
};

#[cfg(test)]
mod checks;
