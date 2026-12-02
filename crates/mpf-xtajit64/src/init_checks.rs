//! Tests for Wine's initialization exports.

use crate::{process_init, thread_init, STATUS_SUCCESS};

#[test]
fn process_init_returns_success() {
    assert_eq!(
        process_init(),
        STATUS_SUCCESS,
        "process initialization should succeed"
    );
}

#[test]
fn thread_init_returns_success() {
    assert_eq!(
        thread_init(),
        STATUS_SUCCESS,
        "thread initialization should succeed"
    );
}
