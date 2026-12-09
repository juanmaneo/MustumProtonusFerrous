//! Integration tests for `mpf_ntdll::sync`.
//!
//! The `test_*` functions are ported from Wine's `dlls/ntdll/tests/sync.c`:
//! `test_event`, `test_keyed_events` (object-type rows only), `test_mutant`,
//! `test_semaphore` and `test_wait_on_address`. The other tests check the
//! state rules that these cases rely on. Wine cases that need threads, the
//! server, handles or the object namespace are not ported. See the module
//! docs of `mpf_ntdll::sync` for the list.

use mpf_ntdll::ntstatus::{
    STATUS_ABANDONED_WAIT_0, STATUS_INVALID_PARAMETER, STATUS_INVALID_PARAMETER_1,
    STATUS_MUTANT_LIMIT_EXCEEDED, STATUS_MUTANT_NOT_OWNED, STATUS_OBJECT_TYPE_MISMATCH,
    STATUS_SEMAPHORE_LIMIT_EXCEEDED,
};
use mpf_ntdll::sync::{
    wait_multiple, would_block_on_address, Event, EventKind, Mutex, ObjectType, Semaphore,
    SyncError, ThreadId, WaitOutcome, Waitable, MAXIMUM_WAIT_OBJECTS,
};

const OWNER: ThreadId = ThreadId(1);
const OTHER: ThreadId = ThreadId(2);

fn notification_events(count: usize, signaled: bool) -> Vec<Event> {
    (0..count)
        .map(|_| Event::new(EventKind::Notification, signaled))
        .collect()
}

#[test]
fn test_event() {
    let mut event = Event::new(EventKind::Notification, false);
    assert_eq!(event.kind(), EventKind::Notification);
    assert!(!event.is_signaled());

    assert!(!event.pulse());
    assert!(!event.is_signaled());
    assert!(!event.set());
    assert!(event.set());
    assert!(event.reset());
    assert!(!event.reset());
    assert!(!event.pulse());
    assert!(!event.set());
    assert!(event.pulse());
    assert!(!event.is_signaled());

    let mut boosted = Event::new(EventKind::Synchronization, false);
    boosted.set_event_boost_priority();
    assert!(boosted.is_signaled());
}

#[test]
fn test_event_auto_reset_is_consumed_by_wait() {
    let mut auto = Event::new(EventKind::Synchronization, true);
    let taken = wait_multiple(&mut [Waitable::Event(&mut auto)], false, OWNER);
    assert_eq!(taken, Ok(Some(WaitOutcome::Signaled(0))));
    assert!(!auto.is_signaled());

    let mut manual = Event::new(EventKind::Notification, true);
    for _ in 0..2 {
        let satisfied = wait_multiple(&mut [Waitable::Event(&mut manual)], false, OWNER);
        assert_eq!(satisfied, Ok(Some(WaitOutcome::Signaled(0))));
    }
    assert!(manual.is_signaled());
}

#[test]
fn test_event_invalid_type() {
    assert_eq!(EventKind::try_from(0u32), Ok(EventKind::Notification));
    assert_eq!(EventKind::try_from(1u32), Ok(EventKind::Synchronization));

    let err = EventKind::try_from(2u32);
    assert_eq!(err, Err(SyncError::InvalidParameter));
    let status = err.expect_err("2 is not an event type").status();
    assert_eq!(status, STATUS_INVALID_PARAMETER);
}

#[test]
fn test_keyed_events() {
    assert_eq!(
        ObjectType::KeyedEvent.require(ObjectType::Event),
        Err(SyncError::ObjectTypeMismatch)
    );
    assert_eq!(
        ObjectType::Event.require(ObjectType::KeyedEvent),
        Err(SyncError::ObjectTypeMismatch)
    );
    assert_eq!(
        ObjectType::KeyedEvent.require(ObjectType::KeyedEvent),
        Ok(())
    );

    let status = ObjectType::KeyedEvent
        .require(ObjectType::Event)
        .expect_err("keyed event is not an event")
        .status();
    assert_eq!(status, STATUS_OBJECT_TYPE_MISMATCH);
}

#[test]
fn test_mutant() {
    let mut mutex = Mutex::new(Some(OWNER));
    assert_eq!(mutex.current_count(), 0);
    assert!(mutex.is_owned_by(OWNER));
    assert!(!mutex.is_abandoned());

    let blocked = wait_multiple(&mut [Waitable::Mutex(&mut mutex)], false, OTHER);
    assert_eq!(blocked, Ok(None));
    assert!(mutex.is_owned_by(OWNER));
    assert_eq!(mutex.current_count(), 0);

    let recursive = wait_multiple(&mut [Waitable::Mutex(&mut mutex)], false, OWNER);
    assert_eq!(recursive, Ok(Some(WaitOutcome::Signaled(0))));
    assert_eq!(mutex.current_count(), -1);

    assert_eq!(mutex.release(OWNER), Ok(-1));
    assert_eq!(mutex.release(OWNER), Ok(0));
    assert_eq!(mutex.current_count(), 1);
    assert!(!mutex.is_owned_by(OWNER));
}

#[test]
fn test_mutant_abandoned() {
    let mut mutex = Mutex::new(Some(OWNER));
    assert_eq!(mutex.release(OWNER), Ok(0));

    let taken = wait_multiple(&mut [Waitable::Mutex(&mut mutex)], false, OTHER);
    assert_eq!(taken, Ok(Some(WaitOutcome::Signaled(0))));
    assert!(mutex.abandon(OTHER));
    assert_eq!(mutex.current_count(), 1);
    assert!(!mutex.is_owned_by(OTHER));
    assert!(mutex.is_abandoned());

    let abandoned = wait_multiple(&mut [Waitable::Mutex(&mut mutex)], false, OWNER)
        .expect("a free mutant satisfies the wait")
        .expect("the abandoned mutant is reported");
    assert_eq!(abandoned, WaitOutcome::Abandoned(0));
    assert_eq!(abandoned.status(), STATUS_ABANDONED_WAIT_0);
    assert_eq!(mutex.current_count(), 0);
    assert!(mutex.is_owned_by(OWNER));
    assert!(!mutex.is_abandoned());
}

#[test]
fn test_mutant_release_not_owned() {
    let mut mutex = Mutex::new(Some(OWNER));
    let err = mutex.release(OTHER);
    assert_eq!(err, Err(SyncError::MutantNotOwned));
    let status = err.expect_err("non-owner release fails").status();
    assert_eq!(status, STATUS_MUTANT_NOT_OWNED);
    assert_eq!(mutex.current_count(), 0);
    assert!(mutex.is_owned_by(OWNER));

    let mut free = Mutex::new(None);
    assert_eq!(free.release(OWNER), Err(SyncError::MutantNotOwned));
    assert_eq!(free.current_count(), 1);
}

#[test]
fn mutant_abandon_by_non_owner_is_noop() {
    let mut mutex = Mutex::new(Some(OWNER));
    assert!(!mutex.abandon(OTHER));
    assert!(mutex.is_owned_by(OWNER));
    assert_eq!(mutex.current_count(), 0);
    assert!(!mutex.is_abandoned());
}

#[test]
fn test_semaphore() {
    assert_eq!(Semaphore::new(2, 1), Err(SyncError::InvalidParameter));
    assert_eq!(Semaphore::new(-1, 2), Err(SyncError::InvalidParameter));
    assert_eq!(Semaphore::new(0, 0), Err(SyncError::InvalidParameter));

    let mut semaphore = Semaphore::new(1, 2).expect("1 <= 2 is a valid semaphore");
    assert_eq!(semaphore.current_count(), 1);
    assert_eq!(semaphore.maximum_count(), 2);

    let taken = wait_multiple(&mut [Waitable::Semaphore(&mut semaphore)], false, OWNER);
    assert_eq!(taken, Ok(Some(WaitOutcome::Signaled(0))));
    assert_eq!(semaphore.current_count(), 0);

    let blocked = wait_multiple(&mut [Waitable::Semaphore(&mut semaphore)], false, OWNER);
    assert_eq!(blocked, Ok(None));

    assert_eq!(semaphore.release(-1), Err(SyncError::InvalidParameter));
    assert_eq!(semaphore.release(0), Err(SyncError::InvalidParameter));

    let over = semaphore.release(3);
    assert_eq!(over, Err(SyncError::SemaphoreLimitExceeded));
    let status = over.expect_err("3 exceeds the maximum").status();
    assert_eq!(status, STATUS_SEMAPHORE_LIMIT_EXCEEDED);
    assert_eq!(semaphore.current_count(), 0);

    assert_eq!(semaphore.release(1), Ok(0));
    assert_eq!(semaphore.release(1), Ok(1));
    assert_eq!(semaphore.release(1), Err(SyncError::SemaphoreLimitExceeded));
    assert_eq!(semaphore.current_count(), 2);
    assert_eq!(semaphore.maximum_count(), 2);
}

#[test]
fn semaphore_release_overflow_is_limit_error() {
    let mut semaphore = Semaphore::new(1, i32::MAX).expect("1 <= i32::MAX is valid");
    assert_eq!(
        semaphore.release(i32::MAX),
        Err(SyncError::SemaphoreLimitExceeded)
    );
    assert_eq!(semaphore.current_count(), 1);
}

#[test]
fn test_wait_on_address() {
    assert_eq!(
        would_block_on_address(5, 0, 0),
        Err(SyncError::InvalidParameter)
    );
    assert_eq!(
        would_block_on_address(0, 0, 0),
        Err(SyncError::InvalidParameter)
    );
    assert_eq!(would_block_on_address(8, 0, 0), Ok(true));
    assert_eq!(would_block_on_address(8, 0, 1), Ok(false));

    for (size, bits) in [(1usize, 8u32), (2, 16), (4, 32)] {
        assert_eq!(would_block_on_address(size, 0, u64::MAX << bits), Ok(true));
        assert_eq!(
            would_block_on_address(size * 2, 0, u64::MAX << bits),
            Ok(false)
        );
    }
}

#[test]
fn would_block_low_bytes_only() {
    assert_eq!(would_block_on_address(1, 0x100, 0x200), Ok(true));
    assert_eq!(would_block_on_address(2, 0x100, 0x200), Ok(false));
}

#[test]
fn wait_multiple_any_takes_first_signaled_only() {
    let mut manual = Event::new(EventKind::Notification, true);
    let mut auto = Event::new(EventKind::Synchronization, true);
    let outcome = wait_multiple(
        &mut [Waitable::Event(&mut manual), Waitable::Event(&mut auto)],
        false,
        OWNER,
    );
    assert_eq!(outcome, Ok(Some(WaitOutcome::Signaled(0))));
    assert!(manual.is_signaled());
    assert!(auto.is_signaled());
}

#[test]
fn wait_multiple_any_skips_unsignaled() {
    let mut first = Event::new(EventKind::Synchronization, false);
    let mut second = Event::new(EventKind::Synchronization, true);
    let outcome = wait_multiple(
        &mut [Waitable::Event(&mut first), Waitable::Event(&mut second)],
        false,
        OWNER,
    );
    assert_eq!(outcome, Ok(Some(WaitOutcome::Signaled(1))));
    assert!(!first.is_signaled());
    assert!(!second.is_signaled());
}

#[test]
fn wait_multiple_all_requires_all_signaled() {
    let mut event = Event::new(EventKind::Synchronization, true);
    let mut blocker = Event::new(EventKind::Notification, false);
    let blocked = wait_multiple(
        &mut [Waitable::Event(&mut event), Waitable::Event(&mut blocker)],
        true,
        OWNER,
    );
    assert_eq!(blocked, Ok(None));
    assert!(event.is_signaled());

    blocker.set();
    let satisfied = wait_multiple(
        &mut [Waitable::Event(&mut event), Waitable::Event(&mut blocker)],
        true,
        OWNER,
    );
    assert_eq!(satisfied, Ok(Some(WaitOutcome::Signaled(0))));
    assert!(!event.is_signaled());
    assert!(blocker.is_signaled());
}

#[test]
fn wait_multiple_all_consumes_semaphore_only_after_every_object_is_signaled() {
    let mut semaphore = Semaphore::new(1, 1).expect("one available unit is valid");
    let mut event = Event::new(EventKind::Notification, false);
    let blocked = wait_multiple(
        &mut [
            Waitable::Semaphore(&mut semaphore),
            Waitable::Event(&mut event),
        ],
        true,
        OWNER,
    );
    assert_eq!(
        blocked,
        Ok(None),
        "wait-all should remain blocked while the event is clear"
    );
    assert_eq!(
        semaphore.current_count(),
        1,
        "a blocked wait-all should not consume the available semaphore unit"
    );

    assert!(!event.set(), "the notification event should start clear");
    let satisfied = wait_multiple(
        &mut [
            Waitable::Semaphore(&mut semaphore),
            Waitable::Event(&mut event),
        ],
        true,
        OWNER,
    )
    .expect("the ready wait-all should succeed")
    .expect("both objects are signaled");
    assert_eq!(
        satisfied,
        WaitOutcome::Signaled(0),
        "wait-all reports the first object index"
    );
    assert_eq!(
        semaphore.current_count(),
        0,
        "a satisfied wait-all should consume one semaphore unit"
    );
    assert!(
        event.is_signaled(),
        "a notification event remains signaled after satisfying a wait"
    );
}

#[test]
fn wait_multiple_all_reports_abandoned() {
    let mut mutex = Mutex::new(Some(OWNER));
    assert!(mutex.abandon(OWNER));
    let mut event = Event::new(EventKind::Synchronization, true);
    let outcome = wait_multiple(
        &mut [Waitable::Mutex(&mut mutex), Waitable::Event(&mut event)],
        true,
        OTHER,
    );
    assert_eq!(outcome, Ok(Some(WaitOutcome::Abandoned(0))));
    assert!(mutex.is_owned_by(OTHER));
    assert!(!mutex.is_abandoned());
    assert!(!event.is_signaled());
}

#[test]
fn wait_multiple_all_blocked_by_other_owner_changes_nothing() {
    let mut mutex = Mutex::new(Some(OWNER));
    let mut event = Event::new(EventKind::Synchronization, true);
    let outcome = wait_multiple(
        &mut [Waitable::Mutex(&mut mutex), Waitable::Event(&mut event)],
        true,
        OTHER,
    );
    assert_eq!(outcome, Ok(None));
    assert!(mutex.is_owned_by(OWNER));
    assert_eq!(mutex.current_count(), 0);
    assert!(event.is_signaled());
}

#[test]
fn wait_multiple_rejects_bad_count() {
    assert_eq!(
        wait_multiple(&mut [], false, OWNER),
        Err(SyncError::InvalidWaitCount)
    );
    assert_eq!(
        wait_multiple(&mut [], true, OWNER),
        Err(SyncError::InvalidWaitCount)
    );

    let mut too_many = notification_events(MAXIMUM_WAIT_OBJECTS + 1, true);
    let mut too_many_waitables: Vec<Waitable> = too_many.iter_mut().map(Waitable::Event).collect();
    let rejected = wait_multiple(&mut too_many_waitables, false, OWNER);
    assert_eq!(rejected, Err(SyncError::InvalidWaitCount));
    let status = rejected.expect_err("65 objects is over the limit").status();
    assert_eq!(status, STATUS_INVALID_PARAMETER_1);
}

#[test]
fn wait_multiple_accepts_maximum_count_and_reports_last_index() {
    let mut events = notification_events(MAXIMUM_WAIT_OBJECTS, false);
    if let Some(last) = events.last_mut() {
        last.set();
    }
    let mut waitables: Vec<Waitable> = events.iter_mut().map(Waitable::Event).collect();
    let last_index = u8::try_from(MAXIMUM_WAIT_OBJECTS - 1).expect("63 fits in u8");
    let outcome = wait_multiple(&mut waitables, false, OWNER);
    assert_eq!(outcome, Ok(Some(WaitOutcome::Signaled(last_index))));
}

#[test]
fn wait_outcome_status_round_trip() {
    assert_eq!(WaitOutcome::Signaled(5).status(), 5);
    assert_eq!(WaitOutcome::Abandoned(5).status(), 0x85);
    assert_eq!(WaitOutcome::Signaled(5).index(), 5);
    assert_eq!(WaitOutcome::Abandoned(5).index(), 5);

    assert_eq!(WaitOutcome::from_status(5), Some(WaitOutcome::Signaled(5)));
    assert_eq!(
        WaitOutcome::from_status(0x85),
        Some(WaitOutcome::Abandoned(5))
    );
    assert_eq!(
        WaitOutcome::from_status(63),
        Some(WaitOutcome::Signaled(63))
    );
    assert_eq!(WaitOutcome::from_status(64), None);
    assert_eq!(WaitOutcome::from_status(0xC0), None);
    assert_eq!(WaitOutcome::from_status(0x101), None);
    assert_eq!(WaitOutcome::from_status(0x102), None);
}

#[test]
fn sync_error_statuses_match_wine() {
    assert_eq!(
        SyncError::InvalidParameter.status(),
        STATUS_INVALID_PARAMETER
    );
    assert_eq!(
        SyncError::InvalidWaitCount.status(),
        STATUS_INVALID_PARAMETER_1
    );
    assert_eq!(
        SyncError::ObjectTypeMismatch.status(),
        STATUS_OBJECT_TYPE_MISMATCH
    );
    assert_eq!(SyncError::MutantNotOwned.status(), STATUS_MUTANT_NOT_OWNED);
    assert_eq!(
        SyncError::MutantLimitExceeded.status(),
        STATUS_MUTANT_LIMIT_EXCEEDED
    );
    assert_eq!(
        SyncError::SemaphoreLimitExceeded.status(),
        STATUS_SEMAPHORE_LIMIT_EXCEEDED
    );
}

#[test]
fn sync_error_display_is_nonempty() {
    let errors = [
        SyncError::InvalidParameter,
        SyncError::InvalidWaitCount,
        SyncError::ObjectTypeMismatch,
        SyncError::MutantNotOwned,
        SyncError::MutantLimitExceeded,
        SyncError::SemaphoreLimitExceeded,
    ];
    for error in errors {
        assert!(!error.to_string().is_empty());
    }
}
