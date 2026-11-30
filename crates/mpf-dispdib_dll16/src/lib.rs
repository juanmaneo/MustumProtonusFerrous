//! Portable logic from Wine's `dlls/dispdib.dll16/dispdib.c` and
//! `dlls/dispdib.dll16/dispdib.dll16.spec`.
//!
//! `DisplayDib` ignores its DIB header pointer, pixel pointer and flags, writes
//! only a `FIXME` trace, and returns `DISPLAYDIB_NOERROR` on every call. The
//! Win16 calling convention and `-ret16` ABI detail are recorded as metadata,
//! not implemented as a platform ABI.
//!
//! Skipped: the `FIXME` diagnostic (logging only), VGA/GDI display takeover
//! (not implemented by this source), and Win16 ABI/calling convention details.

use std::ffi::{c_char, c_void};

/// `DISPLAYDIB_NOERROR` from `include/dispdib.h`.
pub const DISPLAYDIB_NOERROR: u16 = 0x0000;
/// `DISPLAYDIB_NOTSUPPORTED` from `include/dispdib.h`.
pub const DISPLAYDIB_NOTSUPPORTED: u16 = 0x0001;
/// `DISPLAYDIB_INVALIDDIB` from `include/dispdib.h`.
pub const DISPLAYDIB_INVALIDDIB: u16 = 0x0002;
/// `DISPLAYDIB_INVALIDFORMAT` from `include/dispdib.h`.
pub const DISPLAYDIB_INVALIDFORMAT: u16 = 0x0003;
/// `DISPLAYDIB_INVALIDTASK` from `include/dispdib.h`.
pub const DISPLAYDIB_INVALIDTASK: u16 = 0x0004;

/// `DISPLAYDIB_NOPALETTE` from `include/dispdib.h`.
pub const DISPLAYDIB_NOPALETTE: u16 = 0x0010;
/// `DISPLAYDIB_NOCENTER` from `include/dispdib.h`.
pub const DISPLAYDIB_NOCENTER: u16 = 0x0020;
/// `DISPLAYDIB_NOWAIT` from `include/dispdib.h`.
pub const DISPLAYDIB_NOWAIT: u16 = 0x0040;
/// `DISPLAYDIB_BEGIN` from `include/dispdib.h`.
pub const DISPLAYDIB_BEGIN: u16 = 0x8000;
/// `DISPLAYDIB_END` from `include/dispdib.h`.
pub const DISPLAYDIB_END: u16 = 0x4000;
/// `DISPLAYDIB_MODE` from `include/dispdib.h`.
pub const DISPLAYDIB_MODE: u16 = 0x000f;
/// `DISPLAYDIB_MODE_DEFAULT` from `include/dispdib.h`.
pub const DISPLAYDIB_MODE_DEFAULT: u16 = 0x0000;
/// `DISPLAYDIB_MODE_320x200x8` from `include/dispdib.h`.
pub const DISPLAYDIB_MODE_320X200X8: u16 = 0x0001;
/// `DISPLAYDIB_MODE_320x240x8` from `include/dispdib.h`.
pub const DISPLAYDIB_MODE_320X240X8: u16 = 0x0005;

/// Calling-convention information from the `dispdib.dll16.spec` export entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallingConvention {
    /// Win16 `pascal` export.
    Pascal,
}

/// One exported entry in `dispdib.dll16.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    /// The ordinal at the start of the spec entry.
    pub ordinal: u16,
    /// Exported name.
    pub name: &'static str,
    /// Calling convention stated by the spec.
    pub calling_convention: CallingConvention,
    /// Whether the spec marks the export `-ret16`.
    pub ret16: bool,
}

/// `dispdib.dll16.spec` export table, in spec order.
pub const EXPORTS: [Export; 1] = [Export {
    ordinal: 1,
    name: "DisplayDib",
    calling_convention: CallingConvention::Pascal,
    ret16: true,
}];

/// `DisplayDib` from `dlls/dispdib.dll16/dispdib.c`.
///
/// The C body does not inspect either pointer or `flags`; it only logs a `FIXME`
/// and returns `DISPLAYDIB_NOERROR`. Pointers are represented with their native
/// Rust pointer types, but this function never dereferences them.
pub fn display_dib(_lpbi: *const c_void, _lp_bits: *const c_char, _flags: u16) -> u16 {
    DISPLAYDIB_NOERROR
}

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
