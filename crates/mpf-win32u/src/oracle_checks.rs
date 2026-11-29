use super::*;

#[test]
fn inverts_translation_and_a_linear_transform_with_negative_determinant() {
    let src = Xform {
        m11: 0.,
        m12: 4.,
        m21: 2.,
        m22: 0.,
        dx: 16.,
        dy: -12.,
    };
    let inverse = Xform {
        m11: 0.,
        m12: 0.5,
        m21: 0.25,
        m22: 0.,
        dx: 3.,
        dy: -8.,
    };
    assert_eq!(src.inverse(), Some(inverse));
    assert_eq!(inverse.inverse(), Some(src));
}
