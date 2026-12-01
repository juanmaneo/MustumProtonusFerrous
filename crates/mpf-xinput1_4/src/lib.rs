//! Partial port of Wine's `dlls/xinput1_4`.
//!
//! `dlls/xinput1_4/Makefile.in` sets `MODULE = xinput1_4.dll` and `PARENTSRC = ../xinput1_3`,
//! compiling `dlls/xinput1_3/main.c` with the 10 ordinal exports declared in `xinput1_4.spec`.
//!
//! Ported:
//! - `xinput1_4.spec` ordinal export table and module name: [`MODULE_NAME`], [`ExportKind`],
//!   [`ExportEntry`], [`EXPORTS`], [`find_by_name`], [`find_by_ordinal`].
//! - `10 stub XInputGetAudioDeviceIds`: [`xinput_get_audio_device_ids`],
//!   [`wine_spec_unimplemented_stub`], [`StubException`].
//! - Portable argument checks and guide-button masking from the shared
//!   `dlls/xinput1_3/main.c` implementation:
//!   [`mask_guide_button`], [`validate_state_call`], [`validate_set_state_index`],
//!   [`validate_keystroke_index`], [`check_capabilities_args`], [`get_battery_information`].
//! - State snapshot result handling for `XInputGetState` and ordinal `XInputGetStateEx`:
//!   [`get_state`], [`get_state_ex`], [`XInputState`], [`XInputGamepad`].
//!
//! `xinput1_4` inherits `main.c` through `PARENTSRC = ../xinput1_3`; this crate ports only
//! selected portable behavior, not Wine's controller I/O or DLL implementation.
//!
//! Skipped:
//! - HID device enumeration, update thread, critical sections, and Win32 I/O in `xinput1_3/main.c`.
//! - `DllMain` and `XInputEnable` Win32 side effects.

mod exports;
mod stub;
mod xinput;

pub use exports::{find_by_name, find_by_ordinal, ExportEntry, ExportKind, EXPORTS, MODULE_NAME};
pub use stub::{
    wine_spec_unimplemented_stub, xinput_get_audio_device_ids, StubException,
    EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
};
pub use xinput::{
    check_capabilities_args, get_battery_information, get_state, get_state_ex, mask_guide_button,
    validate_keystroke_index, validate_set_state_index, validate_state_call, XInputGamepad,
    XInputState, ERROR_BAD_ARGUMENTS, ERROR_DEVICE_NOT_CONNECTED, ERROR_NOT_SUPPORTED,
    ERROR_SUCCESS, XINPUT_DEVSUBTYPE_GAMEPAD, XINPUT_FLAG_GAMEPAD, XINPUT_GAMEPAD_GUIDE,
    XUSER_INDEX_ANY, XUSER_MAX_COUNT,
};

#[cfg(test)]
mod checks;
