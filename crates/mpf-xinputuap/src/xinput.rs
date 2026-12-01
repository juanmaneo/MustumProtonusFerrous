/// `ERROR_SUCCESS` from `include/winerror.h`.
pub const ERROR_SUCCESS: u32 = 0;
/// `ERROR_NOT_SUPPORTED` from `include/winerror.h`.
pub const ERROR_NOT_SUPPORTED: u32 = 50;
/// `ERROR_BAD_ARGUMENTS` from `include/winerror.h`.
pub const ERROR_BAD_ARGUMENTS: u32 = 160;
/// `ERROR_DEVICE_NOT_CONNECTED` from `include/winerror.h`.
pub const ERROR_DEVICE_NOT_CONNECTED: u32 = 1167;
/// `ERROR_EMPTY` from `include/winerror.h`, returned by `XInputGetKeystroke` when no input edge exists.
pub const ERROR_EMPTY: u32 = 4306;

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

/// `XInputGetState` clears `XINPUT_GAMEPAD_GUIDE` from `state->Gamepad.wButtons`.
pub fn mask_guide_button(buttons: u16) -> u16 {
    buttons & !XINPUT_GAMEPAD_GUIDE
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

/// Portable argument and subtype check from `XInputGetCapabilitiesEx` (called by
/// `XInputGetCapabilities`) in `dlls/xinput1_3/main.c`.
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
