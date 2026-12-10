//! Allocation-free image-list metadata from Wine 11.22's `dlls/comctl32/imagelist.c`.
//!
//! This models positive-size DIB lists only, not bitmap storage, rendering, flags,
//! overlays, handles, or GDI failures. Initial reservation is capped at `USHRT_MAX`,
//! as in `ImageListImpl_Initialize`. Resizing follows `ImageList_SetImageCount`,
//! including its extra reserved slot and shrinking behavior. Rectangles follow
//! `imagelist_point_from_index` and `ImageList_GetImageInfo`'s four-column layout.

use std::fmt;

const TILE_COUNT: i32 = 4;

/// A failure to create, resize, or query image-list metadata.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ImageListMetadataError {
    /// A positive-size DIB list requires both dimensions to be greater than zero.
    InvalidDimensions {
        /// Requested image width.
        width: i32,
        /// Requested image height.
        height: i32,
    },
    /// The image count plus Wine's reserved slot does not fit a signed `INT`.
    ImageCountTooLarge {
        /// Requested live image count.
        count: u32,
    },
    /// The index is negative or outside the live image count, regardless of capacity.
    InvalidImageIndex {
        /// Requested image index.
        index: i32,
        /// Current live image count.
        count: u32,
    },
    /// An image rectangle coordinate does not fit Wine's signed 32-bit `RECT`.
    CoordinateOverflow {
        /// Image whose rectangle could not be represented.
        index: i32,
    },
}

impl fmt::Display for ImageListMetadataError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDimensions { width, height } => {
                write!(
                    formatter,
                    "image dimensions must be positive, got {width}x{height}"
                )
            }
            Self::ImageCountTooLarge { count } => {
                write!(
                    formatter,
                    "image count {count} plus its reserved slot exceeds INT_MAX"
                )
            }
            Self::InvalidImageIndex { index, count } => {
                write!(
                    formatter,
                    "image index {index} is outside the live image count {count}"
                )
            }
            Self::CoordinateOverflow { index } => {
                write!(
                    formatter,
                    "rectangle for image {index} exceeds signed 32-bit coordinates"
                )
            }
        }
    }
}

impl std::error::Error for ImageListMetadataError {}

/// An image's half-open rectangle within Wine's four-column backing bitmap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageRect {
    /// Inclusive horizontal start.
    pub left: i32,
    /// Inclusive vertical start.
    pub top: i32,
    /// Exclusive horizontal end.
    pub right: i32,
    /// Exclusive vertical end.
    pub bottom: i32,
}

/// Logical image count, reservation, and geometry for a positive-size DIB image list.
///
/// This owns no image pixels or OS resources. A successful operation describes the
/// metadata transition only; it does not claim a corresponding bitmap can be allocated.
/// Grow increments are not needed: Wine's explicit `ImageList_SetImageCount` always
/// replaces capacity with `count + 1`, independently of the initial reservation or grow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageListMetadata {
    width: i32,
    height: i32,
    image_count: u32,
    capacity: u32,
}

impl ImageListMetadata {
    /// Creates an empty list, reserving `min(initial, 65535) + 1` image slots.
    ///
    /// This is the positive-size DIB subset of `ImageListImpl_Initialize`.
    /// Unlike Wine's signed initial-count parameter, `initial` cannot be negative.
    /// Zero-size DDB lists and bitmap allocation are not modeled.
    ///
    /// # Errors
    /// Returns [`ImageListMetadataError::InvalidDimensions`] if either dimension
    /// is zero or negative. No bitmap geometry or memory allocation is attempted.
    #[must_use = "creation can reject invalid image dimensions"]
    pub fn new(width: i32, height: i32, initial: u32) -> Result<Self, ImageListMetadataError> {
        if width <= 0 || height <= 0 {
            return Err(ImageListMetadataError::InvalidDimensions { width, height });
        }
        Ok(Self {
            width,
            height,
            image_count: 0,
            capacity: initial.min(u32::from(u16::MAX)) + 1,
        })
    }

    /// Returns the width and height of one image, not the backing bitmap.
    #[must_use]
    pub fn icon_size(&self) -> (i32, i32) {
        (self.width, self.height)
    }

    /// Returns the number of live images, excluding reserved storage.
    #[must_use]
    pub fn image_count(&self) -> u32 {
        self.image_count
    }

    /// Returns Wine's `cMaxImage` slot count, including its extra reserved slot.
    ///
    /// This is logical capacity, not an allocation size or a `Vec` capacity.
    #[must_use]
    pub fn capacity(&self) -> u32 {
        self.capacity
    }

    /// Sets the live count and replaces capacity with `count + 1`, even when shrinking.
    ///
    /// This follows the metadata update in `ImageList_SetImageCount`; existing
    /// reservation is not retained, even if the requested live count is unchanged.
    /// Bitmap copying, per-image flags, and allocation failures are outside this model.
    ///
    /// # Errors
    /// Returns [`ImageListMetadataError::ImageCountTooLarge`] for `count >= INT_MAX`.
    /// Wine stores capacity in a signed `INT`; this port rejects overflow rather
    /// than reproducing its wrapped or unrepresentable state. Errors leave the list unchanged.
    #[must_use = "a rejected count leaves the metadata unchanged"]
    pub fn set_image_count(&mut self, count: u32) -> Result<(), ImageListMetadataError> {
        if count >= i32::MAX.unsigned_abs() {
            return Err(ImageListMetadataError::ImageCountTooLarge { count });
        }
        self.capacity = count + 1;
        self.image_count = count;
        Ok(())
    }

    /// Returns the live image's rectangle in Wine's four-column tile layout.
    ///
    /// Reserved but non-live slots are not valid images. Coordinates use signed
    /// 32-bit integers like Wine's `RECT`; no bitmap storage is accessed.
    ///
    /// # Errors
    /// Returns [`ImageListMetadataError::InvalidImageIndex`] for a negative index
    /// or an index at or beyond the live count, and
    /// [`ImageListMetadataError::CoordinateOverflow`] when any coordinate overflows.
    #[must_use = "the index or its rectangle coordinates may be invalid"]
    pub fn image_rect(&self, index: i32) -> Result<ImageRect, ImageListMetadataError> {
        if index < 0 || index.unsigned_abs() >= self.image_count {
            return Err(ImageListMetadataError::InvalidImageIndex {
                index,
                count: self.image_count,
            });
        }
        let overflow = ImageListMetadataError::CoordinateOverflow { index };
        let left = (index % TILE_COUNT)
            .checked_mul(self.width)
            .ok_or(overflow)?;
        let top = (index / TILE_COUNT)
            .checked_mul(self.height)
            .ok_or(overflow)?;
        let right = left.checked_add(self.width).ok_or(overflow)?;
        let bottom = top.checked_add(self.height).ok_or(overflow)?;
        Ok(ImageRect {
            left,
            top,
            right,
            bottom,
        })
    }
}
