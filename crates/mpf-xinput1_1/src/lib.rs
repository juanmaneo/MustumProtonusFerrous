//! Partial port of Wine's `dlls/xinput1_1`.
//!
//! `dlls/xinput1_1/Makefile.in` sets `MODULE = xinput1_1.dll` and `PARENTSRC = ../xinput1_3`,
//! compiling `dlls/xinput1_3/main.c` with the 5 `@ stdcall` exports declared in `xinput1_1.spec`.
//!
//! Ported:
//! - `xinput1_1.spec` export table and module name: [`MODULE_NAME`], [`EXPORTS`], [`is_export`].
//! - Portable argument checks and guide-button masking from `dlls/xinput1_3/main.c` for the 5
//!   exported functions (`XInputGetState`, `XInputSetState`, `XInputGetCapabilities`,
//!   `XInputGetDSoundAudioDeviceGuids`): [`mask_guide_button`], [`validate_state_call`],
//!   [`validate_set_state_index`], [`check_capabilities_args`],
//!   [`get_dsound_audio_device_guids`].
//! - Cached-state publishing and the `XInputGetState` packet/GUIDE behavior: [`XInputState`],
//!   [`publish_current_state`], [`get_state`].
//!
//! Skipped:
//! - HID device enumeration, update thread, critical sections, and Win32 I/O in `xinput1_3/main.c`.
//! - `XInputEnable` device-enable loop (purely side-effecting on HID controllers).
//! - No `@ stub` exports exist in `xinput1_1.spec`.

mod exports;
mod xinput;

pub use exports::{is_export, EXPORTS, MODULE_NAME};
pub use xinput::{
    check_capabilities_args, get_dsound_audio_device_guids, get_state, mask_guide_button,
    publish_current_state, validate_set_state_index, validate_state_call, XInputState,
    ERROR_BAD_ARGUMENTS, ERROR_DEVICE_NOT_CONNECTED, ERROR_NOT_SUPPORTED, ERROR_SUCCESS,
    XINPUT_DEVSUBTYPE_GAMEPAD, XINPUT_FLAG_GAMEPAD, XINPUT_GAMEPAD_GUIDE, XUSER_MAX_COUNT,
};

#[cfg(test)]
mod checks;
