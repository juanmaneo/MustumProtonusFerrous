//! Public integration tests for Wine's `NtQueryEvent` basic-information query.

use mpf_ntdll::ntstatus::{STATUS_INFO_LENGTH_MISMATCH, STATUS_INVALID_INFO_CLASS};
use mpf_ntdll::sync::{
    wait_multiple, Event, EventBasicInformation, EventKind, SyncError, WaitOutcome, Waitable,
    EVENT_BASIC_INFORMATION_CLASS, EVENT_BASIC_INFORMATION_SIZE,
};

const BASIC: usize = EVENT_BASIC_INFORMATION_SIZE;

#[test]
fn basic_information_tracks_event_state_transitions() {
    let mut notification = Event::new(EventKind::Notification, false);
    let query = |event: &Event, return_length: Option<&mut usize>| {
        event.query_basic_information(EVENT_BASIC_INFORMATION_CLASS, BASIC, return_length)
    };
    let mut return_length = usize::MAX;

    assert_eq!(
        query(&notification, Some(&mut return_length)),
        Ok(EventBasicInformation {
            event_type: EventKind::Notification,
            event_state: false,
        })
    );
    assert_eq!(return_length, BASIC);

    assert!(!notification.set());
    assert!(
        query(&notification, None)
            .expect("the basic query is valid")
            .event_state
    );

    assert!(notification.pulse());
    assert!(
        !query(&notification, Some(&mut return_length))
            .expect("the basic query is valid")
            .event_state
    );
    assert_eq!(return_length, BASIC);

    assert!(!notification.set());
    assert!(notification.reset());
    assert!(
        !query(&notification, Some(&mut return_length))
            .expect("the basic query is valid")
            .event_state
    );
    assert_eq!(return_length, BASIC);

    let mut synchronization = Event::new(EventKind::Synchronization, true);
    let consumed = wait_multiple(
        &mut [Waitable::Event(&mut synchronization)],
        false,
        mpf_ntdll::sync::ThreadId(1),
    );
    assert_eq!(consumed, Ok(Some(WaitOutcome::Signaled(0))));
    assert_eq!(
        synchronization
            .query_basic_information(EVENT_BASIC_INFORMATION_CLASS, BASIC, None)
            .expect("the basic query is valid"),
        EventBasicInformation {
            event_type: EventKind::Synchronization,
            event_state: false,
        }
    );
}

#[test]
fn query_checks_information_class_before_exact_buffer_length() {
    let event = Event::new(EventKind::Notification, true);

    let mut return_length = usize::MAX;
    let error = event
        .query_basic_information(u32::MAX, 0, Some(&mut return_length))
        .expect_err("an unsupported class is rejected before the buffer length");
    assert_eq!(error, SyncError::InvalidInfoClass);
    assert_eq!(error.status(), STATUS_INVALID_INFO_CLASS);
    assert_eq!(return_length, usize::MAX);

    for buffer_length in [0, BASIC - 1, BASIC + 1] {
        let error = event
            .query_basic_information(
                EVENT_BASIC_INFORMATION_CLASS,
                buffer_length,
                Some(&mut return_length),
            )
            .expect_err("Wine requires the exact basic-information size");
        assert_eq!(error, SyncError::InfoLengthMismatch);
        assert_eq!(error.status(), STATUS_INFO_LENGTH_MISMATCH);
        assert_eq!(return_length, usize::MAX);
    }

    assert!(
        event.is_signaled(),
        "queries and validation failures do not mutate events"
    );
}
