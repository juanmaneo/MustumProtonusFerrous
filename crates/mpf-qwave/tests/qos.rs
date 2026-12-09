//! Conformance cases seeded from Wine 11.22's `dlls/qwave/tests/qos.c`.
//!
//! Wine marks the `TRUE` result of a valid `QOSCreateHandle` and the handle
//! checks in `QOSCloseHandle` as `todo_wine`, because Wine does not implement
//! QOS handles yet. These cases assert the behaviour Wine 11.22 has today, so a
//! real implementation must update them deliberately.

use mpf_qwave::{
    qos_add_socket_to_flow, qos_close_handle, qos_create_handle_outcome, LastErrorEffect,
    QosAddSocketToFlowArgs, QosCallOutcome, QosVersion,
};

const ERROR_INVALID_PARAMETER: u32 = 87;
const ERROR_NOT_SUPPORTED: u32 = 50;
const ERROR_SERVICE_ALREADY_RUNNING: u32 = 1056;
const PRIOR_LAST_ERROR: u32 = 0xdead_beef;

fn version(major: u16, minor: u16) -> Option<QosVersion> {
    Some(QosVersion { major, minor })
}

fn assert_failure_with_error(outcome: QosCallOutcome, error: u32, what: &str) {
    assert!(!outcome.return_value, "{what}: should return FALSE");
    assert_eq!(
        outcome.last_error,
        LastErrorEffect::Set(error),
        "{what}: should set last error to {error}"
    );
}

#[test]
fn create_handle_rejects_null_version_and_handle() {
    let outcome = qos_create_handle_outcome(None, false);
    assert_failure_with_error(
        outcome,
        ERROR_INVALID_PARAMETER,
        "QOSCreateHandle(NULL, NULL)",
    );
}

#[test]
fn create_handle_rejects_missing_output_handle() {
    let outcome = qos_create_handle_outcome(version(1, 0), false);
    assert_failure_with_error(
        outcome,
        ERROR_INVALID_PARAMETER,
        "QOSCreateHandle(1.0, NULL)",
    );
}

#[test]
fn create_handle_rejects_version_zero_zero() {
    let outcome = qos_create_handle_outcome(version(0, 0), true);
    assert_failure_with_error(
        outcome,
        ERROR_INVALID_PARAMETER,
        "QOSCreateHandle(0.0, &handle)",
    );
}

#[test]
fn create_handle_rejects_unknown_minor_version() {
    let outcome = qos_create_handle_outcome(version(1, 5), true);
    assert_failure_with_error(
        outcome,
        ERROR_INVALID_PARAMETER,
        "QOSCreateHandle(1.5, &handle)",
    );
}

#[test]
fn create_handle_rejects_unknown_major_version() {
    let outcome = qos_create_handle_outcome(version(2, 0), true);
    assert_failure_with_error(
        outcome,
        ERROR_INVALID_PARAMETER,
        "QOSCreateHandle(2.0, &handle)",
    );
}

#[test]
fn create_handle_valid_version_returns_false_with_service_already_running() {
    // Wine's test expects TRUE here, which is todo_wine: Wine's placeholder
    // reports the service as already running and always returns FALSE.
    let outcome = qos_create_handle_outcome(version(1, 0), true);
    assert_failure_with_error(
        outcome,
        ERROR_SERVICE_ALREADY_RUNNING,
        "QOSCreateHandle(1.0, &handle)",
    );
}

#[test]
fn close_handle_null_returns_false_and_keeps_last_error() {
    let outcome = qos_close_handle(0);
    assert!(
        !outcome.return_value,
        "QOSCloseHandle(NULL) should return FALSE"
    );
    assert_eq!(
        outcome.last_error_after(PRIOR_LAST_ERROR),
        PRIOR_LAST_ERROR,
        "QOSCloseHandle(NULL) should leave last error unchanged"
    );
}

#[test]
fn close_handle_returns_false_and_keeps_last_error_for_any_value() {
    // Wine's test expects TRUE for a handle from QOSCreateHandle, which is
    // todo_wine: Wine's stub never returns TRUE.
    for handle in [0x1234_usize, 0xdead_beef] {
        let outcome = qos_close_handle(handle);
        assert!(
            !outcome.return_value,
            "QOSCloseHandle({handle:#x}) should return FALSE"
        );
        assert_eq!(
            outcome.last_error_after(PRIOR_LAST_ERROR),
            PRIOR_LAST_ERROR,
            "QOSCloseHandle({handle:#x}) should leave last error unchanged"
        );
    }
}

#[test]
fn add_socket_to_flow_is_not_supported() {
    let outcome = qos_add_socket_to_flow(QosAddSocketToFlowArgs {
        handle: 0x1234,
        socket: 4,
        address: None,
        traffic_type: 0,
        flags: 0,
        flow_id: None,
    });
    assert_failure_with_error(outcome, ERROR_NOT_SUPPORTED, "QOSAddSocketToFlow");
}
