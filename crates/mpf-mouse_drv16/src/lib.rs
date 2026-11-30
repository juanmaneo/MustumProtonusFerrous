//! Source-grounded subset of Wine's `dlls/mouse.drv16/mouse.c`.
//!
//! Ported:
//! - `Inquire16`: initializes the packed `MOUSEINFO` fields (mouse exists, not relative, two
//!   buttons, rate 34, all thresholds, resolutions, and comm port zero) and reports its
//!   sixteen-byte packed size.
//! - `Enable16` and `Disable16`: the source bodies are empty, so the models are no-ops.
//! - `MOUSEINFO` packed byte representation in field order, using little-endian 16-bit words as
//!   the Win16 ABI does.
//!
//! Skipped:
//! - The spec-only stub exports `MOUSEGETINTVECT`, `GETSETMOUSEDATA`, and `POWEREVENTPROC`, plus
//!   the commented-out `CPLAPPLET` entry; they have no behavior in the source.
//! - The `FARPROC16` callback passed to `Enable16` is unused by the source and is not modeled.
//! - Win16 far-pointer/segment handling and the `user32` import; these belong to the loader and
//!   are outside this component's deterministic logic.

/// Number of bytes in `MOUSEINFO` under the source's `#pragma pack(push,1)`.
pub const MOUSEINFO_SIZE: u16 = 16;

/// Rust representation of mouse.c's packed `_MOUSEINFO` record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MouseInfo {
    pub exist: u8,
    pub relative: u8,
    pub num_buttons: u16,
    pub rate: u16,
    pub x_threshold: u16,
    pub y_threshold: u16,
    pub x_res: u16,
    pub y_res: u16,
    pub mouse_comm_port: u16,
}

impl MouseInfo {
    /// Serialize the packed C record in field order, independent of host struct layout.
    pub const fn to_packed_bytes(self) -> [u8; MOUSEINFO_SIZE as usize] {
        let num_buttons = self.num_buttons.to_le_bytes();
        let rate = self.rate.to_le_bytes();
        let x_threshold = self.x_threshold.to_le_bytes();
        let y_threshold = self.y_threshold.to_le_bytes();
        let x_res = self.x_res.to_le_bytes();
        let y_res = self.y_res.to_le_bytes();
        let mouse_comm_port = self.mouse_comm_port.to_le_bytes();
        [
            self.exist,
            self.relative,
            num_buttons[0],
            num_buttons[1],
            rate[0],
            rate[1],
            x_threshold[0],
            x_threshold[1],
            y_threshold[0],
            y_threshold[1],
            x_res[0],
            x_res[1],
            y_res[0],
            y_res[1],
            mouse_comm_port[0],
            mouse_comm_port[1],
        ]
    }
}

/// Model `Inquire16`: replace the output record with its initialized values and return `sizeof(MOUSEINFO)`.
pub fn inquire(info: &mut MouseInfo) -> u16 {
    *info = MouseInfo {
        exist: 1,
        relative: 0,
        num_buttons: 2,
        rate: 34,
        x_threshold: 0,
        y_threshold: 0,
        x_res: 0,
        y_res: 0,
        mouse_comm_port: 0,
    };
    MOUSEINFO_SIZE
}

/// Model `Enable16`, whose source body is empty and therefore has no observable effect.
pub fn enable() {}

/// Model `Disable16`, whose source body is empty and therefore has no observable effect.
pub fn disable() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inquire_initializes_every_field_and_reports_packed_size() {
        let mut info = MouseInfo {
            exist: 0,
            relative: 1,
            num_buttons: u16::MAX,
            rate: u16::MAX,
            x_threshold: u16::MAX,
            y_threshold: u16::MAX,
            x_res: u16::MAX,
            y_res: u16::MAX,
            mouse_comm_port: u16::MAX,
        };

        assert_eq!(inquire(&mut info), 16);
        assert_eq!(
            info,
            MouseInfo {
                exist: 1,
                relative: 0,
                num_buttons: 2,
                rate: 34,
                x_threshold: 0,
                y_threshold: 0,
                x_res: 0,
                y_res: 0,
                mouse_comm_port: 0,
            }
        );
        assert_eq!(
            info.to_packed_bytes(),
            [1, 0, 2, 0, 34, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
        );
    }

    #[test]
    fn packed_bytes_keep_the_declared_field_order_and_little_endian_words() {
        let info = MouseInfo {
            exist: 0x11,
            relative: 0x22,
            num_buttons: 0x3344,
            rate: 0x5566,
            x_threshold: 0x7788,
            y_threshold: 0x99aa,
            x_res: 0xbbcc,
            y_res: 0xddee,
            mouse_comm_port: 0xf001,
        };

        assert_eq!(
            info.to_packed_bytes(),
            [
                0x11, 0x22, 0x44, 0x33, 0x66, 0x55, 0x88, 0x77, 0xaa, 0x99, 0xcc, 0xbb, 0xee, 0xdd,
                0x01, 0xf0,
            ]
        );
    }

    #[test]
    fn enable_and_disable_have_no_observable_effect() {
        enable();
        disable();
    }
}
