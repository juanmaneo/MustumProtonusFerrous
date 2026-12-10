//! Public-API cases derived from `ImageList_SetIconSize` in Wine 11.22's
//! `dlls/comctl32/imagelist.c`: the live images are dropped and `cMaxImage` is reset to
//! `cInitial + 1`, while `cGrow` is kept.

use mpf_comctl32::{ImageListMetadata, ImageListMetadataError, ImageRect};

fn populated(initial: u32, grow: i32) -> ImageListMetadata {
    let mut metadata = ImageListMetadata::with_growth(16, 16, initial, grow)
        .expect("positive DIB dimensions are valid");
    metadata
        .add_images(10)
        .expect("small append is representable");
    metadata
}

#[test]
fn set_icon_size_replaces_geometry_and_drops_all_live_images() {
    let mut metadata = populated(4, 4);

    metadata
        .set_icon_size(32, 8)
        .expect("positive dimensions are accepted");

    assert_eq!(metadata.icon_size(), (32, 8), "new size is stored");
    assert_eq!(metadata.image_count(), 0, "every image is removed");
}

#[test]
fn set_icon_size_restores_the_initial_reservation() {
    for (initial, capacity) in [(0, 1), (4, 5), (65_535, 65_536), (0xc0c0c0, 65_536)] {
        let mut metadata = populated(initial, 4);

        metadata
            .set_icon_size(8, 8)
            .expect("positive dimensions are accepted");

        assert_eq!(
            metadata.capacity(),
            capacity,
            "capacity is the capped initial reservation {initial} plus one, not the grown value"
        );
    }
}

#[test]
fn set_icon_size_ignores_explicit_count_changes_when_restoring_reservation() {
    let mut metadata = ImageListMetadata::new(16, 16, 4).expect("valid list");
    metadata
        .set_image_count(42)
        .expect("count is representable");
    assert_eq!(metadata.capacity(), 43, "explicit count replaced capacity");

    metadata
        .set_icon_size(16, 16)
        .expect("same dimensions are accepted");

    assert_eq!(metadata.capacity(), 5, "initial reservation is remembered");
    assert_eq!(metadata.image_count(), 0, "an unchanged size still clears");
}

#[test]
fn set_icon_size_is_not_affected_by_clearing_before_it() {
    let mut metadata = populated(4, 4);
    metadata.remove(-1).expect("clear is allowed");
    assert_eq!(metadata.capacity(), 4, "clear reset capacity to grow");

    metadata
        .set_icon_size(5, 6)
        .expect("positive dimensions are accepted");

    assert_eq!(metadata.capacity(), 5, "initial reservation wins over grow");
}

#[test]
fn set_icon_size_preserves_the_grow_increment() {
    for grow in [-5, 0, 1, 5, 100, 1000, 65_533] {
        let mut metadata = populated(2, grow);
        let normalized = metadata.grow_increment();

        metadata
            .set_icon_size(9, 9)
            .expect("positive dimensions are accepted");

        assert_eq!(
            metadata.grow_increment(),
            normalized,
            "grow {grow} stays normalized"
        );
    }
}

#[test]
fn rectangles_use_the_new_size_after_resizing() {
    let mut metadata = populated(4, 4);
    metadata
        .set_icon_size(10, 20)
        .expect("positive dimensions are accepted");
    metadata.add_images(6).expect("append is representable");

    assert_eq!(
        metadata.image_rect(5),
        Ok(ImageRect {
            left: 10,
            top: 20,
            right: 20,
            bottom: 40,
        }),
        "image five is in the second row, second column of the new layout"
    );
}

#[test]
fn previously_live_indices_are_invalid_after_resizing() {
    let mut metadata = populated(4, 4);
    metadata
        .set_icon_size(16, 16)
        .expect("positive dimensions are accepted");

    assert_eq!(
        metadata.image_rect(0),
        Err(ImageListMetadataError::InvalidImageIndex { index: 0, count: 0 }),
        "no image survives the resize"
    );
}

#[test]
fn append_growth_after_resizing_starts_from_the_restored_reservation() {
    let mut metadata = populated(4, 4);
    metadata
        .set_icon_size(16, 16)
        .expect("positive dimensions are accepted");

    assert_eq!(metadata.add_images(3), Ok(0), "first image starts at zero");
    assert_eq!(metadata.capacity(), 5, "three images fit in five slots");
    assert_eq!(
        metadata.add_images(2),
        Ok(3),
        "appending continues at three"
    );
    assert_eq!(
        metadata.capacity(),
        10,
        "five images reach capacity five, then grow by four plus one"
    );
}

#[test]
fn set_icon_size_rejects_each_zero_or_negative_dimension_without_changes() {
    for (width, height) in [(0, 0), (0, 8), (8, 0), (-1, 8), (8, -1), (-1, -1)] {
        let mut metadata = populated(4, 4);
        let before = metadata.clone();

        assert_eq!(
            metadata.set_icon_size(width, height),
            Err(ImageListMetadataError::InvalidDimensions { width, height }),
            "{width}x{height} is not a positive DIB size"
        );
        assert_eq!(metadata, before, "rejected resize leaves metadata intact");
    }
}
