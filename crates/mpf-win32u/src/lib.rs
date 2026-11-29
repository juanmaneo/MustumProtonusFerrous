//! Portable GDI affine inversion (`DC_InvertXform`, Wine `win32u/dc.c`).
//! Device contexts and user/GDI syscall dispatch are not implemented.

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

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;
