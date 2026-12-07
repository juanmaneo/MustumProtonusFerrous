//! `ID3DXMatrixStack` checks, following Wine's `test_matrix_stack` in
//! `dlls/d3dx9_36/tests/math.c`, plus the local and non-local forms of each method. The
//! expected tops are built with the `Matrix` operations in the order the C methods apply them.

use crate::common::set_matrix;
use mpf_d3dx9_36::{Matrix, MatrixStack, Vec3};

#[test]
fn new_and_default_start_at_identity() {
    assert_eq!(MatrixStack::new().top(), Matrix::identity());
    assert_eq!(MatrixStack::default().top(), Matrix::identity());
}

#[test]
fn wine_sequence() {
    let mat1 = set_matrix([
        1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0,
    ]);
    let mat2 = set_matrix([
        17.0, 18.0, 19.0, 20.0, 21.0, 22.0, 23.0, 24.0, 25.0, 26.0, 27.0, 28.0, 29.0, 30.0, 31.0,
        32.0,
    ]);

    let mut stack = MatrixStack::new();
    stack.pop();
    stack.push();
    assert_eq!(stack.top(), Matrix::identity());
    stack.push();
    stack.load_matrix(mat1);
    assert_eq!(stack.top(), mat1);
    stack.push();
    assert_eq!(stack.top(), mat1);
    stack.load_matrix(mat2);
    assert_eq!(stack.top(), mat2);
    stack.push();
    assert_eq!(stack.top(), mat2);
    stack.load_identity();
    assert_eq!(stack.top(), Matrix::identity());
    stack.pop();
    assert_eq!(stack.top(), mat2);
    stack.pop();
    assert_eq!(stack.top(), mat1);
    stack.pop();
    assert_eq!(stack.top(), Matrix::identity());
    stack.pop();
    assert_eq!(stack.top(), Matrix::identity());
}

#[test]
fn pop_at_base_keeps_top() {
    let a = Matrix::rotation_x(0.25);
    let mut stack = MatrixStack::new();
    stack.load_matrix(a);
    stack.pop();
    assert_eq!(stack.top(), a);
}

#[test]
fn push_copies_top() {
    let a = Matrix::rotation_x(0.25);
    let mut stack = MatrixStack::new();
    stack.load_matrix(a);
    stack.push();
    stack.load_identity();
    assert_eq!(stack.top(), Matrix::identity());
    stack.pop();
    assert_eq!(stack.top(), a);
}

#[test]
fn clone_debug_and_equality() {
    let mut stack = MatrixStack::default();
    stack.push();
    stack.translate(1.0, 2.0, 3.0);
    let copy = stack.clone();
    assert_eq!(copy, stack);
    assert!(format!("{stack:?}").contains("MatrixStack"));
}

#[test]
fn mult_matrix_and_local() {
    let a = Matrix::translation(1.0, 2.0, 3.0);
    let b = Matrix::scaling(2.0, 3.0, 4.0);
    let mut stack = MatrixStack::new();
    stack.load_matrix(a);
    stack.mult_matrix(b);
    assert_eq!(stack.top(), a.multiply(b));
    stack.mult_matrix_local(b);
    assert_eq!(stack.top(), b.multiply(a.multiply(b)));
}

#[test]
fn transforms_apply_on_either_side_of_the_top() {
    let axis = Vec3 {
        x: 1.0,
        y: -3.0,
        z: 7.0,
    };
    let base = Matrix::rotation_x(0.25);
    let stack_on_base = || {
        let mut stack = MatrixStack::new();
        stack.load_matrix(base);
        stack
    };

    let rotation = Matrix::rotation_axis(axis, 0.7);
    let mut stack = stack_on_base();
    stack.rotate_axis(axis, 0.7);
    assert_eq!(stack.top(), base.multiply(rotation));
    stack = stack_on_base();
    stack.rotate_axis_local(axis, 0.7);
    assert_eq!(stack.top(), rotation.multiply(base));

    let ypr = Matrix::rotation_yaw_pitch_roll(0.3, 0.4, 0.5);
    stack = stack_on_base();
    stack.rotate_yaw_pitch_roll(0.3, 0.4, 0.5);
    assert_eq!(stack.top(), base.multiply(ypr));
    stack = stack_on_base();
    stack.rotate_yaw_pitch_roll_local(0.3, 0.4, 0.5);
    assert_eq!(stack.top(), ypr.multiply(base));

    let scaling = Matrix::scaling(2.0, 3.0, 4.0);
    stack = stack_on_base();
    stack.scale(2.0, 3.0, 4.0);
    assert_eq!(stack.top(), base.multiply(scaling));
    stack = stack_on_base();
    stack.scale_local(2.0, 3.0, 4.0);
    assert_eq!(stack.top(), scaling.multiply(base));

    let translation = Matrix::translation(1.0, 2.0, 3.0);
    stack = stack_on_base();
    stack.translate(1.0, 2.0, 3.0);
    assert_eq!(stack.top(), base.multiply(translation));
    stack = stack_on_base();
    stack.translate_local(1.0, 2.0, 3.0);
    assert_eq!(stack.top(), translation.multiply(base));
}
