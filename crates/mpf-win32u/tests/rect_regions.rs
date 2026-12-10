//! Source-derived cases from Wine 11.22 `dlls/win32u/region.c`.
//! These exercise the public value API, not a live Wine DLL or private helpers.

use mpf_win32u::{Rect, RectRegion, RegionError};

#[test]
fn raw_rectangles_preserve_the_supplied_edges() {
    let raw_rect = Rect::new(8, 6, -4, -2);
    assert_eq!(
        [raw_rect.left, raw_rect.top, raw_rect.right, raw_rect.bottom],
        [8, 6, -4, -2],
        "raw RECT values must not normalize edges before an operation interprets them"
    );
}

#[test]
fn creating_regions_normalizes_either_or_both_axes() {
    let expected_region = RectRegion::new(Rect::new(-4, -2, 8, 6));
    for input_rect in [
        Rect::new(-4, -2, 8, 6),
        Rect::new(8, -2, -4, 6),
        Rect::new(-4, 6, 8, -2),
        Rect::new(8, 6, -4, -2),
    ] {
        let actual_region = RectRegion::new(input_rect);
        assert_eq!(
            actual_region, expected_region,
            "SetRectRgn must reorder either axis of {input_rect:?}"
        );
        assert_eq!(
            actual_region.bounds(),
            Rect::new(-4, -2, 8, 6),
            "GetRgnBox geometry must expose normalized bounds"
        );
        assert!(
            !actual_region.is_empty(),
            "reversed nondegenerate edges must not create an empty region"
        );
    }
    assert_ne!(
        expected_region,
        RectRegion::new(Rect::new(-4, -2, 9, 6)),
        "different covered areas must not compare equal"
    );
}

#[test]
fn zero_width_or_height_canonicalizes_all_empty_regions() {
    for degenerate_rect in [
        Rect::new(7, -3, 7, 20),
        Rect::new(7, 20, 7, -3),
        Rect::new(-8, 12, 40, 12),
        Rect::new(40, 12, -8, 12),
        Rect::new(i32::MIN, i32::MAX, i32::MIN, i32::MAX),
    ] {
        let empty_region = RectRegion::new(degenerate_rect);
        assert!(
            empty_region.is_empty(),
            "zero extent on either axis must produce NULLREGION for {degenerate_rect:?}"
        );
        assert_eq!(
            empty_region.bounds(),
            Rect::default(),
            "empty regions must discard their original bounds"
        );
        assert_eq!(
            empty_region,
            RectRegion::default(),
            "EqualRgn must consider all empty regions equal"
        );
    }
}

#[test]
fn setting_a_rectangle_replaces_and_can_revive_an_empty_region() {
    let mut mutable_region = RectRegion::new(Rect::new(1, 2, 30, 40));
    mutable_region.set_rect(Rect::new(5, 6, 5, 9));
    assert_eq!(
        mutable_region,
        RectRegion::default(),
        "SetRectRgn with zero width must discard the previous covered area"
    );
    mutable_region.set_rect(Rect::new(12, 14, -2, -4));
    assert_eq!(
        mutable_region.bounds(),
        Rect::new(-2, -4, 12, 14),
        "SetRectRgn must revive an empty region and normalize both axes"
    );
    assert!(
        !mutable_region.contains_point(20, 30),
        "replacing a region must not retain its former area"
    );
}

#[test]
fn point_membership_includes_only_left_and_top_edges() {
    let query_region = RectRegion::new(Rect::new(-4, -2, 8, 6));
    for (x, y, expected_membership) in [
        (-4, -2, true),
        (7, 5, true),
        (-4, 5, true),
        (7, -2, true),
        (0, 0, true),
        (-5, 0, false),
        (0, -3, false),
        (8, 0, false),
        (0, 6, false),
        (8, 6, false),
        (i32::MIN, i32::MIN, false),
        (i32::MAX, i32::MAX, false),
    ] {
        assert_eq!(
            query_region.contains_point(x, y),
            expected_membership,
            "PtInRegion must use half-open edges at ({x}, {y})"
        );
    }
}

#[test]
fn rectangle_membership_accepts_overlap_containment_and_reversed_edges() {
    let query_region = RectRegion::new(Rect::new(0, 0, 10, 10));
    for overlapping_rect in [
        Rect::new(2, 3, 4, 5),
        Rect::new(-2, -3, 20, 30),
        Rect::new(0, 0, 10, 10),
        Rect::new(-2, 3, 1, 5),
        Rect::new(9, 9, 12, 12),
        Rect::new(4, 3, 2, 5),
        Rect::new(2, 5, 4, 3),
        Rect::new(4, 5, 2, 3),
    ] {
        assert!(
            query_region.intersects_rect(overlapping_rect),
            "RectInRegion must normalize and accept partial overlap for {overlapping_rect:?}"
        );
    }
}

#[test]
fn rectangle_membership_rejects_disjoint_and_edge_only_contact() {
    let query_region = RectRegion::new(Rect::new(0, 0, 10, 10));
    for outside_rect in [
        Rect::new(-4, 2, -1, 5),
        Rect::new(11, 2, 14, 5),
        Rect::new(2, -4, 5, -1),
        Rect::new(2, 11, 5, 14),
        Rect::new(-4, 2, 0, 5),
        Rect::new(10, 2, 14, 5),
        Rect::new(2, -4, 5, 0),
        Rect::new(2, 10, 5, 14),
        Rect::new(10, 10, 14, 14),
    ] {
        assert!(
            !query_region.intersects_rect(outside_rect),
            "RectInRegion must reject disjoint or touching-only query {outside_rect:?}"
        );
    }
}

#[test]
fn rectangle_queries_preserve_wines_degenerate_interior_behavior() {
    let query_region = RectRegion::new(Rect::new(0, 0, 10, 10));
    for interior_query in [
        Rect::new(5, 2, 5, 8),
        Rect::new(2, 5, 8, 5),
        Rect::new(5, 5, 5, 5),
        Rect::new(5, -1, 5, 11),
    ] {
        assert!(
            query_region.intersects_rect(interior_query),
            "Wine's overlap inequalities accept the interior degenerate query {interior_query:?}"
        );
        assert!(
            RectRegion::new(interior_query).is_empty(),
            "query normalization must not be confused with constructing a region"
        );
    }
    for boundary_query in [
        Rect::new(0, 2, 0, 8),
        Rect::new(10, 2, 10, 8),
        Rect::new(2, 0, 8, 0),
        Rect::new(2, 10, 8, 10),
        Rect::new(0, 0, 0, 0),
    ] {
        assert!(
            !query_region.intersects_rect(boundary_query),
            "a degenerate query on an outer edge must not match: {boundary_query:?}"
        );
    }
}

#[test]
fn intersection_clips_both_axes_without_mutating_either_operand() {
    let first_region = RectRegion::new(Rect::new(-5, 2, 8, 20));
    let second_region = RectRegion::new(Rect::new(12, 10, 3, -4));
    let clipped_region = RectRegion::new(Rect::new(3, 2, 8, 10));
    assert_eq!(
        first_region.intersection(&second_region),
        clipped_region,
        "RGN_AND must select the common area on both axes"
    );
    assert_eq!(
        second_region.intersection(&first_region),
        clipped_region,
        "intersection must be commutative"
    );
    assert_eq!(
        first_region.intersection(&first_region),
        first_region,
        "intersecting a region with itself must preserve it"
    );
    assert_eq!(
        first_region.intersection(&clipped_region),
        clipped_region,
        "intersection with a contained region must return that region"
    );
    assert_eq!(
        first_region.bounds(),
        Rect::new(-5, 2, 8, 20),
        "intersection must not mutate the first operand"
    );
    assert_eq!(
        second_region.bounds(),
        Rect::new(3, -4, 12, 10),
        "intersection must not mutate the second operand"
    );
}

#[test]
fn disjoint_and_touching_intersections_are_canonical_empty_regions() {
    let first_region = RectRegion::new(Rect::new(0, 0, 10, 10));
    for other_rect in [
        Rect::new(11, 2, 15, 5),
        Rect::new(-5, 2, -1, 5),
        Rect::new(2, 11, 5, 15),
        Rect::new(2, -5, 5, -1),
        Rect::new(10, 2, 15, 5),
        Rect::new(2, 10, 5, 15),
        Rect::new(10, 10, 15, 15),
    ] {
        let other_region = RectRegion::new(other_rect);
        assert_eq!(
            first_region.intersection(&other_region),
            RectRegion::default(),
            "intersection must not normalize a disjoint result into a nonempty region: {other_rect:?}"
        );
    }
}

#[test]
fn offsets_move_every_edge_and_update_membership() {
    let mut moving_region = RectRegion::new(Rect::new(1, 2, 5, 7));
    moving_region
        .try_offset(10, -20)
        .expect("representable positive and negative offsets must succeed");
    assert_eq!(
        moving_region.bounds(),
        Rect::new(11, -18, 15, -13),
        "OffsetRgn must translate all four edges"
    );
    assert!(
        moving_region.contains_point(11, -18),
        "translated membership must include the new left/top corner"
    );
    assert!(
        !moving_region.contains_point(1, 2),
        "translated membership must no longer include the old location"
    );
    moving_region
        .try_offset(-10, 20)
        .expect("inverse representable offsets must succeed");
    assert_eq!(
        moving_region.bounds(),
        Rect::new(1, 2, 5, 7),
        "opposite offsets must restore the original region"
    );
    moving_region
        .try_offset(0, 0)
        .expect("zero offsets must succeed");
    assert_eq!(
        moving_region.bounds(),
        Rect::new(1, 2, 5, 7),
        "zero offsets must preserve bounds"
    );
}

#[test]
fn overflowing_any_edge_reports_an_error_without_partial_mutation() {
    for (original_rect, dx, dy, failing_edge) in [
        (Rect::new(i32::MIN, 0, -1, 1), -1, 0, "left"),
        (Rect::new(0, i32::MIN, 1, -1), 7, -1, "top"),
        (Rect::new(0, 0, i32::MAX, 1), 1, 7, "right"),
        (Rect::new(0, 0, 1, i32::MAX), 7, 1, "bottom"),
    ] {
        let original_region = RectRegion::new(original_rect);
        let mut failing_region = original_region;
        assert_eq!(
            failing_region.try_offset(dx, dy),
            Err(RegionError::CoordinateOverflow),
            "overflow of the {failing_edge} edge must be reported"
        );
        assert_eq!(
            failing_region, original_region,
            "overflow of the {failing_edge} edge must not partially move the region"
        );
    }
}

#[test]
fn offsets_accept_exact_signed_limits_and_extreme_deltas() {
    let mut boundary_region = RectRegion::new(Rect::new(0, 0, 1, 1));
    boundary_region
        .try_offset(i32::MIN, i32::MIN)
        .expect("i32::MIN deltas with representable sums must be accepted");
    assert_eq!(
        boundary_region.bounds(),
        Rect::new(i32::MIN, i32::MIN, i32::MIN + 1, i32::MIN + 1),
        "translation may reach the exact signed minimum"
    );
    boundary_region
        .try_offset(i32::MAX, i32::MAX)
        .expect("i32::MAX deltas with representable sums must be accepted");
    assert_eq!(
        boundary_region.bounds(),
        Rect::new(-1, -1, 0, 0),
        "extreme offsets must be added without narrowing or negating them"
    );
    boundary_region
        .try_offset(i32::MAX, i32::MAX)
        .expect("right and bottom may reach the exact signed maximum");
    assert_eq!(
        boundary_region.bounds(),
        Rect::new(i32::MAX - 1, i32::MAX - 1, i32::MAX, i32::MAX),
        "the exact signed maximum must not be treated as overflow"
    );
}

#[test]
fn empty_regions_stay_empty_under_queries_intersection_and_extreme_offsets() {
    let mut empty_region = RectRegion::new(Rect::new(7, 8, 7, 20));
    let enclosing_rect = Rect::new(i32::MIN, i32::MIN, i32::MAX, i32::MAX);
    let enclosing_region = RectRegion::new(enclosing_rect);
    for (dx, dy) in [(i32::MIN, i32::MAX), (i32::MAX, i32::MIN)] {
        empty_region
            .try_offset(dx, dy)
            .expect("empty regions must accept all offsets without moving their zero bounds");
        assert_eq!(
            empty_region.bounds(),
            Rect::default(),
            "OffsetRgn must leave empty extents canonical"
        );
    }
    assert!(
        !empty_region.contains_point(0, 0),
        "an empty region must not contain its zero bounds"
    );
    assert!(
        !empty_region.intersects_rect(enclosing_rect),
        "an empty region must not intersect even a query enclosing the origin"
    );
    assert_eq!(
        empty_region.intersection(&enclosing_region),
        RectRegion::default(),
        "an empty first operand must make an empty intersection"
    );
    assert_eq!(
        enclosing_region.intersection(&empty_region),
        RectRegion::default(),
        "an empty second operand must make an empty intersection"
    );
}

#[test]
fn full_range_regions_do_not_require_representable_width_or_height() {
    let full_rect = Rect::new(i32::MIN, i32::MIN, i32::MAX, i32::MAX);
    let mut full_region = RectRegion::new(full_rect);
    assert_eq!(
        full_region.bounds(),
        full_rect,
        "CreateRectRgn must not restrict coordinates to 27 bits or subtract edges"
    );
    assert!(
        full_region.contains_point(i32::MIN, i32::MIN),
        "full-range regions must include their minimum corner"
    );
    assert!(
        full_region.contains_point(i32::MAX - 1, i32::MAX - 1),
        "full-range regions must include points immediately before the maximum edges"
    );
    assert!(
        !full_region.contains_point(i32::MAX, i32::MAX),
        "maximum right and bottom edges remain excluded"
    );
    assert!(
        full_region.intersects_rect(Rect::new(2, 3, -2, -3)),
        "full-range regions must support normalized rectangle queries"
    );
    full_region
        .try_offset(0, 0)
        .expect("zero translation of full-range bounds must succeed");
    let small_region = RectRegion::new(Rect::new(-1, -2, 3, 4));
    assert_eq!(
        full_region.intersection(&small_region),
        small_region,
        "full-range intersection must not overflow when clipping"
    );
}

#[test]
fn coordinate_overflow_is_a_descriptive_standard_error() {
    let mut failing_region = RectRegion::new(Rect::new(0, 0, i32::MAX, 1));
    let overflow_error = failing_region
        .try_offset(1, 0)
        .expect_err("overflow must return the public typed error");
    let standard_error: &dyn std::error::Error = &overflow_error;
    assert_eq!(
        standard_error.to_string(),
        "translated region edge is outside the signed 32-bit range",
        "the error must explain the violated coordinate constraint"
    );
    assert!(
        standard_error.source().is_none(),
        "checked arithmetic overflow has no lower-level error cause"
    );
}
