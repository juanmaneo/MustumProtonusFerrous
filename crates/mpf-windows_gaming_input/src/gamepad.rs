//! `gamepad.c` readings and vibration conversion.

use crate::provider::ControllerState;

pub const MENU: u32 = 0x1;
pub const VIEW: u32 = 0x2;
pub const A: u32 = 0x4;
pub const B: u32 = 0x8;
pub const X: u32 = 0x10;
pub const Y: u32 = 0x20;
pub const DPAD_UP: u32 = 0x40;
pub const DPAD_DOWN: u32 = 0x80;
pub const DPAD_LEFT: u32 = 0x100;
pub const DPAD_RIGHT: u32 = 0x200;
pub const LEFT_SHOULDER: u32 = 0x400;
pub const RIGHT_SHOULDER: u32 = 0x800;
pub const LEFT_THUMBSTICK: u32 = 0x1000;
pub const RIGHT_THUMBSTICK: u32 = 0x2000;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GamepadReading {
    pub timestamp: u64,
    pub buttons: u32,
    pub left_thumbstick_x: f64,
    pub left_thumbstick_y: f64,
    pub left_trigger: f64,
    pub right_thumbstick_x: f64,
    pub right_thumbstick_y: f64,
    pub right_trigger: f64,
}

/// Remembers the initial axes/buttons/switches; a first change latches the reading on.
#[derive(Clone, Debug)]
pub struct Gamepad {
    initial: ControllerState,
    state_changed: bool,
}

impl Gamepad {
    pub fn new(initial: ControllerState) -> Self {
        Self {
            initial,
            state_changed: false,
        }
    }

    /// `gamepad_GetCurrentReading`: timestamp alone does not trip the initial-state latch.
    pub fn current_reading(&mut self, state: &ControllerState) -> GamepadReading {
        if !self.state_changed
            && (self
                .initial
                .axes
                .iter()
                .zip(state.axes)
                .any(|(a, b)| a.to_bits() != b.to_bits())
                || self.initial.buttons != state.buttons
                || self.initial.switches != state.switches)
        {
            self.state_changed = true;
        }
        if !self.state_changed {
            return GamepadReading::default();
        }
        let mut buttons = 0;
        let masks = [
            A,
            B,
            X,
            Y,
            LEFT_SHOULDER,
            RIGHT_SHOULDER,
            VIEW,
            MENU,
            LEFT_THUMBSTICK,
            RIGHT_THUMBSTICK,
        ];
        for (pressed, mask) in state.buttons[..10].iter().zip(masks) {
            if *pressed {
                buttons |= mask;
            }
        }
        match state.switches[0] {
            1 | 2 | 8 => buttons |= DPAD_UP,
            4..=6 => buttons |= DPAD_DOWN,
            _ => {}
        }
        match state.switches[0] {
            2..=4 => buttons |= DPAD_RIGHT,
            6..=8 => buttons |= DPAD_LEFT,
            _ => {}
        }
        GamepadReading {
            timestamp: state.timestamp,
            buttons,
            left_thumbstick_x: 2.0 * state.axes[1] - 1.0,
            left_thumbstick_y: 2.0 * state.axes[0] - 1.0,
            left_trigger: state.axes[4],
            right_thumbstick_x: 2.0 * state.axes[3] - 1.0,
            right_thumbstick_y: 2.0 * state.axes[2] - 1.0,
            right_trigger: state.axes[5],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProviderVibration {
    pub rumble: u16,
    pub buzz: u16,
    pub left: u16,
    pub right: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GamepadVibration {
    pub left_motor: f64,
    pub right_motor: f64,
    pub left_trigger: f64,
    pub right_trigger: f64,
}

impl From<ProviderVibration> for GamepadVibration {
    fn from(v: ProviderVibration) -> Self {
        Self {
            left_motor: f64::from(v.rumble) / 65535.0,
            right_motor: f64::from(v.buzz) / 65535.0,
            left_trigger: f64::from(v.left) / 65535.0,
            right_trigger: f64::from(v.right) / 65535.0,
        }
    }
}

impl From<GamepadVibration> for ProviderVibration {
    fn from(v: GamepadVibration) -> Self {
        Self {
            rumble: (v.left_motor * 65535.0) as u16,
            buzz: (v.right_motor * 65535.0) as u16,
            left: (v.left_trigger * 65535.0) as u16,
            right: (v.right_trigger * 65535.0) as u16,
        }
    }
}

/// `provider_put_Vibration` skips the device write for an unchanged report.
pub fn vibration_changed(previous: ProviderVibration, next: ProviderVibration) -> bool {
    previous != next
}
