/// `ERROR_SUCCESS` from `include/winerror.h`.
pub const ERROR_SUCCESS: u32 = 0;
/// `ERROR_NOT_SUPPORTED` from `include/winerror.h`.
pub const ERROR_NOT_SUPPORTED: u32 = 50;
/// `ERROR_BAD_ARGUMENTS` from `include/winerror.h`.
pub const ERROR_BAD_ARGUMENTS: u32 = 160;
/// `ERROR_DEVICE_NOT_CONNECTED` from `include/winerror.h`.
pub const ERROR_DEVICE_NOT_CONNECTED: u32 = 1167;

/// `XUSER_MAX_COUNT` from `include/xinput.h`.
pub const XUSER_MAX_COUNT: u32 = 4;
/// `XUSER_INDEX_ANY` from `include/xinput.h`.
pub const XUSER_INDEX_ANY: u32 = 0x0000_00FF;
/// `XINPUT_GAMEPAD_GUIDE` from `dlls/xinput1_3/main.c`.
pub const XINPUT_GAMEPAD_GUIDE: u16 = 0x0400;
/// `XINPUT_FLAG_GAMEPAD` from `include/xinput.h`.
pub const XINPUT_FLAG_GAMEPAD: u32 = 0x0000_0001;
/// `XINPUT_DEVSUBTYPE_GAMEPAD` from `include/xinput.h`.
pub const XINPUT_DEVSUBTYPE_GAMEPAD: u8 = 0x01;

/// `XInputGetState` clears `XINPUT_GAMEPAD_GUIDE`; `XInputGetStateEx` preserves it.
pub fn mask_guide_button(buttons: u16) -> u16 {
    buttons & !XINPUT_GAMEPAD_GUIDE
}

/// The XINPUT_GAMEPAD fields copied into an XINPUT_STATE snapshot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct XInputGamepad {
    pub buttons: u16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub left_thumb_x: i16,
    pub left_thumb_y: i16,
    pub right_thumb_x: i16,
    pub right_thumb_y: i16,
}

/// Portable representation of the XINPUT_STATE fields written by the state APIs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct XInputState {
    pub packet_number: u32,
    pub gamepad: XInputGamepad,
}

/// Applies the shared state lookup result using `XInputGetState` semantics. Wine requires a
/// non-null output pointer and an in-range user index; the standard API hides the guide bit.
/// `snapshot` is the current state returned by Wine's controller lookup, or `None` when no
/// controller state is available.
pub fn get_state(
    index: u32,
    output: Option<&mut XInputState>,
    snapshot: Option<XInputState>,
) -> u32 {
    copy_state_snapshot(index, output, snapshot, false)
}

/// Applies the shared state lookup result using `XInputGetStateEx` semantics, preserving the
/// guide bit in the returned button mask.
pub fn get_state_ex(
    index: u32,
    output: Option<&mut XInputState>,
    snapshot: Option<XInputState>,
) -> u32 {
    copy_state_snapshot(index, output, snapshot, true)
}

fn copy_state_snapshot(
    index: u32,
    output: Option<&mut XInputState>,
    snapshot: Option<XInputState>,
    preserve_guide: bool,
) -> u32 {
    let Some(output) = output else {
        return ERROR_BAD_ARGUMENTS;
    };
    if index >= XUSER_MAX_COUNT {
        return ERROR_BAD_ARGUMENTS;
    }
    let Some(mut snapshot) = snapshot else {
        return ERROR_DEVICE_NOT_CONNECTED;
    };

    if !preserve_guide {
        snapshot.gamepad.buttons = mask_guide_button(snapshot.gamepad.buttons);
    }
    *output = snapshot;
    ERROR_SUCCESS
}

/// Argument validation performed by `xinput_get_state` in `dlls/xinput1_3/main.c`.
pub fn validate_state_call(index: u32, has_state: bool) -> u32 {
    if !has_state || index >= XUSER_MAX_COUNT {
        return ERROR_BAD_ARGUMENTS;
    }
    ERROR_SUCCESS
}

/// Index validation performed by `XInputSetState` in `dlls/xinput1_3/main.c`.
pub fn validate_set_state_index(index: u32) -> u32 {
    if index >= XUSER_MAX_COUNT {
        return ERROR_BAD_ARGUMENTS;
    }
    ERROR_SUCCESS
}

/// Index validation performed by `XInputGetKeystroke` in `dlls/xinput1_3/main.c`.
pub fn validate_keystroke_index(index: u32) -> u32 {
    if index >= XUSER_MAX_COUNT && index != XUSER_INDEX_ANY {
        return ERROR_BAD_ARGUMENTS;
    }
    ERROR_SUCCESS
}

/// Portable argument and subtype check from `XInputGetCapabilitiesEx` in `dlls/xinput1_3/main.c`.
pub fn check_capabilities_args(index: u32, flags: u32, connected: bool, subtype: u8) -> u32 {
    if index >= XUSER_MAX_COUNT {
        return ERROR_BAD_ARGUMENTS;
    }
    if !connected {
        return ERROR_DEVICE_NOT_CONNECTED;
    }
    if (flags & XINPUT_FLAG_GAMEPAD) != 0 && subtype != XINPUT_DEVSUBTYPE_GAMEPAD {
        return ERROR_DEVICE_NOT_CONNECTED;
    }
    ERROR_SUCCESS
}

/// `XInputGetBatteryInformation` from `dlls/xinput1_3/main.c`: validates index, then returns
/// `ERROR_NOT_SUPPORTED` when connected or `ERROR_DEVICE_NOT_CONNECTED` when not connected.
pub fn get_battery_information(index: u32, connected: bool) -> u32 {
    if index >= XUSER_MAX_COUNT {
        return ERROR_BAD_ARGUMENTS;
    }
    if connected {
        ERROR_NOT_SUPPORTED
    } else {
        ERROR_DEVICE_NOT_CONNECTED
    }
}
