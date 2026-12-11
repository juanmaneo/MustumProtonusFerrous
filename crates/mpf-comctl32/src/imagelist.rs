//! Allocation-free image-list metadata from Wine 11.22's `dlls/comctl32/imagelist.c`.
//!
//! This models positive-size DIB lists only, not bitmap storage, rendering, flags,
//! handles, or GDI failures. Overlay slot-to-image-index metadata is included, but
//! overlay composition is not. Initial reservation and grow normalization follow
//! `ImageListImpl_Initialize`. Explicit resizing, automatic append growth, and removal
//! follow `ImageList_SetImageCount`, `IMAGELIST_InternalExpandBitmaps`, and
//! `ImageList_Remove`. Rectangles follow `imagelist_point_from_index` and
//! `ImageList_GetImageInfo`'s four-column layout. Overlay mappings follow
//! `ImageList_SetOverlayImage` and `ImageListImpl_GetOverlayImage`.

use std::fmt;

const TILE_COUNT: i32 = 4;
const MAX_OVERLAY_INDEX: i32 = 15;
const OVERLAY_SLOT_COUNT: usize = 15;

/// A failure to create, change, or query image-list metadata.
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
    /// Grow rounding would overflow Wine's signed `INT` before its `WORD` conversion.
    GrowIncrementTooLarge {
        /// Requested grow increment before normalization.
        grow: i32,
    },
    /// Automatic growth would exceed Wine's signed `INT` capacity field.
    CapacityTooLarge {
        /// Capacity required by Wine's growth formula.
        capacity: u64,
    },
    /// The index is invalid for the operation, regardless of reserved capacity.
    ///
    /// Rectangle queries reject all negative indices; removal accepts `-1` to clear.
    InvalidImageIndex {
        /// Requested image index.
        index: i32,
        /// Current live image count.
        count: u32,
    },
    /// The one-based overlay slot is outside Wine's supported range of one through fifteen.
    InvalidOverlayIndex {
        /// Requested overlay slot.
        index: i32,
    },
    /// No overlay slot is assigned to the requested image index.
    OverlayImageNotFound {
        /// Requested image index.
        image_index: i32,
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
            Self::GrowIncrementTooLarge { grow } => {
                write!(
                    formatter,
                    "grow increment {grow} plus rounding exceeds INT_MAX"
                )
            }
            Self::CapacityTooLarge { capacity } => {
                write!(
                    formatter,
                    "automatic growth capacity {capacity} exceeds INT_MAX"
                )
            }
            Self::InvalidImageIndex { index, count } => {
                write!(
                    formatter,
                    "image index {index} is outside the live image count {count}"
                )
            }
            Self::InvalidOverlayIndex { index } => {
                write!(
                    formatter,
                    "overlay index {index} is outside the supported range 1 through 15"
                )
            }
            Self::OverlayImageNotFound { image_index } => {
                write!(
                    formatter,
                    "image index {image_index} has no assigned overlay index"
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

fn validate_dimensions(width: i32, height: i32) -> Result<(), ImageListMetadataError> {
    if width <= 0 || height <= 0 {
        return Err(ImageListMetadataError::InvalidDimensions { width, height });
    }
    Ok(())
}

/// Logical image count, reservation, and geometry for a positive-size DIB image list.
///
/// This owns no image pixels or OS resources. A successful operation describes the
/// metadata transition only; it does not claim a corresponding bitmap can be allocated.
/// Append growth uses Wine's normalized grow increment. Explicit count resizing
/// replaces capacity with `count + 1`, independently of that increment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageListMetadata {
    width: i32,
    height: i32,
    image_count: u32,
    capacity: u32,
    initial_capacity: u32,
    grow_increment: u32,
    overlay_images: [i32; OVERLAY_SLOT_COUNT],
}

impl ImageListMetadata {
    /// Creates an empty list with `min(initial, 65535) + 1` slots and grow increment four.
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
        Self::with_growth(width, height, initial, 4)
    }

    /// Creates an empty list with a configurable Wine grow increment.
    ///
    /// Like [`Self::new`], this reserves `min(initial, 65535) + 1` slots. Wine
    /// normalizes `grow` by taking at least one, rounding up to a multiple of four,
    /// retaining the low `WORD`, then limiting to 256. The order matters: for
    /// example, 65533 rounds to 65536, whose low word is zero, not 256.
    /// No backing bitmap is allocated or checked.
    ///
    /// # Errors
    /// Returns [`ImageListMetadataError::InvalidDimensions`] for nonpositive sizes,
    /// or [`ImageListMetadataError::GrowIncrementTooLarge`] if adding three for
    /// rounding would overflow Wine's signed `INT`. C signed overflow is not modeled.
    #[must_use = "creation can reject invalid dimensions or grow rounding"]
    pub fn with_growth(
        width: i32,
        height: i32,
        initial: u32,
        grow: i32,
    ) -> Result<Self, ImageListMetadataError> {
        validate_dimensions(width, height)?;
        let rounded_grow = grow
            .max(1)
            .checked_add(3)
            .ok_or(ImageListMetadataError::GrowIncrementTooLarge { grow })?;
        let grow_increment = (rounded_grow.unsigned_abs() & !3 & u32::from(u16::MAX)).min(256);
        let capacity = initial.min(u32::from(u16::MAX)) + 1;
        Ok(Self {
            width,
            height,
            image_count: 0,
            capacity,
            initial_capacity: capacity,
            grow_increment,
            overlay_images: [-1; OVERLAY_SLOT_COUNT],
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

    /// Returns Wine's `cMaxImage` slot count, including any reserved slots.
    ///
    /// This is logical capacity, not an allocation size or a `Vec` capacity.
    /// It need not equal `image_count + 1`: append growth retains spare slots,
    /// and clearing a nonempty list resets capacity to the grow increment.
    #[must_use]
    pub fn capacity(&self) -> u32 {
        self.capacity
    }

    /// Returns Wine's normalized `cGrow`, preserved across all count changes.
    #[must_use]
    pub fn grow_increment(&self) -> u32 {
        self.grow_increment
    }

    /// Replaces the image size, removes every live image, and restores the reservation
    /// made at construction.
    ///
    /// This follows `ImageList_SetIconSize`, which sets `cMaxImage = cInitial + 1` and
    /// `cCurImage = 0`; the grow increment is kept. Wine's function does not check
    /// the size, but this positive-size DIB model rejects nonpositive dimensions so
    /// the geometry stays valid. No bitmap is reallocated or checked.
    ///
    /// # Errors
    /// Returns [`ImageListMetadataError::InvalidDimensions`] if either dimension is
    /// zero or negative. Errors leave the list unchanged.
    #[must_use = "a rejected size leaves the metadata unchanged"]
    pub fn set_icon_size(&mut self, width: i32, height: i32) -> Result<(), ImageListMetadataError> {
        validate_dimensions(width, height)?;
        self.width = width;
        self.height = height;
        self.image_count = 0;
        self.capacity = self.initial_capacity;
        self.overlay_images = [-1; OVERLAY_SLOT_COUNT];
        Ok(())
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

    /// Appends `count` logical images, returning the previous live count.
    ///
    /// The caller supplies the whole-image count that `ImageList_Add` obtains from
    /// bitmap width divided by image width; this method validates no bitmap or icon.
    /// `add_images(1)` also models the count/capacity transition of a successful
    /// `ImageList_ReplaceIcon` append (`index == -1`), not icon-copy success.
    ///
    /// When `image_count + count >= capacity`, capacity becomes
    /// `capacity + max(count, grow_increment) + 1`. Equality triggers growth.
    /// A zero count returns the current count without creating a live image, but
    /// still grows a zero-capacity list, as Wine's expansion helper does.
    ///
    /// # Errors
    /// Returns [`ImageListMetadataError::CapacityTooLarge`] if the new capacity
    /// exceeds Wine's signed `INT`. Errors preserve all metadata. Success makes
    /// no claim about resource allocation, copying, pixels, or per-image flags.
    #[must_use = "append may reject unrepresentable growth and returns the first index"]
    pub fn add_images(&mut self, count: u32) -> Result<u32, ImageListMetadataError> {
        let requested_count = u64::from(self.image_count) + u64::from(count);
        let requested_capacity = if requested_count >= u64::from(self.capacity) {
            u64::from(self.capacity) + u64::from(count.max(self.grow_increment)) + 1
        } else {
            u64::from(self.capacity)
        };
        let signed_capacity = i32::try_from(requested_capacity).map_err(|_conversion_error| {
            ImageListMetadataError::CapacityTooLarge {
                capacity: requested_capacity,
            }
        })?;
        let first_index = self.image_count;
        self.capacity = signed_capacity.unsigned_abs();
        // The validated capacity strictly exceeds the requested count, so this fits.
        self.image_count += count;
        Ok(first_index)
    }

    /// Removes one live image, or all live images when `index == -1`.
    ///
    /// Single removal compacts later images to the preceding indices and preserves
    /// capacity, even when removing the last image. Rectangles remain index-based;
    /// no pixels or image identities are stored. `-1` delegates to [`Self::clear`].
    ///
    /// # Errors
    /// Returns [`ImageListMetadataError::InvalidImageIndex`] for `index < -1` or
    /// `index >= image_count`, including reserved but non-live slots. An error
    /// preserves all metadata; bitmap reallocation failures are not modeled.
    #[must_use = "removal can reject an index without changing metadata"]
    pub fn remove(&mut self, index: i32) -> Result<(), ImageListMetadataError> {
        if index == -1 {
            self.clear();
            return Ok(());
        }
        if index < 0 || index.unsigned_abs() >= self.image_count {
            return Err(ImageListMetadataError::InvalidImageIndex {
                index,
                count: self.image_count,
            });
        }
        self.image_count -= 1;
        Ok(())
    }

    /// Clears a nonempty list and resets capacity to the normalized grow increment.
    ///
    /// This is the metadata transition of `ImageList_Remove(-1)`, not
    /// `set_image_count(0)`. An already-empty list is left entirely unchanged,
    /// including its reservation. The reset may shrink or increase capacity and
    /// can yield zero when grow normalization wrapped to zero. No resource
    /// operation is attempted or reported as successful.
    pub fn clear(&mut self) {
        if self.image_count != 0 {
            self.image_count = 0;
            self.capacity = self.grow_increment;
            self.overlay_images = [-1; OVERLAY_SLOT_COUNT];
        }
    }

    /// Assigns an image index to one of Wine's one-based overlay slots.
    ///
    /// Slots range from 1 through 15. `image_index == -1` clears the selected
    /// slot; otherwise Wine accepts indices from zero through `image_count`
    /// inclusive. That upper boundary is not necessarily a live image. This
    /// stores only the index mapping and does not draw or composite bitmaps.
    ///
    /// # Errors
    /// Returns [`ImageListMetadataError::InvalidOverlayIndex`] for a slot outside
    /// 1 through 15, or [`ImageListMetadataError::InvalidImageIndex`] for an image
    /// index below -1 or above the live count. Rejected assignments leave the
    /// metadata unchanged.
    #[must_use = "overlay slot and target validation can fail"]
    pub fn set_overlay_image(
        &mut self,
        image_index: i32,
        overlay_index: i32,
    ) -> Result<(), ImageListMetadataError> {
        if !(1..=MAX_OVERLAY_INDEX).contains(&overlay_index) {
            return Err(ImageListMetadataError::InvalidOverlayIndex {
                index: overlay_index,
            });
        }
        if image_index < -1 || (image_index >= 0 && image_index.unsigned_abs() > self.image_count) {
            return Err(ImageListMetadataError::InvalidImageIndex {
                index: image_index,
                count: self.image_count,
            });
        }

        let selected_slot = self
            .overlay_images
            .iter_mut()
            .zip(1..=MAX_OVERLAY_INDEX)
            .find_map(|(stored_image, current_slot)| {
                if current_slot == overlay_index {
                    Some(stored_image)
                } else {
                    None
                }
            })
            .ok_or(ImageListMetadataError::InvalidOverlayIndex {
                index: overlay_index,
            })?;
        *selected_slot = image_index;
        Ok(())
    }

    /// Returns the first overlay slot assigned to an image index.
    ///
    /// This models IImageList2's `GetOverlayImage` query, whose input is the
    /// image index and whose output is the one-based overlay slot. Wine accepts
    /// indices from zero through `image_count` inclusive here as well. If an
    /// image is assigned to multiple slots, the lowest slot is returned.
    ///
    /// # Errors
    /// Returns [`ImageListMetadataError::InvalidImageIndex`] for a negative index
    /// or an index above the live count, and
    /// [`ImageListMetadataError::OverlayImageNotFound`] if no slot maps to it.
    #[must_use = "the image index may be invalid or have no overlay slot"]
    pub fn overlay_index(&self, image_index: i32) -> Result<usize, ImageListMetadataError> {
        if image_index < 0 || image_index.unsigned_abs() > self.image_count {
            return Err(ImageListMetadataError::InvalidImageIndex {
                index: image_index,
                count: self.image_count,
            });
        }

        self.overlay_images
            .iter()
            .position(|mapped_image| *mapped_image == image_index)
            .map(|slot| slot + 1)
            .ok_or(ImageListMetadataError::OverlayImageNotFound { image_index })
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
