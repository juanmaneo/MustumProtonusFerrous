//! Window-to-viewport transform from Wine 11.22 `dlls/win32u/dc.c`.

use crate::{Rect, Xform};

/// Mapping-mode inputs read by Wine's `construct_window_to_viewport()`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowViewport {
    /// Window origin (`wnd_org`).
    pub window_origin: (i32, i32),
    /// Window extent (`wnd_ext`); zero on either axis has no transform.
    pub window_extent: (i32, i32),
    /// Viewport origin (`vport_org`).
    pub viewport_origin: (i32, i32),
    /// Viewport extent (`vport_ext`).
    pub viewport_extent: (i32, i32),
    /// Mirrors the X axis, as `LAYOUT_RTL` does in Wine.
    pub right_to_left: bool,
    /// Supplies the width used for mirroring when `right_to_left` is set.
    pub visible_rect: Rect,
}

impl WindowViewport {
    /// Builds the page-to-device transform for the mapping mode.
    ///
    /// Returns `None` when either window extent is zero. Wine divides by the
    /// window extent without a guard, so this is a deliberate safe-Rust
    /// deviation that avoids infinite coefficients. Coefficients are computed in
    /// `f64` and stored as `f32`, matching Wine's `XFORM` fields.
    #[must_use]
    pub fn to_xform(self) -> Option<Xform> {
        let (window_x, window_y) = self.window_origin;
        let (window_cx, window_cy) = self.window_extent;
        let (viewport_x, viewport_y) = self.viewport_origin;
        let (viewport_cx, viewport_cy) = self.viewport_extent;
        if window_cx == 0 || window_cy == 0 {
            return None;
        }

        let mut scale_x = f64::from(viewport_cx) / f64::from(window_cx);
        let scale_y = f64::from(viewport_cy) / f64::from(window_cy);
        if self.right_to_left {
            scale_x = -scale_x;
        }
        // Wine stores eDx in a float before mirroring, so the mirror is f32 math.
        let mut dx = (f64::from(viewport_x) - scale_x * f64::from(window_x)) as f32;
        let dy = (f64::from(viewport_y) - scale_y * f64::from(window_y)) as f32;
        if self.right_to_left {
            let visible_width =
                i64::from(self.visible_rect.right) - i64::from(self.visible_rect.left) - 1;
            dx = visible_width as f32 - dx;
        }

        Some(Xform {
            m11: scale_x as f32,
            m12: 0.0,
            m21: 0.0,
            m22: scale_y as f32,
            dx,
            dy,
        })
    }
}
