//! Partial port of Wine's `dlls/xinputuap`.
//!
//! `dlls/xinputuap/Makefile.in` sets `MODULE = xinputuap.dll` and `PARENTSRC = ../xinput1_3`,
//! compiling `dlls/xinput1_3/main.c` with the 8 ordinal exports declared in `xinputuap.spec`.
//!
//! Ported:
//! - `xinputuap.spec` ordinal export table and module name: [`MODULE_NAME`], [`ExportKind`],
//!   [`ExportEntry`], [`EXPORTS`], [`find_by_name`], [`find_by_ordinal`].
//! - `3 stub XInputGetAudioDeviceIds`: [`xinput_get_audio_device_ids`],
//!   [`wine_spec_unimplemented_stub`], [`StubException`].
//! - Portable argument checks, guide-button masking, and `XInputGetKeystroke` edge polling from
//!   `dlls/xinput1_3/main.c`: [`mask_guide_button`], [`validate_state_call`],
//!   [`validate_set_state_index`], [`validate_keystroke_index`], [`check_capabilities_args`],
//!   [`get_battery_information`], [`KeystrokeTracker`].
//!
//! Skipped:
//! - HID device enumeration, update thread, critical sections, and Win32 I/O in `xinput1_3/main.c`.
//! - `DllMain` and `XInputEnable` Win32 side effects.

mod exports;
mod keystroke;
mod stub;
mod xinput;

pub use exports::{find_by_name, find_by_ordinal, ExportEntry, ExportKind, EXPORTS, MODULE_NAME};
pub use keystroke::{
    GamepadState, Keystroke, KeystrokeTracker, VK_PAD_A, VK_PAD_B, VK_PAD_BACK, VK_PAD_DPAD_DOWN,
    VK_PAD_DPAD_LEFT, VK_PAD_DPAD_RIGHT, VK_PAD_DPAD_UP, VK_PAD_LSHOULDER, VK_PAD_LTHUMB_DOWN,
    VK_PAD_LTHUMB_DOWNLEFT, VK_PAD_LTHUMB_DOWNRIGHT, VK_PAD_LTHUMB_LEFT, VK_PAD_LTHUMB_PRESS,
    VK_PAD_LTHUMB_RIGHT, VK_PAD_LTHUMB_UP, VK_PAD_LTHUMB_UPLEFT, VK_PAD_LTHUMB_UPRIGHT,
    VK_PAD_LTRIGGER, VK_PAD_RSHOULDER, VK_PAD_RTHUMB_DOWN, VK_PAD_RTHUMB_DOWNLEFT,
    VK_PAD_RTHUMB_DOWNRIGHT, VK_PAD_RTHUMB_LEFT, VK_PAD_RTHUMB_PRESS, VK_PAD_RTHUMB_RIGHT,
    VK_PAD_RTHUMB_UP, VK_PAD_RTHUMB_UPLEFT, VK_PAD_RTHUMB_UPRIGHT, VK_PAD_RTRIGGER, VK_PAD_START,
    VK_PAD_X, VK_PAD_Y, XINPUT_GAMEPAD_A, XINPUT_GAMEPAD_B, XINPUT_GAMEPAD_BACK,
    XINPUT_GAMEPAD_DPAD_DOWN, XINPUT_GAMEPAD_DPAD_LEFT, XINPUT_GAMEPAD_DPAD_RIGHT,
    XINPUT_GAMEPAD_DPAD_UP, XINPUT_GAMEPAD_LEFT_SHOULDER, XINPUT_GAMEPAD_LEFT_THUMB,
    XINPUT_GAMEPAD_RIGHT_SHOULDER, XINPUT_GAMEPAD_RIGHT_THUMB, XINPUT_GAMEPAD_START,
    XINPUT_GAMEPAD_X, XINPUT_GAMEPAD_Y, XINPUT_KEYSTROKE_KEYDOWN, XINPUT_KEYSTROKE_KEYUP,
};
pub use stub::{
    wine_spec_unimplemented_stub, xinput_get_audio_device_ids, StubException,
    EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
};
pub use xinput::{
    check_capabilities_args, get_battery_information, mask_guide_button, validate_keystroke_index,
    validate_set_state_index, validate_state_call, ERROR_BAD_ARGUMENTS, ERROR_DEVICE_NOT_CONNECTED,
    ERROR_EMPTY, ERROR_NOT_SUPPORTED, ERROR_SUCCESS, XINPUT_DEVSUBTYPE_GAMEPAD,
    XINPUT_FLAG_GAMEPAD, XINPUT_GAMEPAD_GUIDE, XUSER_INDEX_ANY, XUSER_MAX_COUNT,
};

#[cfg(test)]
mod checks;
