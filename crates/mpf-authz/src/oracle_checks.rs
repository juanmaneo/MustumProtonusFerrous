//! Source-seeded test vectors for the seven `authz.c` stubs.
//!
//! Runtime behavior is independently checked against the installed Wine 11.22 DLL by
//! `tests/live_oracle.rs`; this module's compact rows exercise the model across prior last-error
//! states derived from the source's unconditional `SetLastError` and `return FALSE`.

use super::*;

/// `(prior last error, expected return, expected last error)` for oracle rows 01-03.
const ROWS: [(u32, bool, u32); 3] = [(0, false, 120), (5, false, 120), (0xffff_ffff, false, 120)];

fn check_rows(export: fn(&mut u32) -> bool) {
    for (prior, ret, last_error) in ROWS {
        let mut slot = prior;
        assert_eq!(export(&mut slot), ret, "return for prior {prior}");
        assert_eq!(slot, last_error, "last error for prior {prior}");
    }
}

#[test]
fn oracle_authz_initialize_resource_manager_rows() {
    // oracle rows 01-03
    check_rows(authz_initialize_resource_manager);
}

#[test]
fn oracle_authz_free_resource_manager_rows() {
    // oracle rows 04-06
    check_rows(authz_free_resource_manager);
}

#[test]
fn oracle_authz_install_security_event_source_rows() {
    // oracle rows 07-09
    check_rows(authz_install_security_event_source);
}

#[test]
fn oracle_authz_access_check_rows() {
    // oracle rows 10-12
    check_rows(authz_access_check);
}

#[test]
fn oracle_authz_free_context_rows() {
    // oracle rows 13-15
    check_rows(authz_free_context);
}

#[test]
fn oracle_authz_initialize_context_from_sid_rows() {
    // oracle rows 16-18
    check_rows(authz_initialize_context_from_sid);
}

#[test]
fn oracle_authz_initialize_context_from_token_rows() {
    // oracle rows 19-21
    check_rows(authz_initialize_context_from_token);
}
