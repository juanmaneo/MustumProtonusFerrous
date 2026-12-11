//! Regression tests for threadpool handles retaining their issuing owner.

use mpf_ntdll::ntstatus::STATUS_INVALID_HANDLE;
use mpf_ntdll::threadpool::{Pool, Priority, StackInformation, ThreadpoolError, TimerQueue};

const STACK: StackInformation = StackInformation {
    reserve: 0,
    commit: 0,
};

#[test]
fn foreign_work_handle_with_matching_index_is_rejected() {
    let mut source = Pool::new(STACK);
    let foreign = source.alloc_work(Priority::Normal);

    let mut target = Pool::new(STACK);
    let local = target.alloc_work(Priority::Normal);

    assert_ne!(
        foreign, local,
        "same-index handles from distinct pools differ"
    );
    assert_eq!(
        target.post(foreign),
        Err(ThreadpoolError::UnknownWork),
        "post must reject a foreign handle even when its index exists locally"
    );
    assert_eq!(
        target.pending(foreign),
        Err(ThreadpoolError::UnknownWork),
        "pending must reject a foreign handle"
    );
    assert_eq!(
        target.running(foreign),
        Err(ThreadpoolError::UnknownWork),
        "running must reject a foreign handle"
    );
    assert_eq!(
        target.complete(foreign),
        Err(ThreadpoolError::UnknownWork),
        "complete must reject a foreign handle"
    );
    assert_eq!(
        target.cancel(foreign),
        Err(ThreadpoolError::UnknownWork),
        "cancel must reject a foreign handle"
    );
    assert_eq!(
        ThreadpoolError::UnknownWork.status(),
        STATUS_INVALID_HANDLE,
        "foreign work handles map to STATUS_INVALID_HANDLE"
    );
    assert_eq!(target.pending(local), Ok(0));
    assert_eq!(target.running(local), Ok(0));
    assert_eq!(
        target.busy_count(),
        0,
        "rejections must not mutate the pool"
    );
    assert_eq!(target.start_next(), None);

    assert_eq!(target.post(local), Ok(()), "a local handle remains usable");
    assert_eq!(target.start_next(), Some(local));
    assert_eq!(target.complete(local), Ok(()));
}

#[test]
fn foreign_timer_handle_with_matching_index_is_rejected() {
    let mut source = TimerQueue::default();
    let foreign = source.alloc();

    let mut target = TimerQueue::default();
    let local = target.alloc();

    assert_ne!(
        foreign, local,
        "same-index handles from distinct queues differ"
    );
    let is_set_error = target
        .is_set(foreign)
        .expect_err("is_set must reject a foreign timer handle");
    assert_eq!(is_set_error, ThreadpoolError::UnknownTimer);
    assert_eq!(is_set_error.status(), STATUS_INVALID_HANDLE);
    assert_eq!(
        target.set(foreign, Some(25), 0, 0, 0),
        Err(ThreadpoolError::UnknownTimer),
        "set must reject a foreign handle even when its index exists locally"
    );
    assert_eq!(target.is_set(local), Ok(false));
    assert_eq!(
        target.next_timeout(),
        None,
        "rejections must not mutate the queue"
    );

    assert_eq!(target.set(local, Some(25), 0, 0, 0), Ok(false));
    assert_eq!(target.fire_due(25), vec![local]);
}

#[test]
fn cloned_models_remap_queued_handles_to_their_new_owner() {
    let mut source_pool = Pool::new(STACK);
    let source_work = source_pool.alloc_work(Priority::Normal);
    assert_eq!(source_pool.post(source_work), Ok(()));

    let mut cloned_pool = source_pool.clone();
    assert_eq!(
        cloned_pool.post(source_work),
        Err(ThreadpoolError::UnknownWork),
        "a cloned pool must reject handles issued by its source"
    );
    let cloned_work = cloned_pool.start_next();
    assert!(
        cloned_work.is_some(),
        "the cloned queue should preserve pending work"
    );
    if let Some(cloned_work) = cloned_work {
        assert_ne!(cloned_work, source_work);
        assert_eq!(cloned_pool.complete(cloned_work), Ok(()));
    }

    let mut source_timers = TimerQueue::default();
    let source_timer = source_timers.alloc();
    assert_eq!(
        source_timers.set(source_timer, Some(25), 0, 0, 0),
        Ok(false)
    );

    let mut cloned_timers = source_timers.clone();
    assert_eq!(
        cloned_timers.is_set(source_timer),
        Err(ThreadpoolError::UnknownTimer),
        "a cloned queue must reject handles issued by its source"
    );
    let cloned_fired = cloned_timers.fire_due(25);
    assert_eq!(cloned_fired.len(), 1, "the cloned timer remains queued");
    if let Some(cloned_timer) = cloned_fired.first() {
        assert_ne!(*cloned_timer, source_timer);
        assert_eq!(cloned_timers.is_set(*cloned_timer), Ok(true));
    }
}
