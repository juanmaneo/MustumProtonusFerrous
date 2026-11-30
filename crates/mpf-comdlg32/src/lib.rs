//! Deterministic color conversion helpers from Wine's `dlls/comdlg32/colordlg.c`.
//!
//! This ports `hsl_to_x`, `CC_HSLtoRGB`, and `CC_RGBtoHSL`. The conversions retain Wine's
//! integer arithmetic, 0..240 HSL hue/saturation/lightness scale, and Windows `COLORREF` layout.

pub mod color;

/// Returns a color from the common color dialog's predefined 6-by-8 palette.
///
/// Rows and columns are zero-based. Returns `None` when either coordinate is outside the palette.
#[must_use]
pub fn predefined_color(row: usize, column: usize) -> Option<u32> {
    const COLORS: [[u32; 8]; 6] = [
        [
            0x0080_80ff,
            0x0080_ffff,
            0x0080_ff80,
            0x0080_ff00,
            0x00ff_ff80,
            0x00ff_8000,
            0x00c0_80ff,
            0x00ff_80ff,
        ],
        [
            0x0000_00ff,
            0x0000_ffff,
            0x0000_ff80,
            0x0040_ff00,
            0x00ff_ff00,
            0x00c0_8000,
            0x00c0_8080,
            0x00ff_00ff,
        ],
        [
            0x0040_4080,
            0x0040_80ff,
            0x0000_ff00,
            0x0080_8000,
            0x0080_4000,
            0x00ff_8080,
            0x0040_0080,
            0x0080_00ff,
        ],
        [
            0x0000_0080,
            0x0000_80ff,
            0x0000_8000,
            0x0040_8000,
            0x00ff_0000,
            0x00a0_0000,
            0x0080_0080,
            0x00ff_0080,
        ],
        [
            0x0000_0040,
            0x0000_4080,
            0x0000_4000,
            0x0040_4000,
            0x0080_0000,
            0x0040_0000,
            0x0040_0040,
            0x0080_0040,
        ],
        [
            0x0000_0000,
            0x0000_8080,
            0x0040_8080,
            0x0080_8080,
            0x0080_8040,
            0x00c0_c0c0,
            0x0040_0040,
            0x00ff_ffff,
        ],
    ];
    COLORS
        .get(row)
        .and_then(|colors| colors.get(column))
        .copied()
}

/// Converts HSL values to a Windows `COLORREF` through the crate's primary API.
pub fn hsl_to_rgb(hue: i32, saturation: i32, luminosity: i32) -> u32 {
    color::hsl_to_rgb(hue, saturation, luminosity)
}

#[cfg(test)]
mod root_api_tests {
    #[test]
    fn hsl_to_rgb_matches_the_color_module() {
        assert_eq!(
            super::hsl_to_rgb(0, 240, 120),
            super::color::hsl_to_rgb(0, 240, 120)
        );
    }
}

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;
