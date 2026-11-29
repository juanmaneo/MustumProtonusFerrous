use super::*;

#[test]
fn rejects_singular_and_near_singular_transforms() {
    let xform = Xform {
        m11: 1.,
        m12: 0.,
        m21: 0.,
        m22: 0.,
        dx: 2.,
        dy: 3.,
    };
    for m22 in [-1e-13, 0., 1e-13] {
        assert_eq!((Xform { m22, ..xform }).inverse(), None);
    }
    assert!((Xform {
        m22: 1e-11,
        ..xform
    })
    .inverse()
    .is_some());
}
