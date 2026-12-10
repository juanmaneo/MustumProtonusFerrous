//! Public tests for Wine 11.22's canonical y/x-banded region geometry.

use mpf_win32u::{Rect, Region};

fn rects(region: &Region) -> Vec<Rect> {
    region.rects().to_vec()
}

#[test]
fn from_rects_discards_reversed_and_empty_rectangles_like_extcreateregion() {
    let region = Region::from_rects([
        Rect::new(0, 0, 4, 4),
        Rect::new(4, 0, 8, 4),
        Rect::new(8, 4, 4, 8),
        Rect::new(1, 2, 1, 6),
        Rect::new(2, 6, 6, 6),
    ]);

    assert_eq!(
        rects(&region),
        vec![Rect::new(0, 0, 8, 4)],
        "ExtCreateRegion must drop invalid-order inputs and coalesce touching spans"
    );
}

#[test]
fn construction_forms_canonical_bands_and_coalesces_matching_whole_bands() {
    let region = Region::from_rects([
        Rect::new(0, 0, 3, 2),
        Rect::new(5, 0, 8, 2),
        Rect::new(2, 2, 6, 4),
        Rect::new(0, 4, 3, 6),
        Rect::new(5, 4, 8, 6),
    ]);

    assert_eq!(
        rects(&region),
        vec![
            Rect::new(0, 0, 3, 2),
            Rect::new(5, 0, 8, 2),
            Rect::new(2, 2, 6, 4),
            Rect::new(0, 4, 3, 6),
            Rect::new(5, 4, 8, 6),
        ],
        "coalescing requires identical complete spans in adjacent bands"
    );

    let coalesced_region = Region::from_rects([
        Rect::new(0, 0, 3, 2),
        Rect::new(5, 0, 8, 2),
        Rect::new(0, 2, 3, 4),
        Rect::new(5, 2, 8, 4),
    ]);
    assert_eq!(
        rects(&coalesced_region),
        vec![Rect::new(0, 0, 3, 4), Rect::new(5, 0, 8, 4)],
        "matching adjacent bands must coalesce as whole bands"
    );
}

#[test]
fn bounds_and_point_queries_cover_holes_and_half_open_edges() {
    let region = Region::from_rects([Rect::new(-4, -2, 0, 2), Rect::new(2, 1, 8, 6)]);

    assert_eq!(region.bounds(), Rect::new(-4, -2, 8, 6));
    for (x, y, expected) in [
        (-4, -2, true),
        (-1, 1, true),
        (2, 1, true),
        (7, 5, true),
        (0, 0, false),
        (1, 2, false),
        (0, 2, false),
        (8, 5, false),
        (2, 6, false),
    ] {
        assert_eq!(
            region.contains_point(x, y),
            expected,
            "point membership mismatch at ({x}, {y})"
        );
    }
}

#[test]
fn boolean_operations_return_canonical_nonmutating_geometry() {
    let first = Region::new(Rect::new(0, 0, 6, 4));
    let second = Region::new(Rect::new(2, 1, 8, 3));

    assert_eq!(
        rects(&first.union(&second)),
        vec![
            Rect::new(0, 0, 6, 1),
            Rect::new(0, 1, 8, 3),
            Rect::new(0, 3, 6, 4)
        ],
        "RGN_OR must cover either input and retain canonical y bands"
    );
    assert_eq!(
        rects(&first.intersection(&second)),
        vec![Rect::new(2, 1, 6, 3)],
        "RGN_AND must cover only the common area"
    );
    assert_eq!(
        rects(&first.difference(&second)),
        vec![
            Rect::new(0, 0, 6, 1),
            Rect::new(0, 1, 2, 3),
            Rect::new(0, 3, 6, 4)
        ],
        "RGN_DIFF must preserve only the minuend's uncovered area"
    );
    assert_eq!(
        rects(&first.xor(&second)),
        vec![
            Rect::new(0, 0, 6, 1),
            Rect::new(0, 1, 2, 3),
            Rect::new(6, 1, 8, 3),
            Rect::new(0, 3, 6, 4),
        ],
        "RGN_XOR must cover area belonging to exactly one operand"
    );
    assert_eq!(first, Region::new(Rect::new(0, 0, 6, 4)));
    assert_eq!(second, Region::new(Rect::new(2, 1, 8, 3)));
}

#[test]
fn rectangle_query_normalizes_query_but_preserves_degenerate_overlap_rules() {
    let region = Region::from_rects([Rect::new(0, 0, 4, 4), Rect::new(8, 0, 12, 4)]);

    for (query, expected) in [
        (Rect::new(3, 3, 1, 1), true),
        (Rect::new(4, 1, 8, 3), false),
        (Rect::new(2, 1, 2, 3), true),
        (Rect::new(0, 1, 0, 3), false),
        (Rect::new(5, 1, 7, 3), false),
    ] {
        assert_eq!(
            region.intersects_rect(query),
            expected,
            "rectangle query mismatch for {query:?}"
        );
    }
    assert!(
        !Region::default().intersects_rect(Rect::new(-1, -1, 1, 1)),
        "an empty region must never intersect a query"
    );
}

#[test]
fn offset_reports_overflow_on_each_edge_without_mutation() {
    for (original_rect, dx, dy, edge) in [
        (Rect::new(i32::MIN, 0, -1, 1), -1, 0, "left"),
        (Rect::new(0, i32::MIN, 1, -1), 0, -1, "top"),
        (Rect::new(0, 0, i32::MAX, 1), 1, 0, "right"),
        (Rect::new(0, 0, 1, i32::MAX), 0, 1, "bottom"),
    ] {
        let original_region = Region::new(original_rect);
        let mut moved_region = original_region.clone();

        assert!(
            moved_region.try_offset(dx, dy).is_err(),
            "overflow of the {edge} edge must fail"
        );
        assert_eq!(
            moved_region, original_region,
            "overflow of the {edge} edge must not mutate the region"
        );
    }
}

#[test]
fn offset_is_atomic_across_all_rectangles_and_accepts_empty_regions() {
    let mut region = Region::from_rects([
        Rect::new(0, 0, 2, 2),
        Rect::new(i32::MAX - 2, 0, i32::MAX, 2),
    ]);
    let original = region.clone();
    assert!(region.try_offset(1, 0).is_err(), "overflow must fail");
    assert_eq!(
        region, original,
        "overflow must leave every rectangle unchanged"
    );

    region
        .try_offset(i32::MIN, 0)
        .expect("representable translation must succeed");
    assert_eq!(
        region.bounds(),
        Rect::new(i32::MIN, 0, -1, 2),
        "translation must move all edges without narrowing"
    );

    let mut empty_region = Region::default();
    empty_region
        .try_offset(i32::MIN, i32::MAX)
        .expect("empty regions must accept any translation");
    assert!(
        empty_region.is_empty(),
        "empty translation must remain empty"
    );
}

#[test]
fn extreme_coordinates_and_touching_edges_do_not_overflow() {
    let full = Region::from_rects([Rect::new(i32::MIN, i32::MIN, i32::MAX, i32::MAX)]);
    let touching = Region::from_rects([Rect::new(i32::MAX - 1, 0, i32::MAX, 1)]);

    assert_eq!(
        full.bounds(),
        Rect::new(i32::MIN, i32::MIN, i32::MAX, i32::MAX)
    );
    assert_eq!(
        rects(&full.intersection(&touching)),
        vec![Rect::new(i32::MAX - 1, 0, i32::MAX, 1)],
        "sweep operations must use edge ordering, not coordinate subtraction"
    );
}
