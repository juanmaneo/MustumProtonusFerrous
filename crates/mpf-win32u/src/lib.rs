//! Portable, deterministic GDI helpers from Wine `win32u`.
//! Includes affine inversion and point transformation, window-to-viewport
//! mapping, gamma-ramp validation, and canonical value-based regions. Device contexts and user/GDI syscall
//! dispatch are not implemented.

mod mapping;
mod region;

pub use mapping::WindowViewport;
pub use region::{Rect, RectRegion, Region, RegionError};

/// An integer point in logical or device coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    #[must_use]
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// Direction to use when transforming points through an [`Xform`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransformMode {
    /// Logical/page coordinates to device coordinates (`NtGdiLPtoDP`).
    LpToDp,
    /// Device coordinates to logical/page coordinates (`NtGdiDPtoLP`).
    DpToLp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Xform {
    pub m11: f32,
    pub m12: f32,
    pub m21: f32,
    pub m22: f32,
    pub dx: f32,
    pub dy: f32,
}

impl Xform {
    /// Transforms one integer point and rounds each result as Wine's GDI does.
    ///
    /// `LpToDp` applies this matrix; `DpToLp` applies its inverse and returns
    /// `None` when the matrix is singular. Wine 11.22 performs the affine
    /// calculations in `double` and uses `GDI_ROUND(value) = floor(value + 0.5)`.
    /// This safe Rust API also returns `None` for non-finite or out-of-range
    /// results, where Wine's C float-to-integer conversion is undefined.
    #[must_use]
    pub fn transform_point(self, point: Point, mode: TransformMode) -> Option<Point> {
        self.for_mode(mode)?.apply_to_point(point)
    }

    /// Transforms a slice of points, returning `None` if any result is invalid.
    ///
    /// The mode is resolved once for the whole slice. In particular, reverse
    /// transformation of a singular matrix returns `None` even for an empty
    /// slice, like Wine's validity check before the `DPtoLP` point loop.
    #[must_use]
    pub fn transform_points(self, points: &[Point], mode: TransformMode) -> Option<Vec<Point>> {
        let transform = self.for_mode(mode)?;
        points
            .iter()
            .copied()
            .map(|point| transform.apply_to_point(point))
            .collect()
    }

    fn for_mode(self, mode: TransformMode) -> Option<Self> {
        match mode {
            TransformMode::LpToDp => Some(self),
            TransformMode::DpToLp => self.inverse(),
        }
    }

    fn apply_to_point(self, point: Point) -> Option<Point> {
        let x = f64::from(point.x);
        let y = f64::from(point.y);
        Some(Point {
            x: gdi_round(x * f64::from(self.m11) + y * f64::from(self.m21) + f64::from(self.dx))?,
            y: gdi_round(x * f64::from(self.m12) + y * f64::from(self.m22) + f64::from(self.dy))?,
        })
    }

    pub fn inverse(self) -> Option<Self> {
        // Wine evaluates the float products before promoting their difference to double.
        let determinant = f64::from(self.m11 * self.m22 - self.m12 * self.m21);
        if determinant > -1e-12 && determinant < 1e-12 {
            return None;
        }
        let m11 = (f64::from(self.m22) / determinant) as f32;
        let m12 = (f64::from(-self.m12) / determinant) as f32;
        let m21 = (f64::from(-self.m21) / determinant) as f32;
        let m22 = (f64::from(self.m11) / determinant) as f32;
        Some(Self {
            m11,
            m12,
            m21,
            m22,
            dx: -self.dx * m11 - self.dy * m21,
            dy: -self.dx * m12 - self.dy * m22,
        })
    }
}

fn gdi_round(value: f64) -> Option<i32> {
    let rounded = (value + 0.5).floor();
    if !rounded.is_finite() || rounded < f64::from(i32::MIN) || rounded > f64::from(i32::MAX) {
        return None;
    }
    Some(rounded as i32)
}

/// Checks whether three 256-entry color gamma ramps are acceptable to Wine.
///
/// This ports `check_gamma_ramps()` from Wine's `win32u/dc.c`; it validates
/// each channel's range and estimates whether its gamma is uniform and not
/// excessively bright. It does not interact with a device context or display.
pub fn is_valid_gamma_ramps(ramps: &[[u16; 256]; 3]) -> bool {
    for ramp in ramps {
        let first = u32::from(ramp[0]);
        let last = u32::from(ramp[255]);
        if first >= last {
            return false;
        }

        let range = (last - first) as f32;
        let mut gamma_sum = 0.0_f32;
        let mut gamma_min = 0.0_f32;
        let mut gamma_max = 0.0_f32;
        let mut gamma_count = 0_u32;

        for (index, &value) in ramp.iter().enumerate().take(255).skip(1) {
            let value = u32::from(value);
            if value < first || value > last {
                return false;
            }

            let offset = value - first;
            if offset == 0 {
                continue;
            }

            let x = (index as f64 / 255.0) as f32;
            let y = offset as f32 / range;
            let log_x = x.ln();
            let log_y = y.ln();
            let gamma = log_y / log_x;
            let error = -log_x * 128.0 / (offset as f32 * log_x * log_x);

            if gamma_count == 0 || gamma_min > gamma + error {
                gamma_min = gamma + error;
            }
            if gamma_count == 0 || gamma_max < gamma - error {
                gamma_max = gamma - error;
            }
            gamma_sum += gamma;
            gamma_count += 1;
        }

        if gamma_count == 0 {
            return false;
        }

        let average_gamma = gamma_sum / gamma_count as f32;
        if gamma_max - gamma_min > 12.8 || average_gamma < 0.2 {
            return false;
        }
    }

    true
}

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;
