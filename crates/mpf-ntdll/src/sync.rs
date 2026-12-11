//! Safe model of the synchronization state rules in Wine `dlls/ntdll/sync.c`.
//!
//! Port notes:
//! - `sync.c` is mostly a client wrapper over server requests. Its only
//!   self-contained state rule is `compare_addr` and the size check in
//!   `RtlWaitOnAddress`, ported as [`would_block_on_address`].
//! - The event, mutant and semaphore rules come from `server/event.c`,
//!   `server/mutex.c` and `server/semaphore.c`. The argument checks come from
//!   `dlls/ntdll/unix/sync.c`. `NtQueryEvent` validates its information class
//!   before requiring the exact basic-information size.
//! - A Wine object handle becomes an owned value or a `&mut` borrow. A wait
//!   borrows each object once, so it cannot name the same object twice.

//! - Mutant recursion overflow returns [`SyncError::MutantLimitExceeded`].
//!   Wine wraps the count instead (FIXME in `server/mutex.c`).
//! - A wait-all result reports index 0, as Wine does. An abandoned mutant in
//!   the set turns the result into `STATUS_ABANDONED_WAIT_0`.
//!
//! # Out of scope
//!
//! - Blocking waits and timeouts. They need threads and the scheduler, so
//!   [`wait_multiple`] returns `Ok(None)` where Wine would block.
//! - Alertable waits and APCs (`NtWaitForAlertByThreadId`,
//!   `NtAlertThreadByThreadId`, `STATUS_USER_APC`, `STATUS_ALERTED`). They
//!   need per-thread alert state.
//! - `RtlWakeAddressSingle`, `RtlWakeAddressAll` and the futex queues. They
//!   track waiters across threads.
//! - Keyed-event waiter queues and key matching. Only the object-type check
//!   is modelled, in [`ObjectType::require`].
//! - Object namespace, handles, access masks, and `NtOpen*`/`NtClose`. They
//!   need the object manager.
//! - Waitable timers (`unix/sync.c`), `NtDelayExecution` and completion ports
//!   (`server/completion.c`). They need the scheduler or the server.
//! - `RtlRunOnce`, SRW locks, condition variables, `RTL_RWLOCK` resources,
//!   barriers and SLIST. They are blocking or lock-free primitives built on
//!   the operations above. Critical sections are in `critical_section.rs`.
//! - The remaining syscall ABI details: raw output-buffer pointers and
//!   handle/access validation. `NtQueryEvent`'s class, exact length, and
//!   optional `ReturnLength` output are modelled by
//!   [`Event::query_basic_information`].

use std::fmt;

use crate::ntstatus::{
    NtStatus, STATUS_ABANDONED_WAIT_0, STATUS_INFO_LENGTH_MISMATCH, STATUS_INVALID_INFO_CLASS,
    STATUS_INVALID_PARAMETER, STATUS_INVALID_PARAMETER_1, STATUS_MUTANT_LIMIT_EXCEEDED,
    STATUS_MUTANT_NOT_OWNED, STATUS_OBJECT_TYPE_MISMATCH, STATUS_SEMAPHORE_LIMIT_EXCEEDED,
    STATUS_WAIT_0,
};

/// Wine `MAXIMUM_WAIT_OBJECTS` (`include/winnt.h`).
pub const MAXIMUM_WAIT_OBJECTS: usize = 64;

/// Failure of a synchronization operation. Each variant maps to the NTSTATUS
/// that Wine reports for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncError {
    /// A create or release argument is out of range (`STATUS_INVALID_PARAMETER`).
    InvalidParameter,
    /// A wait names zero objects or more than [`MAXIMUM_WAIT_OBJECTS`]
    /// (`STATUS_INVALID_PARAMETER_1`).
    InvalidWaitCount,
    /// The object is not of the required type (`STATUS_OBJECT_TYPE_MISMATCH`).
    ObjectTypeMismatch,
    /// The calling thread does not own the mutant (`STATUS_MUTANT_NOT_OWNED`).
    MutantNotOwned,
    /// The mutant's recursion count is at its maximum (`STATUS_MUTANT_LIMIT_EXCEEDED`).
    MutantLimitExceeded,
    /// The release would take the semaphore above its maximum
    /// (`STATUS_SEMAPHORE_LIMIT_EXCEEDED`).
    SemaphoreLimitExceeded,
    /// The requested query class is unsupported (`STATUS_INVALID_INFO_CLASS`).
    InvalidInfoClass,
    /// The query buffer length does not exactly match the information record
    /// (`STATUS_INFO_LENGTH_MISMATCH`).
    InfoLengthMismatch,
}

impl SyncError {
    /// Returns the NTSTATUS code that Wine reports for this error.
    pub fn status(self) -> NtStatus {
        match self {
            Self::InvalidParameter => STATUS_INVALID_PARAMETER,
            Self::InvalidWaitCount => STATUS_INVALID_PARAMETER_1,
            Self::ObjectTypeMismatch => STATUS_OBJECT_TYPE_MISMATCH,
            Self::MutantNotOwned => STATUS_MUTANT_NOT_OWNED,
            Self::MutantLimitExceeded => STATUS_MUTANT_LIMIT_EXCEEDED,
            Self::SemaphoreLimitExceeded => STATUS_SEMAPHORE_LIMIT_EXCEEDED,
            Self::InvalidInfoClass => STATUS_INVALID_INFO_CLASS,
            Self::InfoLengthMismatch => STATUS_INFO_LENGTH_MISMATCH,
        }
    }
}

impl fmt::Display for SyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameter => f.write_str("invalid parameter"),
            Self::InvalidWaitCount => f.write_str("wait object count must be between 1 and 64"),
            Self::ObjectTypeMismatch => f.write_str("object is not of the required type"),
            Self::MutantNotOwned => f.write_str("mutant is not owned by the calling thread"),
            Self::MutantLimitExceeded => f.write_str("mutant recursion count limit exceeded"),
            Self::SemaphoreLimitExceeded => f.write_str("semaphore count would exceed its maximum"),
            Self::InvalidInfoClass => f.write_str("unsupported synchronization information class"),
            Self::InfoLengthMismatch => {
                f.write_str("synchronization information buffer length mismatch")
            }
        }
    }
}

impl std::error::Error for SyncError {}

/// Identity of the thread that performs a wait or an ownership operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThreadId(pub u32);

/// Kind of synchronization object, as checked by the server before an
/// operation on a handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectType {
    /// An event.
    Event,
    /// A mutant (mutex).
    Mutant,
    /// A semaphore.
    Semaphore,
    /// A keyed event.
    KeyedEvent,
}

impl ObjectType {
    /// Checks that this object is of the `expected` type. For example,
    /// `NtPulseEvent` on a keyed event handle fails this check.
    ///
    /// # Errors
    ///
    /// Returns [`SyncError::ObjectTypeMismatch`] if the types differ.
    pub fn require(self, expected: ObjectType) -> Result<(), SyncError> {
        if self == expected {
            Ok(())
        } else {
            Err(SyncError::ObjectTypeMismatch)
        }
    }
}

/// Event type, from `NtCreateEvent`'s `EVENT_TYPE` argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    /// Manual reset. Stays signaled until reset, and satisfies every wait.
    Notification,
    /// Auto reset. Is cleared by the wait it satisfies.
    Synchronization,
}

impl TryFrom<u32> for EventKind {
    type Error = SyncError;

    /// Maps the `EVENT_TYPE` value. `NotificationEvent` is 0 and
    /// `SynchronizationEvent` is 1.
    ///
    /// # Errors
    ///
    /// Returns [`SyncError::InvalidParameter`] for any other value.
    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Notification),
            1 => Ok(Self::Synchronization),
            _ => Err(SyncError::InvalidParameter),
        }
    }
}

/// `EventBasicInformation` class from `NtQueryEvent`.
///
/// The fields are the event kind and whether the event is signaled at the time
/// of the query. This is a typed result, not an ABI-layout structure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventBasicInformation {
    /// The manual-reset or auto-reset event kind.
    pub event_type: EventKind,
    /// Whether the event is currently signaled.
    pub event_state: bool,
}

/// `EventBasicInformation` information class (`EventBasicInformation` in
/// `winternl.h`).
pub const EVENT_BASIC_INFORMATION_CLASS: u32 = 0;
/// Exact `sizeof(EVENT_BASIC_INFORMATION)` in Wine's ntdll.
pub const EVENT_BASIC_INFORMATION_SIZE: usize = 2 * std::mem::size_of::<u32>();

/// Event state, as in `server/event.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    kind: EventKind,
    signaled: bool,
}

impl Event {
    /// Creates an event of `kind`. `initial_state` is whether it starts signaled.
    pub fn new(kind: EventKind, initial_state: bool) -> Self {
        Self {
            kind,
            signaled: initial_state,
        }
    }

    /// Returns the event type.
    pub fn kind(&self) -> EventKind {
        self.kind
    }

    /// Returns whether the event is signaled.
    pub fn is_signaled(&self) -> bool {
        self.signaled
    }

    /// Queries basic event information, modeling `NtQueryEvent`.
    ///
    /// Wine 11.22 accepts information class
    /// [`EVENT_BASIC_INFORMATION_CLASS`] and requires the buffer length to be
    /// exactly [`EVENT_BASIC_INFORMATION_SIZE`]. It checks the class before
    /// checking the length. On success, `return_length` is set to the exact
    /// information size; class and length errors leave it untouched. Passing
    /// `None` models a null `ReturnLength` pointer. Handle and access
    /// validation are not part of this object-level model.
    ///
    /// # Errors
    ///
    /// Returns [`SyncError::InvalidInfoClass`] for any other class, or
    /// [`SyncError::InfoLengthMismatch`] unless the buffer length is exact.
    pub fn query_basic_information(
        &self,
        information_class: u32,
        buffer_length: usize,
        return_length: Option<&mut usize>,
    ) -> Result<EventBasicInformation, SyncError> {
        if information_class != EVENT_BASIC_INFORMATION_CLASS {
            return Err(SyncError::InvalidInfoClass);
        }
        if buffer_length != EVENT_BASIC_INFORMATION_SIZE {
            return Err(SyncError::InfoLengthMismatch);
        }
        if let Some(return_length) = return_length {
            *return_length = EVENT_BASIC_INFORMATION_SIZE;
        }
        Ok(EventBasicInformation {
            event_type: self.kind,
            event_state: self.signaled,
        })
    }

    /// Signals the event (`NtSetEvent`) and returns its previous state.
    pub fn set(&mut self) -> bool {
        std::mem::replace(&mut self.signaled, true)
    }

    /// Clears the event (`NtResetEvent`) and returns its previous state.
    pub fn reset(&mut self) -> bool {
        std::mem::replace(&mut self.signaled, false)
    }

    /// Pulses the event (`NtPulseEvent`) and returns its previous state.
    ///
    /// Wine signals and then clears the event, so the state left behind is
    /// clear whatever it was before. Waiters are out of scope.
    pub fn pulse(&mut self) -> bool {
        self.reset()
    }

    /// Signals the event (`NtSetEventBoostPriority`). Wine forwards this to
    /// `NtSetEvent` and discards the previous state.
    pub fn set_event_boost_priority(&mut self) {
        self.set();
    }

    /// Clears an auto reset event when a wait consumes it. Manual reset
    /// events are unchanged.
    fn take(&mut self) {
        if self.kind == EventKind::Synchronization {
            self.signaled = false;
        }
    }
}

/// `MutantBasicInformation` class from `NtQueryMutant`.
///
/// This typed result reports the mutant's count, whether the supplied caller
/// owns it, and whether it is abandoned. It is not an ABI-layout structure;
/// Wine's information record is 8 bytes because its two `BOOLEAN` fields are
/// followed by ABI padding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MutantBasicInformation {
    /// The mutant recursion count reported by `NtQueryMutant`.
    pub current_count: i32,
    /// Whether the thread supplied to the query owns the mutant.
    pub owned_by_caller: bool,
    /// Whether the mutant is abandoned.
    pub abandoned_state: bool,
}

/// `MutantBasicInformation` information class (`winternl.h`).
pub const MUTANT_BASIC_INFORMATION_CLASS: u32 = 0;
/// Exact `sizeof(MUTANT_BASIC_INFORMATION)`: a `LONG`, two `BOOLEAN`s and
/// ABI padding to the record's 4-byte alignment.
pub const MUTANT_BASIC_INFORMATION_SIZE: usize = 2 * std::mem::size_of::<u32>();

/// NT mutant state, modelled as a mutex using `server/mutex.c` semantics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mutex {
    /// Recursion count. Zero means the mutant is free.
    count: u32,
    owner: Option<ThreadId>,
    abandoned: bool,
}

impl Mutex {
    /// Creates a mutant. If `initial_owner` is set, the mutant starts owned
    /// by that thread with a recursion count of 1.
    pub fn new(initial_owner: Option<ThreadId>) -> Self {
        Self {
            count: u32::from(initial_owner.is_some()),
            owner: initial_owner,
            abandoned: false,
        }
    }

    /// Returns the count that `NtQueryMutant` reports: `1 - count`. It is 1
    /// for a free mutant, 0 for one held once, and -1 for one held twice.
    pub fn current_count(&self) -> i32 {
        1u32.wrapping_sub(self.count).cast_signed()
    }

    /// Returns whether `thread` owns the mutant.
    pub fn is_owned_by(&self, thread: ThreadId) -> bool {
        self.owner == Some(thread)
    }

    /// Queries basic mutant information, modeling `NtQueryMutant`.
    ///
    /// Wine 11.22 accepts information class
    /// [`MUTANT_BASIC_INFORMATION_CLASS`] and requires the buffer length to be
    /// exactly [`MUTANT_BASIC_INFORMATION_SIZE`]. It checks the class before
    /// checking the length. On success, `return_length` is set to the exact
    /// information size; class and length errors leave it untouched. Passing
    /// `None` models a null `ReturnLength` pointer. Handle and access
    /// validation are outside this object-level model.
    ///
    /// # Errors
    ///
    /// Returns [`SyncError::InvalidInfoClass`] for any other class, or
    /// [`SyncError::InfoLengthMismatch`] unless the buffer length is exact.
    pub fn query_basic_information(
        &self,
        information_class: u32,
        buffer_length: usize,
        caller: ThreadId,
        return_length: Option<&mut usize>,
    ) -> Result<MutantBasicInformation, SyncError> {
        if information_class != MUTANT_BASIC_INFORMATION_CLASS {
            return Err(SyncError::InvalidInfoClass);
        }
        if buffer_length != MUTANT_BASIC_INFORMATION_SIZE {
            return Err(SyncError::InfoLengthMismatch);
        }

        let information = MutantBasicInformation {
            current_count: self.current_count(),
            owned_by_caller: self.is_owned_by(caller),
            abandoned_state: self.abandoned,
        };
        if let Some(return_length) = return_length {
            *return_length = MUTANT_BASIC_INFORMATION_SIZE;
        }
        Ok(information)
    }

    /// Returns whether the mutant was abandoned by its owner and not yet
    /// taken by a later wait.
    pub fn is_abandoned(&self) -> bool {
        self.abandoned
    }

    /// Releases one recursion level held by `thread` (`NtReleaseMutant`).
    /// Returns the current count from before the release. The mutant is
    /// freed when the count reaches zero.
    ///
    /// # Errors
    ///
    /// Returns [`SyncError::MutantNotOwned`] if `thread` does not own the
    /// mutant. The mutant is left unchanged.
    pub fn release(&mut self, thread: ThreadId) -> Result<i32, SyncError> {
        let remaining = self
            .count
            .checked_sub(1)
            .filter(|_| self.owner == Some(thread))
            .ok_or(SyncError::MutantNotOwned)?;
        let previous = self.current_count();
        self.count = remaining;
        if remaining == 0 {
            self.owner = None;
        }
        Ok(previous)
    }

    /// Abandons the mutant if `thread` owns it, as Wine does when the owning
    /// thread exits. All recursion levels are dropped and the mutant is
    /// marked abandoned. Returns `false` and changes nothing otherwise.
    pub fn abandon(&mut self, thread: ThreadId) -> bool {
        if self.owner != Some(thread) {
            return false;
        }
        self.count = 0;
        self.owner = None;
        self.abandoned = true;
        true
    }

    /// Returns whether a wait by `thread` is satisfied: the mutant is free or
    /// already owned by `thread` (recursive acquire).
    fn is_signaled_for(&self, thread: ThreadId) -> bool {
        self.count == 0 || self.owner == Some(thread)
    }

    /// Checks that one more recursion level can be taken.
    ///
    /// # Errors
    ///
    /// Returns [`SyncError::MutantLimitExceeded`] if the count is at its maximum.
    fn check_take(&self) -> Result<(), SyncError> {
        if self.count == u32::MAX {
            Err(SyncError::MutantLimitExceeded)
        } else {
            Ok(())
        }
    }

    /// Takes the mutant for `thread` as a satisfied wait does. Returns whether
    /// the mutant had been abandoned, which the wait reports as
    /// `STATUS_ABANDONED_WAIT_0`. The abandoned flag is cleared.
    ///
    /// # Errors
    ///
    /// Returns [`SyncError::MutantLimitExceeded`] if the count is at its
    /// maximum, or [`SyncError::MutantNotOwned`] if another thread owns the
    /// mutant. The mutant is left unchanged in both cases.
    fn take(&mut self, thread: ThreadId) -> Result<bool, SyncError> {
        let next = self
            .count
            .checked_add(1)
            .ok_or(SyncError::MutantLimitExceeded)?;
        if self.count > 0 && self.owner != Some(thread) {
            return Err(SyncError::MutantNotOwned);
        }
        if self.count == 0 {
            self.owner = Some(thread);
        }
        self.count = next;
        Ok(std::mem::take(&mut self.abandoned))
    }
}

/// `SemaphoreBasicInformation` class from `NtQuerySemaphore`.
///
/// The current and maximum semaphore counts returned by `NtQuerySemaphore`.
///
/// This typed result uses the semaphore model's validated `i32` count domain;
/// the Wine information record contains two 32-bit fields and is 8 bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SemaphoreBasicInformation {
    /// The number of currently available semaphore units.
    pub current_count: i32,
    /// The maximum number of semaphore units.
    pub maximum_count: i32,
}

/// `SemaphoreBasicInformation` information class (`winternl.h`).
pub const SEMAPHORE_BASIC_INFORMATION_CLASS: u32 = 0;
/// Exact `sizeof(SEMAPHORE_BASIC_INFORMATION)`: two `ULONG` fields.
pub const SEMAPHORE_BASIC_INFORMATION_SIZE: usize = 2 * std::mem::size_of::<u32>();

/// Semaphore state, as in `server/semaphore.c`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Semaphore {
    count: i32,
    maximum: i32,
}

impl Semaphore {
    /// Creates a semaphore with `initial` available and a limit of `maximum`.
    ///
    /// # Errors
    ///
    /// Returns [`SyncError::InvalidParameter`] unless `maximum > 0` and
    /// `0 <= initial <= maximum`.
    pub fn new(initial: i32, maximum: i32) -> Result<Self, SyncError> {
        if maximum <= 0 || initial < 0 || initial > maximum {
            return Err(SyncError::InvalidParameter);
        }
        Ok(Self {
            count: initial,
            maximum,
        })
    }

    /// Returns the current count.
    pub fn current_count(&self) -> i32 {
        self.count
    }

    /// Returns the maximum count.
    pub fn maximum_count(&self) -> i32 {
        self.maximum
    }

    /// Queries basic semaphore information, modeling `NtQuerySemaphore`.
    ///
    /// Wine 11.22 accepts information class
    /// [`SEMAPHORE_BASIC_INFORMATION_CLASS`] and requires the buffer length to
    /// be exactly [`SEMAPHORE_BASIC_INFORMATION_SIZE`]. It checks the class
    /// before checking the length. On success, `return_length` is set to the
    /// exact information size; class and length errors leave it untouched.
    /// Passing `None` models a null `ReturnLength` pointer. Handle and access
    /// validation are outside this object-level model.
    ///
    /// # Errors
    ///
    /// Returns [`SyncError::InvalidInfoClass`] for any other class, or
    /// [`SyncError::InfoLengthMismatch`] unless the buffer length is exact.
    pub fn query_basic_information(
        &self,
        information_class: u32,
        buffer_length: usize,
        return_length: Option<&mut usize>,
    ) -> Result<SemaphoreBasicInformation, SyncError> {
        if information_class != SEMAPHORE_BASIC_INFORMATION_CLASS {
            return Err(SyncError::InvalidInfoClass);
        }
        if buffer_length != SEMAPHORE_BASIC_INFORMATION_SIZE {
            return Err(SyncError::InfoLengthMismatch);
        }
        if let Some(return_length) = return_length {
            *return_length = SEMAPHORE_BASIC_INFORMATION_SIZE;
        }
        Ok(SemaphoreBasicInformation {
            current_count: self.count,
            maximum_count: self.maximum,
        })
    }

    /// Adds `count` to the semaphore (`NtReleaseSemaphore`) and returns the
    /// count from before the release.
    ///
    /// # Errors
    ///
    /// Returns [`SyncError::InvalidParameter`] if `count` is not positive, and
    /// [`SyncError::SemaphoreLimitExceeded`] if the result would exceed the
    /// maximum. The semaphore is left unchanged in both cases.
    pub fn release(&mut self, count: i32) -> Result<i32, SyncError> {
        if count <= 0 {
            return Err(SyncError::InvalidParameter);
        }
        let next = self
            .count
            .checked_add(count)
            .filter(|&total| total <= self.maximum)
            .ok_or(SyncError::SemaphoreLimitExceeded)?;
        let previous = self.count;
        self.count = next;
        Ok(previous)
    }

    /// Returns whether a wait can take the semaphore.
    fn is_signaled(&self) -> bool {
        self.count > 0
    }

    /// Takes one unit as a satisfied wait does. A wait only takes when
    /// `is_signaled` holds, so the saturating subtraction does not change the
    /// count. It keeps the operation free of a panic path.
    fn take(&mut self) {
        self.count = self.count.saturating_sub(1);
    }
}

/// One object in a wait set. Each variant borrows the object, so a wait cannot
/// name the same object twice.
#[derive(Debug)]
pub enum Waitable<'a> {
    /// An event.
    Event(&'a mut Event),
    /// A mutant.
    Mutex(&'a mut Mutex),
    /// A semaphore.
    Semaphore(&'a mut Semaphore),
}

impl Waitable<'_> {
    /// Returns whether a wait by `thread` on this object is satisfied.
    fn is_signaled(&self, thread: ThreadId) -> bool {
        match self {
            Self::Event(event) => event.is_signaled(),
            Self::Mutex(mutex) => mutex.is_signaled_for(thread),
            Self::Semaphore(semaphore) => semaphore.is_signaled(),
        }
    }

    /// Checks that a satisfied wait can take this object.
    fn check_take(&self) -> Result<(), SyncError> {
        match self {
            Self::Mutex(mutex) => mutex.check_take(),
            Self::Event(_) | Self::Semaphore(_) => Ok(()),
        }
    }

    /// Applies a satisfied wait to this object. Returns whether a mutant was
    /// abandoned.
    fn take(&mut self, thread: ThreadId) -> Result<bool, SyncError> {
        match self {
            Self::Event(event) => {
                event.take();
                Ok(false)
            }
            Self::Mutex(mutex) => mutex.take(thread),
            Self::Semaphore(semaphore) => {
                semaphore.take();
                Ok(false)
            }
        }
    }
}

/// Result of a satisfied wait: which object satisfied it, and whether that
/// object was an abandoned mutant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitOutcome {
    /// The object at this index was signaled (`STATUS_WAIT_0 + index`).
    Signaled(u8),
    /// The mutant at this index was abandoned (`STATUS_ABANDONED_WAIT_0 + index`).
    Abandoned(u8),
}

impl WaitOutcome {
    fn new(index: u8, abandoned: bool) -> Self {
        if abandoned {
            Self::Abandoned(index)
        } else {
            Self::Signaled(index)
        }
    }

    /// Returns the index of the satisfying object in the wait set.
    pub fn index(self) -> usize {
        match self {
            Self::Signaled(index) | Self::Abandoned(index) => usize::from(index),
        }
    }

    /// Returns the NTSTATUS that the wait reports.
    pub fn status(self) -> NtStatus {
        match self {
            Self::Signaled(index) => STATUS_WAIT_0 + i32::from(index),
            Self::Abandoned(index) => STATUS_ABANDONED_WAIT_0 + i32::from(index),
        }
    }

    /// Decodes a wait status. Returns `None` for any status outside the
    /// `WAIT_0` and `ABANDONED_WAIT_0` ranges for valid indices, such as
    /// `STATUS_TIMEOUT`.
    pub fn from_status(status: NtStatus) -> Option<Self> {
        wait_index(status, STATUS_WAIT_0)
            .map(Self::Signaled)
            .or_else(|| wait_index(status, STATUS_ABANDONED_WAIT_0).map(Self::Abandoned))
    }
}

/// Returns the index `i` with `base + i == status`, for `i` below
/// [`MAXIMUM_WAIT_OBJECTS`].
fn wait_index(status: NtStatus, base: NtStatus) -> Option<u8> {
    (0..=u8::MAX).find(|&index| {
        usize::from(index) < MAXIMUM_WAIT_OBJECTS && base + i32::from(index) == status
    })
}

/// Evaluates a `WaitForMultipleObjects`-style wait by `thread` over `objects`.
///
/// With `wait_all` false, the first signaled object (in order) satisfies the
/// wait. With `wait_all` true, every object must be signaled. Either way,
/// satisfying the wait applies the take rules to the objects (auto reset
/// events are cleared, mutants are acquired, semaphores decremented).
///
/// Returns `Ok(None)` when the wait is not satisfied. Wine would block here,
/// and the blocking itself is out of scope. Nothing is changed in that case.
///
/// # Errors
///
/// Returns [`SyncError::InvalidWaitCount`] if `objects` is empty or holds more
/// than [`MAXIMUM_WAIT_OBJECTS`] entries. Returns
/// [`SyncError::MutantLimitExceeded`] if a mutant that would be taken is at its
/// recursion limit. No object is changed when an error is returned.
pub fn wait_multiple(
    objects: &mut [Waitable<'_>],
    wait_all: bool,
    thread: ThreadId,
) -> Result<Option<WaitOutcome>, SyncError> {
    if objects.is_empty() || objects.len() > MAXIMUM_WAIT_OBJECTS {
        return Err(SyncError::InvalidWaitCount);
    }
    if wait_all {
        return wait_all_objects(objects, thread);
    }
    let found = objects
        .iter_mut()
        .enumerate()
        .find(|(_, waitable)| waitable.is_signaled(thread));
    let Some((position, waitable)) = found else {
        return Ok(None);
    };
    let abandoned = waitable.take(thread)?;
    let index = u8::try_from(position).map_err(|_| SyncError::InvalidWaitCount)?;
    Ok(Some(WaitOutcome::new(index, abandoned)))
}

/// Wait-all case of [`wait_multiple`]. Wine reports index 0 for a satisfied
/// wait-all, plus the abandoned flag when any mutant was abandoned.
fn wait_all_objects(
    objects: &mut [Waitable<'_>],
    thread: ThreadId,
) -> Result<Option<WaitOutcome>, SyncError> {
    if !objects.iter().all(|waitable| waitable.is_signaled(thread)) {
        return Ok(None);
    }
    for waitable in objects.iter() {
        waitable.check_take()?;
    }
    let mut abandoned = false;
    for waitable in objects.iter_mut() {
        abandoned |= waitable.take(thread)?;
    }
    Ok(Some(WaitOutcome::new(0, abandoned)))
}

/// Reports whether `RtlWaitOnAddress` would block on an address whose current
/// contents are `value`, given the expected contents `compare`.
///
/// Only the low `size` bytes take part, as in `compare_addr`. Wine blocks only
/// when they are equal, and returns `STATUS_SUCCESS` immediately otherwise.
///
/// # Errors
///
/// Returns [`SyncError::InvalidParameter`] unless `size` is 1, 2, 4 or 8.
pub fn would_block_on_address(size: usize, value: u64, compare: u64) -> Result<bool, SyncError> {
    let bits: u32 = match size {
        1 => 8,
        2 => 16,
        4 => 32,
        8 => 64,
        _ => return Err(SyncError::InvalidParameter),
    };
    let mask = u64::MAX >> (u64::BITS - bits);
    Ok(((value ^ compare) & mask) == 0)
}
