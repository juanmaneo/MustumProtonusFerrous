//! Headless subset of Wine's `dlls/wing32/wing32.c` WinG API.
//!
//! Ported:
//! - `WinGRecommendDIBFormat`: `recommend_dib_format`; writes the 320x1, 8-bpp, `BI_RGB` header and fails on a null pointer.
//! - `WinGStretchBlt`: `stretch_blt_with`; sets `COLORONCOLOR`, calls `StretchBlt` with `SRCCOPY`, then restores the old mode.
//!
//! Skipped (each one is a GDI call on live device, bitmap, or palette state, with no logic of its own):
//! - `WinGCreateDC`: `CreateCompatibleDC(0)`.
//! - `WinGCreateBitmap`: `CreateDIBSection`.
//! - `WinGGetDIBPointer`: `GetObjectW` on a live bitmap handle.
//! - `WinGSetDIBColorTable` and `WinGGetDIBColorTable`: `SetDIBColorTable` and `GetDIBColorTable` on a device context.
//! - `WinGCreateHalftonePalette`: `GetDC(0)` and `CreateHalftonePalette`.
//! - `WinGCreateHalftoneBrush`: `CreateSolidBrush(color)`; the device context and brush type are ignored.
//! - `WinGBitBlt`: `BitBlt` with `SRCCOPY`.

/// `BI_RGB`, the uncompressed `biCompression` value.
pub const BI_RGB: u32 = 0;
/// `COLORONCOLOR`, the stretch mode that `WinGStretchBlt` temporarily selects.
pub const COLORONCOLOR: i32 = 3;
/// `SRCCOPY`, the raster operation that `WinGStretchBlt` passes to `StretchBlt`.
pub const SRCCOPY: u32 = 0x00cc_0020;
/// `sizeof(BITMAPINFOHEADER)`, the `biSize` that `WinGRecommendDIBFormat` writes.
pub const BITMAPINFOHEADER_SIZE: u32 = 40;

/// The `BITMAPINFOHEADER` fields, with the Win32 field widths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BitmapInfoHeader {
    pub size: u32,
    pub width: i32,
    pub height: i32,
    pub planes: u16,
    pub bit_count: u16,
    pub compression: u32,
    pub size_image: u32,
    pub x_pels_per_meter: i32,
    pub y_pels_per_meter: i32,
    pub clr_used: u32,
    pub clr_important: u32,
}

/// Fills `header` with the 320x1, 8-bpp, uncompressed format that WinG recommends and returns `true`.
///
/// Returns `false` and leaves nothing behind when `header` is `None`. Prior field values are overwritten, never read.
/// Only `bmiHeader` is written; the color table that follows it in `BITMAPINFO` is untouched.
pub fn recommend_dib_format(header: Option<&mut BitmapInfoHeader>) -> bool {
    let Some(header) = header else {
        return false;
    };
    *header = BitmapInfoHeader {
        size: BITMAPINFOHEADER_SIZE,
        width: 320,
        height: 1,
        planes: 1,
        bit_count: 8,
        compression: BI_RGB,
        size_image: 0,
        x_pels_per_meter: 0,
        y_pels_per_meter: 0,
        clr_used: 0,
        clr_important: 0,
    };
    true
}

/// Parameters passed through by `WinGStretchBlt` to the underlying `StretchBlt` call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StretchBltArgs {
    pub hdc_dst: isize,
    pub x_dst: i32,
    pub y_dst: i32,
    pub width_dst: i32,
    pub height_dst: i32,
    pub hdc_src: isize,
    pub x_src: i32,
    pub y_src: i32,
    pub width_src: i32,
    pub height_src: i32,
}

/// Runs the stateful part of `WinGStretchBlt` using caller-provided GDI hooks.
///
/// Wine temporarily changes the destination DC stretch mode to `COLORONCOLOR`, calls `StretchBlt`
/// with `SRCCOPY`, restores the exact value returned by `SetStretchBltMode`, and returns the
/// `StretchBlt` result. This helper keeps that sequencing testable without owning real GDI handles.
pub fn stretch_blt_with(
    args: StretchBltArgs,
    mut set_stretch_blt_mode: impl FnMut(isize, i32) -> i32,
    mut stretch_blt: impl FnMut(StretchBltArgs, u32) -> bool,
) -> bool {
    let old_blt_mode = set_stretch_blt_mode(args.hdc_dst, COLORONCOLOR);
    let ret = stretch_blt(args, SRCCOPY);
    set_stretch_blt_mode(args.hdc_dst, old_blt_mode);
    ret
}

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_size_matches_win32_layout() {
        assert_eq!(std::mem::size_of::<BitmapInfoHeader>(), 40);
        assert_eq!(
            BITMAPINFOHEADER_SIZE as usize,
            std::mem::size_of::<BitmapInfoHeader>()
        );
    }

    #[test]
    fn null_header_fails() {
        assert!(!recommend_dib_format(None));
    }

    #[test]
    fn recommended_header_is_320_by_1_at_8_bpp() {
        let mut header = BitmapInfoHeader {
            size: 0,
            width: -7,
            height: 99,
            planes: 3,
            bit_count: 24,
            compression: 3,
            size_image: 5,
            x_pels_per_meter: 6,
            y_pels_per_meter: 7,
            clr_used: 8,
            clr_important: 9,
        };
        assert!(recommend_dib_format(Some(&mut header)));
        assert_eq!(header.width, 320);
        assert_eq!(header.height, 1);
        assert_eq!(header.bit_count, 8);
        assert_eq!(header.compression, BI_RGB);
        assert_eq!(header.size, 40);
    }

    #[test]
    fn stretch_blt_forces_coloroncolor_uses_srccopy_and_restores_old_mode() {
        let args = StretchBltArgs {
            hdc_dst: 11,
            x_dst: 1,
            y_dst: 2,
            width_dst: 3,
            height_dst: 4,
            hdc_src: 22,
            x_src: 5,
            y_src: 6,
            width_src: 7,
            height_src: 8,
        };
        let mut modes = Vec::new();
        let mut blits = Vec::new();

        let ret = stretch_blt_with(
            args,
            |hdc, mode| {
                modes.push((hdc, mode));
                1234
            },
            |blit_args, rop| {
                blits.push((blit_args, rop));
                true
            },
        );

        assert!(ret);
        assert_eq!(modes, [(args.hdc_dst, COLORONCOLOR), (args.hdc_dst, 1234)]);
        assert_eq!(blits, [(args, SRCCOPY)]);
    }

    #[test]
    fn stretch_blt_restores_old_mode_when_blt_fails() {
        let args = StretchBltArgs {
            hdc_dst: -1,
            x_dst: 0,
            y_dst: 0,
            width_dst: -320,
            height_dst: 200,
            hdc_src: -2,
            x_src: 9,
            y_src: 10,
            width_src: 11,
            height_src: 12,
        };
        let mut modes = Vec::new();

        let ret = stretch_blt_with(
            args,
            |hdc, mode| {
                modes.push((hdc, mode));
                -99
            },
            |blit_args, rop| {
                assert_eq!(blit_args, args);
                assert_eq!(rop, SRCCOPY);
                false
            },
        );

        assert!(!ret);
        assert_eq!(modes, [(args.hdc_dst, COLORONCOLOR), (args.hdc_dst, -99)]);
    }
}
