//! Public point-transform cases based on Wine 11.22 `NtGdiTransformPoints`
//! in `dlls/win32u/mapping.c` and `GDI_ROUND` in `ntgdi_private.h`.

use mpf_win32u::{Point, TransformMode, WindowViewport, Xform};

#[test]
fn lp_to_dp_applies_the_full_affine_matrix() {
    let transform = Xform {
        m11: 2.0,
        m12: 3.0,
        m21: 4.0,
        m22: 5.0,
        dx: 6.0,
        dy: 7.0,
    };

    assert_eq!(
        transform.transform_point(Point::new(1, 2), TransformMode::LpToDp),
        Some(Point::new(16, 20)),
        "x' = x*M11 + y*M21 + Dx; y' = x*M12 + y*M22 + Dy"
    );
}

#[test]
fn transforms_multiple_points_and_empty_slices() {
    let transform = Xform {
        m11: 2.0,
        m12: 0.0,
        m21: 0.0,
        m22: 3.0,
        dx: 1.0,
        dy: -1.0,
    };
    let points = [Point::new(0, 0), Point::new(2, 3)];

    assert_eq!(
        transform.transform_points(&points, TransformMode::LpToDp),
        Some(vec![Point::new(1, -1), Point::new(5, 8)])
    );
    assert_eq!(
        transform.transform_points(&[], TransformMode::LpToDp),
        Some(vec![])
    );

    let singular = Xform {
        m22: 0.0,
        ..transform
    };
    assert_eq!(
        singular.transform_points(&[], TransformMode::DpToLp),
        None,
        "Wine validates the inverse transform even when count is zero"
    );
}

#[test]
fn dp_to_lp_uses_the_inverse_matrix() {
    let transform = Xform {
        m11: 2.0,
        m12: 0.0,
        m21: 0.0,
        m22: 4.0,
        dx: 6.0,
        dy: 8.0,
    };

    assert_eq!(
        transform.transform_point(Point::new(12, 16), TransformMode::DpToLp),
        Some(Point::new(3, 2))
    );
}

#[test]
fn mapping_transform_can_be_used_in_both_directions() {
    let mapping = WindowViewport {
        window_origin: (1, 2),
        window_extent: (2, 4),
        viewport_origin: (10, 20),
        viewport_extent: (6, 8),
        right_to_left: false,
        visible_rect: Default::default(),
    };
    let transform = mapping.to_xform().unwrap();

    assert_eq!(
        transform.transform_point(Point::new(1, 2), TransformMode::LpToDp),
        Some(Point::new(10, 20))
    );
    assert_eq!(
        transform.transform_point(Point::new(10, 20), TransformMode::DpToLp),
        Some(Point::new(1, 2))
    );
}

#[test]
fn rounds_half_values_toward_positive_infinity() {
    let transform = Xform {
        m11: 1.0,
        m12: 0.0,
        m21: 0.0,
        m22: 1.0,
        dx: 0.5,
        dy: -0.5,
    };

    assert_eq!(
        transform.transform_point(Point::new(0, 0), TransformMode::LpToDp),
        Some(Point::new(1, 0)),
        "floor(value + 0.5) rounds +0.5 to 1 and -0.5 to 0"
    );

    let negative_half = Xform {
        dx: -1.5,
        dy: 1.5,
        ..transform
    };
    assert_eq!(
        negative_half.transform_point(Point::new(0, 0), TransformMode::LpToDp),
        Some(Point::new(-1, 2))
    );
}

#[test]
fn dp_to_lp_rejects_a_singular_transform() {
    let singular = Xform {
        m11: 1.0,
        m12: 2.0,
        m21: 2.0,
        m22: 4.0,
        dx: 0.0,
        dy: 0.0,
    };

    assert_eq!(
        singular.transform_point(Point::new(1, 2), TransformMode::DpToLp),
        None
    );
}

#[test]
fn point_transform_rejects_non_finite_and_out_of_range_results() {
    let too_large = Xform {
        m11: 1.0,
        m12: 0.0,
        m21: 0.0,
        m22: 1.0,
        dx: f32::MAX,
        dy: 0.0,
    };
    assert_eq!(
        too_large.transform_point(Point::new(0, 0), TransformMode::LpToDp),
        None
    );

    let non_finite = Xform {
        dx: f32::INFINITY,
        ..too_large
    };
    assert_eq!(
        non_finite.transform_point(Point::new(0, 0), TransformMode::LpToDp),
        None
    );
}
