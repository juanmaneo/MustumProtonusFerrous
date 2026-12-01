use crate::{
    ERROR_BAD_ARGUMENTS, ERROR_DEVICE_NOT_CONNECTED, ERROR_EMPTY, ERROR_SUCCESS, XUSER_MAX_COUNT,
};

pub const XINPUT_KEYSTROKE_KEYDOWN: u16 = 0x0001;
pub const XINPUT_KEYSTROKE_KEYUP: u16 = 0x0002;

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
pub const XINPUT_GAMEPAD_A: u16 = 0x1000;
pub const XINPUT_GAMEPAD_B: u16 = 0x2000;
pub const XINPUT_GAMEPAD_X: u16 = 0x4000;
pub const XINPUT_GAMEPAD_Y: u16 = 0x8000;

pub const VK_PAD_A: u16 = 0x5800;
pub const VK_PAD_B: u16 = 0x5801;
pub const VK_PAD_X: u16 = 0x5802;
pub const VK_PAD_Y: u16 = 0x5803;
pub const VK_PAD_RSHOULDER: u16 = 0x5804;
pub const VK_PAD_LSHOULDER: u16 = 0x5805;
pub const VK_PAD_LTRIGGER: u16 = 0x5806;
pub const VK_PAD_RTRIGGER: u16 = 0x5807;
pub const VK_PAD_DPAD_UP: u16 = 0x5810;
pub const VK_PAD_DPAD_DOWN: u16 = 0x5811;
pub const VK_PAD_DPAD_LEFT: u16 = 0x5812;
pub const VK_PAD_DPAD_RIGHT: u16 = 0x5813;
pub const VK_PAD_START: u16 = 0x5814;
pub const VK_PAD_BACK: u16 = 0x5815;
pub const VK_PAD_LTHUMB_PRESS: u16 = 0x5816;
pub const VK_PAD_RTHUMB_PRESS: u16 = 0x5817;
pub const VK_PAD_LTHUMB_UP: u16 = 0x5820;
pub const VK_PAD_LTHUMB_DOWN: u16 = 0x5821;
pub const VK_PAD_LTHUMB_RIGHT: u16 = 0x5822;
pub const VK_PAD_LTHUMB_LEFT: u16 = 0x5823;
pub const VK_PAD_LTHUMB_UPLEFT: u16 = 0x5824;
pub const VK_PAD_LTHUMB_UPRIGHT: u16 = 0x5825;
pub const VK_PAD_LTHUMB_DOWNRIGHT: u16 = 0x5826;
pub const VK_PAD_LTHUMB_DOWNLEFT: u16 = 0x5827;
pub const VK_PAD_RTHUMB_UP: u16 = 0x5830;
pub const VK_PAD_RTHUMB_DOWN: u16 = 0x5831;
pub const VK_PAD_RTHUMB_RIGHT: u16 = 0x5832;
pub const VK_PAD_RTHUMB_LEFT: u16 = 0x5833;
pub const VK_PAD_RTHUMB_UPLEFT: u16 = 0x5834;
pub const VK_PAD_RTHUMB_UPRIGHT: u16 = 0x5835;
pub const VK_PAD_RTHUMB_DOWNRIGHT: u16 = 0x5836;
pub const VK_PAD_RTHUMB_DOWNLEFT: u16 = 0x5837;

const TRIGGER_THRESHOLD: u8 = 30;
const THUMB_THRESHOLD: i16 = 20_000;

/// The `XINPUT_GAMEPAD` fields that `check_for_keystroke` reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GamepadState {
    pub buttons: u16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub left_thumb_x: i16,
    pub left_thumb_y: i16,
    pub right_thumb_x: i16,
    pub right_thumb_y: i16,
}

/// The `XINPUT_KEYSTROKE` fields written by Wine when it emits one event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keystroke {
    pub virtual_key: u16,
    pub unicode: u16,
    pub flags: u16,
    pub user_index: u8,
    pub hid_code: u8,
}

/// Per-user previous gamepad state, the `static last_state[]` of `check_for_keystroke`.
///
/// Each poll emits at most one edge, in Wine's priority order: buttons, left trigger,
/// right trigger, left thumbstick, right thumbstick.
#[derive(Clone, Debug, Default)]
pub struct KeystrokeTracker {
    // XUSER_MAX_COUNT is 4, so the u32 to usize conversion cannot truncate.
    previous: [GamepadState; XUSER_MAX_COUNT as usize],
}

const BUTTONS: [(u16, u16); 14] = [
    (XINPUT_GAMEPAD_DPAD_UP, VK_PAD_DPAD_UP),
    (XINPUT_GAMEPAD_DPAD_DOWN, VK_PAD_DPAD_DOWN),
    (XINPUT_GAMEPAD_DPAD_LEFT, VK_PAD_DPAD_LEFT),
    (XINPUT_GAMEPAD_DPAD_RIGHT, VK_PAD_DPAD_RIGHT),
    (XINPUT_GAMEPAD_START, VK_PAD_START),
    (XINPUT_GAMEPAD_BACK, VK_PAD_BACK),
    (XINPUT_GAMEPAD_LEFT_THUMB, VK_PAD_LTHUMB_PRESS),
    (XINPUT_GAMEPAD_RIGHT_THUMB, VK_PAD_RTHUMB_PRESS),
    (XINPUT_GAMEPAD_LEFT_SHOULDER, VK_PAD_LSHOULDER),
    (XINPUT_GAMEPAD_RIGHT_SHOULDER, VK_PAD_RSHOULDER),
    (XINPUT_GAMEPAD_A, VK_PAD_A),
    (XINPUT_GAMEPAD_B, VK_PAD_B),
    (XINPUT_GAMEPAD_X, VK_PAD_X),
    (XINPUT_GAMEPAD_Y, VK_PAD_Y),
];

impl KeystrokeTracker {
    /// Polls one user, the `check_for_keystroke` body.
    ///
    /// Returns `ERROR_BAD_ARGUMENTS` for an index at or above `XUSER_MAX_COUNT`,
    /// `ERROR_DEVICE_NOT_CONNECTED` when `current` is `None`, `ERROR_EMPTY` when no edge
    /// is pending, and `ERROR_SUCCESS` together with the emitted keystroke otherwise.
    pub fn poll(&mut self, index: u32, current: Option<GamepadState>) -> (u32, Option<Keystroke>) {
        let Some(user_index) = user_index(index) else {
            return (ERROR_BAD_ARGUMENTS, None);
        };
        let Some(current) = current else {
            return (ERROR_DEVICE_NOT_CONNECTED, None);
        };

        let previous = &mut self.previous[usize::from(user_index)];

        if let Some(keystroke) = poll_buttons(user_index, &mut previous.buttons, current.buttons) {
            return found(keystroke);
        }
        if let Some(keystroke) = poll_trigger(
            user_index,
            &mut previous.left_trigger,
            current.left_trigger,
            VK_PAD_LTRIGGER,
        ) {
            return found(keystroke);
        }
        if let Some(keystroke) = poll_trigger(
            user_index,
            &mut previous.right_trigger,
            current.right_trigger,
            VK_PAD_RTRIGGER,
        ) {
            return found(keystroke);
        }
        if let Some(keystroke) = poll_stick(
            user_index,
            &mut previous.left_thumb_x,
            &mut previous.left_thumb_y,
            current.left_thumb_x,
            current.left_thumb_y,
            VK_PAD_LTHUMB_UP,
        ) {
            return found(keystroke);
        }
        if let Some(keystroke) = poll_stick(
            user_index,
            &mut previous.right_thumb_x,
            &mut previous.right_thumb_y,
            current.right_thumb_x,
            current.right_thumb_y,
            VK_PAD_RTHUMB_UP,
        ) {
            return found(keystroke);
        }

        (ERROR_EMPTY, None)
    }

    /// `XUSER_INDEX_ANY`: polls users in ascending order and returns the first edge found.
    ///
    /// Disconnected users are skipped, matching the loop in `XInputGetKeystroke`.
    pub fn poll_any(
        &mut self,
        current: [Option<GamepadState>; XUSER_MAX_COUNT as usize],
    ) -> (u32, Option<Keystroke>) {
        for (state, index) in current.into_iter().zip(0..XUSER_MAX_COUNT) {
            let (status, keystroke) = self.poll(index, state);
            if status == ERROR_SUCCESS {
                return (status, keystroke);
            }
        }
        (ERROR_EMPTY, None)
    }
}

fn found(keystroke: Keystroke) -> (u32, Option<Keystroke>) {
    (ERROR_SUCCESS, Some(keystroke))
}

fn user_index(index: u32) -> Option<u8> {
    u8::try_from(index)
        .ok()
        .filter(|user| u32::from(*user) < XUSER_MAX_COUNT)
}

fn key_flags(pressed: bool) -> u16 {
    if pressed {
        XINPUT_KEYSTROKE_KEYDOWN
    } else {
        XINPUT_KEYSTROKE_KEYUP
    }
}

fn keystroke(user_index: u8, virtual_key: u16, flags: u16) -> Keystroke {
    Keystroke {
        virtual_key,
        unicode: 0,
        flags,
        user_index,
        hid_code: 0,
    }
}

fn poll_buttons(user_index: u8, previous: &mut u16, current: u16) -> Option<Keystroke> {
    for (mask, virtual_key) in BUTTONS {
        if (current ^ *previous) & mask != 0 {
            let pressed = current & mask != 0;
            if pressed {
                *previous |= mask;
            } else {
                *previous &= !mask;
            }
            return Some(keystroke(user_index, virtual_key, key_flags(pressed)));
        }
    }
    None
}

fn trigger_is_on(value: u8) -> bool {
    value > TRIGGER_THRESHOLD
}

fn poll_trigger(
    user_index: u8,
    previous: &mut u8,
    current: u8,
    virtual_key: u16,
) -> Option<Keystroke> {
    if trigger_is_on(current) == trigger_is_on(*previous) {
        return None;
    }
    // Wine only records the raw value when the threshold is crossed.
    *previous = current;
    Some(keystroke(
        user_index,
        virtual_key,
        key_flags(trigger_is_on(current)),
    ))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Axis {
    Low,
    Off,
    High,
}

fn axis_state(value: i16) -> Axis {
    if value > THUMB_THRESHOLD {
        Axis::High
    } else if value < -THUMB_THRESHOLD {
        Axis::Low
    } else {
        Axis::Off
    }
}

/// The `js_vk_offs` mapping from `dlls/xinput1_3/main.c`, `None` when centred.
fn stick_virtual_key(x: Axis, y: Axis, base: u16) -> Option<u16> {
    let offset = match (x, y) {
        (Axis::Off, Axis::Off) => return None,
        (Axis::Low, Axis::Off) => 3,
        (Axis::High, Axis::Off) => 2,
        (Axis::Off, Axis::High) => 0,
        (Axis::Low, Axis::High) => 4,
        (Axis::High, Axis::High) => 5,
        (Axis::Off, Axis::Low) => 1,
        (Axis::Low, Axis::Low) => 7,
        (Axis::High, Axis::Low) => 6,
    };
    Some(base + offset)
}

/// `check_joystick_keystroke`: a direction change releases the old direction first and
/// records the centred position, so the new direction is pressed on the following poll.
fn poll_stick(
    user_index: u8,
    previous_x: &mut i16,
    previous_y: &mut i16,
    current_x: i16,
    current_y: i16,
    base_virtual_key: u16,
) -> Option<Keystroke> {
    let current_key = stick_virtual_key(
        axis_state(current_x),
        axis_state(current_y),
        base_virtual_key,
    );
    let previous_key = stick_virtual_key(
        axis_state(*previous_x),
        axis_state(*previous_y),
        base_virtual_key,
    );

    if current_key != previous_key {
        if let Some(previous_key) = previous_key {
            *previous_x = 0;
            *previous_y = 0;
            return Some(keystroke(user_index, previous_key, XINPUT_KEYSTROKE_KEYUP));
        }
        if let Some(current_key) = current_key {
            *previous_x = current_x;
            *previous_y = current_y;
            return Some(keystroke(user_index, current_key, XINPUT_KEYSTROKE_KEYDOWN));
        }
    }

    *previous_x = current_x;
    *previous_y = current_y;
    None
}
