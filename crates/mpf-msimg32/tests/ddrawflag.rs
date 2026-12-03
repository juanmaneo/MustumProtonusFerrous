//! `vSetDdrawflag` through the public API. Vectors from the verbatim Wine C body.

use mpf_msimg32::{v_set_ddrawflag, ERROR_CALL_NOT_IMPLEMENTED};

#[test]
fn constant_matches_winerror_h() {
    assert_eq!(ERROR_CALL_NOT_IMPLEMENTED, 120);
}

#[test]
fn overwrites_any_prior_last_error_and_is_idempotent() {
    for prior in [0, 1, 5, 87, 120, i32::MAX as u32, 1 << 31, u32::MAX] {
        let mut last_error = prior;
        v_set_ddrawflag(&mut last_error);
        assert_eq!(last_error, 120, "prior {prior}: must become 120");
        v_set_ddrawflag(&mut last_error);
        assert_eq!(last_error, 120, "prior {prior}: second call must keep 120");
    }
}
