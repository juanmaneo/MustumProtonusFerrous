//! Source-derived cases from Wine 11.22 `construct_window_to_viewport()` in `dlls/win32u/dc.c`.
//! These exercise the public value API, not a live Wine DLL or private helpers.

use mpf_win32u::{Rect, WindowViewport, Xform};

fn scaled_mapping() -> WindowViewport {
    WindowViewport {
        window_origin: (1, 2),
        window_extent: (2, 4),
        viewport_origin: (10, 20),
        viewport_extent: (6, 8),
        right_to_left: false,
        visible_rect: Rect::new(0, 0, 100, 50),
    }
}

#[test]
fn default_dc_mapping_state_is_identity() {
    let default_mapping = WindowViewport {
        window_origin: (0, 0),
        window_extent: (1, 1),
        viewport_origin: (0, 0),
        viewport_extent: (1, 1),
        right_to_left: false,
        visible_rect: Rect::default(),
    };
    assert_eq!(
        default_mapping.to_xform(),
        Some(Xform {
            m11: 1.,
            m12: 0.,
            m21: 0.,
            m22: 1.,
            dx: 0.,
            dy: 0.,
        }),
        "set_initial_dc_state's 1x1 extents must map identically"
    );
}

#[test]
fn scales_each_axis_and_offsets_by_the_window_origin() {
    assert_eq!(
        scaled_mapping().to_xform(),
        Some(Xform {
            m11: 3.,
            m12: 0.,
            m21: 0.,
            m22: 2.,
            dx: 7.,
            dy: 16.,
        }),
        "scale is viewport/window extent and dx = vport_org.x - scale.x * wnd_org.x"
    );
}

#[test]
fn right_to_left_mirrors_x_and_uses_visible_width_without_scaling_y() {
    let mapping = WindowViewport {
        right_to_left: true,
        ..scaled_mapping()
    };
    assert_eq!(
        mapping.to_xform(),
        Some(Xform {
            m11: -3.,
            m12: 0.,
            m21: 0.,
            m22: 2.,
            dx: 86.,
            dy: 16.,
        }),
        "Wine negates scaleX before computing eDx, then sets eDx = right - left - 1 - eDx"
    );
}

#[test]
fn right_to_left_rounds_the_intermediate_translation_to_float() {
    let mapping = WindowViewport {
        window_origin: (1, 0),
        window_extent: (3, 1),
        viewport_origin: (0, 0),
        viewport_extent: (1, 1),
        right_to_left: true,
        visible_rect: Rect::new(0, 0, 2, 1),
    };
    assert_eq!(
        mapping.to_xform().map(|transform| transform.dx.to_bits()),
        Some((1.0_f32 - (1.0_f64 / 3.0) as f32).to_bits()),
        "RTL translation must round to f32 before mirroring"
    );
}

#[test]
fn zero_window_extent_has_no_transform() {
    for window_extent in [(0, 4), (2, 0), (0, 0)] {
        let mapping = WindowViewport {
            window_extent,
            ..scaled_mapping()
        };
        assert_eq!(
            mapping.to_xform(),
            None,
            "a zero window extent must not produce a divide-by-zero transform: {window_extent:?}"
        );
    }
}

#[test]
fn zero_viewport_extent_collapses_that_axis_without_failing() {
    let mapping = WindowViewport {
        viewport_extent: (0, 8),
        ..scaled_mapping()
    };
    assert_eq!(
        mapping.to_xform(),
        Some(Xform {
            m11: 0.,
            m12: 0.,
            m21: 0.,
            m22: 2.,
            dx: 10.,
            dy: 16.,
        }),
        "a zero viewport extent is a valid scale of zero; the resulting matrix is singular"
    );
}
