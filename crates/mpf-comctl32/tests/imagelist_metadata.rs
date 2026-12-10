//! Public-API cases derived from Wine 11.22's `tests/imagelist.c` and
//! `imagelist.c`; the crate README identifies source- versus test-backed cases.

use mpf_comctl32::{ImageListMetadata, ImageListMetadataError, ImageRect};

#[test]
fn creation_reserves_slots_without_creating_live_images() {
    let metadata = ImageListMetadata::new(16, 24, 4).expect("positive DIB dimensions are valid");

    assert_eq!(
        metadata.icon_size(),
        (16, 24),
        "image dimensions are preserved"
    );
    assert_eq!(
        metadata.image_count(),
        0,
        "initial reservation creates no live images"
    );
    assert_eq!(
        metadata.capacity(),
        5,
        "Wine reserves initial plus one slots"
    );
}

#[test]
fn initial_reservation_is_capped_at_ushort_max() {
    for (initial, capacity) in [
        (0, 1),
        (65_534, 65_535),
        (65_535, 65_536),
        (65_536, 65_536),
        (0xc0c0c0, 65_536),
        (u32::MAX, 65_536),
    ] {
        let metadata = ImageListMetadata::new(32, 32, initial)
            .expect("large initial reservation is truncated rather than rejected");
        assert_eq!(
            metadata.capacity(),
            capacity,
            "initial reservation {initial} must be capped before adding the spare slot"
        );
        assert_eq!(
            metadata.image_count(),
            0,
            "a capped reservation is still empty"
        );
    }
}

#[test]
fn dib_creation_rejects_each_zero_or_negative_dimension() {
    for (width, height) in [
        (0, 0),
        (0, 16),
        (16, 0),
        (16, -1),
        (-1, 16),
        (-1, -1),
        (i32::MIN, 16),
        (16, i32::MIN),
    ] {
        let failure = ImageListMetadata::new(width, height, 0)
            .expect_err("DIB dimensions must both be positive");
        assert_eq!(
            failure,
            ImageListMetadataError::InvalidDimensions { width, height },
            "invalid dimensions must be reported without wrapping"
        );
    }
}

#[test]
fn count_grows_shrinks_and_clears_like_wine_test_imagecount() {
    let mut metadata =
        ImageListMetadata::new(84, 84, 0).expect("Wine's imagecount fixture is valid");

    for count in [3, 1, 0] {
        metadata
            .set_image_count(count)
            .expect("small explicit count changes succeed");
        assert_eq!(
            metadata.image_count(),
            count,
            "explicit resizing must update the live count"
        );
        assert_eq!(
            metadata.capacity(),
            count + 1,
            "each resize must replace, not retain, the reservation"
        );
        assert_eq!(
            metadata.icon_size(),
            (84, 84),
            "resizing the count must preserve image dimensions"
        );
    }
}

#[test]
fn explicit_count_replaces_capacity_like_wine_storage_tests() {
    let mut metadata = ImageListMetadata::new(48, 48, 2).expect("storage fixture is valid");

    for (count, capacity) in [(22, 23), (0, 1), (42, 43)] {
        metadata
            .set_image_count(count)
            .expect("Wine's storage count transitions are supported");
        assert_eq!(
            metadata.capacity(),
            capacity,
            "SetImageCount uses exactly count plus one, not a grow increment"
        );
    }
}

#[test]
fn setting_the_same_live_count_still_replaces_initial_reservation() {
    let mut metadata = ImageListMetadata::new(16, 16, 100).expect("initial reservation is valid");

    metadata
        .set_image_count(0)
        .expect("setting an empty list's count to zero succeeds");

    assert_eq!(metadata.image_count(), 0, "the list must remain empty");
    assert_eq!(
        metadata.capacity(),
        1,
        "an unchanged live count must still discard excess reservation"
    );
}

#[test]
fn largest_supported_count_needs_no_bitmap_allocation() {
    let mut metadata = ImageListMetadata::new(1, 1, 0).expect("unit image size is valid");

    metadata
        .set_image_count(2_147_483_646)
        .expect("INT_MAX minus one leaves room for the reserved slot");

    assert_eq!(
        metadata.image_count(),
        2_147_483_646,
        "large live counts must remain exact"
    );
    assert_eq!(
        metadata.capacity(),
        2_147_483_647,
        "capacity may reach INT_MAX without wrapping"
    );
    assert_eq!(
        metadata
            .image_rect(2_147_483_645)
            .expect("the last unit image rectangle fits signed coordinates"),
        ImageRect {
            left: 1,
            top: 536_870_911,
            right: 2,
            bottom: 536_870_912
        },
        "large indices must use the same four-column layout without allocating pixels"
    );
}

#[test]
fn unrepresentable_counts_leave_all_metadata_unchanged() {
    let mut metadata = ImageListMetadata::new(16, 24, 9).expect("fixture dimensions are valid");
    metadata.set_image_count(5).expect("fixture count is valid");
    let before = metadata.clone();

    for count in [2_147_483_647, 2_147_483_648, u32::MAX] {
        assert_eq!(
            metadata.set_image_count(count),
            Err(ImageListMetadataError::ImageCountTooLarge { count }),
            "a count whose spare slot cannot fit INT must fail"
        );
        assert_eq!(
            metadata, before,
            "a rejected resize must preserve size, count, and capacity"
        );
    }
}

#[test]
fn image_rectangles_wrap_after_each_four_columns() {
    let mut metadata = ImageListMetadata::new(16, 24, 0).expect("rectangular image size is valid");
    metadata
        .set_image_count(9)
        .expect("three partial rows are supported");
    let expected = [
        (0, 0, 16, 24),
        (16, 0, 32, 24),
        (32, 0, 48, 24),
        (48, 0, 64, 24),
        (0, 24, 16, 48),
        (16, 24, 32, 48),
        (32, 24, 48, 48),
        (48, 24, 64, 48),
        (0, 48, 16, 72),
    ];

    for (position, (left, top, right, bottom)) in expected.into_iter().enumerate() {
        let index = i32::try_from(position).expect("fixture index fits INT");
        assert_eq!(
            metadata
                .image_rect(index)
                .expect("a live image has a representable rectangle"),
            ImageRect {
                left,
                top,
                right,
                bottom
            },
            "image {index} must use index modulo four for x and index divided by four for y"
        );
    }
}

#[test]
fn reserved_slots_are_not_live_images() {
    let metadata = ImageListMetadata::new(16, 16, 100).expect("reserved empty list is valid");

    assert_eq!(
        metadata.image_rect(0),
        Err(ImageListMetadataError::InvalidImageIndex { index: 0, count: 0 }),
        "an empty list must reject image zero even when storage was reserved"
    );
}

#[test]
fn rectangle_lookup_rejects_negative_and_out_of_range_indices() {
    let mut metadata = ImageListMetadata::new(16, 16, 0).expect("fixture dimensions are valid");
    metadata.set_image_count(3).expect("fixture count is valid");

    for index in [i32::MIN, -1, 3, 4, i32::MAX] {
        assert_eq!(
            metadata.image_rect(index),
            Err(ImageListMetadataError::InvalidImageIndex { index, count: 3 }),
            "only nonnegative indices strictly below the live count are valid"
        );
    }
}

#[test]
fn shrinking_invalidates_previously_live_rectangles() {
    let mut metadata = ImageListMetadata::new(10, 20, 0).expect("fixture dimensions are valid");
    metadata.set_image_count(6).expect("fixture count is valid");
    assert_eq!(
        metadata
            .image_rect(5)
            .expect("image five is initially live"),
        ImageRect {
            left: 10,
            top: 20,
            right: 20,
            bottom: 40
        },
        "a live image must be queryable before shrinking"
    );

    metadata.set_image_count(1).expect("shrinking succeeds");

    assert_eq!(
        metadata.image_rect(5),
        Err(ImageListMetadataError::InvalidImageIndex { index: 5, count: 1 }),
        "queries must use the new live count, not a stale reservation"
    );
}

#[test]
fn left_coordinate_multiplication_overflow_is_reported() {
    let mut metadata = ImageListMetadata::new(i32::MAX, 1, 0)
        .expect("metadata does not allocate a backing bitmap");
    metadata
        .set_image_count(4)
        .expect("small live count is valid");

    assert_eq!(
        metadata.image_rect(3),
        Err(ImageListMetadataError::CoordinateOverflow { index: 3 }),
        "column times width must not wrap"
    );
}

#[test]
fn top_coordinate_multiplication_overflow_is_reported() {
    let mut metadata = ImageListMetadata::new(1, i32::MAX, 0)
        .expect("metadata does not allocate a backing bitmap");
    metadata
        .set_image_count(9)
        .expect("small live count is valid");

    assert_eq!(
        metadata.image_rect(8),
        Err(ImageListMetadataError::CoordinateOverflow { index: 8 }),
        "row times height must not wrap"
    );
}

#[test]
fn right_coordinate_addition_overflow_is_reported() {
    let mut metadata = ImageListMetadata::new(i32::MAX, 1, 0)
        .expect("metadata does not allocate a backing bitmap");
    metadata
        .set_image_count(2)
        .expect("small live count is valid");

    assert_eq!(
        metadata.image_rect(1),
        Err(ImageListMetadataError::CoordinateOverflow { index: 1 }),
        "left plus width must not wrap"
    );
}

#[test]
fn bottom_coordinate_addition_overflow_is_reported() {
    let mut metadata = ImageListMetadata::new(1, i32::MAX, 0)
        .expect("metadata does not allocate a backing bitmap");
    metadata
        .set_image_count(5)
        .expect("small live count is valid");

    assert_eq!(
        metadata.image_rect(4),
        Err(ImageListMetadataError::CoordinateOverflow { index: 4 }),
        "top plus height must not wrap"
    );
}

#[test]
fn coordinates_at_int_max_remain_valid() {
    let mut metadata = ImageListMetadata::new(i32::MAX, i32::MAX, 0)
        .expect("positive metadata dimensions are valid");
    metadata
        .set_image_count(1)
        .expect("a single live image is valid");

    assert_eq!(
        metadata
            .image_rect(0)
            .expect("coordinates equal to INT_MAX do not overflow"),
        ImageRect {
            left: 0,
            top: 0,
            right: i32::MAX,
            bottom: i32::MAX
        },
        "the signed coordinate limit is inclusive"
    );
}

#[test]
fn metadata_errors_preserve_context_in_their_display_messages() {
    let cases = [
        (
            ImageListMetadataError::InvalidDimensions {
                width: 0,
                height: 16,
            },
            "image dimensions must be positive, got 0x16",
        ),
        (
            ImageListMetadataError::ImageCountTooLarge { count: u32::MAX },
            "image count 4294967295 plus its reserved slot exceeds INT_MAX",
        ),
        (
            ImageListMetadataError::InvalidImageIndex {
                index: -1,
                count: 3,
            },
            "image index -1 is outside the live image count 3",
        ),
        (
            ImageListMetadataError::CoordinateOverflow { index: 4 },
            "rectangle for image 4 exceeds signed 32-bit coordinates",
        ),
    ];

    for (error, message) in cases {
        assert_eq!(
            error.to_string(),
            message,
            "typed errors must explain the rejected operation"
        );
        assert!(
            std::error::Error::source(&error).is_none(),
            "validation errors have no lower-level cause to discard"
        );
    }
}
