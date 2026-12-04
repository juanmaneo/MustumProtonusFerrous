//! Behavior checks derived from Wine 11.22 `dlls/qwave/main.c` and `tests/qos.c`.
//!
//! Wine's tests mark handle creation/close success and invalid-handle error checks
//! as `todo_wine`; these assertions intentionally match the implementation in
//! `main.c`, not the future behavior those tests anticipate.

use super::*;

fn version(major: u16, minor: u16) -> Option<QosVersion> {
    Some(QosVersion { major, minor })
}

#[test]
fn create_handle_returns_false_and_sets_source_selected_error() {
    let rows = [
        (None, false, ERROR_INVALID_PARAMETER),
        (None, true, ERROR_INVALID_PARAMETER),
        (version(1, 0), false, ERROR_INVALID_PARAMETER),
        (version(1, 0), true, ERROR_SERVICE_ALREADY_RUNNING),
        (version(0, 0), true, ERROR_INVALID_PARAMETER),
        (version(1, 5), true, ERROR_INVALID_PARAMETER),
        (version(2, 0), true, ERROR_INVALID_PARAMETER),
    ];

    for (version, handle_present, expected_error) in rows {
        let outcome = qos_create_handle_outcome(version, handle_present);
        assert!(!outcome.return_value, "version={version:?}");
        assert_eq!(outcome.last_error, LastErrorEffect::Set(expected_error));
        assert_eq!(outcome.last_error_after(0xdead_beef), expected_error);
    }
}

#[test]
fn add_socket_to_flow_ignores_arguments_but_sets_not_supported() {
    let rows = [
        QosAddSocketToFlowArgs {
            handle: 0,
            socket: 0,
            address: None,
            traffic_type: 0,
            flags: 0,
            flow_id: None,
        },
        QosAddSocketToFlowArgs {
            handle: usize::MAX,
            socket: usize::MAX,
            address: Some(usize::MAX),
            traffic_type: u32::MAX,
            flags: u32::MAX,
            flow_id: Some(usize::MAX),
        },
    ];

    for args in rows {
        let outcome = qos_add_socket_to_flow(args);
        assert!(!outcome.return_value);
        assert_eq!(
            outcome.last_error,
            LastErrorEffect::Set(ERROR_NOT_SUPPORTED)
        );
        assert_eq!(outcome.last_error_after(0xdead_beef), ERROR_NOT_SUPPORTED);
    }
}

#[test]
fn close_handle_returns_false_without_changing_last_error() {
    for handle in [0, 0xdead_beef, usize::MAX] {
        let outcome = qos_close_handle(handle);
        assert!(!outcome.return_value);
        assert_eq!(outcome.last_error, LastErrorEffect::Unchanged);
        assert_eq!(outcome.last_error_after(0xdead_beef), 0xdead_beef);
    }
}
