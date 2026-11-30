//! Source-grounded subset of Wine's `dlls/keyboard.drv16/keyboard.c`.
//!
//! Ported:
//! - `Inquire16`: initializes the packed `KBINFO` fields to zero, sets `StateSize` to 16, and
//!   reports its six-byte packed size.
//! - `Enable16`: clears the full 256-byte keyboard-state array.
//! - `KBINFO` packed byte representation in field order, using the little-endian 16-bit
//!   `StateSize` used by the Win16 ABI.
//!
//! Skipped:
//! - `ToAscii16`, OEM/ANSI conversions, key scans, keyboard type/code-page queries, virtual-key
//!   mapping, and key-name lookup: these delegate to user32 APIs whose behavior is outside this
//!   component's deterministic logic.
//! - `SetSpeed16` and `ScreenSwitchEnable16` are stubs; spec-only stub exports are also omitted.
//! - `Disable16` is a no-op, and the `Enable16` callback parameter is unused; neither has
//!   independent behavior to model here.

/// Number of bytes in `KBINFO` under the source's `#pragma pack(push,1)`.
pub const KBINFO_SIZE: u16 = 6;
/// Number of keyboard-state bytes cleared by `Enable16`'s `memset`.
pub const KEY_STATE_SIZE: usize = 256;

/// Rust representation of keyboard.c's packed `_KBINFO` record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyboardInfo {
    pub begin_first_range: u8,
    pub end_first_range: u8,
    pub begin_second_range: u8,
    pub end_second_range: u8,
    pub state_size: u16,
}

impl KeyboardInfo {
    /// Serialize the packed C record in field order, independent of host struct layout.
    pub const fn to_packed_bytes(self) -> [u8; KBINFO_SIZE as usize] {
        let state_size = self.state_size.to_le_bytes();
        [
            self.begin_first_range,
            self.end_first_range,
            self.begin_second_range,
            self.end_second_range,
            state_size[0],
            state_size[1],
        ]
    }
}

/// Model `Inquire16`: replace the output record with its initialized values and return `sizeof(KBINFO)`.
pub fn inquire(info: &mut KeyboardInfo) -> u16 {
    *info = KeyboardInfo {
        begin_first_range: 0,
        end_first_range: 0,
        begin_second_range: 0,
        end_second_range: 0,
        state_size: 16,
    };
    KBINFO_SIZE
}

/// Model the observable effect of `Enable16` for a valid 256-byte state buffer.
///
/// The C function ignores its callback argument and unconditionally clears exactly 256 bytes.
pub fn enable(key_state: &mut [u8; KEY_STATE_SIZE]) {
    key_state.fill(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inquire_initializes_every_field_and_reports_packed_size() {
        let mut info = KeyboardInfo {
            begin_first_range: 1,
            end_first_range: 2,
            begin_second_range: 3,
            end_second_range: 4,
            state_size: u16::MAX,
        };

        assert_eq!(inquire(&mut info), 6);
        assert_eq!(
            info,
            KeyboardInfo {
                begin_first_range: 0,
                end_first_range: 0,
                begin_second_range: 0,
                end_second_range: 0,
                state_size: 16,
            }
        );
        assert_eq!(info.to_packed_bytes(), [0, 0, 0, 0, 16, 0]);
    }

    #[test]
    fn packed_bytes_keep_the_declared_field_order_and_little_endian_word() {
        let info = KeyboardInfo {
            begin_first_range: 0x11,
            end_first_range: 0x22,
            begin_second_range: 0x33,
            end_second_range: 0x44,
            state_size: 0x1234,
        };

        assert_eq!(info.to_packed_bytes(), [0x11, 0x22, 0x33, 0x44, 0x34, 0x12]);
    }

    #[test]
    fn enable_clears_all_256_bytes_including_both_ends() {
        let mut key_state = [0xa5; KEY_STATE_SIZE];
        enable(&mut key_state);

        assert_eq!(key_state, [0; KEY_STATE_SIZE]);
    }

    #[test]
    fn enable_leaves_an_already_clear_buffer_clear() {
        let mut key_state = [0; KEY_STATE_SIZE];
        enable(&mut key_state);

        assert_eq!(key_state, [0; KEY_STATE_SIZE]);
    }
}
