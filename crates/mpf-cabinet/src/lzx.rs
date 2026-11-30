//! Deterministic table and window setup from `LZXfdi_init` in `fdi.c`.
//!
//! This does not allocate the decoder window or implement LZX decompression.

use crate::Error;

/// The static LZX decoding parameters initialized for a `2^window` cabinet
/// compression window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LzxConfig {
    pub window_size: u32,
    pub position_slots: usize,
    pub main_elements: usize,
    pub extra_bits: [u8; 51],
    pub position_base: [u32; 51],
}

const EXTRA_BITS: [u8; 51] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13, 14, 14, 15, 15, 16, 16, 17, 17, 17, 17, 17, 17, 17, 17, 17, 17, 17, 17, 17, 17, 17,
];

const POSITION_BASE: [u32; 51] = [
    0, 1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128, 192, 256, 384, 512, 768, 1024, 1536,
    2048, 3072, 4096, 6144, 8192, 12288, 16384, 24576, 32768, 49152, 65536, 98304, 131072, 196608,
    262144, 393216, 524288, 655360, 786432, 917504, 1048576, 1179648, 1310720, 1441792, 1572864,
    1703936, 1835008, 1966080, 2097152,
];

/// Builds the static parameters initialized by Wine's `LZXfdi_init` for a
/// window exponent. LZX supports exponents 15 through 21; other values return
/// `DECR_DATAFORMAT` (`Error::DataFormat`).
pub fn init(window: i32) -> Result<LzxConfig, Error> {
    if !(15..=21).contains(&window) {
        return Err(Error::DataFormat);
    }

    let position_slots = match window {
        20 => 42,
        21 => 50,
        _ => (window as usize) * 2,
    };

    Ok(LzxConfig {
        window_size: 1 << window,
        position_slots,
        main_elements: 256 + (position_slots << 3),
        extra_bits: EXTRA_BITS,
        position_base: POSITION_BASE,
    })
}
