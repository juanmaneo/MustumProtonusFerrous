//! Value-based rectangular regions from Wine 11.22 `dlls/win32u/region.c`.
//!
//! Only empty and single-rectangle regions are represented. There are no GDI
//! handles, device contexts, complex regions, or syscall/last-error emulation.
//! Translation is checked rather than emulating overflowing C signed arithmetic.

use std::{error::Error, fmt};

/// A Win32-style rectangle with signed 32-bit edges.
///
/// Edges may be reversed or equal. This raw value does not normalize them;
/// [`RectRegion`] interprets them according to the operation being performed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    /// The left edge, inclusive for point membership in a normalized region.
    pub left: i32,
    /// The top edge, inclusive for point membership in a normalized region.
    pub top: i32,
    /// The right edge, exclusive for point membership in a normalized region.
    pub right: i32,
    /// The bottom edge, exclusive for point membership in a normalized region.
    pub bottom: i32,
}

impl Rect {
    /// Stores the four edges without reordering or restricting their range.
    #[must_use]
    pub fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    fn ordered(self) -> Self {
        Self::new(
            self.left.min(self.right),
            self.top.min(self.bottom),
            self.left.max(self.right),
            self.top.max(self.bottom),
        )
    }

    fn overlaps(self, other: Self) -> bool {
        self.right > other.left
            && self.left < other.right
            && self.bottom > other.top
            && self.top < other.bottom
    }
}

/// A checked rectangular-region operation failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RegionError {
    /// At least one translated edge would be outside the signed 32-bit range.
    CoordinateOverflow,
}

impl fmt::Display for RegionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CoordinateOverflow => {
                formatter.write_str("translated region edge is outside the signed 32-bit range")
            }
        }
    }
}

impl Error for RegionError {}

/// An empty or single-rectangle region with Wine's rectangular-region semantics.
///
/// Nonempty bounds are ordered; every empty region has bounds `(0, 0, 0, 0)`.
/// Equality compares covered area, including equality of all empty regions.
/// The default is empty. Complex regions cannot be represented by this type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RectRegion {
    bounds: Rect,
}

impl RectRegion {
    /// Creates a region, following `NtGdiCreateRectRgn` / `NtGdiSetRectRgn`.
    ///
    /// Reversed edges are reordered independently on each axis. A zero width
    /// or height produces the canonical empty region. All `i32` edges are valid.
    #[must_use]
    pub fn new(rect: Rect) -> Self {
        let ordered_rect = rect.ordered();
        if ordered_rect.left == ordered_rect.right || ordered_rect.top == ordered_rect.bottom {
            Self::default()
        } else {
            Self {
                bounds: ordered_rect,
            }
        }
    }

    /// Replaces this region using the same normalization as [`Self::new`].
    pub fn set_rect(&mut self, rect: Rect) {
        *self = Self::new(rect);
    }

    /// Returns the region's bounds, or an all-zero rectangle for an empty region.
    ///
    /// This is the geometry portion of `NtGdiGetRgnBox`.
    #[must_use]
    pub fn bounds(&self) -> Rect {
        self.bounds
    }

    /// Returns whether the region covers no points (`NULLREGION` in GDI).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bounds.left == self.bounds.right
    }

    /// Tests point membership as in `NtGdiPtInRegion`.
    ///
    /// Left and top edges are included; right and bottom edges are excluded.
    #[must_use]
    pub fn contains_point(&self, x: i32, y: i32) -> bool {
        self.bounds.left <= x
            && x < self.bounds.right
            && self.bounds.top <= y
            && y < self.bounds.bottom
    }

    /// Tests rectangle membership as in `NtGdiRectInRegion` for a simple region.
    ///
    /// Query edges are reordered before testing. Touching an outer edge alone
    /// does not count. Like Wine, this does not reject degenerate queries: a
    /// zero-width or zero-height rectangle strictly inside the region can match.
    /// An empty region never matches, even when a query encloses the origin.
    #[must_use]
    pub fn intersects_rect(&self, rect: Rect) -> bool {
        !self.is_empty() && self.bounds.overlaps(rect.ordered())
    }

    /// Returns the intersection, the rectangular subset of `NtGdiCombineRgn(AND)`.
    ///
    /// Disjoint regions, edge-only contact, and empty operands produce the
    /// canonical empty region. Neither operand is changed.
    #[must_use]
    pub fn intersection(&self, other: &Self) -> Self {
        if self.is_empty() || other.is_empty() || !self.bounds.overlaps(other.bounds) {
            return Self::default();
        }
        Self::new(Rect::new(
            self.bounds.left.max(other.bounds.left),
            self.bounds.top.max(other.bounds.top),
            self.bounds.right.min(other.bounds.right),
            self.bounds.bottom.min(other.bounds.bottom),
        ))
    }

    /// Moves the region as in `NtGdiOffsetRgn` for representable results.
    ///
    /// Positive offsets move right/down; negative offsets move left/up. Empty
    /// regions remain canonical and accept any offsets without arithmetic.
    /// Unlike Wine's unchecked signed additions, this rejects overflow.
    ///
    /// # Errors
    ///
    /// Returns [`RegionError::CoordinateOverflow`] if any edge would exceed
    /// the `i32` range. The entire region is unchanged on failure.
    pub fn try_offset(&mut self, dx: i32, dy: i32) -> Result<(), RegionError> {
        if self.is_empty() {
            return Ok(());
        }
        let translated_bounds = Rect {
            left: self
                .bounds
                .left
                .checked_add(dx)
                .ok_or(RegionError::CoordinateOverflow)?,
            top: self
                .bounds
                .top
                .checked_add(dy)
                .ok_or(RegionError::CoordinateOverflow)?,
            right: self
                .bounds
                .right
                .checked_add(dx)
                .ok_or(RegionError::CoordinateOverflow)?,
            bottom: self
                .bounds
                .bottom
                .checked_add(dy)
                .ok_or(RegionError::CoordinateOverflow)?,
        };
        self.bounds = translated_bounds;
        Ok(())
    }
}
