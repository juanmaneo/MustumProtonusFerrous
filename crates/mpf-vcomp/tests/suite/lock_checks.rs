//! The `test_omp_test_lock` and `test_omp_test_nest_lock` rows of Wine's
//! `dlls/vcomp/tests/vcomp.c`, applied to `mpf_vcomp::lock`. The `todo_wine` rows of the init-lock
//! tests are left out, because Wine marks them as known failures.

use mpf_vcomp::lock::{Acquire, LockError, OmpLock};

const MAIN: u32 = 1;
const OTHER: u32 = 2;

#[test]
fn test_lock_succeeds_once_then_fails_for_the_holder() {
    let mut lock = OmpLock::new();
    assert!(lock.test(MAIN));
    assert!(!lock.test(MAIN));
    assert_eq!(lock.owner(), Some(MAIN));
}

#[test]
fn test_lock_fails_for_another_thread_while_held() {
    let mut lock = OmpLock::new();
    assert!(lock.test(MAIN));
    assert!(!lock.test(OTHER));
    assert_eq!(lock.owner(), Some(MAIN));
}

#[test]
fn unset_frees_the_lock_for_test() {
    let mut lock = OmpLock::new();
    assert!(lock.test(MAIN));
    assert_eq!(lock.unset(MAIN), Ok(()));
    assert_eq!(lock.owner(), None);
    assert!(lock.test(OTHER));
}

#[test]
fn test_nest_lock_counts_recursive_acquires() {
    let mut lock = OmpLock::new();
    assert_eq!(lock.set_nest(MAIN), Acquire::Acquired);
    assert_eq!(lock.set_nest(MAIN), Acquire::Acquired);
    assert_eq!(lock.unset_nest(MAIN), Ok(1));
    assert_eq!(lock.unset_nest(MAIN), Ok(0));
    assert_eq!(lock.owner(), None);

    assert_eq!(lock.test_nest(MAIN), 1);
    assert_eq!(lock.test_nest(MAIN), 2);
    assert_eq!(lock.test_nest(MAIN), 3);
}

#[test]
fn test_nest_lock_is_zero_for_another_thread_while_held() {
    let mut lock = OmpLock::new();
    assert_eq!(lock.test_nest(MAIN), 1);
    assert_eq!(lock.test_nest(OTHER), 0);
    assert_eq!(lock.owner(), Some(MAIN));
}

#[test]
fn set_lock_on_a_lock_the_caller_holds_is_an_error() {
    let mut lock = OmpLock::new();
    assert_eq!(lock.set(MAIN), Ok(Acquire::Acquired));
    assert_eq!(lock.set(MAIN), Err(LockError::HeldBySelf));
}

#[test]
fn set_lock_by_another_thread_reports_blocked_and_keeps_the_owner() {
    let mut lock = OmpLock::new();
    assert_eq!(lock.set(MAIN), Ok(Acquire::Acquired));
    assert_eq!(lock.set(OTHER), Ok(Acquire::Blocked));
    assert_eq!(lock.owner(), Some(MAIN));
}

#[test]
fn unset_by_a_thread_that_does_not_hold_the_lock_is_an_error() {
    let mut lock = OmpLock::new();
    assert_eq!(lock.unset(MAIN), Err(LockError::NotOwner));
    assert_eq!(lock.unset_nest(MAIN), Err(LockError::NotOwner));
    assert!(lock.test(MAIN));
    assert_eq!(lock.unset(OTHER), Err(LockError::NotOwner));
    assert_eq!(lock.owner(), Some(MAIN));
}
