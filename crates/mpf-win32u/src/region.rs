//! Value-based region geometry from Wine 11.22 `dlls/win32u/region.c`.
//!
//! [`Region`] uses canonical y/x bands; [`RectRegion`] retains its allocation-free
//! empty/single-rectangle API. There are no GDI handles, device contexts, or
//! syscall/last-error emulation. Rectangular translation uses checked arithmetic.

use std::{error::Error, fmt};

/// A Win32-style rectangle with signed 32-bit edges.
///
/// Edges may be reversed or equal. This raw value does not normalize them;
/// [`RectRegion`] and [`Region`] interpret them according to the operation.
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

/// A checked region operation failed.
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

/// A finite union of rectangles in Wine's canonical y/x-banded form.
///
/// Rectangles are nonempty and sorted by top, then left. Every rectangle in a
/// band has the same top and bottom; horizontal spans neither overlap nor touch.
/// Adjacent bands with identical horizontal spans are coalesced as whole bands,
/// never as individual rectangles. Equality therefore compares covered area.
/// The default is empty, and rectangle edges use the full `i32` range.
///
/// Construction from multiple rectangles and Boolean operations use a bounded
/// edge sweep: for `n` input rectangles, at most `2n - 1` y slabs each sort at
/// most `2n` x events. Worst-case time is `O(n² log(n + 1))`, with `O(n)` scratch
/// space plus the `O(n²)` worst-case result. No coordinate distances are iterated
/// or subtracted. Allocation follows ordinary `Vec` behavior, not a fallible GDI
/// allocation contract. Queries scan the stored rectangles without allocating.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Region {
    rects: Vec<Rect>,
}

impl Region {
    /// Constructs an empty or single-rectangle region, normalizing both axes.
    ///
    /// Zero width or height becomes empty, just as with [`RectRegion::new`].
    #[must_use]
    pub fn new(rect: Rect) -> Self {
        Self::from(RectRegion::new(rect))
    }

    /// Constructs the union of any finite sequence of raw rectangles.
    ///
    /// Like the untransformed `NtGdiExtCreateRegion` path, a rectangle is kept
    /// only if `left < right` and `top < bottom`; reversed or empty rectangles
    /// are discarded rather than reordered (unlike [`Self::new`]). Input order,
    /// duplicates, overlaps, and touching spans do not affect the canonical
    /// result. `RGNDATA` parsing and the transform path are not emulated.
    #[must_use]
    pub fn from_rects(rects: impl IntoIterator<Item = Rect>) -> Self {
        let positive_rects: Vec<Rect> = rects
            .into_iter()
            .filter(|rect| rect.left < rect.right && rect.top < rect.bottom)
            .collect();
        Self::sweep(&positive_rects, &[], Operation::Union)
    }

    /// Borrows the canonical, nonoverlapping rectangles in y/x-band order.
    ///
    /// Empty regions expose an empty slice, not a zero-area rectangle. Mutation
    /// is not exposed, so callers cannot invalidate the band invariants.
    #[must_use]
    pub fn rects(&self) -> &[Rect] {
        &self.rects
    }

    /// Returns whether the region covers no area, in constant time.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rects.is_empty()
    }

    /// Returns the smallest enclosing rectangle, or all-zero bounds if empty.
    ///
    /// Runs in `O(r)` time for `r` stored rectangles, without edge arithmetic.
    #[must_use]
    pub fn bounds(&self) -> Rect {
        let Some(first_rect) = self.rects.first() else {
            return Rect::default();
        };
        self.rects.iter().fold(*first_rect, |enclosing, current| {
            Rect::new(
                enclosing.left.min(current.left),
                enclosing.top.min(current.top),
                enclosing.right.max(current.right),
                enclosing.bottom.max(current.bottom),
            )
        })
    }

    /// Tests half-open point membership: left/top included, right/bottom excluded.
    ///
    /// Runs in `O(r)` time for `r` stored rectangles. Holes and gaps are excluded.
    #[must_use]
    pub fn contains_point(&self, x: i32, y: i32) -> bool {
        self.rects
            .iter()
            .any(|rect| rect.left <= x && x < rect.right && rect.top <= y && y < rect.bottom)
    }

    /// Tests rectangle membership as in `NtGdiRectInRegion`.
    ///
    /// Query edges are reordered first. As in Wine, the query must strictly
    /// overlap the bounds, and then either its top-left point lies in the region
    /// or some stored rectangle strictly overlaps it. Degenerate queries are not
    /// rejected up front. Empty regions never match.
    #[must_use]
    pub fn intersects_rect(&self, rect: Rect) -> bool {
        let query = rect.ordered();
        !self.is_empty()
            && self.bounds().overlaps(query)
            && (self.contains_point(query.left, query.top)
                || self.rects.iter().any(|stored| stored.overlaps(query)))
    }

    /// Moves the region as in `NtGdiOffsetRgn` for representable results.
    ///
    /// # Errors
    ///
    /// Returns [`RegionError::CoordinateOverflow`] if any edge would leave the
    /// `i32` range. The region is unchanged on failure. Wine's unchecked signed
    /// additions are deliberately not emulated.
    pub fn try_offset(&mut self, dx: i32, dy: i32) -> Result<(), RegionError> {
        let translated_rects = self
            .rects
            .iter()
            .map(|rect| {
                Ok(Rect::new(
                    rect.left
                        .checked_add(dx)
                        .ok_or(RegionError::CoordinateOverflow)?,
                    rect.top
                        .checked_add(dy)
                        .ok_or(RegionError::CoordinateOverflow)?,
                    rect.right
                        .checked_add(dx)
                        .ok_or(RegionError::CoordinateOverflow)?,
                    rect.bottom
                        .checked_add(dy)
                        .ok_or(RegionError::CoordinateOverflow)?,
                ))
            })
            .collect::<Result<Vec<Rect>, RegionError>>()?;
        self.rects = translated_rects;
        Ok(())
    }

    /// Returns the canonical union (`RGN_OR` geometry), without changing inputs.
    #[must_use]
    pub fn union(&self, other: &Self) -> Self {
        Self::sweep(&self.rects, &other.rects, Operation::Union)
    }

    /// Returns the canonical intersection (`RGN_AND` geometry), without mutation.
    #[must_use]
    pub fn intersection(&self, other: &Self) -> Self {
        Self::sweep(&self.rects, &other.rects, Operation::Intersection)
    }

    /// Returns the canonical area in `self` but not `other` (`RGN_DIFF` geometry).
    ///
    /// Neither operand is changed. Unlike the other operations, order matters.
    #[must_use]
    pub fn difference(&self, other: &Self) -> Self {
        Self::sweep(&self.rects, &other.rects, Operation::Difference)
    }

    /// Returns the canonical area in exactly one operand (`RGN_XOR` geometry).
    ///
    /// Neither operand is changed. Shared edges alone remove no area.
    #[must_use]
    pub fn xor(&self, other: &Self) -> Self {
        Self::sweep(&self.rects, &other.rects, Operation::Xor)
    }

    fn sweep(first: &[Rect], second: &[Rect], operation: Operation) -> Self {
        let mut y_edges: Vec<i32> = first
            .iter()
            .chain(second)
            .flat_map(|rect| [rect.top, rect.bottom])
            .collect();
        y_edges.sort_unstable();
        y_edges.dedup();

        let mut result = Self::default();
        let mut previous_band_start = 0;
        let mut events = Vec::new();
        let mut intervals: Vec<(i32, i32)> = Vec::new();
        for slab in y_edges.windows(2) {
            let top = slab[0];
            let bottom = slab[1];
            events.clear();
            for (source_rects, operand) in [(first, Operand::First), (second, Operand::Second)] {
                for rect in source_rects {
                    if rect.top <= top && bottom <= rect.bottom {
                        events.push((rect.left, operand, Edge::Enter));
                        events.push((rect.right, operand, Edge::Leave));
                    }
                }
            }
            events.sort_unstable_by_key(|event| event.0);
            intervals.clear();
            let mut previous_x = None;
            let mut first_depth = 0_usize;
            let mut second_depth = 0_usize;
            for &(x, operand, edge) in &events {
                if let Some(left) = previous_x
                    .filter(|&left| left < x && operation.includes(first_depth, second_depth))
                {
                    match intervals.last_mut() {
                        Some(previous_interval) if previous_interval.1 == left => {
                            previous_interval.1 = x;
                        }
                        _ => intervals.push((left, x)),
                    }
                }
                let depth = match operand {
                    Operand::First => &mut first_depth,
                    Operand::Second => &mut second_depth,
                };
                // Positive-width inputs ensure every leave has a prior enter.
                // Counts are bounded by the number of rectangles in memory.
                match edge {
                    Edge::Enter => *depth += 1,
                    Edge::Leave => *depth -= 1,
                }
                // Equal-x events emit no span, so their tie ordering is immaterial.
                previous_x = Some(x);
            }
            result.append_band(&intervals, top, bottom, &mut previous_band_start);
        }
        result
    }

    fn append_band(
        &mut self,
        intervals: &[(i32, i32)],
        top: i32,
        bottom: i32,
        previous_band_start: &mut usize,
    ) {
        if intervals.is_empty() {
            return;
        }
        let previous_band = &mut self.rects[*previous_band_start..];
        // Wine REGION_Coalesce compares every span, not individual rectangles.
        // The adjacency check also prevents coalescing across an empty slab.
        if previous_band.len() == intervals.len()
            && previous_band
                .iter()
                .zip(intervals)
                .all(|(rect, &(left, right))| {
                    rect.bottom == top && rect.left == left && rect.right == right
                })
        {
            for previous_rect in previous_band {
                previous_rect.bottom = bottom;
            }
        } else {
            *previous_band_start = self.rects.len();
            self.rects.extend(
                intervals
                    .iter()
                    .map(|&(left, right)| Rect::new(left, top, right, bottom)),
            );
        }
    }
}

impl From<Rect> for Region {
    /// Normalizes the raw rectangle using [`Region::new`].
    fn from(rect: Rect) -> Self {
        Self::new(rect)
    }
}

impl From<RectRegion> for Region {
    /// Preserves the empty/single-rectangle geometry of an allocation-free region.
    fn from(simple_region: RectRegion) -> Self {
        if simple_region.is_empty() {
            Self::default()
        } else {
            Self {
                rects: vec![simple_region.bounds()],
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Operand {
    First,
    Second,
}

#[derive(Clone, Copy)]
enum Edge {
    Enter,
    Leave,
}

#[derive(Clone, Copy)]
enum Operation {
    Union,
    Intersection,
    Difference,
    Xor,
}

impl Operation {
    fn includes(self, first_depth: usize, second_depth: usize) -> bool {
        let in_first = first_depth != 0;
        let in_second = second_depth != 0;
        match self {
            Self::Union => in_first || in_second,
            Self::Intersection => in_first && in_second,
            Self::Difference => in_first && !in_second,
            Self::Xor => in_first != in_second,
        }
    }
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
