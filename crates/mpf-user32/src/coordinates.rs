//! Coordinate translation for the current headless, top-level window model.
//!
//! Oracle: Wine 11.22 `dlls/win32u/window.c`, `get_windows_offset` and
//! `map_window_points` (lines 3475-3582 and 3659-3680), and
//! `dlls/user32/tests/win.c`, `test_map_points` (lines 10776-10918).

use crate::{with_state, Hwnd, Point, User32State};
use std::{error::Error, fmt, io::ErrorKind};

/// A failure to translate coordinates between headless windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum CoordinateError {
    /// A non-NULL source or destination handle does not name a live window.
    InvalidWindowHandle(Hwnd),
}

impl CoordinateError {
    /// Classifies an invalid window handle as invalid input.
    #[must_use]
    pub const fn kind(&self) -> ErrorKind {
        match self {
            Self::InvalidWindowHandle(_) => ErrorKind::InvalidInput,
        }
    }

    /// Returns Wine's Win32 error code (`ERROR_INVALID_WINDOW_HANDLE`, 1400).
    #[must_use]
    pub const fn raw_os_error(&self) -> i32 {
        match self {
            Self::InvalidWindowHandle(_) => 1400,
        }
    }
}

impl fmt::Display for CoordinateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidWindowHandle(handle) => {
                write!(formatter, "invalid window handle {handle:#x}")
            }
        }
    }
}

impl Error for CoordinateError {}

fn window_origin(state: &User32State, handle: Hwnd) -> Result<Point, CoordinateError> {
    if handle == 0 {
        return Ok(Point::default());
    }
    match state.windows.get(&handle) {
        Some(window) => Ok(Point {
            x: window.rect.left,
            y: window.rect.top,
        }),
        None => Err(CoordinateError::InvalidWindowHandle(handle)),
    }
}

/// `MapWindowPoints`: translates client points between live headless windows.
///
/// Either handle may be 0 to denote screen coordinates; the desktop handle also
/// denotes screen coordinates. Origins come from the stored window rectangles,
/// consistent with this crate's client rectangles (no non-client area, parent
/// hierarchy, mirrored layout, or DPI scaling is modeled yet). Points need not
/// lie inside either window. Two points retain their order, as in Wine's
/// non-mirrored case; they are not normalized into a rectangle.
///
/// Returns Wine's packed displacement: the low 16 bits of the horizontal offset
/// in the low word and the low 16 bits of the vertical offset in the high word.
/// Translation itself uses full 32-bit, wrapping Win32 coordinate arithmetic.
/// An empty slice still validates both handles and returns the displacement.
/// `Ok(0)` is a successful mapping, not an error (even a nonzero displacement
/// can have zero low words). Unlike the C API, errors are returned explicitly
/// rather than through a last-error slot.
///
/// # Errors
/// Returns [`CoordinateError::InvalidWindowHandle`] for a nonzero handle that
/// is unknown or destroyed, checking the source before the destination even if
/// the handles are equal or the slice is empty. On error, no points are changed.
#[must_use = "coordinate translation can fail without changing any points"]
pub fn map_window_points(
    source: Hwnd,
    destination: Hwnd,
    points: &mut [Point],
) -> Result<i32, CoordinateError> {
    let offset = with_state(|state| -> Result<Point, CoordinateError> {
        let source_origin = window_origin(state, source)?;
        let destination_origin = window_origin(state, destination)?;
        Ok(Point {
            x: source_origin.x.wrapping_sub(destination_origin.x),
            y: source_origin.y.wrapping_sub(destination_origin.y),
        })
    })?;

    for point in points {
        point.x = point.x.wrapping_add(offset.x);
        point.y = point.y.wrapping_add(offset.y);
    }

    // MAKELONG truncates the return value, not the displacement applied above.
    let horizontal_bytes = offset.x.to_le_bytes();
    let vertical_bytes = offset.y.to_le_bytes();
    Ok(i32::from_le_bytes([
        horizontal_bytes[0],
        horizontal_bytes[1],
        vertical_bytes[0],
        vertical_bytes[1],
    ]))
}
