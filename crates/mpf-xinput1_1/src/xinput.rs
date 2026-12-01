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
/// `XINPUT_GAMEPAD_GUIDE` from `dlls/xinput1_3/main.c`.
pub const XINPUT_GAMEPAD_GUIDE: u16 = 0x0400;
/// `XINPUT_FLAG_GAMEPAD` from `include/xinput.h`.
pub const XINPUT_FLAG_GAMEPAD: u32 = 0x0000_0001;
/// `XINPUT_DEVSUBTYPE_GAMEPAD` from `include/xinput.h`.
pub const XINPUT_DEVSUBTYPE_GAMEPAD: u8 = 0x01;

/// The state fields used by Wine's `set_current_state`, `get_current_state`, and `XInputGetState`.
/// This deliberately models the portable state payload, not the Win32 controller/HID machinery.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct XInputState {
    pub packet_number: u32,
    pub buttons: u16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub left_thumb_x: i16,
    pub left_thumb_y: i16,
    pub right_thumb_x: i16,
    pub right_thumb_y: i16,
}

/// Port of `set_current_state` in `dlls/xinput1_3/main.c`.
///
/// Publishing a state copies its contents and advances its packet number, skipping zero because
/// `get_current_state` treats a zero packet number as no available state. Passing `None` clears
/// the cached state, matching Wine's null-state branch.
pub fn publish_current_state(current: &mut XInputState, next: Option<&XInputState>) {
    let Some(next) = next else {
        *current = XInputState::default();
        return;
    };

    *current = *next;
    current.packet_number = current.packet_number.wrapping_add(1);
    if current.packet_number == 0 {
        current.packet_number = 1;
    }
}

/// Portable result and output handling for Wine's `XInputGetState` after its controller refresh.
///
/// The implementation copies the sampled state for a valid index. A zero packet number triggers
/// one refresh and second read; this portable slice accepts the post-refresh sample directly and
/// yields `ERROR_DEVICE_NOT_CONNECTED` if its packet number is still zero. On success the public
/// `XInputGetState` wrapper removes the GUIDE bit. Invalid arguments leave the output untouched.
pub fn get_state(index: u32, state: Option<&mut XInputState>, sampled: XInputState) -> u32 {
    let Some(state) = state else {
        return ERROR_BAD_ARGUMENTS;
    };
    if index >= XUSER_MAX_COUNT {
        return ERROR_BAD_ARGUMENTS;
    }

    *state = sampled;
    if sampled.packet_number == 0 {
        return ERROR_DEVICE_NOT_CONNECTED;
    }

    state.buttons = mask_guide_button(state.buttons);
    ERROR_SUCCESS
}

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
