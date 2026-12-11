//! Public-API runtime regressions derived from Wine 11.22 sources and live-probe observations.
//! These tests exercise host threads, not a Wine binary or the NT syscall ABI.

#![forbid(unsafe_code)]

use std::error::Error;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use mpf_ntdll::ntstatus::{
    STATUS_ABANDONED_WAIT_0, STATUS_ACCESS_DENIED, STATUS_INSUFFICIENT_RESOURCES,
    STATUS_INVALID_HANDLE, STATUS_INVALID_PARAMETER, STATUS_INVALID_PARAMETER_1,
    STATUS_MUTANT_NOT_OWNED, STATUS_OBJECT_TYPE_MISMATCH, STATUS_SEMAPHORE_LIMIT_EXCEEDED,
    STATUS_UNSUCCESSFUL, STATUS_WAIT_0,
};
use mpf_ntdll::runtime::{
    AccessMask, Runtime, RuntimeError, WaitMode, WaitResult, WaitTimeout, STATUS_TIMEOUT,
};
use mpf_ntdll::sync::{EventKind, SyncError, WaitOutcome, MAXIMUM_WAIT_OBJECTS};

const POLL: WaitTimeout = WaitTimeout::Finite(Duration::ZERO);
const BOUNDED: WaitTimeout = WaitTimeout::Finite(Duration::from_secs(3));
const CHANNEL_LIMIT: Duration = Duration::from_secs(4);

fn signaled(index: u8) -> WaitResult {
    WaitResult::Satisfied(WaitOutcome::Signaled(index))
}

fn assert_still_blocked(receiver: &Receiver<Result<WaitResult, RuntimeError>>) {
    assert_eq!(
        receiver.recv_timeout(Duration::from_millis(30)),
        Err(RecvTimeoutError::Timeout),
        "an unsatisfied wait must remain blocked, not return a model would-block result"
    );
}

#[test]
fn event_models_remain_shared_across_runtime_clones_and_duplicates() {
    let runtime = Runtime::new();
    let shared_runtime = runtime.clone();
    let event = runtime
        .create_event(EventKind::Notification, false, AccessMask::ALL)
        .expect("create manual-reset event");
    let duplicate = shared_runtime
        .duplicate(&event, AccessMask::ALL)
        .expect("duplicate event without copying state");
    assert_ne!(
        event.value(),
        duplicate.value(),
        "duplicate needs its own entry"
    );
    assert_eq!(event.value() % 4, 0, "handles are four-aligned");
    assert_ne!(event.value(), 0, "zero is not an allocated handle");
    assert_eq!(runtime.wait(&event, POLL), Ok(WaitResult::TimedOut));
    assert_eq!(shared_runtime.set_event(&duplicate), Ok(false));
    assert_eq!(runtime.set_event(&event), Ok(true));
    for _ in 0..2 {
        assert_eq!(runtime.wait(&event, POLL), Ok(signaled(0)));
        assert_eq!(shared_runtime.wait(&duplicate, POLL), Ok(signaled(0)));
    }
    runtime.close(&event).expect("close source entry only");
    assert_eq!(shared_runtime.reset_event(&duplicate), Ok(true));
    assert_eq!(runtime.reset_event(&duplicate), Ok(false));
    let information = runtime
        .query_event(&duplicate)
        .expect("query surviving object");
    assert_eq!(information.event_type, EventKind::Notification);
    assert!(
        !information.event_state,
        "reset through a duplicate changes live state"
    );
    shared_runtime.close(&duplicate).expect("close final entry");
    assert_eq!(
        runtime.query_event(&duplicate),
        Err(RuntimeError::InvalidHandle)
    );
}

#[test]
fn synchronization_event_consumes_once_across_all_handles() {
    let runtime = Runtime::default();
    let event = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("create initially signaled auto-reset event");
    let alias = runtime
        .duplicate(&event, AccessMask::ALL)
        .expect("duplicate event");
    assert_eq!(runtime.wait(&alias, POLL), Ok(signaled(0)));
    assert_eq!(runtime.wait(&event, POLL), Ok(WaitResult::TimedOut));
    assert_eq!(runtime.set_event(&event), Ok(false));
    assert_eq!(
        runtime.set_event(&alias),
        Ok(true),
        "event signals do not accumulate"
    );
    assert_eq!(runtime.wait(&event, POLL), Ok(signaled(0)));
    assert_eq!(runtime.wait(&alias, POLL), Ok(WaitResult::TimedOut));
}

#[test]
fn semaphore_units_and_limit_errors_use_one_live_model() {
    let runtime = Runtime::new();
    let semaphore = runtime
        .create_semaphore(1, 3, AccessMask::ALL)
        .expect("valid counts");
    let alias = runtime
        .duplicate(&semaphore, AccessMask::ALL)
        .expect("duplicate semaphore");
    assert_eq!(runtime.wait(&alias, POLL), Ok(signaled(0)));
    assert_eq!(
        runtime
            .query_semaphore(&semaphore)
            .expect("query shared count")
            .current_count,
        0
    );
    runtime.close(&semaphore).expect("alias preserves lifetime");
    assert_eq!(runtime.release_semaphore(&alias, 2), Ok(0));
    assert_eq!(
        runtime.release_semaphore(&alias, 2),
        Err(RuntimeError::Sync(SyncError::SemaphoreLimitExceeded))
    );
    assert_eq!(
        runtime.release_semaphore(&alias, i32::MAX),
        Err(RuntimeError::Sync(SyncError::SemaphoreLimitExceeded))
    );
    let information = runtime
        .query_semaphore(&alias)
        .expect("failed releases preserve count");
    assert_eq!(
        (information.current_count, information.maximum_count),
        (2, 3)
    );
    for _ in 0..2 {
        assert_eq!(runtime.wait(&alias, POLL), Ok(signaled(0)));
    }
    assert_eq!(runtime.wait(&alias, POLL), Ok(WaitResult::TimedOut));
    assert_eq!(runtime.release_semaphore(&alias, 1), Ok(0));
}

#[test]
fn semaphore_parameter_errors_precede_handle_validation() {
    let runtime = Runtime::new();
    for (initial, maximum) in [(-1, 1), (0, 0), (0, -1), (2, 1)] {
        assert!(
            matches!(
                runtime.create_semaphore(initial, maximum, AccessMask::ALL),
                Err(RuntimeError::Sync(SyncError::InvalidParameter))
            ),
            "semaphore creation must reject invalid count bounds"
        );
    }
    let closed = runtime
        .create_semaphore(0, 1, AccessMask::ALL)
        .expect("create semaphore");
    runtime.close(&closed).expect("close semaphore");
    for count in [0, -1, i32::MIN] {
        assert_eq!(
            runtime.release_semaphore(&closed, count),
            Err(RuntimeError::Sync(SyncError::InvalidParameter))
        );
    }
    assert_eq!(
        runtime.release_semaphore(&closed, 1),
        Err(RuntimeError::InvalidHandle)
    );
}

#[test]
fn rights_are_checked_per_entry_and_duplicates_cannot_escalate() {
    let runtime = Runtime::new();
    assert_eq!(AccessMask::ALL.bits(), 0x0010_0003);
    assert_eq!(AccessMask::from_bits(0x0010_0003), Ok(AccessMask::ALL));
    assert_eq!(
        AccessMask::from_bits(0x8000_0000),
        Err(RuntimeError::InvalidAccessMask)
    );
    assert!(AccessMask::ALL.contains(AccessMask::NONE));
    let event = runtime
        .create_event(EventKind::Notification, false, AccessMask::ALL)
        .expect("create event");
    let observer = runtime
        .duplicate(
            &event,
            AccessMask::QUERY_STATE.union(AccessMask::SYNCHRONIZE),
        )
        .expect("reduce rights");
    assert_eq!(
        runtime.set_event(&observer),
        Err(RuntimeError::AccessDenied)
    );
    assert_eq!(
        runtime.reset_event(&observer),
        Err(RuntimeError::AccessDenied)
    );
    assert!(
        !runtime
            .query_event(&observer)
            .expect("query is granted")
            .event_state
    );
    assert_eq!(runtime.wait(&observer, POLL), Ok(WaitResult::TimedOut));
    assert!(matches!(
        runtime.duplicate(&observer, AccessMask::ALL),
        Err(RuntimeError::AccessDenied)
    ));
    let modifier = runtime
        .duplicate(&event, AccessMask::MODIFY_STATE)
        .expect("modify-only entry");
    assert_eq!(
        runtime.query_event(&modifier),
        Err(RuntimeError::AccessDenied)
    );
    assert_eq!(
        runtime.wait(&modifier, POLL),
        Err(RuntimeError::AccessDenied)
    );
    assert_eq!(runtime.set_event(&modifier), Ok(false));
    let powerless = runtime
        .duplicate(&event, AccessMask::NONE)
        .expect("zero-rights entry");
    runtime
        .close(&powerless)
        .expect("close does not need rights");
    assert_eq!(
        runtime.wait(&observer, POLL),
        Ok(signaled(0)),
        "access failures must not consume or reset the event"
    );
}

#[test]
fn semaphore_and_mutant_query_and_modify_rights_are_enforced() {
    let runtime = Runtime::new();
    let semaphore = runtime
        .create_semaphore(1, 2, AccessMask::QUERY_STATE)
        .expect("query-only semaphore");
    assert_eq!(
        runtime.release_semaphore(&semaphore, 1),
        Err(RuntimeError::AccessDenied)
    );
    assert_eq!(
        runtime.wait(&semaphore, POLL),
        Err(RuntimeError::AccessDenied)
    );
    assert_eq!(
        runtime
            .query_semaphore(&semaphore)
            .expect("query permitted")
            .current_count,
        1
    );
    let modify_only = runtime
        .create_semaphore(0, 1, AccessMask::MODIFY_STATE)
        .expect("modify-only semaphore");
    assert_eq!(
        runtime.query_semaphore(&modify_only),
        Err(RuntimeError::AccessDenied)
    );
    assert_eq!(runtime.release_semaphore(&modify_only, 1), Ok(0));
    assert!(matches!(
        runtime.create_mutex(false, AccessMask::ALL),
        Err(RuntimeError::InvalidAccessMask)
    ));
    let mutex = runtime
        .create_mutex(true, AccessMask::NONE)
        .expect("owned mutant with no rights");
    assert_eq!(runtime.query_mutex(&mutex), Err(RuntimeError::AccessDenied));
    assert_eq!(runtime.wait(&mutex, POLL), Err(RuntimeError::AccessDenied));
    assert_eq!(
        runtime.release_mutex(&mutex),
        Ok(0),
        "ownership, not access bits, controls NtReleaseMutant"
    );
}

#[test]
fn type_mismatch_precedes_access_checks() {
    let runtime = Runtime::new();
    let semaphore = runtime
        .create_semaphore(0, 1, AccessMask::NONE)
        .expect("zero-rights semaphore");
    let event = runtime
        .create_event(EventKind::Notification, false, AccessMask::NONE)
        .expect("zero-rights event");
    let mismatch = Err(RuntimeError::Sync(SyncError::ObjectTypeMismatch));
    assert_eq!(runtime.set_event(&semaphore), mismatch);
    assert_eq!(runtime.reset_event(&semaphore), mismatch);
    assert_eq!(
        runtime.query_event(&semaphore),
        Err(RuntimeError::Sync(SyncError::ObjectTypeMismatch))
    );
    assert_eq!(
        runtime.release_semaphore(&event, 1),
        Err(RuntimeError::Sync(SyncError::ObjectTypeMismatch))
    );
    assert_eq!(
        runtime.query_semaphore(&event),
        Err(RuntimeError::Sync(SyncError::ObjectTypeMismatch))
    );
    assert_eq!(
        runtime.release_mutex(&event),
        Err(RuntimeError::Sync(SyncError::ObjectTypeMismatch))
    );
    assert_eq!(
        runtime.query_mutex(&event),
        Err(RuntimeError::Sync(SyncError::ObjectTypeMismatch))
    );
    assert_eq!(
        runtime.abandon_mutex(&event),
        Err(RuntimeError::Sync(SyncError::ObjectTypeMismatch))
    );
}

#[test]
fn closed_and_foreign_tokens_never_alias_live_entries() {
    let runtime = Runtime::new();
    let other_runtime = Runtime::new();
    let event = runtime
        .create_event(EventKind::Notification, true, AccessMask::ALL)
        .expect("first runtime event");
    let foreign = other_runtime
        .create_event(EventKind::Notification, true, AccessMask::ALL)
        .expect("second runtime event");
    assert_eq!(
        event.value(),
        foreign.value(),
        "numeric overlap must not defeat runtime identity"
    );
    assert_eq!(
        runtime.wait(&foreign, POLL),
        Err(RuntimeError::InvalidHandle)
    );
    assert_eq!(
        runtime.set_event(&foreign),
        Err(RuntimeError::InvalidHandle)
    );
    assert_eq!(runtime.close(&foreign), Err(RuntimeError::InvalidHandle));
    assert!(matches!(
        runtime.duplicate(&foreign, AccessMask::NONE),
        Err(RuntimeError::InvalidHandle)
    ));
    let copied_token = event.clone();
    runtime.close(&event).expect("close original entry");
    assert_eq!(
        runtime.wait(&copied_token, POLL),
        Err(RuntimeError::InvalidHandle)
    );
    assert_eq!(
        runtime.close(&copied_token),
        Err(RuntimeError::InvalidHandle)
    );
    assert!(matches!(
        runtime.duplicate(&copied_token, AccessMask::NONE),
        Err(RuntimeError::InvalidHandle)
    ));
    let replacement = runtime
        .create_event(EventKind::Notification, false, AccessMask::ALL)
        .expect("new entry");
    assert_ne!(
        replacement.value(),
        copied_token.value(),
        "closed values are not reused"
    );
    assert_eq!(other_runtime.wait(&foreign, POLL), Ok(signaled(0)));
}

#[test]
fn finite_timeout_really_blocks_and_zero_timeout_still_checks_readiness() {
    let runtime = Runtime::new();
    let event = runtime
        .create_event(EventKind::Notification, false, AccessMask::ALL)
        .expect("create event");
    let started = Instant::now();
    assert_eq!(
        runtime.wait(&event, WaitTimeout::Finite(Duration::from_millis(40))),
        Ok(WaitResult::TimedOut)
    );
    assert!(
        started.elapsed() >= Duration::from_millis(40),
        "finite wait must not return would-block immediately"
    );
    assert_eq!(WaitResult::TimedOut.status(), STATUS_TIMEOUT);
    assert_eq!(
        runtime.wait(&event, WaitTimeout::Finite(Duration::MAX)),
        Err(RuntimeError::TimeoutOutOfRange)
    );
    runtime.set_event(&event).expect("signal event");
    assert_eq!(runtime.wait(&event, POLL), Ok(signaled(0)));
    assert_eq!(signaled(0).status(), STATUS_WAIT_0);
}

#[test]
fn event_set_wakes_a_blocked_host_thread() {
    let runtime = Runtime::new();
    let event = runtime
        .create_event(EventKind::Synchronization, false, AccessMask::ALL)
        .expect("create event");
    let worker_runtime = runtime.clone();
    let worker_event = event.clone();
    let (started_sender, started_receiver) = mpsc::channel();
    let (finished_sender, finished_receiver) = mpsc::channel();
    thread::scope(|scope| {
        let worker = scope.spawn(move || {
            started_sender.send(()).expect("announce wait entry");
            let result = worker_runtime.wait(&worker_event, BOUNDED);
            finished_sender.send(result).expect("deliver completion");
        });
        started_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("worker starts");
        assert_still_blocked(&finished_receiver);
        assert_eq!(runtime.set_event(&event), Ok(false));
        let observed = finished_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("signal wakes worker");
        worker.join().expect("join event waiter");
        assert_eq!(observed, Ok(signaled(0)));
    });
    assert_eq!(runtime.wait(&event, POLL), Ok(WaitResult::TimedOut));
}

#[test]
fn infinite_wait_is_released_by_another_host_thread() {
    let runtime = Runtime::new();
    let semaphore = runtime
        .create_semaphore(0, 1, AccessMask::ALL)
        .expect("create semaphore");
    thread::scope(|scope| {
        let signaller = scope.spawn(|| {
            thread::sleep(Duration::from_millis(30));
            runtime.release_semaphore(&semaphore, 1)
        });
        let result = runtime.wait(&semaphore, WaitTimeout::Infinite);
        let release = signaller.join().expect("join infinite-wait signaller");
        assert_eq!(release, Ok(0));
        assert_eq!(result, Ok(signaled(0)));
    });
}

#[test]
fn manual_event_wakes_all_registered_waiters_even_when_reset_immediately() {
    let runtime = Runtime::new();
    let event = runtime
        .create_event(EventKind::Notification, false, AccessMask::ALL)
        .expect("create event");
    let (started_sender, started_receiver) = mpsc::channel();
    let (finished_sender, finished_receiver) = mpsc::channel();
    thread::scope(|scope| {
        let mut workers = Vec::new();
        for _ in 0..2 {
            let worker_runtime = runtime.clone();
            let worker_event = event.clone();
            let start_channel = started_sender.clone();
            let finish_channel = finished_sender.clone();
            workers.push(scope.spawn(move || {
                start_channel.send(()).expect("announce manual wait");
                let result = worker_runtime.wait(&worker_event, BOUNDED);
                finish_channel
                    .send(result)
                    .expect("deliver manual completion");
            }));
        }
        for _ in 0..2 {
            started_receiver
                .recv_timeout(CHANNEL_LIMIT)
                .expect("manual waiter starts");
        }
        assert_still_blocked(&finished_receiver);
        assert_eq!(runtime.set_event(&event), Ok(false));
        assert_eq!(runtime.reset_event(&event), Ok(true));
        let first_result = finished_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("first manual wake");
        let second_result = finished_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("second manual wake");
        for worker in workers {
            worker.join().expect("join manual event waiter");
        }
        assert_eq!(first_result, Ok(signaled(0)));
        assert_eq!(second_result, Ok(signaled(0)));
    });
    assert_eq!(runtime.wait(&event, POLL), Ok(WaitResult::TimedOut));
}

#[test]
fn auto_event_releases_exactly_one_of_two_registered_waiters_per_set() {
    let runtime = Runtime::new();
    let event = runtime
        .create_event(EventKind::Synchronization, false, AccessMask::ALL)
        .expect("create auto event");
    let (started_sender, started_receiver) = mpsc::channel();
    let (finished_sender, finished_receiver) = mpsc::channel();
    thread::scope(|scope| {
        let mut workers = Vec::new();
        for _ in 0..2 {
            let worker_runtime = runtime.clone();
            let worker_event = event.clone();
            let start_channel = started_sender.clone();
            let finish_channel = finished_sender.clone();
            workers.push(scope.spawn(move || {
                start_channel.send(()).expect("announce auto wait");
                let result = worker_runtime.wait(&worker_event, BOUNDED);
                finish_channel
                    .send(result)
                    .expect("deliver auto completion");
            }));
        }
        for _ in 0..2 {
            started_receiver
                .recv_timeout(CHANNEL_LIMIT)
                .expect("auto waiter starts");
        }
        assert_still_blocked(&finished_receiver);
        runtime.set_event(&event).expect("first signal");
        let first_result = finished_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("first auto wake");
        assert_still_blocked(&finished_receiver);
        runtime.set_event(&event).expect("second signal");
        let second_result = finished_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("second auto wake");
        for worker in workers {
            worker.join().expect("join auto event waiter");
        }
        assert_eq!(first_result, Ok(signaled(0)));
        assert_eq!(second_result, Ok(signaled(0)));
    });
}

#[test]
fn wait_any_respects_caller_order_instead_of_object_store_order() {
    let runtime = Runtime::new();
    let first_created = runtime
        .create_semaphore(1, 1, AccessMask::ALL)
        .expect("first object");
    let second_created = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("second object");
    let handles = [&second_created, &first_created];
    assert_eq!(
        runtime.wait_multiple(&handles, WaitMode::Any, POLL),
        Ok(signaled(0))
    );
    assert_eq!(
        runtime.wait_multiple(&handles, WaitMode::Any, POLL),
        Ok(signaled(1))
    );
    assert_eq!(signaled(1).status(), STATUS_WAIT_0 + 1);
    assert_eq!(
        runtime.wait_multiple(&handles, WaitMode::Any, POLL),
        Ok(WaitResult::TimedOut)
    );
}

#[test]
fn wait_any_aliases_preserve_first_original_indices_not_deduplicated_indices() {
    let runtime = Runtime::new();
    let ready = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("create ready B before A to exercise store reordering");
    let blocked = runtime
        .create_event(EventKind::Synchronization, false, AccessMask::ALL)
        .expect("create unsignaled A");
    let blocked_alias = runtime
        .duplicate(&blocked, AccessMask::ALL)
        .expect("duplicate unsignaled A");
    let result = runtime
        .wait_multiple(&[&blocked, &blocked_alias, &ready], WaitMode::Any, POLL)
        .expect("wait-any accepts A aliases and chooses ready B");
    assert_eq!(
        result,
        signaled(2),
        "B retains its original index after deduplication"
    );
    assert_eq!(result.status(), STATUS_WAIT_0 + 2);
    assert_eq!(runtime.wait(&ready, POLL), Ok(WaitResult::TimedOut));
    runtime
        .set_event(&blocked_alias)
        .expect("signal A through its alias");
    assert_eq!(
        runtime.wait_multiple(
            &[&blocked_alias, &blocked, &blocked_alias],
            WaitMode::Any,
            POLL
        ),
        Ok(signaled(0)),
        "a signaled aliased object reports its first original occurrence"
    );
    assert_eq!(runtime.wait(&blocked, POLL), Ok(WaitResult::TimedOut));
}

#[test]
fn wait_any_repeated_same_event_consumes_one_signal_at_index_zero() {
    let runtime = Runtime::new();
    let event = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("ready auto-reset event");
    assert_eq!(
        runtime.wait_multiple(&[&event, &event, &event], WaitMode::Any, POLL),
        Ok(signaled(0))
    );
    assert_eq!(runtime.wait(&event, POLL), Ok(WaitResult::TimedOut));
}

#[test]
fn wait_any_semaphore_aliases_consume_exactly_one_unit() {
    let runtime = Runtime::new();
    let semaphore = runtime
        .create_semaphore(2, 3, AccessMask::ALL)
        .expect("two available semaphore units");
    let alias = runtime
        .duplicate(&semaphore, AccessMask::ALL)
        .expect("semaphore alias");
    assert_eq!(
        runtime.wait_multiple(&[&alias, &semaphore, &alias], WaitMode::Any, POLL),
        Ok(signaled(0))
    );
    assert_eq!(
        runtime
            .query_semaphore(&semaphore)
            .expect("query remaining unit")
            .current_count,
        1
    );
    assert_eq!(runtime.wait(&semaphore, POLL), Ok(signaled(0)));
    assert_eq!(runtime.wait(&alias, POLL), Ok(WaitResult::TimedOut));
}

#[test]
fn wait_any_validates_every_alias_entry_before_consuming() {
    let runtime = Runtime::new();
    let event = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("ready event");
    let denied_alias = runtime
        .duplicate(&event, AccessMask::QUERY_STATE)
        .expect("nonwaitable alias");
    assert_eq!(
        runtime.wait_multiple(&[&event, &denied_alias], WaitMode::Any, POLL),
        Err(RuntimeError::AccessDenied),
        "deduplication must not bypass an alias's access check"
    );
    let closed_alias = runtime
        .duplicate(&event, AccessMask::ALL)
        .expect("closeable alias");
    runtime
        .close(&closed_alias)
        .expect("close alias before wait");
    assert_eq!(
        runtime.wait_multiple(&[&event, &event, &closed_alias], WaitMode::Any, POLL),
        Err(RuntimeError::InvalidHandle),
        "an earlier duplicate must not skip validation of later tokens"
    );
    assert_eq!(
        runtime.wait(&event, POLL),
        Ok(signaled(0)),
        "failed validation consumes nothing"
    );
}

#[test]
fn wait_any_abandoned_mutex_after_aliases_reports_original_index() {
    let runtime = Runtime::new();
    let event = runtime
        .create_event(EventKind::Synchronization, false, AccessMask::ALL)
        .expect("unsignaled event");
    let alias = runtime
        .duplicate(&event, AccessMask::ALL)
        .expect("event alias");
    let mutex = runtime
        .create_mutex(true, AccessMask::SYNCHRONIZE)
        .expect("owned mutant");
    runtime.abandon_mutex(&mutex).expect("abandon mutant");
    let result = runtime
        .wait_multiple(&[&event, &alias, &mutex, &mutex], WaitMode::Any, POLL)
        .expect("acquire abandoned mutant after aliases");
    assert_eq!(result, WaitResult::Satisfied(WaitOutcome::Abandoned(2)));
    assert_eq!(result.status(), STATUS_ABANDONED_WAIT_0 + 2);
    assert_eq!(
        runtime.release_mutex(&mutex),
        Ok(0),
        "duplicate entries acquire one recursion level"
    );
    assert_eq!(
        runtime.release_mutex(&mutex),
        Err(RuntimeError::Sync(SyncError::MutantNotOwned))
    );
}

#[test]
fn wait_all_checks_every_model_before_consuming_any() {
    let runtime = Runtime::new();
    let event = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("ready event");
    let semaphore = runtime
        .create_semaphore(0, 2, AccessMask::ALL)
        .expect("empty semaphore");
    let handles = [&semaphore, &event];
    assert_eq!(
        runtime.wait_multiple(&handles, WaitMode::All, POLL),
        Ok(WaitResult::TimedOut)
    );
    assert!(
        runtime
            .query_event(&event)
            .expect("query event after failed wait-all")
            .event_state
    );
    runtime
        .release_semaphore(&semaphore, 2)
        .expect("supply semaphore units");
    assert_eq!(
        runtime.wait_multiple(&handles, WaitMode::All, POLL),
        Ok(signaled(0))
    );
    assert!(
        !runtime
            .query_event(&event)
            .expect("auto-reset event consumed")
            .event_state
    );
    assert_eq!(
        runtime
            .query_semaphore(&semaphore)
            .expect("one unit consumed")
            .current_count,
        1
    );
}

#[test]
fn blocking_wait_all_retains_objects_after_all_handles_close() {
    let runtime = Runtime::new();
    let event = runtime
        .create_event(EventKind::Synchronization, false, AccessMask::ALL)
        .expect("event");
    let semaphore = runtime
        .create_semaphore(0, 1, AccessMask::ALL)
        .expect("semaphore");
    let signal_event = runtime
        .duplicate(&event, AccessMask::MODIFY_STATE)
        .expect("event signaller");
    let signal_semaphore = runtime
        .duplicate(&semaphore, AccessMask::MODIFY_STATE)
        .expect("semaphore signaller");
    let (started_sender, started_receiver) = mpsc::channel();
    let (finished_sender, finished_receiver) = mpsc::channel();
    thread::scope(|scope| {
        let worker = scope.spawn(|| {
            started_sender.send(()).expect("announce wait-all entry");
            let result = runtime.wait_multiple(&[&event, &semaphore], WaitMode::All, BOUNDED);
            finished_sender
                .send(result)
                .expect("deliver wait-all completion");
        });
        started_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("wait-all starts");
        assert_still_blocked(&finished_receiver);
        runtime
            .close(&event)
            .expect("registered wait pins closed event");
        runtime
            .close(&semaphore)
            .expect("registered wait pins closed semaphore");
        runtime
            .set_event(&signal_event)
            .expect("satisfy only event");
        runtime
            .close(&signal_event)
            .expect("wait is now the event's only owner");
        assert_still_blocked(&finished_receiver);
        runtime
            .release_semaphore(&signal_semaphore, 1)
            .expect("satisfy entire wait set");
        runtime
            .close(&signal_semaphore)
            .expect("completed wait retains its objects until collected");
        let observed = finished_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("wait-all completes");
        worker.join().expect("join pinned-object waiter");
        assert_eq!(observed, Ok(signaled(0)));
    });
    assert_eq!(runtime.wait(&event, POLL), Err(RuntimeError::InvalidHandle));
}

#[test]
fn blocking_wait_any_wakes_for_the_requested_index() {
    let runtime = Runtime::new();
    let first = runtime
        .create_event(EventKind::Synchronization, false, AccessMask::ALL)
        .expect("first event");
    let second = runtime
        .create_semaphore(0, 1, AccessMask::ALL)
        .expect("second semaphore");
    let (started_sender, started_receiver) = mpsc::channel();
    let (finished_sender, finished_receiver) = mpsc::channel();
    thread::scope(|scope| {
        let worker = scope.spawn(|| {
            started_sender.send(()).expect("announce wait-any");
            let result = runtime.wait_multiple(&[&first, &second], WaitMode::Any, BOUNDED);
            finished_sender
                .send(result)
                .expect("deliver wait-any completion");
        });
        started_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("wait-any starts");
        assert_still_blocked(&finished_receiver);
        runtime
            .release_semaphore(&second, 1)
            .expect("signal second object");
        let observed = finished_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("wait-any wakes");
        worker.join().expect("join wait-any worker");
        assert_eq!(observed, Ok(signaled(1)));
    });
}

#[test]
fn blocking_wait_any_aliases_preserve_index_and_pin_closed_objects() {
    let runtime = Runtime::new();
    let blocked = runtime
        .create_event(EventKind::Synchronization, false, AccessMask::ALL)
        .expect("unsignaled A");
    let alias = runtime
        .duplicate(&blocked, AccessMask::ALL)
        .expect("alias A");
    let target = runtime
        .create_event(EventKind::Synchronization, false, AccessMask::ALL)
        .expect("unsignaled B");
    let signaller = runtime
        .duplicate(&target, AccessMask::MODIFY_STATE)
        .expect("B signaller");
    let (started_sender, started_receiver) = mpsc::channel();
    let (finished_sender, finished_receiver) = mpsc::channel();
    thread::scope(|scope| {
        let worker = scope.spawn(|| {
            started_sender.send(()).expect("announce aliased wait-any");
            let result =
                runtime.wait_multiple(&[&blocked, &alias, &target], WaitMode::Any, BOUNDED);
            finished_sender
                .send(result)
                .expect("deliver aliased completion");
        });
        started_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("aliased waiter starts");
        assert_still_blocked(&finished_receiver);
        runtime.close(&blocked).expect("wait pins A");
        runtime
            .close(&alias)
            .expect("deduplicated target pins A after all A entries close");
        runtime
            .close(&target)
            .expect("wait pins B independently of its token");
        runtime
            .set_event(&signaller)
            .expect("complete wait at original index two");
        runtime.close(&signaller).expect("close final B entry");
        let observed = finished_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("aliased waiter wakes");
        worker.join().expect("join aliased waiter");
        assert_eq!(observed, Ok(signaled(2)));
    });
    assert_eq!(
        runtime.wait(&target, POLL),
        Err(RuntimeError::InvalidHandle)
    );
}

#[test]
fn blocking_wait_any_repeated_event_consumes_one_signal_at_first_index() {
    let runtime = Runtime::new();
    let event = runtime
        .create_event(EventKind::Synchronization, false, AccessMask::ALL)
        .expect("unsignaled event");
    let alias = runtime
        .duplicate(&event, AccessMask::ALL)
        .expect("event alias");
    let (started_sender, started_receiver) = mpsc::channel();
    let (finished_sender, finished_receiver) = mpsc::channel();
    thread::scope(|scope| {
        let worker = scope.spawn(|| {
            started_sender
                .send(())
                .expect("announce repeated event wait");
            let result = runtime.wait_multiple(&[&event, &event, &alias], WaitMode::Any, BOUNDED);
            finished_sender
                .send(result)
                .expect("deliver repeated event completion");
        });
        started_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("repeated event waiter starts");
        assert_still_blocked(&finished_receiver);
        runtime
            .set_event(&alias)
            .expect("one signal satisfies aliased wait set");
        let observed = finished_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("event waiter wakes");
        worker.join().expect("join repeated event waiter");
        assert_eq!(observed, Ok(signaled(0)));
    });
    assert_eq!(runtime.wait(&event, POLL), Ok(WaitResult::TimedOut));
}

#[test]
fn blocking_wait_any_semaphore_aliases_consume_one_released_unit() {
    let runtime = Runtime::new();
    let semaphore = runtime
        .create_semaphore(0, 2, AccessMask::ALL)
        .expect("empty semaphore");
    let alias = runtime
        .duplicate(&semaphore, AccessMask::ALL)
        .expect("semaphore alias");
    let (started_sender, started_receiver) = mpsc::channel();
    let (finished_sender, finished_receiver) = mpsc::channel();
    thread::scope(|scope| {
        let worker = scope.spawn(|| {
            started_sender
                .send(())
                .expect("announce repeated semaphore wait");
            let result =
                runtime.wait_multiple(&[&alias, &semaphore, &alias], WaitMode::Any, BOUNDED);
            finished_sender
                .send(result)
                .expect("deliver repeated semaphore completion");
        });
        started_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("semaphore waiter starts");
        assert_still_blocked(&finished_receiver);
        assert_eq!(runtime.release_semaphore(&semaphore, 2), Ok(0));
        let observed = finished_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("semaphore waiter wakes");
        worker.join().expect("join repeated semaphore waiter");
        assert_eq!(observed, Ok(signaled(0)));
    });
    assert_eq!(
        runtime
            .query_semaphore(&alias)
            .expect("one unit remains")
            .current_count,
        1
    );
    assert_eq!(runtime.wait(&semaphore, POLL), Ok(signaled(0)));
    assert_eq!(runtime.wait(&alias, POLL), Ok(WaitResult::TimedOut));
}

#[test]
fn timed_out_wait_any_aliases_remove_their_registration_without_consuming() {
    let runtime = Runtime::new();
    let semaphore = runtime
        .create_semaphore(0, 1, AccessMask::ALL)
        .expect("empty semaphore");
    let alias = runtime
        .duplicate(&semaphore, AccessMask::ALL)
        .expect("semaphore alias");
    let started = Instant::now();
    assert_eq!(
        runtime.wait_multiple(
            &[&semaphore, &alias, &semaphore],
            WaitMode::Any,
            WaitTimeout::Finite(Duration::from_millis(20))
        ),
        Ok(WaitResult::TimedOut)
    );
    assert!(
        started.elapsed() >= Duration::from_millis(20),
        "aliased wait must block until its finite deadline"
    );
    runtime
        .close(&semaphore)
        .expect("close original token after timeout");
    assert_eq!(runtime.release_semaphore(&alias, 1), Ok(0));
    assert_eq!(
        runtime
            .query_semaphore(&alias)
            .expect("expired registration cannot steal later release")
            .current_count,
        1
    );
    assert_eq!(runtime.wait(&alias, POLL), Ok(signaled(0)));
}

#[test]
fn timed_out_registration_retains_closed_objects_until_cleanup() {
    let runtime = Runtime::new();
    let event = runtime
        .create_event(EventKind::Synchronization, false, AccessMask::ALL)
        .expect("unsignaled event");
    let alias = runtime
        .duplicate(&event, AccessMask::ALL)
        .expect("event alias");
    let (started_sender, started_receiver) = mpsc::channel();
    let (finished_sender, finished_receiver) = mpsc::channel();
    thread::scope(|scope| {
        let worker = scope.spawn(|| {
            started_sender.send(()).expect("announce closing wait");
            let result = runtime.wait_multiple(
                &[&event, &alias],
                WaitMode::Any,
                WaitTimeout::Finite(Duration::from_millis(200)),
            );
            finished_sender
                .send(result)
                .expect("deliver closing wait completion");
        });
        started_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("closing waiter starts");
        assert_still_blocked(&finished_receiver);
        runtime
            .close(&event)
            .expect("close first aliased entry while registered");
        runtime
            .close(&alias)
            .expect("registration is now sole object owner");
        let observed = finished_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("closed-object wait reaches deadline");
        worker.join().expect("join closed-object timeout waiter");
        assert_eq!(observed, Ok(WaitResult::TimedOut));
    });
    let replacement = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("create event after closed-object cleanup");
    assert_eq!(runtime.wait(&replacement, POLL), Ok(signaled(0)));
    assert_eq!(runtime.wait(&event, POLL), Err(RuntimeError::InvalidHandle));
}

#[test]
fn invalid_wait_sets_do_not_consume_ready_objects() {
    let runtime = Runtime::new();
    let event = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("ready event");
    let alias = runtime
        .duplicate(&event, AccessMask::ALL)
        .expect("alias event");
    for mode in [WaitMode::Any, WaitMode::All] {
        assert_eq!(
            runtime.wait_multiple(&[], mode, POLL),
            Err(RuntimeError::Sync(SyncError::InvalidWaitCount))
        );
        assert_eq!(
            runtime.wait_multiple(&[&event; MAXIMUM_WAIT_OBJECTS + 1], mode, POLL),
            Err(RuntimeError::Sync(SyncError::InvalidWaitCount))
        );
    }
    for duplicates in [[&event, &event], [&event, &alias]] {
        let failure = runtime
            .wait_multiple(&duplicates, WaitMode::All, POLL)
            .expect_err("wait-all rejects repeated live objects");
        assert_eq!(failure, RuntimeError::DuplicateObject);
        assert_eq!(
            failure.status(),
            STATUS_INVALID_PARAMETER,
            "Wine 11.22 rejects both repeated tokens and event aliases with INVALID_PARAMETER"
        );
    }
    let closed = runtime
        .create_semaphore(1, 1, AccessMask::ALL)
        .expect("closeable semaphore");
    runtime.close(&closed).expect("invalidate second object");
    assert_eq!(
        runtime.wait_multiple(&[&event, &closed], WaitMode::Any, POLL),
        Err(RuntimeError::InvalidHandle)
    );
    let denied = runtime
        .create_semaphore(1, 1, AccessMask::QUERY_STATE)
        .expect("nonwaitable entry");
    assert_eq!(
        runtime.wait_multiple(&[&event, &denied], WaitMode::Any, POLL),
        Err(RuntimeError::AccessDenied)
    );
    assert_eq!(
        runtime.wait(&event, POLL),
        Ok(signaled(0)),
        "all validation failures leave the ready event untouched"
    );
}

#[test]
fn wait_all_semaphore_alias_rejection_preserves_every_unit() {
    let runtime = Runtime::new();
    let semaphore = runtime
        .create_semaphore(2, 3, AccessMask::ALL)
        .expect("create semaphore with enough units for both entries");
    let alias = runtime
        .duplicate(&semaphore, AccessMask::ALL)
        .expect("duplicate semaphore without copying its count");
    for duplicates in [[&semaphore, &semaphore], [&semaphore, &alias]] {
        let failure = runtime
            .wait_multiple(&duplicates, WaitMode::All, POLL)
            .expect_err("wait-all must reject semaphore aliases despite sufficient units");
        assert_eq!(
            failure,
            RuntimeError::DuplicateObject,
            "the public API retains a typed duplicate-object error"
        );
        assert_eq!(
            failure.status(),
            STATUS_INVALID_PARAMETER,
            "semaphore aliases must report the status observed by the live Wine 11.22 probe"
        );
        assert_eq!(
            runtime
                .query_semaphore(&semaphore)
                .expect("query count after rejected aliased wait-all")
                .current_count,
            2,
            "rejected wait-all must consume neither semaphore unit"
        );
    }
    for _ in 0..2 {
        assert_eq!(runtime.wait(&alias, POLL), Ok(signaled(0)));
    }
    assert_eq!(runtime.wait(&semaphore, POLL), Ok(WaitResult::TimedOut));
}

#[test]
fn maximum_sized_wait_set_is_supported() {
    let runtime = Runtime::new();
    let mut events = Vec::new();
    for _ in 0..MAXIMUM_WAIT_OBJECTS {
        events.push(
            runtime
                .create_event(EventKind::Notification, true, AccessMask::ALL)
                .expect("create wait-set member"),
        );
    }
    let references: Vec<_> = events.iter().collect();
    assert_eq!(
        runtime.wait_multiple(&references, WaitMode::All, POLL),
        Ok(signaled(0))
    );
    for event in events.iter().take(MAXIMUM_WAIT_OBJECTS - 1) {
        runtime
            .reset_event(event)
            .expect("leave only final member signaled");
    }
    assert_eq!(
        runtime.wait_multiple(&references, WaitMode::Any, POLL),
        Ok(signaled(63))
    );
}

#[test]
fn host_thread_mutant_ownership_recursion_and_explicit_abandonment() {
    let runtime = Runtime::new();
    let mutex = runtime
        .create_mutex(true, AccessMask::QUERY_STATE.union(AccessMask::SYNCHRONIZE))
        .expect("create owned mutant");
    assert_eq!(
        runtime.wait(&mutex, POLL),
        Ok(signaled(0)),
        "same host thread can acquire recursively"
    );
    assert_eq!(
        runtime
            .query_mutex(&mutex)
            .expect("query recursive ownership")
            .current_count,
        -1
    );
    assert_eq!(runtime.release_mutex(&mutex), Ok(-1));
    thread::scope(|scope| {
        let other = scope.spawn(|| {
            assert_eq!(runtime.wait(&mutex, POLL), Ok(WaitResult::TimedOut));
            assert_eq!(
                runtime.release_mutex(&mutex),
                Err(RuntimeError::Sync(SyncError::MutantNotOwned))
            );
            assert_eq!(runtime.abandon_mutex(&mutex), Ok(false));
            assert!(
                !runtime
                    .query_mutex(&mutex)
                    .expect("query nonowner")
                    .owned_by_caller
            );
        });
        other.join().expect("join nonowner checks");
    });
    assert_eq!(runtime.abandon_mutex(&mutex), Ok(true));
    let abandoned = runtime.query_mutex(&mutex).expect("query abandoned state");
    assert!(abandoned.abandoned_state);
    assert_eq!(abandoned.current_count, 1);
    thread::scope(|scope| {
        let successor = scope.spawn(|| {
            let result = runtime
                .wait(&mutex, POLL)
                .expect("acquire abandoned mutant");
            assert_eq!(result, WaitResult::Satisfied(WaitOutcome::Abandoned(0)));
            assert_eq!(result.status(), STATUS_ABANDONED_WAIT_0);
            assert!(
                !runtime
                    .query_mutex(&mutex)
                    .expect("abandonment consumed")
                    .abandoned_state
            );
            runtime
                .release_mutex(&mutex)
                .expect("release acquired mutant");
        });
        successor.join().expect("join successor owner");
    });
    assert_eq!(
        runtime.release_mutex(&mutex),
        Err(RuntimeError::Sync(SyncError::MutantNotOwned))
    );
}

#[test]
fn mutant_release_wakes_a_blocked_host_thread() {
    let runtime = Runtime::new();
    let mutex = runtime
        .create_mutex(true, AccessMask::SYNCHRONIZE)
        .expect("owned mutant");
    let (started_sender, started_receiver) = mpsc::channel();
    let (finished_sender, finished_receiver) = mpsc::channel();
    thread::scope(|scope| {
        let worker = scope.spawn(|| {
            started_sender.send(()).expect("announce mutant wait");
            let result = runtime.wait(&mutex, BOUNDED);
            finished_sender
                .send(result)
                .expect("deliver mutant acquisition");
            assert_eq!(result, Ok(signaled(0)));
            runtime
                .release_mutex(&mutex)
                .expect("worker releases ownership");
        });
        started_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("mutant waiter starts");
        assert_still_blocked(&finished_receiver);
        assert_eq!(runtime.release_mutex(&mutex), Ok(0));
        let observed = finished_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("release wakes mutant waiter");
        worker.join().expect("join mutant waiter");
        assert_eq!(observed, Ok(signaled(0)));
    });
}

#[test]
fn unrelated_notifications_do_not_extend_a_finite_deadline() {
    let runtime = Runtime::new();
    let target = runtime
        .create_semaphore(0, 1, AccessMask::ALL)
        .expect("target semaphore");
    let unrelated = runtime
        .create_event(EventKind::Notification, false, AccessMask::ALL)
        .expect("unrelated event");
    let notifier_runtime = runtime.clone();
    let (stop_sender, stop_receiver) = mpsc::channel();
    let (finished_sender, finished_receiver) = mpsc::channel();
    thread::scope(|scope| {
        let notifier = scope.spawn(move || {
            for _ in 0..100 {
                match stop_receiver.recv_timeout(Duration::from_millis(10)) {
                    Ok(()) => return,
                    Err(RecvTimeoutError::Timeout) => {
                        notifier_runtime
                            .set_event(&unrelated)
                            .expect("unrelated state notification");
                    }
                    Err(RecvTimeoutError::Disconnected) => {
                        panic!("notifier stop channel must remain connected");
                    }
                }
            }
        });
        let waiter = scope.spawn(|| {
            let started = Instant::now();
            let result = runtime.wait(&target, WaitTimeout::Finite(Duration::from_millis(50)));
            finished_sender
                .send((result, started.elapsed()))
                .expect("deliver deadline completion");
        });
        let delivery = finished_receiver.recv_timeout(Duration::from_millis(500));
        stop_sender
            .send(())
            .expect("stop notifications before joining");
        notifier.join().expect("join unrelated notifier");
        waiter.join().expect("join finite waiter");
        let (observed, elapsed) =
            delivery.expect("deadline must expire while notifications continue");
        assert_eq!(observed, Ok(WaitResult::TimedOut));
        assert!(
            elapsed >= Duration::from_millis(50),
            "timeout cannot return early"
        );
    });
    runtime
        .release_semaphore(&target, 1)
        .expect("expired waiter must not consume future release");
    assert_eq!(runtime.wait(&target, POLL), Ok(signaled(0)));
}

#[test]
fn queued_wait_all_timeout_leaves_ready_models_unconsumed() {
    let runtime = Runtime::new();
    let event = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("ready auto-reset event");
    let semaphore = runtime
        .create_semaphore(0, 1, AccessMask::ALL)
        .expect("empty semaphore");
    assert_eq!(
        runtime.wait_multiple(
            &[&event, &semaphore],
            WaitMode::All,
            WaitTimeout::Finite(Duration::from_millis(20)),
        ),
        Ok(WaitResult::TimedOut)
    );
    assert!(
        runtime
            .query_event(&event)
            .expect("event remains ready")
            .event_state
    );
    runtime
        .release_semaphore(&semaphore, 1)
        .expect("release after timeout");
    assert_eq!(
        runtime.wait_multiple(&[&event, &semaphore], WaitMode::All, POLL),
        Ok(signaled(0))
    );
}

#[test]
fn wait_all_reports_abandonment_at_index_zero_and_consumes_each_model() {
    let runtime = Runtime::new();
    let event = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("ready event");
    let mutex = runtime
        .create_mutex(true, AccessMask::SYNCHRONIZE)
        .expect("owned mutant");
    runtime
        .abandon_mutex(&mutex)
        .expect("explicitly abandon mutant");
    let result = runtime
        .wait_multiple(&[&event, &mutex], WaitMode::All, POLL)
        .expect("acquire whole abandoned set");
    assert_eq!(result, WaitResult::Satisfied(WaitOutcome::Abandoned(0)));
    assert_eq!(result.status(), STATUS_ABANDONED_WAIT_0);
    assert_eq!(runtime.wait(&event, POLL), Ok(WaitResult::TimedOut));
    runtime
        .release_mutex(&mutex)
        .expect("wait-all acquired mutant for this host thread");
}

#[test]
fn semaphore_release_wakes_only_as_many_waiters_as_available_units() {
    let runtime = Runtime::new();
    let semaphore = runtime
        .create_semaphore(0, 3, AccessMask::ALL)
        .expect("empty semaphore");
    let (started_sender, started_receiver) = mpsc::channel();
    let (finished_sender, finished_receiver) = mpsc::channel();
    thread::scope(|scope| {
        let mut workers = Vec::new();
        for _ in 0..3 {
            let worker_runtime = runtime.clone();
            let worker_semaphore = semaphore.clone();
            let start_channel = started_sender.clone();
            let finish_channel = finished_sender.clone();
            workers.push(scope.spawn(move || {
                start_channel.send(()).expect("announce semaphore wait");
                let result = worker_runtime.wait(&worker_semaphore, BOUNDED);
                finish_channel
                    .send(result)
                    .expect("deliver semaphore completion");
            }));
        }
        for _ in 0..3 {
            started_receiver
                .recv_timeout(CHANNEL_LIMIT)
                .expect("semaphore waiter starts");
        }
        assert_still_blocked(&finished_receiver);
        assert_eq!(runtime.release_semaphore(&semaphore, 2), Ok(0));
        let first_result = finished_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("first semaphore wake");
        let second_result = finished_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("second semaphore wake");
        assert_still_blocked(&finished_receiver);
        assert_eq!(
            runtime
                .query_semaphore(&semaphore)
                .expect("released units consumed")
                .current_count,
            0
        );
        assert_eq!(runtime.release_semaphore(&semaphore, 1), Ok(0));
        let third_result = finished_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("third semaphore wake");
        for worker in workers {
            worker.join().expect("join semaphore waiter");
        }
        assert_eq!(first_result, Ok(signaled(0)));
        assert_eq!(second_result, Ok(signaled(0)));
        assert_eq!(third_result, Ok(signaled(0)));
    });
}

#[test]
fn wait_any_leaves_an_unselected_aliased_mutex_abandoned() {
    let runtime = Runtime::new();
    let event = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("create preferred ready event");
    let mutex = runtime
        .create_mutex(true, AccessMask::QUERY_STATE.union(AccessMask::SYNCHRONIZE))
        .expect("create owned mutant");
    let alias = runtime
        .duplicate(&mutex, AccessMask::SYNCHRONIZE)
        .expect("duplicate mutant for wait-any");
    assert_eq!(runtime.abandon_mutex(&mutex), Ok(true));
    let handles = [&event, &event, &alias, &mutex];
    assert_eq!(
        runtime.wait_multiple(&handles, WaitMode::Any, POLL),
        Ok(signaled(0)),
        "an earlier ready event wins over an abandoned mutant"
    );
    let unselected = runtime
        .query_mutex(&mutex)
        .expect("query unselected abandoned mutant");
    assert_eq!(unselected.current_count, 1, "unselected mutant stays free");
    assert!(
        unselected.abandoned_state,
        "wait-any must not clear an unselected abandonment"
    );
    let acquired = runtime
        .wait_multiple(&handles, WaitMode::Any, POLL)
        .expect("acquire abandoned mutant after consuming preferred event");
    assert_eq!(
        acquired,
        WaitResult::Satisfied(WaitOutcome::Abandoned(2)),
        "the first mutant alias retains its original index"
    );
    assert_eq!(acquired.status(), STATUS_ABANDONED_WAIT_0 + 2);
    assert_eq!(
        runtime.release_mutex(&mutex),
        Ok(0),
        "aliases acquire only once"
    );
    assert_eq!(
        runtime.wait(&alias, POLL),
        Ok(signaled(0)),
        "abandonment is reported only once"
    );
    assert_eq!(runtime.release_mutex(&mutex), Ok(0));
}

#[test]
fn wait_all_timeout_preserves_abandonment_and_existing_recursion() {
    let runtime = Runtime::new();
    let rights = AccessMask::QUERY_STATE.union(AccessMask::SYNCHRONIZE);
    let abandoned = runtime
        .create_mutex(true, rights)
        .expect("create mutant to abandon");
    let recursive = runtime
        .create_mutex(true, rights)
        .expect("create recursively owned mutant");
    assert_eq!(runtime.wait(&recursive, POLL), Ok(signaled(0)));
    assert_eq!(runtime.abandon_mutex(&abandoned), Ok(true));
    let event = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("create ready auto-reset event");
    let semaphore = runtime
        .create_semaphore(0, 1, AccessMask::ALL)
        .expect("create missing wait-all unit");
    let handles = [&abandoned, &recursive, &event, &semaphore];
    assert_eq!(
        runtime.wait_multiple(
            &handles,
            WaitMode::All,
            WaitTimeout::Finite(Duration::from_millis(20))
        ),
        Ok(WaitResult::TimedOut),
        "an incomplete wait-all must time out without acquiring its ready members"
    );
    let untouched = runtime
        .query_mutex(&abandoned)
        .expect("query preserved abandonment");
    assert_eq!(
        untouched.current_count, 1,
        "timed-out wait-all must not own the abandoned mutant"
    );
    assert!(
        untouched.abandoned_state,
        "timed-out wait-all preserves abandonment"
    );
    assert_eq!(
        runtime
            .query_mutex(&recursive)
            .expect("query preserved recursion")
            .current_count,
        -1
    );
    assert!(
        runtime
            .query_event(&event)
            .expect("query unconsumed event")
            .event_state
    );
    assert_eq!(runtime.release_semaphore(&semaphore, 1), Ok(0));
    assert_eq!(
        runtime.wait_multiple(&handles, WaitMode::All, POLL),
        Ok(WaitResult::Satisfied(WaitOutcome::Abandoned(0))),
        "the completed wait-all consumes the retained abandonment at index zero"
    );
    assert_eq!(runtime.release_mutex(&abandoned), Ok(0));
    assert_eq!(
        runtime.release_mutex(&recursive),
        Ok(-2),
        "successful wait-all adds exactly one recursion level"
    );
    assert_eq!(runtime.release_mutex(&recursive), Ok(-1));
    assert_eq!(runtime.release_mutex(&recursive), Ok(0));
    assert_eq!(runtime.wait(&event, POLL), Ok(WaitResult::TimedOut));
    assert_eq!(runtime.wait(&semaphore, POLL), Ok(WaitResult::TimedOut));
}

#[test]
fn queued_abandonment_transfers_an_aliased_mutex_to_the_waiting_host_thread() {
    let runtime = Runtime::new();
    let event = runtime
        .create_event(EventKind::Synchronization, false, AccessMask::ALL)
        .expect("create unsignaled prefix for original-index mapping");
    let mutex = runtime
        .create_mutex(true, AccessMask::QUERY_STATE.union(AccessMask::SYNCHRONIZE))
        .expect("create mutant owned by signaller");
    let alias = runtime
        .duplicate(&mutex, AccessMask::SYNCHRONIZE)
        .expect("duplicate mutant wait entry");
    let owner_handle = runtime
        .duplicate(&mutex, AccessMask::QUERY_STATE)
        .expect("retain owner entry without wait or modify rights");
    assert_eq!(
        runtime.wait(&mutex, POLL),
        Ok(signaled(0)),
        "abandonment must drop every recursion level"
    );
    let worker_runtime = runtime.clone();
    let worker_event = event.clone();
    let worker_mutex = mutex.clone();
    let worker_alias = alias.clone();
    let worker_owner = owner_handle.clone();
    let (started_sender, started_receiver) = mpsc::channel();
    let (finished_sender, finished_receiver) = mpsc::channel();
    let (release_sender, release_receiver) = mpsc::channel();
    thread::scope(|scope| {
        let worker = scope.spawn(move || {
            started_sender
                .send(())
                .expect("announce queued mutant wait");
            let result = worker_runtime.wait_multiple(
                &[&worker_event, &worker_event, &worker_mutex, &worker_alias],
                WaitMode::Any,
                BOUNDED,
            );
            finished_sender
                .send(result)
                .expect("deliver queued abandonment");
            release_receiver
                .recv_timeout(CHANNEL_LIMIT)
                .expect("owner checks finish before release");
            assert_eq!(result, Ok(WaitResult::Satisfied(WaitOutcome::Abandoned(2))));
            let owned = worker_runtime
                .query_mutex(&worker_owner)
                .expect("query ownership from actual waiting thread");
            assert!(
                owned.owned_by_caller,
                "signalling must record the waiter's identity, not the signaller's"
            );
            assert!(!owned.abandoned_state, "acquisition consumes abandonment");
            assert_eq!(owned.current_count, 0, "aliased wait acquires exactly once");
            assert_eq!(
                worker_runtime.release_mutex(&worker_owner),
                Ok(0),
                "waiter releases through a surviving nonwaitable entry"
            );
        });
        started_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("mutant waiter starts");
        assert_still_blocked(&finished_receiver);
        runtime
            .close(&mutex)
            .expect("registered wait retains closed mutant token");
        runtime
            .close(&alias)
            .expect("registered wait retains both closed aliases");
        assert_eq!(
            runtime.abandon_mutex(&owner_handle),
            Ok(true),
            "owner may abandon without modify rights"
        );
        let observed = finished_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("abandonment wakes queued waiter");
        let transferred = runtime
            .query_mutex(&owner_handle)
            .expect("query transferred mutant while waiter holds it");
        let nonowner_release = runtime.release_mutex(&owner_handle);
        let nonowner_abandon = runtime.abandon_mutex(&owner_handle);
        release_sender
            .send(())
            .expect("allow waiter to release acquired mutant");
        worker.join().expect("join queued abandoned-mutant waiter");
        assert_eq!(
            observed,
            Ok(WaitResult::Satisfied(WaitOutcome::Abandoned(2)))
        );
        assert!(
            !transferred.owned_by_caller,
            "previous owner must lose ownership before abandon returns"
        );
        assert!(
            !transferred.abandoned_state,
            "queued acquisition consumes abandonment before abandon returns"
        );
        assert_eq!(transferred.current_count, 0);
        assert_eq!(
            nonowner_release,
            Err(RuntimeError::Sync(SyncError::MutantNotOwned))
        );
        assert_eq!(
            nonowner_abandon,
            Ok(false),
            "nonowner cannot retract transferred ownership"
        );
    });
    assert_eq!(
        runtime
            .query_mutex(&owner_handle)
            .expect("query released transferred mutant")
            .current_count,
        1
    );
}

#[test]
fn queued_wait_all_preserves_abandonment_until_the_whole_set_is_ready() {
    let runtime = Runtime::new();
    let mutex = runtime
        .create_mutex(true, AccessMask::QUERY_STATE.union(AccessMask::SYNCHRONIZE))
        .expect("create owned mutant");
    let event = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("create ready auto-reset event");
    let semaphore = runtime
        .create_semaphore(0, 1, AccessMask::ALL)
        .expect("create missing wait-all unit");
    let (started_sender, started_receiver) = mpsc::channel();
    let (finished_sender, finished_receiver) = mpsc::channel();
    thread::scope(|scope| {
        let worker = scope.spawn(|| {
            started_sender
                .send(())
                .expect("announce abandoned wait-all");
            let result =
                runtime.wait_multiple(&[&event, &mutex, &semaphore], WaitMode::All, BOUNDED);
            finished_sender
                .send(result)
                .expect("deliver abandoned wait-all completion");
            assert_eq!(result, Ok(WaitResult::Satisfied(WaitOutcome::Abandoned(0))));
            assert!(
                runtime
                    .query_mutex(&mutex)
                    .expect("query wait-all acquisition")
                    .owned_by_caller
            );
            assert_eq!(runtime.release_mutex(&mutex), Ok(0));
        });
        started_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("wait-all waiter starts");
        assert_still_blocked(&finished_receiver);
        assert_eq!(runtime.abandon_mutex(&mutex), Ok(true));
        assert_still_blocked(&finished_receiver);
        let retained = runtime
            .query_mutex(&mutex)
            .expect("query abandonment before final wait-all member");
        assert!(
            retained.abandoned_state,
            "an incomplete queued wait-all cannot clear abandonment"
        );
        assert_eq!(
            retained.current_count, 1,
            "an incomplete queued wait-all cannot reserve the mutant"
        );
        assert!(
            runtime
                .query_event(&event)
                .expect("query unreserved auto-reset event")
                .event_state
        );
        assert_eq!(runtime.release_semaphore(&semaphore, 1), Ok(0));
        let observed = finished_receiver
            .recv_timeout(CHANNEL_LIMIT)
            .expect("complete set wakes abandoned wait-all");
        worker.join().expect("join abandoned wait-all waiter");
        assert_eq!(
            observed,
            Ok(WaitResult::Satisfied(WaitOutcome::Abandoned(0)))
        );
    });
    let released = runtime
        .query_mutex(&mutex)
        .expect("query released wait-all mutant");
    assert_eq!(released.current_count, 1);
    assert!(
        !released.abandoned_state,
        "successful wait-all reports abandonment only once"
    );
    assert_eq!(runtime.wait(&event, POLL), Ok(WaitResult::TimedOut));
    assert_eq!(runtime.wait(&semaphore, POLL), Ok(WaitResult::TimedOut));
}

#[test]
fn signal_and_wait_sets_either_event_kind_before_consuming_the_wait_target() {
    for kind in [EventKind::Notification, EventKind::Synchronization] {
        let runtime = Runtime::new();
        let signal = runtime
            .create_event(kind, false, AccessMask::ALL)
            .expect("create signal event");
        let modifier = runtime
            .duplicate(&signal, AccessMask::MODIFY_STATE)
            .expect("grant only signal rights");
        let target = runtime
            .create_event(EventKind::Synchronization, true, AccessMask::ALL)
            .expect("create ready wait target");
        let waiter = runtime
            .duplicate(&target, AccessMask::SYNCHRONIZE)
            .expect("grant only wait rights");
        assert_eq!(
            runtime.signal_and_wait(&modifier, &waiter, POLL),
            Ok(signaled(0)),
            "signal-and-wait must not require query or wait rights on the signal entry"
        );
        assert!(
            runtime
                .query_event(&signal)
                .expect("query successfully signaled event")
                .event_state
        );
        assert!(
            !runtime
                .query_event(&target)
                .expect("query consumed wait target")
                .event_state
        );
    }
}

#[test]
fn signal_and_wait_accepts_the_same_event_and_separately_permissioned_aliases() {
    for kind in [EventKind::Notification, EventKind::Synchronization] {
        let runtime = Runtime::new();
        let event = runtime
            .create_event(kind, false, AccessMask::ALL)
            .expect("create unsignaled self target");
        let modifier = runtime
            .duplicate(&event, AccessMask::MODIFY_STATE)
            .expect("create signal-only alias");
        let waiter = runtime
            .duplicate(&event, AccessMask::SYNCHRONIZE)
            .expect("create wait-only alias");
        assert_eq!(
            runtime.signal_and_wait(&event, &event, POLL),
            Ok(signaled(0)),
            "a self target must be checked after signaling"
        );
        assert_eq!(
            runtime
                .query_event(&event)
                .expect("query direct self target")
                .event_state,
            kind == EventKind::Notification
        );
        runtime
            .reset_event(&event)
            .expect("reset between direct and aliased self waits");
        assert_eq!(
            runtime.signal_and_wait(&modifier, &waiter, POLL),
            Ok(signaled(0)),
            "aliases share one model but retain independent permissions"
        );
        assert_eq!(
            runtime
                .query_event(&event)
                .expect("query aliased self target")
                .event_state,
            kind == EventKind::Notification
        );
    }
}

#[test]
fn signal_and_wait_releases_exactly_one_semaphore_unit_even_on_timeout() {
    let runtime = Runtime::new();
    let semaphore = runtime
        .create_semaphore(0, 3, AccessMask::ALL)
        .expect("create semaphore to signal");
    let modifier = runtime
        .duplicate(&semaphore, AccessMask::MODIFY_STATE)
        .expect("create signal-only semaphore alias");
    let target = runtime
        .create_event(EventKind::Synchronization, false, AccessMask::ALL)
        .expect("create blocked wait target");
    assert_eq!(
        runtime.signal_and_wait(&modifier, &target, POLL),
        Ok(WaitResult::TimedOut)
    );
    assert_eq!(
        runtime
            .query_semaphore(&semaphore)
            .expect("query signal retained after timeout")
            .current_count,
        1,
        "timeout must neither undo nor repeat the release"
    );
    runtime.set_event(&target).expect("make wait target ready");
    assert_eq!(
        runtime.signal_and_wait(&modifier, &target, POLL),
        Ok(signaled(0))
    );
    assert_eq!(
        runtime
            .query_semaphore(&semaphore)
            .expect("query release on successful wait")
            .current_count,
        2
    );
}

#[test]
fn signal_and_wait_semaphore_self_aliases_release_before_acquiring() {
    let runtime = Runtime::new();
    let semaphore = runtime
        .create_semaphore(0, 1, AccessMask::ALL)
        .expect("create empty self-target semaphore");
    let modifier = runtime
        .duplicate(&semaphore, AccessMask::MODIFY_STATE)
        .expect("create signal-only alias");
    let waiter = runtime
        .duplicate(&semaphore, AccessMask::SYNCHRONIZE)
        .expect("create wait-only alias");
    assert_eq!(
        runtime.signal_and_wait(&modifier, &waiter, POLL),
        Ok(signaled(0))
    );
    assert_eq!(
        runtime
            .query_semaphore(&semaphore)
            .expect("query consumed self signal")
            .current_count,
        0
    );
    runtime
        .release_semaphore(&semaphore, 1)
        .expect("fill self-target semaphore");
    assert_eq!(
        runtime.signal_and_wait(&modifier, &waiter, POLL),
        Err(RuntimeError::Sync(SyncError::SemaphoreLimitExceeded)),
        "a full semaphore must fail signaling before a ready self wait can consume a unit"
    );
    assert_eq!(
        runtime
            .query_semaphore(&semaphore)
            .expect("query failed self signal")
            .current_count,
        1
    );
}

#[test]
fn signal_and_wait_mutant_needs_synchronize_unlike_zero_rights_release() {
    let runtime = Runtime::new();
    let mutex = runtime
        .create_mutex(true, AccessMask::QUERY_STATE.union(AccessMask::SYNCHRONIZE))
        .expect("create owned mutant");
    let powerless = runtime
        .duplicate(&mutex, AccessMask::NONE)
        .expect("create zero-rights mutant alias");
    let target = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("create ready wait target");
    assert_eq!(
        runtime.signal_and_wait(&powerless, &target, POLL),
        Err(RuntimeError::AccessDenied),
        "Wine mutant signal-and-wait requires SYNCHRONIZE even for the owner"
    );
    assert!(
        runtime
            .query_mutex(&mutex)
            .expect("query ownership after denied signal")
            .owned_by_caller
    );
    assert_eq!(
        runtime.release_mutex(&powerless),
        Ok(0),
        "ordinary mutant release still permits a zero-rights owner handle"
    );
    assert_eq!(
        runtime.signal_and_wait(&mutex, &target, POLL),
        Err(RuntimeError::Sync(SyncError::MutantNotOwned)),
        "an unowned mutant cannot be signaled even if the wait target is ready"
    );
    assert!(
        runtime
            .query_event(&target)
            .expect("query unconsumed target after signal failures")
            .event_state
    );
    assert_eq!(runtime.wait(&mutex, POLL), Ok(signaled(0)));
    assert_eq!(
        runtime.signal_and_wait(&mutex, &target, POLL),
        Ok(signaled(0)),
        "SYNCHRONIZE suffices without a mutant modify bit"
    );
    assert_eq!(
        runtime
            .query_mutex(&mutex)
            .expect("query released mutant")
            .current_count,
        1
    );
}

#[test]
fn signal_and_wait_mutant_releases_one_recursion_level_and_can_reacquire_itself() {
    let runtime = Runtime::new();
    let mutex = runtime
        .create_mutex(true, AccessMask::QUERY_STATE.union(AccessMask::SYNCHRONIZE))
        .expect("create owned mutant");
    let alias = runtime
        .duplicate(&mutex, AccessMask::SYNCHRONIZE)
        .expect("create mutant signal/wait alias");
    let target = runtime
        .create_event(EventKind::Notification, false, AccessMask::ALL)
        .expect("create blocked wait target");
    assert_eq!(runtime.wait(&mutex, POLL), Ok(signaled(0)));
    assert_eq!(
        runtime.signal_and_wait(&alias, &target, POLL),
        Ok(WaitResult::TimedOut)
    );
    let retained = runtime
        .query_mutex(&mutex)
        .expect("query remaining recursion");
    assert!(
        retained.owned_by_caller,
        "one signal releases only one of two owned recursion levels"
    );
    assert_eq!(retained.current_count, 0);
    assert_eq!(
        runtime.signal_and_wait(&alias, &mutex, POLL),
        Ok(signaled(0)),
        "a mutant can release its last level and then reacquire itself"
    );
    let reacquired = runtime
        .query_mutex(&mutex)
        .expect("query self reacquisition");
    assert!(reacquired.owned_by_caller);
    assert_eq!(reacquired.current_count, 0);
    assert_eq!(runtime.release_mutex(&mutex), Ok(0));
}

#[test]
fn signal_and_wait_nonowner_cannot_release_a_mutant_or_consume_a_ready_target() {
    let runtime = Runtime::new();
    let mutex = runtime
        .create_mutex(true, AccessMask::QUERY_STATE.union(AccessMask::SYNCHRONIZE))
        .expect("create parent-owned mutant");
    let target = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("create ready wait target");
    thread::scope(|scope| {
        let worker = scope.spawn(|| runtime.signal_and_wait(&mutex, &target, POLL));
        let result = worker.join().expect("join nonowner signal-and-wait caller");
        assert_eq!(result, Err(RuntimeError::Sync(SyncError::MutantNotOwned)));
    });
    assert!(
        runtime
            .query_mutex(&mutex)
            .expect("query preserved parent ownership")
            .owned_by_caller
    );
    assert!(
        runtime
            .query_event(&target)
            .expect("query unconsumed wait target")
            .event_state
    );
    assert_eq!(runtime.release_mutex(&mutex), Ok(0));
}

#[test]
fn signal_and_wait_bad_wait_handles_prevent_all_signal_transitions() {
    let runtime = Runtime::new();
    let other_runtime = Runtime::new();
    let event = runtime
        .create_event(EventKind::Notification, false, AccessMask::ALL)
        .expect("create unsignaled event");
    let semaphore = runtime
        .create_semaphore(0, 1, AccessMask::ALL)
        .expect("create empty semaphore");
    let mutex = runtime
        .create_mutex(true, AccessMask::QUERY_STATE.union(AccessMask::SYNCHRONIZE))
        .expect("create owned mutant");
    let target = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("create ready wait target");
    let denied = runtime
        .duplicate(&target, AccessMask::QUERY_STATE)
        .expect("create nonwaitable target alias");
    let closed = runtime
        .duplicate(&target, AccessMask::SYNCHRONIZE)
        .expect("create closeable target alias");
    runtime.close(&closed).expect("invalidate target alias");
    let foreign = other_runtime
        .create_event(EventKind::Notification, true, AccessMask::ALL)
        .expect("create foreign target");
    for signal in [&event, &semaphore, &mutex] {
        for (wait, expected) in [
            (&closed, RuntimeError::InvalidHandle),
            (&foreign, RuntimeError::InvalidHandle),
            (&denied, RuntimeError::AccessDenied),
        ] {
            assert_eq!(
                runtime.signal_and_wait(signal, wait, POLL),
                Err(expected),
                "wait-handle failures must precede and prevent signaling"
            );
        }
    }
    assert!(
        !runtime
            .query_event(&event)
            .expect("query unsignaled event")
            .event_state
    );
    assert_eq!(
        runtime
            .query_semaphore(&semaphore)
            .expect("query unreleased semaphore")
            .current_count,
        0
    );
    let owned = runtime
        .query_mutex(&mutex)
        .expect("query unreleased mutant");
    assert!(owned.owned_by_caller);
    assert_eq!(owned.current_count, 0);
    assert!(
        runtime
            .query_event(&target)
            .expect("query preserved target signal")
            .event_state
    );
    assert_eq!(runtime.release_mutex(&mutex), Ok(0));
}

#[test]
fn signal_and_wait_uses_live_wine_inproc_signal_access_first_error_ordering() {
    let runtime = Runtime::new();
    let event = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("create ready event");
    let denied = runtime
        .duplicate(&event, AccessMask::QUERY_STATE)
        .expect("create entry lacking both signal and wait rights");
    let closed = runtime
        .duplicate(&event, AccessMask::ALL)
        .expect("create closeable alias");
    runtime.close(&closed).expect("invalidate alias");
    let semaphore = runtime
        .create_semaphore(0, 1, AccessMask::ALL)
        .expect("create signal semaphore");
    let denied_semaphore = runtime
        .duplicate(&semaphore, AccessMask::SYNCHRONIZE)
        .expect("create semaphore alias without modify rights");
    let mutex = runtime
        .create_mutex(true, AccessMask::QUERY_STATE.union(AccessMask::SYNCHRONIZE))
        .expect("create owned mutant");
    let zero_rights = runtime
        .duplicate(&mutex, AccessMask::NONE)
        .expect("create zero-rights mutant signal alias");
    assert_eq!(
        runtime.signal_and_wait(&closed, &denied, POLL),
        Err(RuntimeError::InvalidHandle),
        "live Wine validates signal existence before wait access"
    );
    for signal in [&denied, &denied_semaphore, &zero_rights] {
        assert_eq!(
            runtime.signal_and_wait(signal, &closed, POLL),
            Err(RuntimeError::AccessDenied),
            "live Wine validates event/semaphore/mutant signal access before the wait handle"
        );
    }
    assert_eq!(
        runtime
            .query_semaphore(&semaphore)
            .expect("query unreleased semaphore")
            .current_count,
        0
    );
    let preserved = runtime
        .query_mutex(&mutex)
        .expect("query preserved mutant ownership");
    assert!(preserved.owned_by_caller);
    assert_eq!(preserved.current_count, 0);
    assert_eq!(runtime.release_mutex(&zero_rights), Ok(0));
    assert!(
        runtime
            .query_event(&event)
            .expect("query untouched event after dual-invalid calls")
            .event_state
    );
}

#[test]
fn signal_and_wait_validates_wait_before_signal_ownership_or_limit_checks() {
    let runtime = Runtime::new();
    let full = runtime
        .create_semaphore(1, 1, AccessMask::ALL)
        .expect("create full signal semaphore");
    let unowned = runtime
        .create_mutex(
            false,
            AccessMask::QUERY_STATE.union(AccessMask::SYNCHRONIZE),
        )
        .expect("create unowned signal mutant");
    let target = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("create ready wait target");
    let denied = runtime
        .duplicate(&target, AccessMask::QUERY_STATE)
        .expect("create nonwaitable target alias");
    let closed = runtime
        .duplicate(&target, AccessMask::SYNCHRONIZE)
        .expect("create closeable target alias");
    runtime.close(&closed).expect("invalidate target alias");
    for signal in [&full, &unowned] {
        for (wait, expected) in [
            (&closed, RuntimeError::InvalidHandle),
            (&denied, RuntimeError::AccessDenied),
        ] {
            assert_eq!(
                runtime.signal_and_wait(signal, wait, POLL),
                Err(expected),
                "wait validation follows signal access but precedes semaphore limits and mutant ownership"
            );
        }
    }
    assert_eq!(
        runtime
            .query_semaphore(&full)
            .expect("query unchanged full semaphore")
            .current_count,
        1
    );
    assert_eq!(
        runtime
            .query_mutex(&unowned)
            .expect("query unchanged unowned mutant")
            .current_count,
        1
    );
    assert!(
        runtime
            .query_event(&target)
            .expect("query unconsumed wait target")
            .event_state
    );
}

#[test]
fn signal_and_wait_invalid_or_denied_signals_do_not_consume_the_wait_target() {
    let runtime = Runtime::new();
    let other_runtime = Runtime::new();
    let event = runtime
        .create_event(EventKind::Notification, false, AccessMask::ALL)
        .expect("create signal event");
    let semaphore = runtime
        .create_semaphore(0, 1, AccessMask::ALL)
        .expect("create signal semaphore");
    let denied_event = runtime
        .duplicate(&event, AccessMask::SYNCHRONIZE)
        .expect("create event without modify rights");
    let denied_semaphore = runtime
        .duplicate(&semaphore, AccessMask::SYNCHRONIZE)
        .expect("create semaphore without modify rights");
    let closed = runtime
        .duplicate(&event, AccessMask::ALL)
        .expect("create closeable signal alias");
    runtime.close(&closed).expect("invalidate signal alias");
    let foreign = other_runtime
        .create_event(EventKind::Notification, false, AccessMask::ALL)
        .expect("create foreign signal event");
    let target = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("create ready wait target");
    for (signal, expected) in [
        (&denied_event, RuntimeError::AccessDenied),
        (&denied_semaphore, RuntimeError::AccessDenied),
        (&closed, RuntimeError::InvalidHandle),
        (&foreign, RuntimeError::InvalidHandle),
    ] {
        assert_eq!(
            runtime.signal_and_wait(signal, &target, POLL),
            Err(expected)
        );
        assert!(
            runtime
                .query_event(&target)
                .expect("query wait target after failed signal validation")
                .event_state,
            "failed signaling must not consume a ready target"
        );
    }
    assert!(
        !runtime
            .query_event(&event)
            .expect("query denied signal event")
            .event_state
    );
    assert_eq!(
        runtime
            .query_semaphore(&semaphore)
            .expect("query denied signal semaphore")
            .current_count,
        0
    );
    assert!(
        !other_runtime
            .query_event(&foreign)
            .expect("query foreign signal event")
            .event_state
    );
}

#[test]
fn signal_and_wait_failed_signal_preserves_an_abandoned_wait_target() {
    let runtime = Runtime::new();
    let semaphore = runtime
        .create_semaphore(1, 1, AccessMask::ALL)
        .expect("create full signal semaphore");
    let mutex = runtime
        .create_mutex(true, AccessMask::QUERY_STATE.union(AccessMask::SYNCHRONIZE))
        .expect("create mutant to abandon");
    assert_eq!(runtime.abandon_mutex(&mutex), Ok(true));
    assert_eq!(
        runtime.signal_and_wait(&semaphore, &mutex, POLL),
        Err(RuntimeError::Sync(SyncError::SemaphoreLimitExceeded))
    );
    let untouched = runtime
        .query_mutex(&mutex)
        .expect("query abandonment after failed signal");
    assert!(
        untouched.abandoned_state,
        "failed signaling must not clear target abandonment"
    );
    assert_eq!(untouched.current_count, 1);
    assert_eq!(
        runtime
            .query_semaphore(&semaphore)
            .expect("query failed release count")
            .current_count,
        1
    );
    let event = runtime
        .create_event(EventKind::Notification, false, AccessMask::ALL)
        .expect("create valid signal event");
    assert_eq!(
        runtime.signal_and_wait(&event, &mutex, POLL),
        Ok(WaitResult::Satisfied(WaitOutcome::Abandoned(0)))
    );
    assert!(
        runtime
            .query_event(&event)
            .expect("query successful event signal")
            .event_state
    );
    let acquired = runtime
        .query_mutex(&mutex)
        .expect("query acquired abandoned target");
    assert!(acquired.owned_by_caller);
    assert!(!acquired.abandoned_state);
    assert_eq!(runtime.release_mutex(&mutex), Ok(0));
}

#[test]
fn signal_and_wait_finite_timeout_keeps_the_successful_signal() {
    let runtime = Runtime::new();
    let event = runtime
        .create_event(EventKind::Notification, false, AccessMask::ALL)
        .expect("create signal event");
    let target = runtime
        .create_semaphore(0, 1, AccessMask::ALL)
        .expect("create blocked target");
    let started = Instant::now();
    assert_eq!(
        runtime.signal_and_wait(
            &event,
            &target,
            WaitTimeout::Finite(Duration::from_millis(20))
        ),
        Ok(WaitResult::TimedOut)
    );
    assert!(
        started.elapsed() >= Duration::from_millis(20),
        "signal-and-wait must block until its original finite deadline"
    );
    assert!(
        runtime
            .query_event(&event)
            .expect("query signal retained after timeout")
            .event_state
    );
    assert_eq!(runtime.release_semaphore(&target, 1), Ok(0));
    assert_eq!(
        runtime.wait(&target, POLL),
        Ok(signaled(0)),
        "timed-out registration cannot consume a future target release"
    );
}

#[test]
fn signal_and_wait_unrepresentable_timeout_changes_neither_object() {
    let runtime = Runtime::new();
    let event = runtime
        .create_event(EventKind::Notification, false, AccessMask::ALL)
        .expect("create unsignaled source");
    let target = runtime
        .create_event(EventKind::Synchronization, true, AccessMask::ALL)
        .expect("create ready target");
    assert_eq!(
        runtime.signal_and_wait(&event, &target, WaitTimeout::Finite(Duration::MAX)),
        Err(RuntimeError::TimeoutOutOfRange)
    );
    assert!(
        !runtime
            .query_event(&event)
            .expect("query signal after host timeout failure")
            .event_state
    );
    assert!(
        runtime
            .query_event(&target)
            .expect("query target after host timeout failure")
            .event_state
    );
}

#[test]
fn signal_and_wait_registration_cannot_miss_an_immediately_reset_reply() {
    let runtime = Runtime::new();
    let request = runtime
        .create_event(EventKind::Synchronization, false, AccessMask::ALL)
        .expect("create request event");
    let reply = runtime
        .create_event(EventKind::Notification, false, AccessMask::ALL)
        .expect("create transient reply event");
    let worker_runtime = runtime.clone();
    let worker_request = request.clone();
    let worker_reply = reply.clone();
    let (continue_sender, continue_receiver) = mpsc::channel();
    thread::scope(|scope| {
        let worker = scope.spawn(move || {
            for _ in 0..32 {
                assert_eq!(
                    worker_runtime.signal_and_wait(&worker_request, &worker_reply, BOUNDED),
                    Ok(signaled(0)),
                    "reply must not slip between request signaling and wait registration"
                );
                continue_receiver
                    .recv_timeout(CHANNEL_LIMIT)
                    .expect("reply is reset before starting the next round");
            }
        });
        for _ in 0..32 {
            assert_eq!(
                runtime.wait(&request, BOUNDED),
                Ok(signaled(0)),
                "worker must signal each request before waiting"
            );
            assert_eq!(runtime.set_event(&reply), Ok(false));
            assert_eq!(runtime.reset_event(&reply), Ok(true));
            continue_sender
                .send(())
                .expect("allow next signal-and-wait round");
        }
        worker
            .join()
            .expect("join bounded signal-and-wait handshake worker");
    });
}

#[test]
fn signal_and_wait_registration_pins_a_closed_wait_target() {
    let runtime = Runtime::new();
    let request = runtime
        .create_event(EventKind::Synchronization, false, AccessMask::ALL)
        .expect("create registration handshake event");
    let target = runtime
        .create_event(EventKind::Notification, false, AccessMask::ALL)
        .expect("create wait target");
    let modifier = runtime
        .duplicate(&target, AccessMask::MODIFY_STATE)
        .expect("retain reply signal entry");
    thread::scope(|scope| {
        let worker = scope.spawn(|| runtime.signal_and_wait(&request, &target, BOUNDED));
        assert_eq!(
            runtime.wait(&request, BOUNDED),
            Ok(signaled(0)),
            "observing the request under the lock establishes that the target wait is registered"
        );
        runtime
            .close(&request)
            .expect("close source after signaling");
        runtime
            .close(&target)
            .expect("registered wait pins its closed target");
        assert_eq!(runtime.set_event(&modifier), Ok(false));
        assert_eq!(runtime.reset_event(&modifier), Ok(true));
        runtime
            .close(&modifier)
            .expect("close final target entry before joining");
        let result = worker
            .join()
            .expect("join signal-and-wait with closed target");
        assert_eq!(result, Ok(signaled(0)));
    });
    assert_eq!(
        runtime.wait(&target, POLL),
        Err(RuntimeError::InvalidHandle)
    );
}

#[test]
fn signal_and_wait_self_target_respects_existing_queued_waiters() {
    let runtime = Runtime::new();
    let request = runtime
        .create_event(EventKind::Synchronization, false, AccessMask::ALL)
        .expect("create registration handshake event");
    let event = runtime
        .create_event(EventKind::Synchronization, false, AccessMask::ALL)
        .expect("create contended auto-reset event");
    thread::scope(|scope| {
        let worker = scope.spawn(|| runtime.signal_and_wait(&request, &event, BOUNDED));
        assert_eq!(runtime.wait(&request, BOUNDED), Ok(signaled(0)));
        let result = runtime.signal_and_wait(&event, &event, POLL);
        let queued_result = worker
            .join()
            .expect("join earlier registered self-target competitor");
        assert_eq!(
            result,
            Ok(WaitResult::TimedOut),
            "the earlier queued waiter consumes the auto-reset signal once"
        );
        assert_eq!(queued_result, Ok(signaled(0)));
    });
    assert!(
        !runtime
            .query_event(&event)
            .expect("query singly consumed signal")
            .event_state
    );
}

#[test]
fn runtime_errors_preserve_model_source_and_ntstatus() {
    for (error, expected) in [
        (RuntimeError::InvalidHandle, STATUS_INVALID_HANDLE),
        (RuntimeError::AccessDenied, STATUS_ACCESS_DENIED),
        (RuntimeError::InvalidAccessMask, STATUS_INVALID_PARAMETER),
        (RuntimeError::DuplicateObject, STATUS_INVALID_PARAMETER),
        (RuntimeError::TimeoutOutOfRange, STATUS_INVALID_PARAMETER),
        (
            RuntimeError::ResourceExhausted,
            STATUS_INSUFFICIENT_RESOURCES,
        ),
        (RuntimeError::Poisoned, STATUS_UNSUCCESSFUL),
        (RuntimeError::InconsistentState, STATUS_UNSUCCESSFUL),
        (
            RuntimeError::from(SyncError::InvalidWaitCount),
            STATUS_INVALID_PARAMETER_1,
        ),
        (
            RuntimeError::from(SyncError::ObjectTypeMismatch),
            STATUS_OBJECT_TYPE_MISMATCH,
        ),
        (
            RuntimeError::from(SyncError::MutantNotOwned),
            STATUS_MUTANT_NOT_OWNED,
        ),
        (
            RuntimeError::from(SyncError::SemaphoreLimitExceeded),
            STATUS_SEMAPHORE_LIMIT_EXCEEDED,
        ),
    ] {
        assert_eq!(error.status(), expected);
        assert!(
            !error.to_string().is_empty(),
            "errors have actionable display text"
        );
        assert_eq!(
            error.source().is_some(),
            matches!(error, RuntimeError::Sync(_))
        );
    }
    let model_failure = RuntimeError::from(SyncError::InvalidParameter);
    assert_eq!(
        model_failure
            .source()
            .expect("model source retained")
            .to_string(),
        SyncError::InvalidParameter.to_string()
    );
}
