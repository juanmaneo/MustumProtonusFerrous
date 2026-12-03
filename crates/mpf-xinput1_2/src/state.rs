use crate::xinput::{
    mask_guide_button, validate_state_call, ERROR_DEVICE_NOT_CONNECTED, ERROR_SUCCESS,
    XUSER_MAX_COUNT,
};

/// `XINPUT_GAMEPAD` from `include/xinput.h`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gamepad {
    pub buttons: u16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub thumb_lx: i16,
    pub thumb_ly: i16,
    pub thumb_rx: i16,
    pub thumb_ry: i16,
}

/// `XINPUT_STATE` from `include/xinput.h`, as stored in `controllers[i].state` by
/// `dlls/xinput1_3/main.c`. Packet number 0 means no report has been published.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct XInputState {
    pub packet_number: u32,
    pub gamepad: Gamepad,
}

/// The per-user-index state cache that `set_current_state()` and `get_current_state()` maintain
/// in `dlls/xinput1_3/main.c`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StateCache {
    slots: [XInputState; XUSER_MAX_COUNT as usize],
}

impl StateCache {
    /// Returns the cached state for `index`, or the all-zero disconnected state when `index` is
    /// out of range.
    pub fn get(&self, index: u32) -> XInputState {
        self.slots.get(index as usize).copied().unwrap_or_default()
    }

    /// Stores `state` for `index` like `set_current_state()`: `None` clears the slot, `Some`
    /// advances the packet number. Out-of-range indices are ignored.
    pub fn set(&mut self, index: u32, state: Option<Gamepad>) {
        let Some(slot) = self.slots.get_mut(index as usize) else {
            return;
        };
        *slot = match state {
            None => XInputState::default(),
            Some(gamepad) => XInputState {
                packet_number: next_packet_number(slot.packet_number),
                gamepad,
            },
        };
    }
}

/// Advances a packet number, skipping 0 on wrap because 0 marks a disconnected slot.
pub fn next_packet_number(previous: u32) -> u32 {
    match previous.wrapping_add(1) {
        0 => 1,
        next => next,
    }
}

/// Publishes a report for `index` only while its controller is enabled, as
/// `read_controller_state()` does. A disabled controller keeps its previous cache entry.
pub fn publish_report(cache: &mut StateCache, index: u32, enabled: bool, gamepad: Gamepad) {
    if enabled {
        cache.set(index, Some(gamepad));
    }
}

/// `xinput_get_state()` in `dlls/xinput1_3/main.c`. Argument errors return before any refresh.
/// A slot with no cached packet gets one `refresh` pass, then either the state or
/// `ERROR_DEVICE_NOT_CONNECTED`. The guide bit is cleared only on the returned copy.
pub fn get_state(
    cache: &mut StateCache,
    index: u32,
    has_state: bool,
    refresh: &mut dyn FnMut(&mut StateCache),
) -> Result<XInputState, u32> {
    let status = validate_state_call(index, has_state);
    if status != ERROR_SUCCESS {
        return Err(status);
    }
    if cache.get(index).packet_number == 0 {
        refresh(cache);
    }
    let mut state = cache.get(index);
    if state.packet_number == 0 {
        return Err(ERROR_DEVICE_NOT_CONNECTED);
    }
    state.gamepad.buttons = mask_guide_button(state.gamepad.buttons);
    Ok(state)
}
