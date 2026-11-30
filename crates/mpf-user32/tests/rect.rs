use mpf_user32::{
    equal_rect, inflate_rect, intersect_rect, is_rect_empty, offset_rect, pt_in_rect, set_rect,
    subtract_rect, union_rect, Point, Rect,
};

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
    Rect {
        left,
        top,
        right,
        bottom,
    }
}

#[test]
fn set_rect_stores_edges_in_order() {
    assert_eq!(set_rect(1, 2, 3, 4), rect(1, 2, 3, 4));
}

#[test]
fn is_rect_empty_treats_zero_or_negative_extent_as_empty() {
    assert!(!is_rect_empty(&rect(5, 5, 9, 9)));
    assert!(is_rect_empty(&rect(5, 5, 5, 9)));
    assert!(is_rect_empty(&rect(5, 5, 9, 5)));
    assert!(is_rect_empty(&rect(9, 5, 5, 9)));
    assert!(is_rect_empty(&Rect::default()));
}

#[test]
fn pt_in_rect_includes_left_top_and_excludes_right_bottom() {
    let r = rect(10, 20, 30, 40);
    assert!(pt_in_rect(&r, Point { x: 10, y: 20 }));
    assert!(pt_in_rect(&r, Point { x: 29, y: 39 }));
    assert!(!pt_in_rect(&r, Point { x: 30, y: 39 }));
    assert!(!pt_in_rect(&r, Point { x: 29, y: 40 }));
    assert!(!pt_in_rect(&r, Point { x: 9, y: 20 }));
    assert!(!pt_in_rect(&r, Point { x: 10, y: 19 }));
}

#[test]
fn pt_in_rect_is_false_for_empty_rect() {
    assert!(!pt_in_rect(&rect(5, 5, 5, 9), Point { x: 5, y: 6 }));
}

#[test]
fn offset_rect_moves_all_edges() {
    assert_eq!(offset_rect(rect(1, 2, 3, 4), 10, -5), rect(11, -3, 13, -1));
}

#[test]
fn inflate_rect_grows_symmetrically_and_can_shrink() {
    assert_eq!(inflate_rect(rect(10, 10, 20, 20), 2, 3), rect(8, 7, 22, 23));
    assert_eq!(
        inflate_rect(rect(10, 10, 20, 20), -2, -3),
        rect(12, 13, 18, 17)
    );
}

#[test]
fn intersect_rect_returns_overlap() {
    assert_eq!(
        intersect_rect(&rect(0, 0, 10, 10), &rect(5, 2, 20, 7)),
        Some(rect(5, 2, 10, 7))
    );
}

#[test]
fn intersect_rect_of_touching_or_disjoint_rects_is_none() {
    assert_eq!(
        intersect_rect(&rect(0, 0, 10, 10), &rect(10, 0, 20, 10)),
        None
    );
    assert_eq!(
        intersect_rect(&rect(0, 0, 10, 10), &rect(0, 10, 10, 20)),
        None
    );
    assert_eq!(
        intersect_rect(&rect(0, 0, 10, 10), &rect(30, 30, 40, 40)),
        None
    );
}

#[test]
fn intersect_rect_with_empty_operand_is_none() {
    assert_eq!(intersect_rect(&rect(3, 3, 3, 9), &rect(0, 0, 10, 10)), None);
    assert_eq!(intersect_rect(&rect(0, 0, 10, 10), &rect(3, 3, 9, 3)), None);
}

#[test]
fn union_rect_returns_bounding_box() {
    assert_eq!(
        union_rect(&rect(0, 0, 10, 10), &rect(5, -2, 20, 7)),
        Some(rect(0, -2, 20, 10))
    );
}

#[test]
fn union_rect_ignores_empty_operand() {
    let r = rect(1, 1, 4, 4);
    assert_eq!(union_rect(&rect(7, 7, 7, 9), &r), Some(r));
    assert_eq!(union_rect(&r, &rect(7, 7, 9, 7)), Some(r));
}

#[test]
fn union_rect_of_two_empty_rects_is_none() {
    assert_eq!(union_rect(&Rect::default(), &rect(2, 2, 2, 2)), None);
}

#[test]
fn equal_rect_compares_all_edges() {
    assert!(equal_rect(&rect(1, 2, 3, 4), &rect(1, 2, 3, 4)));
    assert!(!equal_rect(&rect(1, 2, 3, 4), &rect(1, 2, 3, 5)));
    assert!(!equal_rect(&rect(0, 2, 3, 4), &rect(1, 2, 3, 4)));
}

#[test]
fn subtract_rect_removes_top_strip_when_overlap_spans_width() {
    assert_eq!(
        subtract_rect(&rect(0, 0, 10, 10), &rect(0, 0, 10, 4)),
        Some(rect(0, 4, 10, 10))
    );
}

#[test]
fn subtract_rect_removes_left_strip_when_overlap_spans_height() {
    assert_eq!(
        subtract_rect(&rect(0, 0, 10, 10), &rect(-5, -5, 3, 20)),
        Some(rect(3, 0, 10, 10))
    );
}

#[test]
fn subtract_rect_keeps_source_when_no_overlap() {
    assert_eq!(
        subtract_rect(&rect(0, 0, 10, 10), &rect(20, 20, 30, 30)),
        Some(rect(0, 0, 10, 10))
    );
}

#[test]
fn subtract_rect_keeps_source_when_hole_is_interior() {
    assert_eq!(
        subtract_rect(&rect(0, 0, 10, 10), &rect(3, 3, 6, 6)),
        Some(rect(0, 0, 10, 10))
    );
}

#[test]
fn subtract_rect_is_none_when_fully_covered_or_source_empty() {
    assert_eq!(subtract_rect(&rect(2, 2, 5, 5), &rect(0, 0, 10, 10)), None);
    assert_eq!(subtract_rect(&rect(2, 2, 2, 5), &rect(0, 0, 10, 10)), None);
}
