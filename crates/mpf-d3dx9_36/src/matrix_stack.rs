//! `ID3DXMatrixStack` of Wine's `dlls/d3dx9_36/math.c`, as a plain Rust value. The C object is a
//! COM interface over a growable array whose last element is the top. Here the top is held
//! apart from the entries beneath it, so every operation works on a value and cannot index out
//! of range. Each method follows the C method of the same name.

use crate::{Matrix, Vec3};

/// An `ID3DXMatrixStack`, starting with the identity as its only element.
#[derive(Clone, Debug, PartialEq)]
pub struct MatrixStack {
    top: Matrix,
    below: Vec<Matrix>,
}

impl Default for MatrixStack {
    fn default() -> Self {
        Self::new()
    }
}

impl MatrixStack {
    /// `D3DXCreateMatrixStack`.
    pub fn new() -> Self {
        Self {
            top: Matrix::identity(),
            below: Vec::new(),
        }
    }

    /// `GetTop`. The matrix is returned by value, so the caller cannot change the stack through it.
    pub fn top(&self) -> Matrix {
        self.top
    }

    /// `LoadIdentity`.
    pub fn load_identity(&mut self) {
        self.top = Matrix::identity();
    }

    /// `LoadMatrix`.
    pub fn load_matrix(&mut self, m: Matrix) {
        self.top = m;
    }

    /// `MultMatrix`: the top becomes `top * m`.
    pub fn mult_matrix(&mut self, m: Matrix) {
        self.top = self.top.multiply(m);
    }

    /// `MultMatrixLocal`: the top becomes `m * top`.
    pub fn mult_matrix_local(&mut self, m: Matrix) {
        self.top = m.multiply(self.top);
    }

    /// `Pop`. Popping the base element succeeds but does nothing, as in C.
    pub fn pop(&mut self) {
        if let Some(m) = self.below.pop() {
            self.top = m;
        }
    }

    /// `Push`: a copy of the top becomes the new top.
    pub fn push(&mut self) {
        self.below.push(self.top);
    }

    /// `RotateAxis`.
    pub fn rotate_axis(&mut self, v: Vec3, angle: f32) {
        self.mult_matrix(Matrix::rotation_axis(v, angle));
    }

    /// `RotateAxisLocal`.
    pub fn rotate_axis_local(&mut self, v: Vec3, angle: f32) {
        self.mult_matrix_local(Matrix::rotation_axis(v, angle));
    }

    /// `RotateYawPitchRoll`. `x` is the yaw, `y` the pitch and `z` the roll.
    pub fn rotate_yaw_pitch_roll(&mut self, x: f32, y: f32, z: f32) {
        self.mult_matrix(Matrix::rotation_yaw_pitch_roll(x, y, z));
    }

    /// `RotateYawPitchRollLocal`. `x` is the yaw, `y` the pitch and `z` the roll.
    pub fn rotate_yaw_pitch_roll_local(&mut self, x: f32, y: f32, z: f32) {
        self.mult_matrix_local(Matrix::rotation_yaw_pitch_roll(x, y, z));
    }

    /// `Scale`.
    pub fn scale(&mut self, x: f32, y: f32, z: f32) {
        self.mult_matrix(Matrix::scaling(x, y, z));
    }

    /// `ScaleLocal`.
    pub fn scale_local(&mut self, x: f32, y: f32, z: f32) {
        self.mult_matrix_local(Matrix::scaling(x, y, z));
    }

    /// `Translate`.
    pub fn translate(&mut self, x: f32, y: f32, z: f32) {
        self.mult_matrix(Matrix::translation(x, y, z));
    }

    /// `TranslateLocal`.
    pub fn translate_local(&mut self, x: f32, y: f32, z: f32) {
        self.mult_matrix_local(Matrix::translation(x, y, z));
    }
}
