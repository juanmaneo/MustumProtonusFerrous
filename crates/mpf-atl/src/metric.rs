//! `AtlHiMetricToPixel` and `AtlPixelToHiMetric` from Wine's `dlls/atl/atl.c`.
//!
//! The C code reads the screen's `LOGPIXELSX` and `LOGPIXELSY` from `GetDC(NULL)`. Here the
//! caller passes those values in as `logpixels`.
//!
//! Deviations from the C code:
//! - The `int` arithmetic wraps on overflow, as a 32-bit multiply does on x86. C leaves
//!   overflow undefined.
//! - Zero DPI is returned as an error instead of trapping in integer division.

use crate::error::Error;

/// `SIZEL`: a width and a height in HIMETRIC or pixels. Both fields are C `LONG`s.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub cx: i32,
    pub cy: i32,
}

/// `AtlHiMetricToPixel`: `cx * LOGPIXELSX / 100` and `cy * LOGPIXELSY / 100`, truncating
/// toward zero.
pub fn hi_metric_to_pixel(hi_metric: Size, logpixels: Size) -> Result<Size, Error> {
    if logpixels.cx == 0 || logpixels.cy == 0 {
        return Err(Error::ZeroDpi);
    }
    Ok(Size {
        cx: hi_metric.cx.wrapping_mul(logpixels.cx).wrapping_div(100),
        cy: hi_metric.cy.wrapping_mul(logpixels.cy).wrapping_div(100),
    })
}

/// `AtlPixelToHiMetric`: `100 * cx / LOGPIXELSX` and `100 * cy / LOGPIXELSY`, truncating
/// toward zero.
pub fn pixel_to_hi_metric(pixel: Size, logpixels: Size) -> Result<Size, Error> {
    if logpixels.cx == 0 || logpixels.cy == 0 {
        return Err(Error::ZeroDpi);
    }
    Ok(Size {
        cx: 100i32.wrapping_mul(pixel.cx).wrapping_div(logpixels.cx),
        cy: 100i32.wrapping_mul(pixel.cy).wrapping_div(logpixels.cy),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DPI_96: Size = Size { cx: 96, cy: 96 };

    fn size(cx: i32, cy: i32) -> Size {
        Size { cx, cy }
    }

    #[test]
    fn one_inch_is_2540_hi_metric() {
        assert_eq!(
            hi_metric_to_pixel(size(2540, 2540), DPI_96).expect("nonzero DPI should convert"),
            size(2438, 2438)
        );
        assert_eq!(
            pixel_to_hi_metric(size(96, 96), DPI_96).expect("nonzero DPI should convert"),
            size(100, 100)
        );
    }

    #[test]
    fn each_axis_uses_its_own_dpi() {
        let dpi = size(120, 72);
        assert_eq!(
            hi_metric_to_pixel(size(2540, 2540), dpi).expect("nonzero DPI should convert"),
            size(3048, 1828)
        );
        assert_eq!(
            pixel_to_hi_metric(size(120, 72), dpi).expect("nonzero DPI should convert"),
            size(100, 100)
        );
    }

    #[test]
    fn hi_metric_to_pixel_truncates_toward_zero() {
        assert_eq!(
            hi_metric_to_pixel(size(1, 1), DPI_96).expect("nonzero DPI should convert"),
            size(0, 0)
        );
        assert_eq!(
            hi_metric_to_pixel(size(-2540, -1), DPI_96).expect("nonzero DPI should convert"),
            size(-2438, 0)
        );
    }

    #[test]
    fn pixel_to_hi_metric_truncates_toward_zero() {
        assert_eq!(
            pixel_to_hi_metric(size(1, 1), DPI_96).expect("nonzero DPI should convert"),
            size(1, 1)
        );
        assert_eq!(
            pixel_to_hi_metric(size(-1, -2), DPI_96).expect("nonzero DPI should convert"),
            size(-1, -2)
        );
        assert_eq!(
            pixel_to_hi_metric(size(2, 0), size(3, 3)).expect("nonzero DPI should convert"),
            size(66, 0)
        );
    }

    #[test]
    fn round_trip_loses_precision_when_pixels_are_not_exact() {
        assert_eq!(
            pixel_to_hi_metric(size(96, 1), DPI_96).expect("nonzero DPI should convert"),
            size(100, 1)
        );
        assert_eq!(
            hi_metric_to_pixel(size(100, 1), DPI_96).expect("nonzero DPI should convert"),
            size(96, 0)
        );
    }

    #[test]
    fn zero_sizes_stay_zero() {
        assert_eq!(
            hi_metric_to_pixel(size(0, 0), DPI_96).expect("nonzero DPI should convert"),
            size(0, 0)
        );
        assert_eq!(
            pixel_to_hi_metric(size(0, 0), DPI_96).expect("nonzero DPI should convert"),
            size(0, 0)
        );
    }

    #[test]
    fn overflowing_multiply_wraps_like_32_bit_arithmetic() {
        // 100 * (2^31 - 1) wraps to -100 in 32 bits, and -100 / 96 truncates to -1.
        assert_eq!(
            pixel_to_hi_metric(size(i32::MAX, 0), DPI_96).expect("nonzero DPI should convert"),
            size(-1, 0)
        );
    }

    #[test]
    fn zero_horizontal_dpi_returns_an_error() {
        assert_eq!(
            pixel_to_hi_metric(size(1, 1), size(0, 96)),
            Err(Error::ZeroDpi)
        );
    }

    #[test]
    fn zero_vertical_dpi_returns_an_error() {
        assert_eq!(
            pixel_to_hi_metric(size(1, 1), size(96, 0)),
            Err(Error::ZeroDpi)
        );
    }
}
