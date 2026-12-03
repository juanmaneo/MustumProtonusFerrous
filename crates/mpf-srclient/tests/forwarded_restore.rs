use mpf_srclient::{sr_set_restore_point_a, sr_set_restore_point_w, StateMgrStatus};

#[test]
fn ansi_forward_sets_status_and_preserves_last_error() {
    let mut status = StateMgrStatus { n_status: 42 };
    let outcome = sr_set_restore_point_a(&mut status);
    assert_eq!(
        status.n_status, 0,
        "the ANSI forward should set success status"
    );
    assert!(!outcome.ret, "the ANSI forward should return FALSE");
    assert_eq!(
        outcome.last_error, None,
        "the ANSI forward should leave last error unchanged"
    );
}

#[test]
fn wide_forward_sets_status_and_preserves_last_error() {
    let mut status = StateMgrStatus { n_status: u32::MAX };
    let outcome = sr_set_restore_point_w(&mut status);
    assert_eq!(
        status.n_status, 0,
        "the wide forward should set success status"
    );
    assert!(!outcome.ret, "the wide forward should return FALSE");
    assert_eq!(
        outcome.last_error, None,
        "the wide forward should leave last error unchanged"
    );
}
