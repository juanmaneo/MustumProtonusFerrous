//! Portable subset of Wine 11.22's `dlls/gdi.exe16`.
//!
//! This DLL is primarily a thunk layer from 16-bit GDI calls to Win32 GDI. The
//! host-dependent graphics calls, selector management, and WOW callbacks are
//! not emulated here. This crate ports the deterministic logic that can be
//! represented without a live device context, plus the complete spec export
//! inventory and the exception records for `stub` exports.
//!
//! Ported from `gdi.c`:
//! - `MulDiv16` rounding, divisor-zero handling, and signed 16-bit result range.
//! - The packed signed-word return convention used by coordinate/size exports.
//! - The `POINT16`, `RECT16`, and `SIZE16` widening conversions, as well as the
//!   saturating character-code conversion in `NEWTEXTMETRICEXW` conversion.
//! - `IsGDIObject16`'s Win32 object-type mapping.
//! - `GdiSeeGdiDo16`, fixed-return compatibility routines, and the no-op
//!   `Death16`/`Resurrection16` behavior.
//! - `gdi.exe16.spec`'s complete export table and `@ stub` exception model.
//!
//! Not ported: drawing/state APIs that call Win32 GDI, callback and thunk
//! machinery, segmented memory and selector manipulation, device/driver and
//! spooler interfaces, font/encoding conversions that depend on ACP, and
//! global GDI object/palette state. The Pascal calling convention and `-ret16`
//! ABI detail are also outside a portable Rust library model.

mod exports;

pub use exports::{export_by_ordinal, export_kind, stub_export, Export, ExportKind, EXPORTS};

/// `EXCEPTION_WINE_STUB` from Wine's `include/winternl.h`.
pub const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
/// `EXCEPTION_NONCONTINUABLE` from Wine's `include/winnt.h`.
pub const EXCEPTION_NONCONTINUABLE: u32 = 0x01;
/// The `MODULE` name from `dlls/gdi.exe16/Makefile.in`, used as the stub module
/// string (the name already contains a dot, so winebuild does not append `.dll`).
pub const MODULE_FILE_NAME: &str = "gdi.exe16";

/// The record raised by `__wine_spec_unimplemented_stub`. Wine raises this
/// non-continuable exception in a loop; the portable model returns its payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StubException {
    pub code: u32,
    pub flags: u32,
    pub number_parameters: u32,
    pub module: &'static str,
    pub function: &'static str,
}

/// The record created for an unimplemented export in the spec.
pub const fn wine_spec_unimplemented_stub(
    module: &'static str,
    function: &'static str,
) -> StubException {
    StubException {
        code: EXCEPTION_WINE_STUB,
        flags: EXCEPTION_NONCONTINUABLE,
        number_parameters: 2,
        module,
        function,
    }
}

/// A signed 16-bit coordinate pair used by `POINT16` and `SIZE16`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pair16 {
    pub x: i16,
    pub y: i16,
}

/// A 32-bit coordinate pair corresponding to a Win32 `POINT`/`SIZE`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pair32 {
    pub x: i32,
    pub y: i32,
}

impl From<Pair16> for Pair32 {
    fn from(value: Pair16) -> Self {
        Self {
            x: i32::from(value.x),
            y: i32::from(value.y),
        }
    }
}

impl From<Pair32> for Pair16 {
    fn from(value: Pair32) -> Self {
        Self {
            x: value.x as i16,
            y: value.y as i16,
        }
    }
}

/// A 16-bit `RECT` as used by the 16-bit GDI exports.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect16 {
    pub left: i16,
    pub top: i16,
    pub right: i16,
    pub bottom: i16,
}

/// A Win32-width rectangle corresponding to [`Rect16`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect32 {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl From<Rect16> for Rect32 {
    fn from(value: Rect16) -> Self {
        Self {
            left: i32::from(value.left),
            top: i32::from(value.top),
            right: i32::from(value.right),
            bottom: i32::from(value.bottom),
        }
    }
}

impl From<Rect32> for Rect16 {
    fn from(value: Rect32) -> Self {
        Self {
            left: value.left as i16,
            top: value.top as i16,
            right: value.right as i16,
            bottom: value.bottom as i16,
        }
    }
}

/// Packs two signed 16-bit values as the low and high words of a `DWORD`, like
/// Wine's `MAKELONG(x, y)` return values. The bit pattern, not sign extension,
/// is preserved in each word.
pub const fn pack_words(low: i16, high: i16) -> u32 {
    (low as u16 as u32) | ((high as u16 as u32) << 16)
}

/// Unpacks a `DWORD` returned by a GDI coordinate/size export into signed words.
pub const fn unpack_words(value: u32) -> Pair16 {
    Pair16 {
        x: value as u16 as i16,
        y: (value >> 16) as u16 as i16,
    }
}

/// `MulDiv16` from `gdi.c` (GDI.128).
///
/// The source rounds to nearest with ties away from zero. A zero divisor and
/// results outside `[-32767, 32767]` both produce the Win16 error sentinel
/// `-32768`. Negation of 16-bit operands uses wrapping semantics, matching the
/// 16-bit assignments in Wine's C implementation.
pub fn mul_div16(multiplicand: i16, multiplier: i16, divisor: i16) -> i16 {
    if divisor == 0 {
        return i16::MIN;
    }

    let mut multiplicand = multiplicand;
    let mut divisor = divisor;
    if divisor < 0 {
        multiplicand = multiplicand.wrapping_neg();
        divisor = divisor.wrapping_neg();
    }

    let a = i32::from(multiplicand);
    let b = i32::from(multiplier);
    let d = i32::from(divisor);
    let half = d / 2;
    let numerator =
        if (multiplicand < 0 && multiplier < 0) || (multiplicand >= 0 && multiplier >= 0) {
            a * b + half
        } else {
            a * b - half
        };
    let result = numerator / d;

    if result > i32::from(i16::MAX) || result < -i32::from(i16::MAX) {
        i16::MIN
    } else {
        result as i16
    }
}

/// Converts the UTF-16 character values in `NEWTEXTMETRICEXW` to the byte
/// fields of `NEWTEXTMETRICEX16`. Wine clamps each value to 255.
pub const fn narrow_metric_char(value: u16) -> u8 {
    if value > u8::MAX as u16 {
        u8::MAX
    } else {
        value as u8
    }
}

/// Win32 GDI object-type-to-Win16 `IsGDIObject16` result mapping from `gdi.c`.
/// The returned value is not merely boolean: Wine returns the mapped object
/// category (for example, DC and memory DC map to 7).
pub const fn is_gdi_object_type(object_type: u32) -> u16 {
    const TYPE_MAP: [u8; 15] = [0, 1, 2, 7, 9, 4, 3, 5, 6, 10, 7, 0, 9, 12, 0];
    if object_type < TYPE_MAP.len() as u32 {
        TYPE_MAP[object_type as usize] as u16
    } else {
        0
    }
}

/// Result of `GdiSeeGdiDo16` for the request type, after omitting its logging.
/// The other three arguments are ignored by the source implementation.
pub const fn gdi_see_gdi_do(request_type: u16) -> u32 {
    match request_type {
        0x0001 | 0x0002 => 0,
        0x0003 => 65_000,
        _ => u32::MAX,
    }
}

/// `SetDCOrg16` is no longer supported by Wine and always returns zero.
pub const fn set_dc_org16() -> u32 {
    0
}

/// `GdiFreeResources16`'s compatibility response. Its argument is ignored.
pub const fn gdi_free_resources16() -> u16 {
    90
}

/// `GdiSignalProc` currently ignores all arguments and returns zero.
pub const fn gdi_signal_proc() -> u16 {
    0
}

/// `SetSolidBrush16` is no longer supported and always reports failure.
pub const fn set_solid_brush16() -> bool {
    false
}

/// `Death16` only emits a message; console support handles the display-mode
/// transition, so there is no portable state change to model.
pub const fn death16(_hdc: u16) {}

/// `Resurrection16` only emits a message; console support handles restoring the
/// display, so there is no portable state change to model.
pub const fn resurrection16(_hdc: u16, _parameters: [u16; 6]) {}

#[cfg(test)]
mod source_checks;

#[cfg(test)]
mod edge_checks;
