#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// SetRect.
pub fn set_rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
    Rect {
        left,
        top,
        right,
        bottom,
    }
}

/// IsRectEmpty: Windows treats zero or negative width/height as empty.
pub fn is_rect_empty(rect: &Rect) -> bool {
    rect.left >= rect.right || rect.top >= rect.bottom
}

/// PtInRect: left/top are inclusive, right/bottom are exclusive.
pub fn pt_in_rect(rect: &Rect, pt: Point) -> bool {
    pt.x >= rect.left && pt.x < rect.right && pt.y >= rect.top && pt.y < rect.bottom
}

/// OffsetRect.
pub fn offset_rect(rect: Rect, dx: i32, dy: i32) -> Rect {
    Rect {
        left: rect.left + dx,
        top: rect.top + dy,
        right: rect.right + dx,
        bottom: rect.bottom + dy,
    }
}

/// InflateRect: grows each side by the given amount (negative shrinks).
pub fn inflate_rect(rect: Rect, dx: i32, dy: i32) -> Rect {
    Rect {
        left: rect.left - dx,
        top: rect.top - dy,
        right: rect.right + dx,
        bottom: rect.bottom + dy,
    }
}

/// IntersectRect: `None` when either input is empty or the rects don't overlap.
pub fn intersect_rect(src1: &Rect, src2: &Rect) -> Option<Rect> {
    if is_rect_empty(src1)
        || is_rect_empty(src2)
        || src1.left >= src2.right
        || src2.left >= src1.right
        || src1.top >= src2.bottom
        || src2.top >= src1.bottom
    {
        return None;
    }
    Some(Rect {
        left: src1.left.max(src2.left),
        top: src1.top.max(src2.top),
        right: src1.right.min(src2.right),
        bottom: src1.bottom.min(src2.bottom),
    })
}

/// UnionRect: bounding box of the non-empty inputs; `None` if both are empty.
pub fn union_rect(src1: &Rect, src2: &Rect) -> Option<Rect> {
    match (is_rect_empty(src1), is_rect_empty(src2)) {
        (true, true) => None,
        (true, false) => Some(*src2),
        (false, true) => Some(*src1),
        (false, false) => Some(Rect {
            left: src1.left.min(src2.left),
            top: src1.top.min(src2.top),
            right: src1.right.max(src2.right),
            bottom: src1.bottom.max(src2.bottom),
        }),
    }
}

/// EqualRect.
pub fn equal_rect(rect1: &Rect, rect2: &Rect) -> bool {
    rect1 == rect2
}

/// SubtractRect: the part of `src1` left after removing `src2`, when that is
/// a single rectangle. `None` if `src1` is empty or fully covered. When the
/// overlap is in the middle, Windows returns `src1` unchanged.
pub fn subtract_rect(src1: &Rect, src2: &Rect) -> Option<Rect> {
    if is_rect_empty(src1) {
        return None;
    }
    let Some(tmp) = intersect_rect(src1, src2) else {
        return Some(*src1);
    };
    if equal_rect(&tmp, src1) {
        return None;
    }
    let mut dest = *src1;
    if tmp.top == dest.top && tmp.bottom == dest.bottom {
        if tmp.left == dest.left {
            dest.left = tmp.right;
        } else if tmp.right == dest.right {
            dest.right = tmp.left;
        }
    } else if tmp.left == dest.left && tmp.right == dest.right {
        if tmp.top == dest.top {
            dest.top = tmp.bottom;
        } else if tmp.bottom == dest.bottom {
            dest.bottom = tmp.top;
        }
    }
    Some(dest)
}
