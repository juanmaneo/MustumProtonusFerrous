//! Integration tests for `mpf_ntdll::threadpool`.
//!
//! Tests named `test_nt_tp_*` port one case from Wine's
//! `dlls/ntdll/tests/threadpool.c`. Tests named `ours_*` check behaviour of
//! `dlls/ntdll/threadpool.c` that the Wine test does not reach.
//!
//! The model has one clock. Times are 100 ns FILETIME units, and the tests pass
//! `now` explicitly, so Wine's wall-clock waits become exact due times.
//!
//! # Skipped Wine cases
//!
//! - `test_RtlQueueWorkItem` (lines 137-172) and `test_RtlRegisterWait`
//!   (lines 211-573). They run real worker threads and real waits.
//! - `test_tp_simple` (lines 587-633, 656-693 and 709-714). Its
//!   callbacks run on worker threads, it waits on semaphores, or it uses cleanup
//!   groups. Lines 634-646 are ported in `test_nt_tp_simple_priority_check`,
//!   lines 648-655 in `test_nt_tp_simple_version_9999_follows_c`, and lines
//!   694-708 in `test_nt_tp_simple_stack_information`.
//! - `test_tp_work` (lines 728-770). The callbacks run on a worker thread, so
//!   the counts depend on timing. Lines 753-765 are ported as exact counts in
//!   `test_nt_tp_work_max_threads_one`.
//! - `test_tp_work_scheduler` (lines 772-813 and 825-841). Lines 814-824 are
//!   ported as an exact run order in `test_nt_tp_work_scheduler_interleave`.
//!   The rest uses cleanup groups, which the model does not have.
//! - `test_tp_group_wait` (lines 875-951) and `test_tp_group_cancel`
//!   (lines 1033-1184). They use cleanup groups and worker threads.
//!   `simple_group_cancel_cb` (lines 955-973) calls `TpCallbackMayRunLong`,
//!   which needs a running callback instance.
//! - `test_tp_instance` (lines 1198-1242) and `test_tp_disassociate`
//!   (lines 1277-1382). They use callback instances and disassociation.
//! - `test_tp_timer` (lines 1390-1536). The checks at lines 1420-1470,
//!   1488-1508 and 1512-1530 are ported in `test_nt_tp_timer_states`,
//!   `test_nt_tp_timer_periodic` and `test_nt_tp_set_timer_ex`. There, the
//!   semaphore waits become `fire_due` calls. Not ported: setup and cleanup,
//!   the `pTpWaitForTimer` calls, and the `GetTickCount` check at lines
//!   1495-1503, which measures wall-clock time.
//! - `test_tp_window_length` (lines 1551-1652). Its semaphore and tick checks
//!   are wall-clock. Lines 1589-1606, 1608-1625 and 1627-1645 are ported in
//!   `test_nt_tp_window_length_not_merged`, `test_nt_tp_window_length_merged`
//!   and `test_nt_tp_window_length_todo_merged`. The last one is `todo_wine` in
//!   Wine, so it pins the model's merged wake-up (see Deviations).
//! - `test_tp_wait` (lines 1673-1907), `test_tp_multi_wait` (lines 1928-2032),
//!   `test_tp_io` (lines 2061-2268), `test_kernel32_tp_io` (lines 2281-2411)
//!   and `test_tp_wait_early_closure` (lines 2413-2497). They use wait objects,
//!   I/O completion ports and real threads.
//! - `START_TEST` (lines 2499-2521). It only drives the tests above.
//!
//! # Deviations from Wine
//!
//! - `TpSimpleTryPost` with version 9999 (line 652) expects
//!   `STATUS_INVALID_PARAMETER`, and Wine marks it `todo_wine`. The C code reads
//!   the priority only for version 3, so the port follows the C code and
//!   accepts it.
//! - `test_tp_window_length` (lines 1627-1645) expects the two timers to merge,
//!   and Wine marks it `todo_wine`. Its comment says Windows merges here. Wine
//!   arms its wake-up only when a timer becomes the head of its queue. Timer1 is
//!   set first, so Wine wakes at 100 ms for timer1 and again at 250 ms for
//!   timer2, and the two callbacks do not merge. The model wakes once, at
//!   250 ms, for both timers, so timer1 runs 150 ms late, still inside its
//!   200 ms window. Wine merges when timer2 is set first (lines 1608-1625), so
//!   its result depends on set order, and the model's does not. Adopting
//!   Wine's armed wake-up would change
//!   `ours_next_timeout_coalesces_within_window` from 5000 to 1000, which is
//!   other timer policy, so the model keeps its policy. See
//!   `TimerQueue::next_timeout`.
//! - A zero timeout is submitted when `fire_due` collects it, not inside
//!   `TpSetTimer`. Wine's test waits up to 50 ms on the semaphore (line 1462),
//!   so the port checks the firing at the `fire_due` call that follows `set`.

use mpf_ntdll::ntstatus::{STATUS_INVALID_HANDLE, STATUS_INVALID_PARAMETER};
use mpf_ntdll::threadpool::{
    environment_priority, Pool, Priority, StackInformation, ThreadpoolError, TimerQueue, WorkId,
};

// Stands in for the stack sizes of the test executable's header, which C reads
// when it allocates a pool.
const IMAGE_STACK: StackInformation = StackInformation {
    reserve: 0x0010_0000,
    commit: 0x0000_1000,
};

/// Runs every pending call of `pool`, completing each one at once, and returns
/// the items in run order.
fn drain(pool: &mut Pool) -> Vec<WorkId> {
    let mut order = Vec::new();
    while let Some(id) = pool.start_next() {
        pool.complete(id)
            .expect("a started call should be completable");
        order.push(id);
    }
    order
}

/// Port of Wine's `test_tp_simple` priority checks, lines 634-646.
#[test]
fn test_nt_tp_simple_priority_check() {
    // C 634-640: priorities HIGH + i for i in 0..3 are accepted under version 3.
    assert_eq!(
        environment_priority(3, 0),
        Ok(Priority::High),
        "priority 0 should be TP_CALLBACK_PRIORITY_HIGH"
    );
    assert_eq!(
        environment_priority(3, 1),
        Ok(Priority::Normal),
        "priority 1 should be TP_CALLBACK_PRIORITY_NORMAL"
    );
    assert_eq!(
        environment_priority(3, 2),
        Ok(Priority::Low),
        "priority 2 should be TP_CALLBACK_PRIORITY_LOW"
    );
    // C 643-645: priority 10 is rejected with STATUS_INVALID_PARAMETER.
    let err = environment_priority(3, 10).expect_err("priority 10 should be rejected");
    assert_eq!(err, ThreadpoolError::InvalidPriority(10));
    assert_eq!(
        err.status(),
        STATUS_INVALID_PARAMETER,
        "an invalid priority should give STATUS_INVALID_PARAMETER"
    );
}

/// Port of Wine's `test_tp_simple` invalid version check, lines 648-655.
#[test]
fn test_nt_tp_simple_version_9999_follows_c() {
    // C 648-655 expects STATUS_INVALID_PARAMETER and marks it todo_wine. The C
    // code reads the priority only for version 3, so an unknown version is not
    // an error here.
    assert_eq!(
        environment_priority(9999, 10),
        Ok(Priority::Normal),
        "version 9999 should not read the priority, so it gives Normal"
    );
}

/// Port of Wine's stack size checks in `test_tp_simple`, lines 694-708.
#[test]
fn test_nt_tp_simple_stack_information() {
    let mut pool = Pool::new(IMAGE_STACK);
    // C 695-697: a new pool reports the stack sizes of the executable's header.
    assert_eq!(
        pool.stack_information(),
        IMAGE_STACK,
        "a new pool should report the image's stack sizes"
    );

    // C 701-708: the threadpool does not validate the sizes, so one byte each is
    // stored unchanged.
    let tiny = StackInformation {
        reserve: 1,
        commit: 1,
    };
    pool.set_stack_information(tiny);
    assert_eq!(
        pool.stack_information(),
        tiny,
        "a stack size of one byte should be stored unchanged"
    );
}

/// Port of Wine's `test_tp_work` post and cancel counts, lines 753-765.
#[test]
fn test_nt_tp_work_max_threads_one() {
    let mut pool = Pool::new(IMAGE_STACK);
    pool.set_max_threads(1);
    let work = pool.alloc_work(Priority::Normal);

    // C 753-758: five identical posts each run once.
    for _ in 0..5 {
        pool.post(work)
            .expect("posting to a known work item should succeed");
    }
    assert_eq!(
        pool.worker_count(),
        1,
        "a single-thread pool should keep one worker"
    );
    let runs = drain(&mut pool);
    assert_eq!(runs.len(), 5, "five posted calls should each run once");

    // C 761-765: ten more posts, then cancel. Fewer than ten should run.
    for _ in 0..10 {
        pool.post(work)
            .expect("posting to a known work item should succeed");
    }
    let first = pool
        .start_next()
        .expect("one of the ten posted calls should start");
    pool.complete(first)
        .expect("the started call should be completable");
    assert_eq!(
        pool.cancel(work),
        Ok(9),
        "cancel should drop the nine calls that have not started"
    );
    assert_eq!(
        pool.pending(work),
        Ok(0),
        "no calls should remain pending after cancel"
    );
    assert_eq!(
        pool.start_next(),
        None,
        "no call should be left to start after cancel"
    );
    assert_eq!(pool.worker_count(), 1, "cancel should not add a worker");
}

/// Port of Wine's `test_tp_work_scheduler` interleave check, lines 814-824.
#[test]
fn test_nt_tp_work_scheduler_interleave() {
    let mut pool = Pool::new(IMAGE_STACK);
    pool.set_max_threads(1);
    let work = pool.alloc_work(Priority::Normal);
    let work2 = pool.alloc_work(Priority::Normal);

    // C 814-819: ten posts of each item, all queued before any runs.
    for _ in 0..10 {
        pool.post(work)
            .expect("posting to a known work item should succeed");
    }
    for _ in 0..10 {
        pool.post(work2)
            .expect("posting to a known work item should succeed");
    }

    // C 820-824: neither item blocks the other. With one thread, the lane
    // alternates between the two items as each callback completes.
    let mut order = Vec::new();
    for _ in 0..20 {
        let id = pool.start_next().expect("a queued call should start");
        order.push(id);
        pool.complete(id)
            .expect("the single worker should complete before starting another call");
    }
    assert_eq!(
        order[..4],
        [work, work2, work, work2],
        "the two items should take turns on the single thread"
    );
    assert_eq!(
        order.iter().filter(|id| **id == work).count(),
        10,
        "the first item should run all ten of its calls"
    );
    assert_eq!(
        order.iter().filter(|id| **id == work2).count(),
        10,
        "the second item should run all ten of its calls"
    );
    assert_eq!(pool.start_next(), None, "every call should have started");
    assert_eq!(
        pool.busy_count(),
        0,
        "completed callbacks should no longer count as busy"
    );
}

/// Port of Wine's `test_tp_timer` state checks, lines 1420-1470.
#[test]
fn test_nt_tp_timer_states() {
    let mut timers = TimerQueue::default();
    let timer = timers.alloc();
    assert_eq!(
        timers.is_set(timer),
        Ok(false),
        "a new timer should not be set"
    );

    // C 1423-1436: a relative timeout of 200 ms. It is not due after 100 ms
    // and fires at 200 ms.
    let mut now: u64 = 10_000_000;
    assert_eq!(
        timers.set(timer, Some(-2_000_000), 0, 0, now),
        Ok(false),
        "the first set should report the timer as not set before"
    );
    assert_eq!(
        timers.is_set(timer),
        Ok(true),
        "a set timer should report itself as set"
    );
    assert!(
        timers.fire_due(now + 1_000_000).is_empty(),
        "a 200 ms timer should not fire after 100 ms"
    );
    assert_eq!(
        timers.fire_due(now + 2_000_000),
        vec![timer],
        "a 200 ms timer should fire at 200 ms"
    );
    assert_eq!(
        timers.is_set(timer),
        Ok(true),
        "a fired one-shot timer should stay set until it is cancelled"
    );

    // C 1438-1452: an absolute due time 200 ms after the last firing.
    now = 12_000_000;
    assert_eq!(
        timers.set(timer, Some(14_000_000), 0, 0, now),
        Ok(true),
        "the previous set state should be reported as set"
    );
    assert!(
        timers.fire_due(13_000_000).is_empty(),
        "an absolute timer should not fire before its due time"
    );
    assert_eq!(
        timers.next_timeout(),
        Some(14_000_000),
        "the next timeout should be the absolute due time"
    );
    assert_eq!(
        timers.fire_due(14_000_000),
        vec![timer],
        "the absolute timer should fire when due"
    );

    // C 1454-1465: a zero timeout is submitted at once and is not queued.
    assert_eq!(timers.set(timer, Some(0), 0, 0, now), Ok(true));
    assert_eq!(
        timers.is_set(timer),
        Ok(true),
        "a zero-timeout timer should be set"
    );
    assert_eq!(
        timers.next_timeout(),
        None,
        "an immediate timer should not appear in the queued timeouts"
    );
    assert_eq!(
        timers.fire_due(now),
        vec![timer],
        "a zero-timeout timer should fire at once"
    );

    // C 1467-1470: cancelling reports the previous state and clears the flag.
    assert_eq!(
        timers.set(timer, None, 0, 0, now),
        Ok(true),
        "cancelling should report the previous set state"
    );
    assert_eq!(
        timers.is_set(timer),
        Ok(false),
        "a cancelled timer should not be set"
    );
    assert!(
        timers.fire_due(now + 1_000_000).is_empty(),
        "a cancelled timer should not fire"
    );
}

/// Port of Wine's `test_tp_timer` periodic firing, lines 1488-1508. The tick
/// check at lines 1495-1503 is not ported.
#[test]
fn test_nt_tp_timer_periodic() {
    let mut timers = TimerQueue::default();
    let timer = timers.alloc();

    // C 1489-1492: a relative timeout of 200 ms repeated every 200 ms.
    let now: u64 = 10_000_000;
    assert_eq!(timers.set(timer, Some(-2_000_000), 200, 0, now), Ok(false));
    assert_eq!(
        timers.is_set(timer),
        Ok(true),
        "a periodic timer should be set"
    );

    // C 1496-1500: three firings, each one period after the last.
    assert_eq!(
        timers.next_timeout(),
        Some(12_000_000),
        "the first firing should be 200 ms after the set"
    );
    assert_eq!(
        timers.fire_due(12_000_000),
        vec![timer],
        "first firing at 200 ms"
    );
    assert_eq!(
        timers.next_timeout(),
        Some(14_000_000),
        "the next firing should be one period later"
    );
    assert_eq!(
        timers.fire_due(14_000_000),
        vec![timer],
        "second firing at 400 ms"
    );
    assert_eq!(
        timers.fire_due(16_000_000),
        vec![timer],
        "third firing at 600 ms"
    );

    // C 1506-1508: unset the timer. The next firing should be dropped.
    assert_eq!(
        timers.set(timer, None, 0, 0, 16_000_000),
        Ok(true),
        "cancelling should report the previous set state"
    );
    assert_eq!(
        timers.is_set(timer),
        Ok(false),
        "a cancelled periodic timer should not be set"
    );
    assert!(
        timers.fire_due(18_000_000).is_empty(),
        "a cancelled periodic timer should not fire again"
    );
    assert_eq!(
        timers.next_timeout(),
        None,
        "no timeout should remain after cancel"
    );
}

/// Port of Wine's `TpSetTimerEx` calls, lines 1512-1530. C shares one body
/// between `TpSetTimer` and `TpSetTimerEx`. The model has one `set`, which
/// returns the value that `TpSetTimerEx` returns.
#[test]
fn test_nt_tp_set_timer_ex() {
    let mut timers = TimerQueue::default();
    let timer = timers.alloc();
    // C 1517-1518: a new timer is not set.
    assert_eq!(
        timers.is_set(timer),
        Ok(false),
        "a new timer should not be set"
    );

    // C 1519-1523: a relative timeout of 200 ms with a period of 200 ms. The
    // call returns the previous set state, which is FALSE.
    let now: u64 = 10_000_000;
    assert_eq!(
        timers.set(timer, Some(-2_000_000), 200, 0, now),
        Ok(false),
        "TpSetTimerEx should return FALSE when the timer was not set"
    );
    assert_eq!(
        timers.is_set(timer),
        Ok(true),
        "a timer given a timeout should be set"
    );

    // C 1526-1529: a NULL timeout cancels the timer. The call returns the
    // previous set state, which is TRUE.
    assert_eq!(
        timers.set(timer, None, 0, 0, now),
        Ok(true),
        "TpSetTimerEx should return TRUE when the timer was set"
    );
    assert_eq!(
        timers.is_set(timer),
        Ok(false),
        "a cancelled timer should not be set"
    );

    // C 1530 waits with cancel = TRUE, so the firing queued by the first call
    // must not run after the cancel.
    assert!(
        timers.fire_due(now + 2_000_000).is_empty(),
        "a cancelled timer should not fire when its first firing was due"
    );
}

/// Port of Wine's `test_tp_window_length` case with timers that are not
/// merged, lines 1589-1606.
#[test]
fn test_nt_tp_window_length_not_merged() {
    let mut timers = TimerQueue::default();
    let timer1 = timers.alloc();
    let timer2 = timers.alloc();
    // C 1593-1598: timer2 is due at 250 ms. timer1 is due at 100 ms with a
    // 75 ms window, which ends before timer2, so the wake-up stays at 100 ms.
    assert_eq!(timers.set(timer2, Some(2_500_000), 0, 0, 0), Ok(false));
    assert_eq!(timers.set(timer1, Some(1_000_000), 0, 75, 0), Ok(false));
    assert_eq!(
        timers.next_timeout(),
        Some(1_000_000),
        "the wake-up should be timer1's due time, since timer2 is past its window"
    );
    assert_eq!(
        timers.fire_due(1_000_000),
        vec![timer1],
        "timer1 should fire alone at 100 ms"
    );
    assert_eq!(
        timers.next_timeout(),
        Some(2_500_000),
        "the next wake-up should be timer2's due time"
    );
    assert_eq!(
        timers.fire_due(2_500_000),
        vec![timer2],
        "timer2 should fire alone at 250 ms"
    );
}

/// Port of Wine's `test_tp_window_length` case with timers that are merged,
/// lines 1608-1625.
#[test]
fn test_nt_tp_window_length_merged() {
    let mut timers = TimerQueue::default();
    let timer1 = timers.alloc();
    let timer2 = timers.alloc();
    // C 1612-1617: timer2 is due at 250 ms. timer1 is due at 100 ms with a
    // 200 ms window, which reaches timer2, so one wake-up serves both.
    assert_eq!(timers.set(timer2, Some(2_500_000), 0, 0, 0), Ok(false));
    assert_eq!(timers.set(timer1, Some(1_000_000), 0, 200, 0), Ok(false));
    assert_eq!(
        timers.next_timeout(),
        Some(2_500_000),
        "the wake-up should be timer2's due time, which is inside timer1's window"
    );
    assert_eq!(
        timers.fire_due(2_500_000),
        vec![timer1, timer2],
        "both timers should fire at the one wake-up"
    );
}

/// Port of Wine's `test_tp_window_length` case with timers that are merged,
/// lines 1627-1645. Wine marks this merge `todo_wine` and wakes at 100 ms and
/// 250 ms, so this pins the model's single merged wake-up (see Deviations).
#[test]
fn test_nt_tp_window_length_todo_merged() {
    let mut timers = TimerQueue::default();
    let timer1 = timers.alloc();
    let timer2 = timers.alloc();
    // C 1631-1633: timer1 is due at 100 ms with a 200 ms window. It is the only
    // timer, so Wine arms its wake-up at 100 ms.
    assert_eq!(timers.set(timer1, Some(1_000_000), 0, 200, 0), Ok(false));
    assert_eq!(
        timers.next_timeout(),
        Some(1_000_000),
        "the first wake-up should be timer1's due time"
    );
    // C 1634-1636: after a 50 ms sleep, timer2 is set at 250 ms. It is behind the
    // head, so Wine does not re-arm and keeps waking at 100 ms. The model moves
    // the wake-up to 250 ms. `now` is the time after the sleep, but due times are
    // absolute, so it does not change this result.
    assert_eq!(
        timers.set(timer2, Some(2_500_000), 0, 0, 500_000),
        Ok(false)
    );
    assert_eq!(
        timers.next_timeout(),
        Some(2_500_000),
        "the wake-up should be timer2's due time, inside timer1's window (Wine keeps 100 ms)"
    );
    assert_eq!(
        timers.fire_due(2_500_000),
        vec![timer1, timer2],
        "both timers should fire at the one wake-up"
    );
}

#[test]
fn ours_pool_defaults() {
    let pool = Pool::new(IMAGE_STACK);
    assert_eq!(
        pool.min_workers(),
        0,
        "a new pool should have a minimum of 0"
    );
    assert_eq!(
        pool.max_workers(),
        500,
        "a new pool should have a maximum of 500"
    );
    assert_eq!(pool.worker_count(), 0, "a new pool should have no workers");
    assert_eq!(pool.busy_count(), 0, "a new pool should have no busy work");
}

#[test]
fn ours_set_max_threads_zero_becomes_one() {
    let mut pool = Pool::new(IMAGE_STACK);
    pool.set_max_threads(0);
    assert_eq!(pool.max_workers(), 1, "a maximum of 0 should become 1");
}

#[test]
fn ours_set_max_threads_clamps_min() {
    let mut pool = Pool::new(IMAGE_STACK);
    pool.set_min_threads(4);
    assert_eq!(
        pool.worker_count(),
        4,
        "setting a minimum should start that many workers"
    );
    pool.set_max_threads(2);
    assert_eq!(
        pool.max_workers(),
        2,
        "the maximum should be the value given"
    );
    assert_eq!(
        pool.min_workers(),
        2,
        "the minimum should be lowered to the maximum"
    );
}

#[test]
fn ours_set_min_threads_raises_max() {
    let mut pool = Pool::new(IMAGE_STACK);
    pool.set_max_threads(3);
    pool.set_min_threads(8);
    assert_eq!(
        pool.min_workers(),
        8,
        "the minimum should be the value given"
    );
    assert_eq!(
        pool.max_workers(),
        8,
        "the maximum should be raised to the minimum"
    );
    assert_eq!(
        pool.worker_count(),
        8,
        "the workers should be raised to the minimum"
    );
}

#[test]
fn ours_alloc_work_starts_one_worker() {
    let mut pool = Pool::new(IMAGE_STACK);
    pool.alloc_work(Priority::Normal);
    assert_eq!(
        pool.worker_count(),
        1,
        "the first work item should start one worker"
    );
    pool.alloc_work(Priority::Low);
    assert_eq!(
        pool.worker_count(),
        1,
        "a second work item should not start another worker"
    );
}

#[test]
fn ours_post_adds_worker_only_up_to_max() {
    let mut pool = Pool::new(IMAGE_STACK);
    pool.set_max_threads(2);
    let a = pool.alloc_work(Priority::Normal);
    let b = pool.alloc_work(Priority::Normal);
    let c = pool.alloc_work(Priority::Normal);

    pool.post(a)
        .expect("posting to a known work item should succeed");
    assert_eq!(
        pool.worker_count(),
        1,
        "the first post should use the existing worker"
    );
    pool.post(b)
        .expect("posting to a known work item should succeed");
    assert_eq!(
        pool.worker_count(),
        2,
        "a post with every worker busy should add one"
    );
    pool.post(c)
        .expect("posting to a known work item should succeed");
    assert_eq!(
        pool.worker_count(),
        2,
        "workers should not exceed the maximum"
    );
    assert_eq!(
        pool.busy_count(),
        3,
        "every queued item should count as busy"
    );
}

#[test]
fn ours_priority_order_high_first() {
    let mut pool = Pool::new(IMAGE_STACK);
    let low = pool.alloc_work(Priority::Low);
    let normal = pool.alloc_work(Priority::Normal);
    let high = pool.alloc_work(Priority::High);
    pool.post(low)
        .expect("posting to a known work item should succeed");
    pool.post(normal)
        .expect("posting to a known work item should succeed");
    pool.post(high)
        .expect("posting to a known work item should succeed");

    assert_eq!(
        drain(&mut pool),
        vec![high, normal, low],
        "High should run before Normal, and Normal before Low"
    );
}

#[test]
fn ours_fifo_within_lane() {
    let mut pool = Pool::new(IMAGE_STACK);
    let a = pool.alloc_work(Priority::Normal);
    let b = pool.alloc_work(Priority::Normal);
    pool.post(a)
        .expect("posting to a known work item should succeed");
    pool.post(b)
        .expect("posting to a known work item should succeed");

    assert_eq!(
        drain(&mut pool),
        vec![a, b],
        "items of one priority should run in the order they were queued"
    );
}

#[test]
fn ours_start_next_respects_max_workers() {
    let mut pool = Pool::new(IMAGE_STACK);
    pool.set_max_threads(1);
    let work = pool.alloc_work(Priority::Normal);
    for _ in 0..2 {
        pool.post(work)
            .expect("posting to a known work item should succeed");
    }

    let first = pool.start_next().expect("the first callback should start");
    assert_eq!(pool.running(work), Ok(1), "one callback should be running");
    assert_eq!(
        pool.start_next(),
        None,
        "a single-worker pool cannot start another callback concurrently"
    );
    pool.complete(first)
        .expect("the first callback should complete");
    assert_eq!(
        pool.start_next(),
        Some(work),
        "the queued callback should start after the worker becomes free"
    );
    pool.complete(work)
        .expect("the queued callback should complete");
    assert_eq!(pool.start_next(), None, "no callback should remain queued");
}

#[test]
fn ours_repeat_post_counts_pending_then_requeues() {
    let mut pool = Pool::new(IMAGE_STACK);
    let work = pool.alloc_work(Priority::Normal);
    for _ in 0..3 {
        pool.post(work)
            .expect("posting to a known work item should succeed");
    }
    assert_eq!(
        pool.pending(work),
        Ok(3),
        "three posts should leave three pending"
    );
    assert_eq!(
        pool.busy_count(),
        1,
        "one queued item should count as one busy entry"
    );
    assert_eq!(pool.worker_count(), 2, "a second post can add a worker");

    let first = pool.start_next().expect("the first call should start");
    assert_eq!(
        pool.pending(work),
        Ok(2),
        "starting a call should reduce pending by one"
    );
    assert_eq!(
        pool.running(work),
        Ok(1),
        "starting a call should count it as running"
    );
    assert_eq!(
        pool.busy_count(),
        2,
        "the running call and requeued item should both count as busy"
    );

    let second = pool
        .start_next()
        .expect("the second worker should start the next call");
    assert_eq!(pool.running(work), Ok(2), "both workers should be running");
    assert_eq!(pool.busy_count(), 3, "the final call should remain queued");
    assert_eq!(
        pool.start_next(),
        None,
        "the third callback must wait while both workers are running"
    );

    pool.complete(first)
        .expect("one running callback should complete");
    let third = pool
        .start_next()
        .expect("the final call should start after a worker becomes free");
    assert_eq!(pool.pending(work), Ok(0), "all calls should have started");
    assert_eq!(
        pool.running(work),
        Ok(2),
        "two callbacks should still be running"
    );
    assert_eq!(pool.start_next(), None, "no further call should be queued");

    pool.complete(second)
        .expect("the second callback should complete");
    pool.complete(third)
        .expect("the final callback should complete");
    assert_eq!(
        pool.running(work),
        Ok(0),
        "all callbacks should be complete"
    );
    assert_eq!(
        pool.busy_count(),
        0,
        "completed work should no longer be busy"
    );
}

#[test]
fn ours_complete_releases_busy() {
    let mut pool = Pool::new(IMAGE_STACK);
    let work = pool.alloc_work(Priority::Normal);
    pool.post(work)
        .expect("posting to a known work item should succeed");
    assert_eq!(
        pool.start_next(),
        Some(work),
        "the posted call should start"
    );
    assert_eq!(pool.busy_count(), 1, "a running call should still be busy");

    assert_eq!(
        pool.complete(work),
        Ok(()),
        "a running call should complete"
    );
    assert_eq!(
        pool.running(work),
        Ok(0),
        "completing should clear the running count"
    );
    assert_eq!(
        pool.busy_count(),
        0,
        "completing should release the busy count"
    );
}

#[test]
fn ours_complete_without_running_is_rejected() {
    let mut pool = Pool::new(IMAGE_STACK);
    let work = pool.alloc_work(Priority::Normal);
    assert_eq!(
        pool.complete(work),
        Err(ThreadpoolError::NotRunning),
        "completing an item with no running call should be rejected"
    );

    pool.post(work)
        .expect("posting to a known work item should succeed");
    pool.start_next().expect("the posted call should start");
    pool.complete(work)
        .expect("the running call should complete");
    assert_eq!(
        pool.complete(work),
        Err(ThreadpoolError::NotRunning),
        "a second completion should be rejected"
    );
}

#[test]
fn ours_cancel_drops_pending_and_keeps_busy_count() {
    let mut pool = Pool::new(IMAGE_STACK);
    let a = pool.alloc_work(Priority::Normal);
    let b = pool.alloc_work(Priority::Normal);
    for _ in 0..3 {
        pool.post(a)
            .expect("posting to a known work item should succeed");
    }
    pool.post(b)
        .expect("posting to a known work item should succeed");

    assert_eq!(
        pool.cancel(a),
        Ok(3),
        "cancel should return the number of dropped calls"
    );
    assert_eq!(
        pool.pending(a),
        Ok(0),
        "cancel should leave no pending calls"
    );
    assert_eq!(
        pool.busy_count(),
        2,
        "cancel should leave busy unchanged, as C does"
    );
    assert_eq!(
        pool.start_next(),
        Some(b),
        "cancel should remove only the cancelled item from its lane"
    );
    assert_eq!(pool.start_next(), None, "the cancelled item should not run");
}

#[test]
fn ours_cancel_leaves_running_call() {
    let mut pool = Pool::new(IMAGE_STACK);
    let work = pool.alloc_work(Priority::Normal);
    pool.post(work)
        .expect("posting to a known work item should succeed");
    pool.post(work)
        .expect("posting to a known work item should succeed");
    assert_eq!(pool.start_next(), Some(work), "the first call should start");

    assert_eq!(
        pool.cancel(work),
        Ok(1),
        "cancel should drop the one call not started"
    );
    assert_eq!(
        pool.running(work),
        Ok(1),
        "cancel should not stop a running call"
    );
    assert_eq!(
        pool.start_next(),
        None,
        "the cancelled call should not be queued again"
    );
    assert_eq!(
        pool.complete(work),
        Ok(()),
        "the running call should still complete"
    );
}

#[test]
fn ours_start_next_on_empty_pool_is_none() {
    let mut pool = Pool::new(IMAGE_STACK);
    assert_eq!(
        pool.start_next(),
        None,
        "an empty pool should have no call to start"
    );
}

#[test]
fn ours_unknown_work_id_is_rejected_by_every_call() {
    let mut other = Pool::new(IMAGE_STACK);
    other.alloc_work(Priority::Normal);
    other.alloc_work(Priority::Normal);
    let stray = other.alloc_work(Priority::Normal);

    let mut pool = Pool::new(IMAGE_STACK);
    pool.alloc_work(Priority::Normal);
    assert_eq!(
        pool.post(stray),
        Err(ThreadpoolError::UnknownWork),
        "post should reject an id from another pool"
    );
    assert_eq!(
        pool.pending(stray),
        Err(ThreadpoolError::UnknownWork),
        "pending should reject an id from another pool"
    );
    assert_eq!(
        pool.running(stray),
        Err(ThreadpoolError::UnknownWork),
        "running should reject an id from another pool"
    );
    assert_eq!(
        pool.complete(stray),
        Err(ThreadpoolError::UnknownWork),
        "complete should reject an id from another pool"
    );
    assert_eq!(
        pool.cancel(stray),
        Err(ThreadpoolError::UnknownWork),
        "cancel should reject an id from another pool"
    );
    assert_eq!(
        pool.busy_count(),
        0,
        "a rejected call should not change the busy count"
    );
}

#[test]
fn ours_environment_version1_ignores_priority() {
    assert_eq!(
        environment_priority(1, 10),
        Ok(Priority::Normal),
        "version 1 has no priority field, so the value should be ignored"
    );
    assert_eq!(
        environment_priority(1, 0),
        Ok(Priority::Normal),
        "version 1 should give Normal whatever the priority is"
    );
}

#[test]
fn ours_priority_try_from_rejects_three() {
    assert_eq!(
        Priority::try_from(3_u32),
        Err(ThreadpoolError::InvalidPriority(3)),
        "TP_CALLBACK_PRIORITY_INVALID should be rejected"
    );
}

#[test]
fn ours_threadpool_error_status_values() {
    assert_eq!(
        ThreadpoolError::InvalidPriority(3).status(),
        STATUS_INVALID_PARAMETER,
        "an invalid priority should give STATUS_INVALID_PARAMETER"
    );
    assert_eq!(
        ThreadpoolError::UnknownWork.status(),
        STATUS_INVALID_HANDLE,
        "an unknown work id should give STATUS_INVALID_HANDLE"
    );
    assert_eq!(
        ThreadpoolError::UnknownTimer.status(),
        STATUS_INVALID_HANDLE,
        "an unknown timer id should give STATUS_INVALID_HANDLE"
    );
    assert_eq!(
        ThreadpoolError::NotRunning.status(),
        STATUS_INVALID_PARAMETER,
        "completing an item with no running call should give STATUS_INVALID_PARAMETER"
    );
}

#[test]
fn ours_threadpool_error_display_text() {
    assert_eq!(
        ThreadpoolError::InvalidPriority(7).to_string(),
        "invalid callback priority 7"
    );
    assert_eq!(
        ThreadpoolError::UnknownWork.to_string(),
        "work item is not in this pool"
    );
    assert_eq!(
        ThreadpoolError::UnknownTimer.to_string(),
        "timer is not in this queue"
    );
    assert_eq!(
        ThreadpoolError::NotRunning.to_string(),
        "work item has no running call"
    );
}

#[test]
fn ours_equal_due_keeps_insertion_order() {
    let mut timers = TimerQueue::default();
    let a = timers.alloc();
    let b = timers.alloc();
    let c = timers.alloc();
    for timer in [a, b, c] {
        timers
            .set(timer, Some(50), 0, 0, 0)
            .expect("setting a known timer should succeed");
    }

    assert_eq!(
        timers.fire_due(50),
        vec![a, b, c],
        "timers with the same due time should fire in the order they were set"
    );
}

#[test]
fn ours_relative_and_absolute_due_times() {
    let mut timers = TimerQueue::default();
    let relative = timers.alloc();
    assert_eq!(
        timers.set(relative, Some(-4_000), 0, 0, 1_000),
        Ok(false),
        "a relative timeout should report the timer as not set before"
    );
    assert_eq!(
        timers.next_timeout(),
        Some(5_000),
        "a negative timeout should be due that far after now"
    );
    assert!(
        timers.fire_due(4_999).is_empty(),
        "the relative timer should not fire early"
    );
    assert_eq!(
        timers.fire_due(5_000),
        vec![relative],
        "the relative timer should fire when due"
    );

    let absolute = timers.alloc();
    assert_eq!(timers.set(absolute, Some(6_000), 0, 0, 5_000), Ok(false));
    assert_eq!(
        timers.next_timeout(),
        Some(6_000),
        "a positive timeout should be the absolute due time, whatever now is"
    );
    assert_eq!(
        timers.fire_due(6_000),
        vec![absolute],
        "the absolute timer should fire when due"
    );
}

#[test]
fn ours_reset_replaces_due() {
    let mut timers = TimerQueue::default();
    let timer = timers.alloc();
    assert_eq!(timers.set(timer, Some(-100), 0, 0, 0), Ok(false));
    assert_eq!(
        timers.set(timer, Some(300), 0, 0, 0),
        Ok(true),
        "setting again should report the previous set state"
    );
    assert_eq!(
        timers.next_timeout(),
        Some(300),
        "the new due time should replace the old one"
    );
    assert!(
        timers.fire_due(100).is_empty(),
        "the replaced due time should no longer fire"
    );
}

#[test]
fn ours_periodic_rearm_skips_past_dues() {
    let mut timers = TimerQueue::default();
    let timer = timers.alloc();
    // A 10 ms period is 100_000 units.
    assert_eq!(timers.set(timer, Some(1_000_000), 10, 0, 0), Ok(false));

    assert_eq!(
        timers.fire_due(5_000_000),
        vec![timer],
        "a late caller should still receive the timer once"
    );
    assert_eq!(
        timers.next_timeout(),
        Some(5_000_001),
        "a re-arm that is already past should be moved to now + 1"
    );
    assert!(
        timers.fire_due(5_000_000).is_empty(),
        "the re-armed timer should not fire again at the same time"
    );
    assert_eq!(
        timers.fire_due(5_000_001),
        vec![timer],
        "the re-armed timer should fire at now + 1"
    );
}

#[test]
fn ours_zero_periodic_fires_now_and_queues_one_period() {
    let mut timers = TimerQueue::default();
    let timer = timers.alloc();
    assert_eq!(timers.set(timer, Some(0), 10, 0, 1_000), Ok(false));

    assert_eq!(
        timers.fire_due(1_000),
        vec![timer],
        "a zero timeout should fire on the next fire_due"
    );
    assert_eq!(
        timers.next_timeout(),
        Some(101_000),
        "the periodic timer should be queued one period after now"
    );
    assert_eq!(
        timers.fire_due(101_000),
        vec![timer],
        "the periodic timer should fire one period later"
    );
}

#[test]
fn ours_next_timeout_coalesces_within_window() {
    let mut timers = TimerQueue::default();
    let a = timers.alloc();
    let b = timers.alloc();
    let c = timers.alloc();
    // A 1 ms window on `a` ends at 11_000 units, so `b` joins its wake-up and
    // `c` at 20_000 does not.
    assert_eq!(timers.set(a, Some(1_000), 0, 1, 0), Ok(false));
    assert_eq!(timers.set(b, Some(5_000), 0, 0, 0), Ok(false));
    assert_eq!(timers.set(c, Some(20_000), 0, 0, 0), Ok(false));

    assert_eq!(
        timers.next_timeout(),
        Some(5_000),
        "the wake-up should be the latest due time inside the first window"
    );
}

#[test]
fn ours_next_timeout_empty_is_none() {
    let timers = TimerQueue::default();
    assert_eq!(
        timers.next_timeout(),
        None,
        "an empty queue should have no timeout"
    );
}

#[test]
fn ours_fire_due_lists_immediate_first() {
    let mut timers = TimerQueue::default();
    let immediate = timers.alloc();
    let queued = timers.alloc();
    assert_eq!(timers.set(immediate, Some(0), 0, 0, 0), Ok(false));
    assert_eq!(timers.set(queued, Some(10), 0, 0, 0), Ok(false));

    assert_eq!(
        timers.fire_due(10),
        vec![immediate, queued],
        "immediate submissions should come before timers that are due"
    );
}

#[test]
fn ours_cancel_removes_immediate_submission() {
    let mut timers = TimerQueue::default();
    let timer = timers.alloc();
    assert_eq!(timers.set(timer, Some(0), 0, 0, 0), Ok(false));
    assert_eq!(
        timers.set(timer, None, 0, 0, 0),
        Ok(true),
        "cancelling should report the previous set state"
    );
    assert!(
        timers.fire_due(0).is_empty(),
        "a cancelled immediate submission should not fire"
    );
}

#[test]
fn ours_unknown_timer_is_rejected() {
    let mut other = TimerQueue::default();
    other.alloc();
    other.alloc();
    let stray = other.alloc();

    let mut timers = TimerQueue::default();
    timers.alloc();
    let err = timers
        .is_set(stray)
        .expect_err("is_set should reject an id from another queue");
    assert_eq!(err, ThreadpoolError::UnknownTimer);
    assert_eq!(
        err.status(),
        STATUS_INVALID_HANDLE,
        "an unknown timer should give STATUS_INVALID_HANDLE"
    );
    assert_eq!(
        timers.set(stray, Some(0), 0, 0, 0),
        Err(ThreadpoolError::UnknownTimer),
        "set should reject an id from another queue"
    );
}
