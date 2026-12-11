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
fn wine_storage_bulk_add_sequence() {
    let mut metadata =
        ImageListMetadata::with_growth(48, 48, 4, 4).expect("Wine storage fixture should be valid");
    for (first, live, capacity) in [(0, 9, 15), (9, 18, 25)] {
        assert_eq!(
            metadata.add_images(9),
            Ok(first),
            "bulk add should return the first index"
        );
        assert_eq!(
            metadata.image_count(),
            live,
            "bulk add should update the live count"
        );
        assert_eq!(
            metadata.capacity(),
            capacity,
            "bulk add should match Wine storage capacity"
        );
    }
}

#[test]
fn wine_storage_icon_growth_and_clear_sequence() {
    let mut metadata = ImageListMetadata::with_growth(48, 48, 2, 99)
        .expect("Wine icon storage fixture should be valid");
    for (first, capacity) in [(0, 3), (1, 3), (2, 104)] {
        assert_eq!(
            metadata.add_images(1),
            Ok(first),
            "icon append should return its index"
        );
        assert_eq!(
            metadata.capacity(),
            capacity,
            "icon append should match Wine storage capacity"
        );
    }
    metadata
        .remove(-1)
        .expect("removing all images should succeed");
    assert_eq!(
        metadata.image_count(),
        0,
        "remove all should empty the list"
    );
    assert_eq!(
        metadata.capacity(),
        100,
        "remove all should reset capacity to normalized grow"
    );
}

#[test]
fn grow_increment_is_normalized_like_imagelist_initialize() {
    for (grow, normalized) in [
        (-5, 4),
        (0, 4),
        (1, 4),
        (4, 4),
        (5, 8),
        (256, 256),
        (257, 256),
        (65_533, 0),
        (2_147_483_644, 256),
    ] {
        let metadata = ImageListMetadata::with_growth(16, 16, 0, grow)
            .expect("grow normalization accepts every representable grow value");
        assert_eq!(
            metadata.grow_increment(),
            normalized,
            "grow {grow} must normalize to {normalized} as in ImageListImpl_Initialize"
        );
    }
}

#[test]
fn grow_rounding_overflow_is_rejected_without_wrapping() {
    assert_eq!(
        ImageListMetadata::with_growth(16, 16, 0, i32::MAX),
        Err(ImageListMetadataError::GrowIncrementTooLarge { grow: i32::MAX }),
        "rounding i32::MAX up by three must not wrap"
    );
}

#[test]
fn grow_increment_survives_explicit_count_changes() {
    let mut metadata =
        ImageListMetadata::with_growth(16, 16, 0, 8).expect("grow eight is a valid fixture");
    metadata
        .set_image_count(5)
        .expect("explicit count change succeeds");

    assert_eq!(
        metadata.grow_increment(),
        8,
        "explicit resizing must not change the normalized grow increment"
    );
}

#[test]
fn growth_reserves_one_extra_slot_after_each_grow_increment() {
    let mut metadata = ImageListMetadata::new(16, 16, 0).expect("fixture dimensions are valid");

    assert_eq!(
        metadata.add_images(1),
        Ok(0),
        "the first append returns the previous live count"
    );
    assert_eq!(
        metadata.capacity(),
        6,
        "growing a one-slot reservation adds max(1, grow) + 1 slots"
    );

    for first_index in 1..5 {
        assert_eq!(
            metadata.add_images(1),
            Ok(first_index),
            "appends fill the existing reservation in order"
        );
        assert_eq!(
            metadata.capacity(),
            6,
            "an append below capacity must not grow the reservation"
        );
    }

    assert_eq!(
        metadata.add_images(1),
        Ok(5),
        "the append that reaches capacity returns the next index"
    );
    assert_eq!(metadata.image_count(), 6, "all six appends are live");
    assert_eq!(
        metadata.capacity(),
        11,
        "reaching capacity triggers another max(1, grow) + 1 growth"
    );
}

#[test]
fn bulk_append_grows_by_the_larger_of_count_and_grow_increment() {
    let mut metadata =
        ImageListMetadata::with_growth(16, 16, 0, 4).expect("grow four is a valid fixture");

    assert_eq!(metadata.add_images(10), Ok(0), "bulk append starts at zero");
    assert_eq!(
        metadata.capacity(),
        12,
        "a count above the grow increment grows by count + 1"
    );

    assert_eq!(
        metadata.add_images(2),
        Ok(10),
        "next append starts after ten"
    );
    assert_eq!(
        metadata.capacity(),
        17,
        "a count below the grow increment grows by grow + 1 from the old capacity"
    );
}

#[test]
fn zero_capacity_growth_comes_from_wrapped_grow_normalization() {
    let mut metadata = ImageListMetadata::with_growth(16, 16, 0, 65_533)
        .expect("wrapping grow normalization is a valid fixture");
    assert_eq!(metadata.grow_increment(), 0, "65533 normalizes to zero");

    assert_eq!(metadata.add_images(1), Ok(0), "one image is appended");
    assert_eq!(
        metadata.capacity(),
        3,
        "growth from one slot adds max(1, 0) + 1 slots"
    );

    metadata.clear();
    assert_eq!(
        metadata.capacity(),
        0,
        "clearing resets capacity to the zero grow increment"
    );
    assert_eq!(
        metadata.add_images(0),
        Ok(0),
        "a zero append on a zero-capacity list still grows"
    );
    assert_eq!(metadata.capacity(), 1, "zero growth adds one spare slot");
    assert_eq!(metadata.image_count(), 0, "a zero append creates no images");
}

#[test]
fn automatic_growth_past_int_max_leaves_metadata_unchanged() {
    let mut metadata = ImageListMetadata::new(1, 1, 0).expect("unit image size is valid");
    metadata
        .set_image_count(2_147_483_646)
        .expect("INT_MAX minus one is a valid explicit count");
    let before = metadata.clone();

    assert_eq!(
        metadata.add_images(1),
        Err(ImageListMetadataError::CapacityTooLarge {
            capacity: 2_147_483_652
        }),
        "growth whose capacity exceeds INT_MAX must be rejected"
    );
    assert_eq!(
        metadata, before,
        "a rejected append must preserve count and capacity"
    );
}

#[test]
fn single_removal_compacts_images_and_preserves_capacity() {
    let mut metadata = ImageListMetadata::new(10, 20, 0).expect("fixture dimensions are valid");
    metadata.set_image_count(3).expect("fixture count is valid");

    metadata.remove(1).expect("index one is live");
    assert_eq!(metadata.image_count(), 2, "removal drops one live image");
    assert_eq!(metadata.capacity(), 4, "removal keeps the reserved slots");

    metadata.remove(1).expect("index one is still live");
    metadata.remove(0).expect("index zero is live");
    assert_eq!(metadata.image_count(), 0, "all single removals succeed");
    assert_eq!(
        metadata.capacity(),
        4,
        "removing the last live image keeps capacity, unlike set_image_count(0)"
    );
}

#[test]
fn removal_rejects_indices_outside_live_images_without_changes() {
    let mut metadata = ImageListMetadata::new(16, 16, 9).expect("fixture dimensions are valid");
    metadata.set_image_count(2).expect("fixture count is valid");
    let before = metadata.clone();

    for index in [i32::MIN, -2, 2, i32::MAX] {
        assert_eq!(
            metadata.remove(index),
            Err(ImageListMetadataError::InvalidImageIndex { index, count: 2 }),
            "only -1 or a live index may be removed"
        );
        assert_eq!(
            metadata, before,
            "a rejected removal must preserve metadata"
        );
    }
}

#[test]
fn removing_all_images_resets_capacity_to_grow_increment() {
    let mut metadata =
        ImageListMetadata::with_growth(16, 16, 100, 8).expect("grow eight is a valid fixture");
    metadata
        .set_image_count(20)
        .expect("fixture count is valid");

    metadata.remove(-1).expect("-1 clears a nonempty list");
    assert_eq!(metadata.image_count(), 0, "all live images are removed");
    assert_eq!(
        metadata.capacity(),
        8,
        "clearing resets capacity to the grow increment, not count + 1"
    );
}

#[test]
fn clearing_an_empty_list_keeps_its_reservation() {
    let mut metadata = ImageListMetadata::new(16, 16, 100).expect("reserved empty list is valid");

    metadata.clear();

    assert_eq!(
        metadata.capacity(),
        101,
        "clearing an already-empty list must leave its reservation unchanged"
    );
}

#[test]
fn overlay_slots_are_one_based_and_queries_return_the_first_matching_slot() {
    let mut metadata = ImageListMetadata::new(16, 16, 0).expect("fixture dimensions are valid");
    metadata.set_image_count(3).expect("fixture count is valid");

    assert_eq!(
        metadata.overlay_index(1),
        Err(ImageListMetadataError::OverlayImageNotFound { image_index: 1 }),
        "an unassigned image has no overlay slot"
    );
    metadata
        .set_overlay_image(1, 12)
        .expect("overlay slot twelve is valid");
    metadata
        .set_overlay_image(1, 3)
        .expect("overlay slot three is valid");
    metadata
        .set_overlay_image(0, 15)
        .expect("overlay slot fifteen is valid");

    assert_eq!(
        metadata.overlay_index(1),
        Ok(3),
        "the query returns the first one-based slot assigned to the image"
    );
    assert_eq!(
        metadata.overlay_index(0),
        Ok(15),
        "the last supported overlay slot is queryable"
    );
}

#[test]
fn overlay_operations_follow_wines_inclusive_count_and_clear_values() {
    let mut metadata = ImageListMetadata::new(16, 16, 0).expect("fixture dimensions are valid");
    metadata.set_image_count(2).expect("fixture count is valid");

    metadata
        .set_overlay_image(2, 15)
        .expect("Wine accepts an image index equal to the live count");
    assert_eq!(metadata.overlay_index(2), Ok(15));
    assert_eq!(
        metadata.image_rect(2),
        Err(ImageListMetadataError::InvalidImageIndex { index: 2, count: 2 }),
        "an overlay target at the inclusive boundary is not a live image"
    );

    metadata
        .set_overlay_image(-1, 15)
        .expect("minus one clears an overlay slot");
    assert_eq!(
        metadata.overlay_index(2),
        Err(ImageListMetadataError::OverlayImageNotFound { image_index: 2 }),
        "clearing the slot removes its image mapping"
    );
    assert_eq!(
        metadata.overlay_index(-1),
        Err(ImageListMetadataError::InvalidImageIndex {
            index: -1,
            count: 2
        }),
        "the query itself does not accept negative image indices"
    );
}

#[test]
fn invalid_overlay_slots_and_targets_leave_metadata_unchanged() {
    let mut metadata = ImageListMetadata::new(16, 16, 0).expect("fixture dimensions are valid");
    metadata.set_image_count(2).expect("fixture count is valid");
    metadata
        .set_overlay_image(1, 4)
        .expect("fixture overlay is valid");
    let before = metadata.clone();

    for overlay_index in [i32::MIN, -1, 0, 16, i32::MAX] {
        assert_eq!(
            metadata.set_overlay_image(1, overlay_index),
            Err(ImageListMetadataError::InvalidOverlayIndex {
                index: overlay_index
            }),
            "overlay index {overlay_index} is outside one through fifteen"
        );
        assert_eq!(
            metadata, before,
            "a rejected slot leaves metadata unchanged"
        );
    }
    for image_index in [i32::MIN, -2, 3, i32::MAX] {
        assert_eq!(
            metadata.set_overlay_image(image_index, 5),
            Err(ImageListMetadataError::InvalidImageIndex {
                index: image_index,
                count: 2
            }),
            "image index {image_index} is outside minus one through the live count"
        );
        assert_eq!(
            metadata, before,
            "a rejected target leaves metadata unchanged"
        );
    }
    assert_eq!(
        metadata.overlay_index(3),
        Err(ImageListMetadataError::InvalidImageIndex { index: 3, count: 2 }),
        "the query accepts no image index greater than the live count"
    );
}

#[test]
fn overlay_assignments_survive_count_changes_but_remove_all_clears_them() {
    let mut metadata = ImageListMetadata::new(16, 16, 0).expect("fixture dimensions are valid");
    metadata.set_image_count(3).expect("fixture count is valid");
    metadata
        .set_overlay_image(1, 4)
        .expect("fixture overlay is valid");

    metadata.remove(0).expect("single removal is valid");
    assert_eq!(
        metadata.overlay_index(1),
        Ok(4),
        "single-image removal does not rewrite stored overlay indices"
    );
    metadata
        .set_image_count(0)
        .expect("shrinking the count is valid");
    assert_eq!(
        metadata.overlay_index(1),
        Err(ImageListMetadataError::InvalidImageIndex { index: 1, count: 0 }),
        "a retained mapping is not queryable while its index exceeds the count"
    );
    metadata
        .set_image_count(2)
        .expect("growing the count is valid");
    assert_eq!(
        metadata.overlay_index(1),
        Ok(4),
        "explicit count changes preserve overlay slots"
    );

    metadata.remove(-1).expect("remove all is valid");
    metadata
        .set_image_count(2)
        .expect("the list can be repopulated by count metadata");
    assert_eq!(
        metadata.overlay_index(1),
        Err(ImageListMetadataError::OverlayImageNotFound { image_index: 1 }),
        "removing all images resets overlay slots"
    );
}

#[test]
fn changing_icon_size_clears_overlay_assignments() {
    let mut metadata = ImageListMetadata::new(16, 16, 0).expect("fixture dimensions are valid");
    metadata.set_image_count(1).expect("fixture count is valid");
    metadata
        .set_overlay_image(0, 2)
        .expect("fixture overlay is valid");

    metadata
        .set_icon_size(8, 8)
        .expect("positive dimensions are accepted");
    metadata
        .set_image_count(1)
        .expect("fixture count can be restored");

    assert_eq!(
        metadata.overlay_index(0),
        Err(ImageListMetadataError::OverlayImageNotFound { image_index: 0 }),
        "changing icon size resets all overlay slots"
    );
}

#[test]
fn clearing_an_empty_list_preserves_overlay_assignments() {
    let mut metadata = ImageListMetadata::new(16, 16, 0).expect("fixture dimensions are valid");
    metadata
        .set_overlay_image(0, 1)
        .expect("Wine accepts image index zero at live count zero");

    metadata.clear();

    assert_eq!(
        metadata.overlay_index(0),
        Ok(1),
        "Wine's empty Remove(-1) returns before resetting overlay slots"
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
            ImageListMetadataError::InvalidOverlayIndex { index: 16 },
            "overlay index 16 is outside the supported range 1 through 15",
        ),
        (
            ImageListMetadataError::OverlayImageNotFound { image_index: 2 },
            "image index 2 has no assigned overlay index",
        ),
        (
            ImageListMetadataError::CoordinateOverflow { index: 4 },
            "rectangle for image 4 exceeds signed 32-bit coordinates",
        ),
        (
            ImageListMetadataError::GrowIncrementTooLarge { grow: i32::MAX },
            "grow increment 2147483647 plus rounding exceeds INT_MAX",
        ),
        (
            ImageListMetadataError::CapacityTooLarge {
                capacity: 2_147_483_652,
            },
            "automatic growth capacity 2147483652 exceeds INT_MAX",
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
