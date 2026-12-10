//! Safe model of the pure parts of Wine `dlls/ntdll/threadpool.c`: the work
//! queue with its priority lanes and thread limits, the timer queue with its
//! due times and window coalescing, and the status codes of the argument checks.
//!
//! Port notes:
//! - The C `TP_POOL` is a heap object. Here it is the owned value [`Pool`], and
//!   work items are [`WorkId`] indices into it. Mutating calls take `&mut self`.
//! - A work item is in at most one lane at a time. [`Pool::post`] queues it only
//!   while it has no pending calls. [`Pool::start_next`] moves it to the tail of
//!   its lane while calls remain pending, so items of one priority take turns.
//! - `busy` mirrors `num_busy_workers`: lane entries plus running calls.
//!   [`Pool::post`] adds a worker when this count reaches the existing worker
//!   count, up to the maximum. [`Pool::start_next`] limits concurrent calls to
//!   the workers that exist.
//! - [`Pool::cancel`] leaves `busy` unchanged, as C leaves `num_busy_workers`
//!   unchanged when it drops pending calls. The count can therefore stay above
//!   the number of queued calls.
//! - Timer due times use 100 ns FILETIME units, as C does. A positive timeout
//!   is absolute. A negative timeout is relative to `now`. Periods and windows
//!   are milliseconds, converted to units with sign extension, as C's `LONG`
//!   is.
//! - Queued due times stay sorted, and equal due times keep their insertion
//!   order.
//! - [`TimerQueue::next_timeout`] ports `get_next_timeout`. It returns the
//!   latest due time that comes before the window end of every earlier timer,
//!   so one wake-up serves several timers.
//! - The NTSTATUS codes come from [`ThreadpoolError::status`] and use
//!   `crate::ntstatus`. No private constant is needed.
//!
//! # Deviations
//!
//! - `now` is an argument of the calls that need it. C reads the performance
//!   counter, and the model has one clock.
//! - Absolute periodic timers are not rebased to the performance counter as C
//!   does, because the model has one clock.
//! - A timer with a zero timeout is submitted on the next
//!   [`TimerQueue::fire_due`] call, not during [`TimerQueue::set`]. If it also
//!   has a period, its first period is queued during `set`.
//! - [`TimerQueue::set`] replaces any pending firing of the timer, including an
//!   immediate submission that has not been collected yet.
//! - [`environment_priority`] ignores the priority field for every version
//!   except 3, as C does. `TpSimpleTryPost` with version 9999 therefore succeeds
//!   here. Wine's test expects `STATUS_INVALID_PARAMETER` and marks it
//!   `todo_wine`.
//! - [`Pool::set_min_threads`] returns `()`. Thread creation can fail in C, but
//!   the model creates no threads.
//! - `TpSetPoolStackInformation` and `TpQueryPoolStackInformation` return
//!   `STATUS_INVALID_PARAMETER` for a NULL pointer. The model passes the sizes
//!   by value, so it has no NULL case.
//! - [`ThreadpoolError::NotRunning`] has no direct C equivalent. The model needs
//!   it to report a completion that has no running call.
//! - [`TimerQueue::next_timeout`] is computed from the whole queue on each call,
//!   as if every timer had been queued when the wake-up was armed. Wine re-arms
//!   its wake-up only when a timer becomes the head of its queue, so a timer set
//!   behind the head is not merged into the armed wake-up. The model merges
//!   it, which is the result Wine's `test_tp_window_length` expects on Windows.
//! - Absolute and relative timers share one queue here. Wine keeps them in two
//!   queues with separate wake-ups, so a relative timer never merges with an
//!   absolute one.
//!
//! # Out of scope
//!
//! - Worker threads and the callbacks they run: `RtlQueueWorkItem`,
//!   `TpCallbackMayRunLong` and `STATUS_TOO_MANY_THREADS`.
//! - Wait objects (`RtlRegisterWait`, `TpWaitFor*`) and I/O completion ports.
//! - Cleanup groups, callback instances, disassociation and finalization
//!   callbacks.
//! - Wall-clock waits, `GetTickCount` ticks and the performance counter.
//! - Wineserver requests and the Win32 wrappers such as `SetThreadpoolTimer`.
//! - The activation context, persistent threads and the race DLL. C prints
//!   FIXMEs for them.
//! - Heap allocation failure. `Vec` aborts on out-of-memory.

use std::collections::VecDeque;
use std::fmt;

use crate::ntstatus::{NtStatus, STATUS_INVALID_HANDLE, STATUS_INVALID_PARAMETER};

/// `MAX_THREADS` default of `TpAllocPool`.
const DEFAULT_MAX_THREADS: u32 = 500;
/// One lane per priority, served in index order: High, Normal, Low.
const LANE_COUNT: usize = 3;
/// The environment version whose `CallbackPriority` field is read.
const ENVIRON_VERSION_WITH_PRIORITY: u32 = 3;
/// FILETIME units (100 ns) per millisecond.
const UNITS_PER_MS: u64 = 10_000;

/// Callback priority, the model of `TP_CALLBACK_PRIORITY`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    /// `TP_CALLBACK_PRIORITY_HIGH`. Served before the other lanes.
    High,
    /// `TP_CALLBACK_PRIORITY_NORMAL`. The priority of an item with no
    /// environment.
    Normal,
    /// `TP_CALLBACK_PRIORITY_LOW`. Served after the other lanes.
    Low,
}

impl Priority {
    /// Index of this priority's lane in [`Pool`].
    const fn lane(self) -> usize {
        match self {
            Self::High => 0,
            Self::Normal => 1,
            Self::Low => 2,
        }
    }
}

impl TryFrom<u32> for Priority {
    type Error = ThreadpoolError;

    /// Maps the C values `0`, `1` and `2`.
    ///
    /// # Errors
    ///
    /// Returns [`ThreadpoolError::InvalidPriority`] for any other value,
    /// including `TP_CALLBACK_PRIORITY_INVALID` (`3`).
    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::High),
            1 => Ok(Self::Normal),
            2 => Ok(Self::Low),
            other => Err(ThreadpoolError::InvalidPriority(other)),
        }
    }
}

/// Reads the callback priority of a `TP_CALLBACK_ENVIRON` with `version` and
/// `priority`, as `TpPostWork` and `TpSimpleTryPost` do. Only version 3 has a
/// priority field. Every other version gives [`Priority::Normal`].
///
/// # Errors
///
/// Returns [`ThreadpoolError::InvalidPriority`] when `version` is 3 and
/// `priority` is not `0..=2`.
pub fn environment_priority(version: u32, priority: u32) -> Result<Priority, ThreadpoolError> {
    if version == ENVIRON_VERSION_WITH_PRIORITY {
        Priority::try_from(priority)
    } else {
        Ok(Priority::Normal)
    }
}

/// Identifies a work item issued by [`Pool::alloc_work`]. An id from another
/// pool is rejected only when its index is past the end of this pool, so ids
/// must not be mixed between pools.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkId(usize);

#[derive(Debug, Clone, Copy)]
struct WorkItem {
    priority: Priority,
    pending: u32,
    running: u32,
}

/// Stack sizes that a pool gives its worker threads, the model of
/// `TP_POOL_STACK_INFORMATION`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StackInformation {
    /// Bytes reserved for a worker's stack, `StackReserve`.
    pub reserve: u64,
    /// Bytes committed for a worker's stack, `StackCommit`.
    pub commit: u64,
}

/// A thread pool's work queue and thread counts, the model of `TP_POOL`.
#[derive(Debug, Clone)]
pub struct Pool {
    min_workers: u32,
    max_workers: u32,
    workers: u32,
    busy: u32,
    running_workers: u32,
    stack: StackInformation,
    items: Vec<WorkItem>,
    lanes: [VecDeque<WorkId>; LANE_COUNT],
}

impl Pool {
    /// Creates a pool with no workers, a minimum of 0 and a maximum of 500, as
    /// `TpAllocPool` does. C copies the stack sizes from the executable's
    /// header, so `stack` is an input here.
    pub fn new(stack: StackInformation) -> Self {
        Self {
            min_workers: 0,
            max_workers: DEFAULT_MAX_THREADS,
            workers: 0,
            busy: 0,
            running_workers: 0,
            stack,
            items: Vec::new(),
            lanes: std::array::from_fn(|_| VecDeque::new()),
        }
    }

    /// Replaces the stack sizes that new workers use, as
    /// `TpSetPoolStackInformation` does. The sizes are stored without a check.
    pub fn set_stack_information(&mut self, stack: StackInformation) {
        self.stack = stack;
    }

    /// Returns the stack sizes that new workers use, as
    /// `TpQueryPoolStackInformation` does.
    pub fn stack_information(&self) -> StackInformation {
        self.stack
    }

    /// Sets the maximum number of workers, as `TpSetPoolMaxThreads` does. A
    /// value below 1 becomes 1, and the minimum is lowered to fit.
    pub fn set_max_threads(&mut self, max: u32) {
        self.max_workers = max.max(1);
        self.min_workers = self.min_workers.min(self.max_workers);
    }

    /// Sets the minimum number of workers, as `TpSetPoolMinThreads` does. The
    /// worker count is raised to the minimum, and the maximum is raised to fit.
    pub fn set_min_threads(&mut self, min: u32) {
        self.workers = self.workers.max(min);
        self.min_workers = min;
        self.max_workers = self.max_workers.max(min);
    }

    /// Creates a work item with no pending or running calls, as
    /// `TpAllocWork` does. The first item in a pool starts one worker.
    pub fn alloc_work(&mut self, priority: Priority) -> WorkId {
        self.workers = self.workers.max(1);
        let id = WorkId(self.items.len());
        self.items.push(WorkItem {
            priority,
            pending: 0,
            running: 0,
        });
        id
    }

    /// Queues one more call of `id`, as `TpPostWork` does. A worker is added
    /// when every worker is busy and the maximum has not been reached.
    ///
    /// # Errors
    ///
    /// Returns [`ThreadpoolError::UnknownWork`] when `id` is not in this pool.
    pub fn post(&mut self, id: WorkId) -> Result<(), ThreadpoolError> {
        let index = self.item_index(id)?;
        if self.busy >= self.workers && self.workers < self.max_workers {
            self.workers = self.workers.saturating_add(1);
        }
        if self.items[index].pending == 0 {
            self.enqueue(id);
        }
        self.items[index].pending = self.items[index].pending.saturating_add(1);
        Ok(())
    }

    /// Takes the next call to run from the highest-priority lane that has one,
    /// and counts it as running. An item that still has pending calls moves to
    /// the tail of its lane. Returns `None` when no call is pending or all
    /// existing workers already have a running call.
    pub fn start_next(&mut self) -> Option<WorkId> {
        if self.running_workers >= self.workers {
            return None;
        }
        let id = self.lanes.iter_mut().find_map(VecDeque::pop_front)?;
        // Lane entries are only ever pushed by `enqueue`, which takes ids that
        // `item_index` has checked, so the index is in range.
        let item = &mut self.items[id.0];
        item.pending = item.pending.saturating_sub(1);
        item.running = item.running.saturating_add(1);
        let has_more = item.pending > 0;
        self.running_workers = self.running_workers.saturating_add(1);
        if has_more {
            self.enqueue(id);
        }
        Some(id)
    }

    /// Marks one running call of `id` as finished.
    ///
    /// # Errors
    ///
    /// Returns [`ThreadpoolError::UnknownWork`] when `id` is not in this pool,
    /// and [`ThreadpoolError::NotRunning`] when `id` has no running call.
    pub fn complete(&mut self, id: WorkId) -> Result<(), ThreadpoolError> {
        let index = self.item_index(id)?;
        let item = &mut self.items[index];
        if item.running == 0 {
            return Err(ThreadpoolError::NotRunning);
        }
        item.running = item.running.saturating_sub(1);
        self.busy = self.busy.saturating_sub(1);
        self.running_workers = self.running_workers.saturating_sub(1);
        Ok(())
    }

    /// Drops the pending calls of `id` without running them, and returns how
    /// many were dropped. A running call is not affected.
    ///
    /// # Errors
    ///
    /// Returns [`ThreadpoolError::UnknownWork`] when `id` is not in this pool.
    pub fn cancel(&mut self, id: WorkId) -> Result<u32, ThreadpoolError> {
        let index = self.item_index(id)?;
        let dropped = std::mem::take(&mut self.items[index].pending);
        let lane = self.items[index].priority.lane();
        self.lanes[lane].retain(|queued| *queued != id);
        Ok(dropped)
    }

    /// Returns the number of calls of `id` that are pending.
    ///
    /// # Errors
    ///
    /// Returns [`ThreadpoolError::UnknownWork`] when `id` is not in this pool.
    pub fn pending(&self, id: WorkId) -> Result<u32, ThreadpoolError> {
        let index = self.item_index(id)?;
        Ok(self.items[index].pending)
    }

    /// Returns the number of calls of `id` that are running.
    ///
    /// # Errors
    ///
    /// Returns [`ThreadpoolError::UnknownWork`] when `id` is not in this pool.
    pub fn running(&self, id: WorkId) -> Result<u32, ThreadpoolError> {
        let index = self.item_index(id)?;
        Ok(self.items[index].running)
    }

    /// Returns the minimum number of workers.
    pub fn min_workers(&self) -> u32 {
        self.min_workers
    }

    /// Returns the maximum number of workers.
    pub fn max_workers(&self) -> u32 {
        self.max_workers
    }

    /// Returns the number of workers that exist.
    pub fn worker_count(&self) -> u32 {
        self.workers
    }

    /// Returns the busy count: lane entries plus running calls, less any
    /// calls that were cancelled.
    pub fn busy_count(&self) -> u32 {
        self.busy
    }

    /// Puts `id` at the tail of its priority lane and counts it as busy.
    fn enqueue(&mut self, id: WorkId) {
        let lane = self.items[id.0].priority.lane();
        self.lanes[lane].push_back(id);
        self.busy = self.busy.saturating_add(1);
    }

    fn item_index(&self, id: WorkId) -> Result<usize, ThreadpoolError> {
        if id.0 < self.items.len() {
            Ok(id.0)
        } else {
            Err(ThreadpoolError::UnknownWork)
        }
    }
}

/// Identifies a timer issued by [`TimerQueue::alloc`]. As with [`WorkId`], an
/// id from another queue is rejected only when its index is out of range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimerId(usize);

#[derive(Debug, Clone, Copy)]
struct Timer {
    period: i32,
    window_length: i32,
    set: bool,
}

/// The timers of one pool, the model of the timer part of `TP_POOL`.
#[derive(Debug, Clone, Default)]
pub struct TimerQueue {
    timers: Vec<Timer>,
    /// Due times in 100 ns units, sorted ascending.
    queued: Vec<(u64, TimerId)>,
    immediate: Vec<TimerId>,
}

impl TimerQueue {
    /// Creates a timer that is not set, as `TpAllocTimer` does.
    pub fn alloc(&mut self) -> TimerId {
        let id = TimerId(self.timers.len());
        self.timers.push(Timer {
            period: 0,
            window_length: 0,
            set: false,
        });
        id
    }

    /// Reports whether the timer is set, as `TpIsTimerSet` does.
    ///
    /// # Errors
    ///
    /// Returns [`ThreadpoolError::UnknownTimer`] when `id` is not in this queue.
    pub fn is_set(&self, id: TimerId) -> Result<bool, ThreadpoolError> {
        let index = self.timer_index(id)?;
        Ok(self.timers[index].set)
    }

    /// Sets or cancels the timer, as `SetThreadpoolTimer` does. Returns the
    /// previous set state.
    ///
    /// `timeout` is in 100 ns units. A positive value is an absolute due time.
    /// A negative value is relative to `now`. Zero means immediate. `None`
    /// cancels the timer. `period` and `window_length` are milliseconds, and
    /// they are kept only when `timeout` is `Some`.
    ///
    /// # Errors
    ///
    /// Returns [`ThreadpoolError::UnknownTimer`] when `id` is not in this queue.
    pub fn set(
        &mut self,
        id: TimerId,
        timeout: Option<i64>,
        period: i32,
        window_length: i32,
        now: u64,
    ) -> Result<bool, ThreadpoolError> {
        let index = self.timer_index(id)?;
        let was_set = std::mem::replace(&mut self.timers[index].set, timeout.is_some());
        self.queued.retain(|(_, queued)| *queued != id);
        self.immediate.retain(|queued| *queued != id);
        let Some(time) = timeout else {
            return Ok(was_set);
        };
        self.timers[index].period = period;
        self.timers[index].window_length = window_length;
        if time == 0 {
            self.immediate.push(id);
            if period != 0 {
                self.insert_queued(now.wrapping_add(ms_to_units(period)), id);
            }
        } else {
            self.insert_queued(due_time(time, now), id);
        }
        Ok(was_set)
    }

    /// Returns the timers that fire at `now`. Immediate submissions come first,
    /// then due timers in due-time order.
    ///
    /// A periodic timer is re-armed one period after its due time. If that is
    /// still not after `now`, it is re-armed at `now + 1` instead, so a late
    /// caller does not receive a burst of catch-up firings.
    pub fn fire_due(&mut self, now: u64) -> Vec<TimerId> {
        let mut fired = std::mem::take(&mut self.immediate);
        let split = self.queued.partition_point(|(due, _)| *due <= now);
        let expired: Vec<(u64, TimerId)> = self.queued.drain(..split).collect();
        for (due, id) in expired {
            fired.push(id);
            // Queued ids were issued by `alloc`, so the index is in range.
            let period = self.timers[id.0].period;
            if period != 0 {
                let candidate = due.wrapping_add(ms_to_units(period));
                let next = if candidate <= now {
                    now.saturating_add(1)
                } else {
                    candidate
                };
                self.insert_queued(next, id);
            }
        }
        fired
    }

    /// Returns the time to wait until, as `get_next_timeout` does, or `None`
    /// when no timer is queued.
    ///
    /// Due times are scanned in order. The scan stops at the first due time
    /// that is not before the earliest end of the windows seen so far. The
    /// result is the last due time before that stop.
    pub fn next_timeout(&self) -> Option<u64> {
        let mut lower = None;
        let mut upper = u64::MAX;
        for &(due, id) in &self.queued {
            if due >= upper {
                break;
            }
            lower = Some(due);
            let window = ms_to_units(self.timers[id.0].window_length);
            upper = upper.min(due.wrapping_add(window));
        }
        lower
    }

    /// Inserts `id` after every entry with a due time at or before `due`, so
    /// equal due times keep their insertion order.
    fn insert_queued(&mut self, due: u64, id: TimerId) {
        let at = self.queued.partition_point(|(other, _)| *other <= due);
        self.queued.insert(at, (due, id));
    }

    fn timer_index(&self, id: TimerId) -> Result<usize, ThreadpoolError> {
        if id.0 < self.timers.len() {
            Ok(id.0)
        } else {
            Err(ThreadpoolError::UnknownTimer)
        }
    }
}

/// Converts a `set` timeout into an absolute due time in 100 ns units.
fn due_time(time: i64, now: u64) -> u64 {
    if time < 0 {
        now.wrapping_add(time.unsigned_abs())
    } else {
        time.cast_unsigned()
    }
}

/// Converts milliseconds to 100 ns units. A negative value sign-extends to
/// 64 bits before the multiply, as C's `LONG` does.
fn ms_to_units(ms: i32) -> u64 {
    i64::from(ms).cast_unsigned().wrapping_mul(UNITS_PER_MS)
}

/// Failure of a threadpool call. [`ThreadpoolError::status`] gives the
/// NTSTATUS that Wine returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ThreadpoolError {
    /// `STATUS_INVALID_PARAMETER`: a version 3 environment has a priority
    /// outside `0..=2`.
    InvalidPriority(u32),
    /// `STATUS_INVALID_HANDLE`: the work item is not in this pool.
    UnknownWork,
    /// `STATUS_INVALID_HANDLE`: the timer is not in this queue.
    UnknownTimer,
    /// `STATUS_INVALID_PARAMETER`: the work item has no running call to
    /// complete.
    NotRunning,
}

impl ThreadpoolError {
    /// Returns the NTSTATUS code for this error.
    pub fn status(self) -> NtStatus {
        match self {
            Self::InvalidPriority(_) | Self::NotRunning => STATUS_INVALID_PARAMETER,
            Self::UnknownWork | Self::UnknownTimer => STATUS_INVALID_HANDLE,
        }
    }
}

impl fmt::Display for ThreadpoolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPriority(priority) => {
                write!(f, "invalid callback priority {priority}")
            }
            Self::UnknownWork => f.write_str("work item is not in this pool"),
            Self::UnknownTimer => f.write_str("timer is not in this queue"),
            Self::NotRunning => f.write_str("work item has no running call"),
        }
    }
}

impl std::error::Error for ThreadpoolError {}
