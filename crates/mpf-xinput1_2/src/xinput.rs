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
/// `XINPUT_DEVTYPE_GAMEPAD` from `include/xinput.h`.
pub const XINPUT_DEVTYPE_GAMEPAD: u8 = 0x01;
/// `XINPUT_DEVSUBTYPE_GAMEPAD` from `include/xinput.h`.
pub const XINPUT_DEVSUBTYPE_GAMEPAD: u8 = 0x01;
/// `XINPUT_CAPS_FFB_SUPPORTED` from `include/xinput.h`.
pub const XINPUT_CAPS_FFB_SUPPORTED: u16 = 0x0001;
/// `XINPUT_FLAG_GAMEPAD` from `include/xinput.h`.
pub const XINPUT_FLAG_GAMEPAD: u32 = 0x0000_0001;

/// `XINPUT_GAMEPAD_*` button values from `include/xinput.h`.
pub const XINPUT_GAMEPAD_DPAD_UP: u16 = 0x0001;
pub const XINPUT_GAMEPAD_DPAD_DOWN: u16 = 0x0002;
pub const XINPUT_GAMEPAD_DPAD_LEFT: u16 = 0x0004;
pub const XINPUT_GAMEPAD_DPAD_RIGHT: u16 = 0x0008;
pub const XINPUT_GAMEPAD_START: u16 = 0x0010;
pub const XINPUT_GAMEPAD_BACK: u16 = 0x0020;
pub const XINPUT_GAMEPAD_LEFT_THUMB: u16 = 0x0040;
pub const XINPUT_GAMEPAD_RIGHT_THUMB: u16 = 0x0080;
pub const XINPUT_GAMEPAD_LEFT_SHOULDER: u16 = 0x0100;
pub const XINPUT_GAMEPAD_RIGHT_SHOULDER: u16 = 0x0200;
/// `XINPUT_GAMEPAD_GUIDE` from `dlls/xinput1_3/main.c`.
pub const XINPUT_GAMEPAD_GUIDE: u16 = 0x0400;
pub const XINPUT_GAMEPAD_A: u16 = 0x1000;
pub const XINPUT_GAMEPAD_B: u16 = 0x2000;
pub const XINPUT_GAMEPAD_X: u16 = 0x4000;
pub const XINPUT_GAMEPAD_Y: u16 = 0x8000;

/// `XInputGetState` clears `XINPUT_GAMEPAD_GUIDE` from `state->Gamepad.wButtons`.
pub fn mask_guide_button(buttons: u16) -> u16 {
    buttons & !XINPUT_GAMEPAD_GUIDE
}

/// Converts an HID value through Wine's `sign_extend`/`scale_value` behavior in
/// `dlls/xinput1_3/main.c` into an XInput axis or trigger range.
///
/// Widths outside `1..=32` and inverted logical ranges map to zero. A value outside the logical
/// range also maps to zero. A zero-width logical range makes `MulDiv` return -1, so the result is
/// `target_min - 1`, as in Wine. The final addition wraps like Wine's 32-bit `LONG` arithmetic.
pub fn scale_hid_value(
    value: u32,
    bit_size: u8,
    logical_min: i32,
    logical_max: i32,
    target_min: i32,
    target_max: i32,
) -> i32 {
    if bit_size == 0 || bit_size > 32 || logical_min > logical_max {
        return 0;
    }

    let raw = if bit_size == 1 || logical_min >= 0 {
        i64::from(value)
    } else {
        let sign = 1u32 << (bit_size - 1);
        i64::from(value.wrapping_sub((value & sign) << 1) as i32)
    };

    if raw < i64::from(logical_min) || raw > i64::from(logical_max) {
        return 0;
    }

    let input_offset = raw - i64::from(logical_min);
    let logical_span = i64::from(logical_max) - i64::from(logical_min);
    let target_span = i64::from(target_max) - i64::from(target_min);
    let scaled = mul_div(input_offset, target_span, logical_span);
    (i64::from(target_min) + scaled) as i32
}

/// `MulDiv` from `dlls/kernelbase/main.c` for a non-negative divisor. Callers pass the logical
/// span, which `scale_hid_value` has already checked is not negative.
fn mul_div(a: i64, b: i64, c: i64) -> i64 {
    if c == 0 {
        return -1;
    }
    let product = i128::from(a) * i128::from(b);
    let half = i128::from(c / 2);
    let rounded = if (a < 0) == (b < 0) {
        product + half
    } else {
        product - half
    };
    let quotient = rounded / i128::from(c);
    if quotient > i128::from(i32::MAX) || quotient < -i128::from(i32::MAX) {
        -1
    } else {
        quotient as i64
    }
}

/// Maps the HID hat-switch values used by Wine's `read_controller_state()` to XInput D-pad bits.
/// Values 0 and outside 1..=8 add no direction bits.
pub fn hat_switch_buttons(value: u32) -> u16 {
    match value {
        1 => XINPUT_GAMEPAD_DPAD_UP,
        2 => XINPUT_GAMEPAD_DPAD_UP | XINPUT_GAMEPAD_DPAD_RIGHT,
        3 => XINPUT_GAMEPAD_DPAD_RIGHT,
        4 => XINPUT_GAMEPAD_DPAD_RIGHT | XINPUT_GAMEPAD_DPAD_DOWN,
        5 => XINPUT_GAMEPAD_DPAD_DOWN,
        6 => XINPUT_GAMEPAD_DPAD_DOWN | XINPUT_GAMEPAD_DPAD_LEFT,
        7 => XINPUT_GAMEPAD_DPAD_LEFT,
        8 => XINPUT_GAMEPAD_DPAD_LEFT | XINPUT_GAMEPAD_DPAD_UP,
        _ => 0,
    }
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

/// Maps a user index to its controller slot, rejecting indices that `XInputSetState`,
/// `XInputGetState`, and `XInputGetCapabilitiesEx` reject before touching any controller.
pub(crate) fn controller_slot(index: u32) -> Result<usize, u32> {
    if index >= XUSER_MAX_COUNT {
        return Err(ERROR_BAD_ARGUMENTS);
    }
    Ok(index as usize)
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

/// `XInputGetDSoundAudioDeviceGuids` from `dlls/xinput1_3/main.c`: validates index and non-null
/// GUID pointers, then returns `ERROR_NOT_SUPPORTED` when connected or
/// `ERROR_DEVICE_NOT_CONNECTED` when not connected.
pub fn get_dsound_audio_device_guids(
    index: u32,
    has_render_guid: bool,
    has_capture_guid: bool,
    connected: bool,
) -> u32 {
    if index >= XUSER_MAX_COUNT || !has_render_guid || !has_capture_guid {
        return ERROR_BAD_ARGUMENTS;
    }
    if connected {
        ERROR_NOT_SUPPORTED
    } else {
        ERROR_DEVICE_NOT_CONNECTED
    }
}
