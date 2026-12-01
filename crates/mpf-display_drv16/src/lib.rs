//! Portable behavior from Wine 11.22's `dlls/display.drv16`.
//!
//! Ported from `display.c`:
//! - `Inquire16` fills both cursor mickey values with 1 and returns the packed
//!   `CURSORINFO16` size ([`inquire16`]).
//! - `MoveCursor16` delegates its unsigned coordinates to `SetCursorPos`
//!   ([`move_cursor16`], whose callback represents the external Win32 call).
//! - `GetDriverResourceID16` maps queried resource ID 3 to 1, widens other IDs,
//!   and ignores its resource-name pointer ([`get_driver_resource_id16_with_name`],
//!   [`get_driver_resource_id16`]).
//! - `DISPLAY_SetCursor`, `CheckCursor16`, and `UserRepaintDisable16` have no
//!   state-changing behavior in their C bodies ([`display_set_cursor16`],
//!   [`check_cursor16`], [`user_repaint_disable16`]).
//! - The complete `.spec` export list and `@ stub` exception records are exposed
//!   as [`EXPORTS`], [`export_stub`], and [`StubException`].
//!
//! Skipped: trace/FIXME logging, the Win32 `SetCursorPos` implementation, the
//! Win16 calling convention, and the `.rc` resource compilation. Stub exports
//! are modeled as the exception record Wine raises rather than as non-returning
//! SEH calls.

mod exports;
mod stub;

pub use exports::{export_stub, Export, ExportKind, EXPORTS};
pub use stub::{
    wine_spec_unimplemented_stub, StubException, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
};

/// `CURSORINFO16` from Wine's `display.c` (packed to two words).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C, packed)]
pub struct CursorInfo16 {
    pub x_mickeys: u16,
    pub y_mickeys: u16,
}

/// Size of the packed `CURSORINFO16` structure returned by `Inquire16`.
pub const CURSORINFO16_SIZE: u16 = std::mem::size_of::<CursorInfo16>() as u16;

/// `Inquire16` (`DISPLAY.101`). The input pointer is assumed valid, as in the C
/// function; the function overwrites both fields and returns `sizeof` the struct.
pub fn inquire16(cursor_info: &mut CursorInfo16) -> u16 {
    cursor_info.x_mickeys = 1;
    cursor_info.y_mickeys = 1;
    CURSORINFO16_SIZE
}

/// `MoveCursor16` (`DISPLAY.103`). The supplied callback stands for the imported
/// Win32 `SetCursorPos`; Wine ignores that API's return value.
pub fn move_cursor16(set_cursor_pos: impl FnOnce(i32, i32), absolute_x: u16, absolute_y: u16) {
    set_cursor_pos(i32::from(absolute_x), i32::from(absolute_y));
}

/// `GetDriverResourceID16` (`DISPLAY.450`) with the same arguments as Wine's
/// implementation. `lpsResName` is intentionally not dereferenced: Wine selects
/// resource 1 solely when `wQueriedResID` is 3, and otherwise returns that WORD
/// widened to a DWORD. The raw pointer may therefore be null.
pub const fn get_driver_resource_id16_with_name(
    queried_resource_id: u16,
    _resource_name: *const std::ffi::c_char,
) -> u32 {
    if queried_resource_id == 3 {
        1
    } else {
        queried_resource_id as u32
    }
}

/// Convenience form of [`get_driver_resource_id16_with_name`] for callers that
/// do not need to supply Wine's unused resource-name pointer.
pub const fn get_driver_resource_id16(queried_resource_id: u16) -> u32 {
    get_driver_resource_id16_with_name(queried_resource_id, std::ptr::null())
}

/// `DISPLAY_SetCursor` (`DISPLAY.102`) is a FIXME-only stub in `display.c`.
pub fn display_set_cursor16(_cursor_info: usize) {}

/// `CheckCursor16` (`DISPLAY.104`) only emits a trace message.
pub fn check_cursor16() {}

/// `UserRepaintDisable16` (`DISPLAY.500`) is a FIXME-only stub in `display.c`.
pub fn user_repaint_disable16(_disable: i16) {}

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod source_checks;
