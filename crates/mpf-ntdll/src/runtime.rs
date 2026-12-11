//! In-process synchronization runtime built on the live [`crate::sync`] models.
//!
//! Cloning [`Runtime`] shares one handle table, object store and wait queue.
//! Handles and registered waits pin object identities; only the object store owns
//! model state. Duplicating a handle never clones an event, mutant or semaphore.
//! One host mutex serializes state transitions and atomic wait-all evaluation.
//! A condition variable parks host threads, without polling. Signaling evaluates
//! registered waits before releasing the mutex, so a subsequent event reset
//! cannot retract an already satisfied wait.
//!
//! # Source verification
//!
//! Compared against the `wine-11.22` sources (not a live Wine binary):
//!
//! - [`server/handle.c`](https://github.com/wine-mirror/wine/blob/wine-11.22/server/handle.c):
//!   `get_handle_obj` checks existence, type, then access; `duplicate_handle`
//!   and `close_handle` retain/release the same object, not copies of its state.
//! - [`server/event.c`](https://github.com/wine-mirror/wine/blob/wine-11.22/server/event.c):
//!   `event_sync_satisfied`, `event_op` and `query_event` supply reset and access rules.
//! - [`server/semaphore.c`](https://github.com/wine-mirror/wine/blob/wine-11.22/server/semaphore.c):
//!   `release_semaphore`, `semaphore_sync_satisfied`, and query/modify access checks.
//! - [`server/mutex.c`](https://github.com/wine-mirror/wine/blob/wine-11.22/server/mutex.c):
//!   ownership, recursion, abandonment, and release requiring no access bits.
//! - [`dlls/ntdll/unix/sync.c`](https://github.com/wine-mirror/wine/blob/wine-11.22/dlls/ntdll/unix/sync.c):
//!   `NtCreateSemaphore`, `NtReleaseSemaphore`, `get_inproc_sync`, `inproc_wait`,
//!   `NtWaitForSingleObject`/`NtWaitForMultipleObjects`, and `inproc_signal_and_wait`:
//!   waits require `SYNCHRONIZE`, and in-flight waits retain objects after closure.
//!   Signal-and-wait checks signal existence/type/access before wait access,
//!   but validates the wait handle before signaling or checking ownership/limits.
//!   It requires modify rights for events/semaphores and `SYNCHRONIZE` for mutants,
//!   unlike ordinary mutant release.
//! - [`server/thread.c`](https://github.com/wine-mirror/wine/blob/wine-11.22/server/thread.c):
//!   `check_wait`/`end_wait` check and consume a whole wait set atomically;
//!   wait-any scans original queue order and consumes only the selected entry.
//!   `select_on(SELECT_SIGNAL_AND_WAIT)` validates/registers the wait target before
//!   signaling, so a failed wait-handle check cannot change the signal object.
//!
//! # Deliberate limits
//!
//! This is a safe Rust API, not an NT syscall ABI or a Wine server connection.
//! There are no APCs, alertable waits, pulse operations, names,
//! security descriptors, pseudo-handles, inheritance or cross-process handles.
//! Access masks model only query, modify and synchronize rights; duplication
//! may preserve/reduce rights, never escalate them through a token/DACL check.
//! Handles are explicit-close, runtime-scoped tokens, not native HANDLE values;
//! copying a token does not duplicate its table entry. Values are not reused.
//! Wait-any accepts repeated object identities (including duplicate-handle
//! aliases), consumes the selected object once, and reports its first original
//! index. Wait-all rejects repeated identities with `STATUS_INVALID_PARAMETER`,
//! as observed for repeated tokens and event/semaphore aliases by the Wine 11.22
//! live probe in `tests/live_runtime/sync_probe.c`.
//!
//! Finite timeouts are relative monotonic [`Duration`]s, not signed NT ticks or
//! absolute wall-clock deadlines. Host scheduling can delay return past a
//! deadline. Initial readiness is checked even for a zero timeout. Once queued,
//! a wait cannot consume a signal whose state transition starts at or after its
//! deadline under the runtime lock.
//! Each operation uses one monotonic cutoff for all queued waits, so scanning a
//! large queue cannot move that operation across individual timeout boundaries.
//! This cutoff is a local policy, not a live claim about native timeout races.
//! Queued waits are considered in registration order, without a
//! starvation/fairness guarantee across competing wait sets. Models are scanned
//! under a coarse runtime lock; this favors correctness over server scalability.
//! Mutant owners are mapped from actual host thread identities, retained until
//! runtime destruction. Host thread exit does not automatically abandon mutants:
//! the owner must call [`Runtime::abandon_mutex`] or release them before exiting.
//! Poisoning fails closed; allocation failure follows standard collection/Arc
//! behavior, rather than providing NT allocation-failure recovery.
//!
//! Signal-and-wait follows the in-process backend's signal-handle/access-first
//! validation order, as observed with the installed Wine 11.22 live probe.
//! The Wine server path checks the wait handle first, so errors involving both
//! handles are backend-dependent. Neither path mutates signal state until the
//! wait handle passes validation.
//! Serializing signaling and wait registration does not promise an immediate
//! host-thread handoff, fairness, or native scheduling equivalence.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::{Arc, Condvar, Mutex as HostMutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

use crate::ntstatus::{
    NtStatus, STATUS_ACCESS_DENIED, STATUS_INSUFFICIENT_RESOURCES, STATUS_INVALID_HANDLE,
    STATUS_INVALID_PARAMETER, STATUS_UNSUCCESSFUL,
};
use crate::sync::{
    self, Event, EventBasicInformation, EventKind, MutantBasicInformation, Mutex, ObjectType,
    Semaphore, SemaphoreBasicInformation, SyncError, ThreadId, WaitOutcome, Waitable,
    MAXIMUM_WAIT_OBJECTS,
};

/// Canonical NT `STATUS_TIMEOUT`; preserved here for runtime API compatibility.
pub use crate::ntstatus::STATUS_TIMEOUT;

/// Supported object access rights; these are a subset of native access masks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccessMask(u32);

impl AccessMask {
    /// No query, modify or wait rights (closing still works).
    pub const NONE: Self = Self(0);
    /// `EVENT_QUERY_STATE`, `SEMAPHORE_QUERY_STATE` or `MUTANT_QUERY_STATE`.
    pub const QUERY_STATE: Self = Self(0x0001);
    /// `EVENT_MODIFY_STATE` or `SEMAPHORE_MODIFY_STATE`; invalid for mutants.
    pub const MODIFY_STATE: Self = Self(0x0002);
    /// Native `SYNCHRONIZE`, required for every object in a wait set.
    pub const SYNCHRONIZE: Self = Self(0x0010_0000);
    /// All rights supported here for events and semaphores, not native ALL_ACCESS.
    pub const ALL: Self = Self(0x0010_0003);

    /// Validates a mask containing only the rights supported by this runtime.
    ///
    /// # Errors
    /// Returns [`RuntimeError::InvalidAccessMask`] for unsupported bits.
    pub fn from_bits(bits: u32) -> Result<Self, RuntimeError> {
        if bits & !Self::ALL.0 != 0 {
            return Err(RuntimeError::InvalidAccessMask);
        }
        Ok(Self(bits))
    }

    /// Returns the supported native access bits.
    #[must_use]
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Combines two supported masks.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Reports whether all requested rights are present.
    #[must_use]
    pub const fn contains(self, requested: Self) -> bool {
        self.0 & requested.0 == requested.0
    }
}

/// Opaque, runtime-scoped handle-table token, with object type checked at use.
/// Cloning this token does not create a handle; use [`Runtime::duplicate`].
/// Tokens hold no object reference and do not close their entry on drop.
#[derive(Debug, Clone)]
pub struct Handle {
    value: u64,
    owner: Weak<Shared>,
}

impl Handle {
    /// Returns a nonzero, four-aligned diagnostic value, not a native HANDLE.
    /// Different runtimes can issue the same value; tokens remain isolated.
    #[must_use]
    pub const fn value(&self) -> u64 {
        self.value
    }
}

/// Selection policy for a wait set; only wait-all requires distinct identities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WaitMode {
    /// Consume the first satisfiable object once, reporting its original index.
    /// Repeated tokens and duplicate-handle aliases are accepted.
    Any,
    /// Consume all distinct objects together, or none; successful index is zero.
    All,
}

/// Host-monotonic, relative timeout policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WaitTimeout {
    /// Park until the wait is satisfied.
    Infinite,
    /// Wait at most this long; zero checks readiness without blocking.
    Finite(Duration),
}

impl WaitTimeout {
    fn deadline(self) -> Result<Option<Instant>, RuntimeError> {
        match self {
            Self::Infinite => Ok(None),
            Self::Finite(duration) => Instant::now()
                .checked_add(duration)
                .map(Some)
                .ok_or(RuntimeError::TimeoutOutOfRange),
        }
    }
}

/// Completion of a blocking wait, including its existing model outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WaitResult {
    /// Objects were acquired/consumed according to [`crate::sync::wait_multiple`].
    Satisfied(WaitOutcome),
    /// The relative deadline elapsed without consuming any objects.
    TimedOut,
}

impl WaitResult {
    /// Returns the existing model's wait/abandoned status, or `STATUS_TIMEOUT`.
    #[must_use]
    pub fn status(self) -> NtStatus {
        match self {
            Self::Satisfied(outcome) => outcome.status(),
            Self::TimedOut => STATUS_TIMEOUT,
        }
    }
}

/// Typed failure of a runtime operation; model failures retain their source.
/// Host-only failures have conservative NTSTATUS mappings, not native errno.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RuntimeError {
    /// The token belongs to another runtime or its entry has been closed.
    InvalidHandle,
    /// The entry lacks required rights, or duplication would add rights.
    AccessDenied,
    /// Unsupported mask bits, or a modify-state mask on a mutant.
    InvalidAccessMask,
    /// A wait-all set repeats an object, possibly through a duplicate handle.
    /// Maps to `STATUS_INVALID_PARAMETER`, preserving this typed distinction.
    DuplicateObject,
    /// The host monotonic clock cannot represent the requested deadline.
    TimeoutOutOfRange,
    /// A handle, wait registration or model thread identifier is exhausted.
    ResourceExhausted,
    /// The runtime mutex was poisoned; potentially inconsistent state is not used.
    Poisoned,
    /// An internal object or wait registration invariant was violated.
    InconsistentState,
    /// An error from the existing synchronization state model.
    Sync(SyncError),
}

impl RuntimeError {
    /// Maps failures to NTSTATUS; host poisoning/invariant errors map to
    /// `STATUS_UNSUCCESSFUL`, deadline/mask/duplicate errors to `STATUS_INVALID_PARAMETER`.
    #[must_use]
    pub fn status(self) -> NtStatus {
        match self {
            Self::InvalidHandle => STATUS_INVALID_HANDLE,
            Self::AccessDenied => STATUS_ACCESS_DENIED,
            Self::InvalidAccessMask | Self::TimeoutOutOfRange | Self::DuplicateObject => {
                STATUS_INVALID_PARAMETER
            }
            Self::ResourceExhausted => STATUS_INSUFFICIENT_RESOURCES,
            Self::Poisoned | Self::InconsistentState => STATUS_UNSUCCESSFUL,
            Self::Sync(error) => error.status(),
        }
    }
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidHandle => formatter.write_str("invalid or foreign runtime handle"),
            Self::AccessDenied => formatter.write_str("handle access denied"),
            Self::InvalidAccessMask => formatter.write_str("unsupported object access mask"),
            Self::DuplicateObject => formatter.write_str("wait-all set repeats an object identity"),
            Self::TimeoutOutOfRange => formatter.write_str("timeout exceeds host clock range"),
            Self::ResourceExhausted => formatter.write_str("runtime identifier space exhausted"),
            Self::Poisoned => formatter.write_str("runtime state mutex is poisoned"),
            Self::InconsistentState => formatter.write_str("runtime state invariant violated"),
            Self::Sync(error) => fmt::Display::fmt(error, formatter),
        }
    }
}

impl std::error::Error for RuntimeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Sync(error) => Some(error),
            _ => None,
        }
    }
}

impl From<SyncError> for RuntimeError {
    fn from(error: SyncError) -> Self {
        Self::Sync(error)
    }
}

/// A shared, explicit-lifetime synchronization environment with real host waits.
/// Clones share state; [`Runtime::new`] creates an independent environment.
/// All fallible operations can report [`RuntimeError::Poisoned`].
#[derive(Debug, Clone)]
pub struct Runtime {
    shared: Arc<Shared>,
}

#[derive(Debug)]
struct Shared {
    state: HostMutex<State>,
    changed: Condvar,
}

#[derive(Debug, Default)]
struct State {
    handles: HashMap<u64, HandleEntry>,
    objects: Vec<ObjectRecord>,
    waiters: BTreeMap<u64, RegisteredWait>,
    threads: HashMap<std::thread::ThreadId, ThreadId>,
    handle_sequence: u64,
    wait_sequence: u64,
    thread_sequence: u32,
}

#[derive(Debug)]
struct HandleEntry {
    object: Arc<ObjectId>,
    access: AccessMask,
}

#[derive(Debug, PartialEq, Eq)]
struct ObjectId(u64);

#[derive(Debug)]
struct ObjectRecord {
    identity: Arc<ObjectId>,
    model: Model,
}

#[derive(Debug)]
enum Model {
    Event(Event),
    Mutex(Mutex),
    Semaphore(Semaphore),
}

impl Model {
    fn object_type(&self) -> ObjectType {
        match self {
            Self::Event(_) => ObjectType::Event,
            Self::Mutex(_) => ObjectType::Mutant,
            Self::Semaphore(_) => ObjectType::Semaphore,
        }
    }

    fn waitable(&mut self) -> Waitable<'_> {
        match self {
            Self::Event(event) => Waitable::Event(event),
            Self::Mutex(mutex) => Waitable::Mutex(mutex),
            Self::Semaphore(semaphore) => Waitable::Semaphore(semaphore),
        }
    }
}

#[derive(Debug)]
struct WaitTarget {
    identity: Arc<ObjectId>,
    original_index: u8,
}

#[derive(Debug)]
struct RegisteredWait {
    objects: Vec<WaitTarget>,
    mode: WaitMode,
    caller: ThreadId,
    deadline: Option<Instant>,
    result: Option<Result<WaitResult, RuntimeError>>,
}

impl State {
    fn caller(&mut self) -> Result<ThreadId, RuntimeError> {
        let host_id = std::thread::current().id();
        if let Some(known_id) = self.threads.get(&host_id) {
            return Ok(*known_id);
        }
        let next_id = self
            .thread_sequence
            .checked_add(1)
            .ok_or(RuntimeError::ResourceExhausted)?;
        let model_id = ThreadId(next_id);
        self.threads.insert(host_id, model_id);
        self.thread_sequence = next_id;
        Ok(model_id)
    }

    fn insert_handle(
        &mut self,
        object: Arc<ObjectId>,
        access: AccessMask,
    ) -> Result<u64, RuntimeError> {
        let next_value = self
            .handle_sequence
            .checked_add(4)
            .ok_or(RuntimeError::ResourceExhausted)?;
        drop(
            self.handles
                .insert(next_value, HandleEntry { object, access }),
        );
        self.handle_sequence = next_value;
        Ok(next_value)
    }

    fn model_mut(&mut self, identity: &ObjectId) -> Result<&mut Model, RuntimeError> {
        self.objects
            .iter_mut()
            .find(|record| *record.identity == *identity)
            .map(|record| &mut record.model)
            .ok_or(RuntimeError::InconsistentState)
    }

    fn collect_objects(&mut self) {
        // The store owns one reference; handles and registered waits own the rest.
        self.objects
            .retain(|record| Arc::strong_count(&record.identity) > 1);
    }

    fn satisfy_waiters(&mut self, transitioned_at: Instant) {
        for registration in self.waiters.values_mut() {
            if registration.result.is_some() {
                continue;
            }
            if registration
                .deadline
                .is_some_and(|limit| transitioned_at >= limit)
            {
                registration.result = Some(Ok(WaitResult::TimedOut));
                continue;
            }
            registration.result = match try_wait(
                &mut self.objects,
                &registration.objects,
                registration.mode,
                registration.caller,
            ) {
                Ok(Some(outcome)) => Some(Ok(WaitResult::Satisfied(outcome))),
                Ok(None) => None,
                Err(error) => Some(Err(error)),
            };
        }
    }

    fn finish_wait(&mut self, registration_id: u64) -> Result<(), RuntimeError> {
        drop(
            self.waiters
                .remove(&registration_id)
                .ok_or(RuntimeError::InconsistentState)?,
        );
        self.collect_objects();
        Ok(())
    }
}

fn try_wait(
    records: &mut [ObjectRecord],
    targets: &[WaitTarget],
    mode: WaitMode,
    caller: ThreadId,
) -> Result<Option<WaitOutcome>, RuntimeError> {
    // Each target pins one distinct live model. Sorting disjoint store borrows
    // restores first-occurrence order without borrowing an aliased model twice.
    let mut ordered_models: Vec<_> = records
        .iter_mut()
        .filter_map(|record| {
            targets
                .iter()
                .position(|target| Arc::ptr_eq(&target.identity, &record.identity))
                .map(|position| (position, &mut record.model))
        })
        .collect();
    if ordered_models.len() != targets.len() {
        return Err(RuntimeError::InconsistentState);
    }
    ordered_models.sort_unstable_by_key(|(position, _)| *position);
    let mut waitables: Vec<_> = ordered_models
        .into_iter()
        .map(|(_, model)| model.waitable())
        .collect();
    let Some(outcome) = sync::wait_multiple(&mut waitables, mode == WaitMode::All, caller)? else {
        return Ok(None);
    };
    // The model reports a deduplicated index; the public result must refer to
    // the original handle slice, including positions occupied by aliases.
    let original_index = targets
        .get(outcome.index())
        .ok_or(RuntimeError::InconsistentState)?
        .original_index;
    Ok(Some(match outcome {
        WaitOutcome::Signaled(_) => WaitOutcome::Signaled(original_index),
        WaitOutcome::Abandoned(_) => WaitOutcome::Abandoned(original_index),
    }))
}

impl Runtime {
    /// Creates an independent runtime with an empty handle table.
    #[must_use]
    pub fn new() -> Self {
        Self {
            shared: Arc::new(Shared {
                state: HostMutex::new(State::default()),
                changed: Condvar::new(),
            }),
        }
    }

    fn lock(&self) -> Result<MutexGuard<'_, State>, RuntimeError> {
        self.shared.state.lock().map_err(|_| RuntimeError::Poisoned)
    }

    fn token(&self, value: u64) -> Handle {
        Handle {
            value,
            owner: Arc::downgrade(&self.shared),
        }
    }

    fn resolve(
        &self,
        state: &State,
        handle: &Handle,
        expected: Option<ObjectType>,
        required: AccessMask,
    ) -> Result<Arc<ObjectId>, RuntimeError> {
        if !Weak::ptr_eq(&handle.owner, &Arc::downgrade(&self.shared)) {
            return Err(RuntimeError::InvalidHandle);
        }
        let entry = state
            .handles
            .get(&handle.value)
            .ok_or(RuntimeError::InvalidHandle)?;
        if let Some(expected_type) = expected {
            let record = state
                .objects
                .iter()
                .find(|candidate| Arc::ptr_eq(&candidate.identity, &entry.object))
                .ok_or(RuntimeError::InconsistentState)?;
            record.model.object_type().require(expected_type)?;
        }
        if !entry.access.contains(required) {
            return Err(RuntimeError::AccessDenied);
        }
        Ok(Arc::clone(&entry.object))
    }

    fn insert_object(
        &self,
        state: &mut State,
        model: Model,
        access: AccessMask,
    ) -> Result<Handle, RuntimeError> {
        if model.object_type() == ObjectType::Mutant && access.contains(AccessMask::MODIFY_STATE) {
            return Err(RuntimeError::InvalidAccessMask);
        }
        let object_value = state
            .handle_sequence
            .checked_add(4)
            .ok_or(RuntimeError::ResourceExhausted)?;
        let identity = Arc::new(ObjectId(object_value));
        let handle_value = state.insert_handle(Arc::clone(&identity), access)?;
        state.objects.push(ObjectRecord { identity, model });
        Ok(self.token(handle_value))
    }

    fn operate<T>(
        &self,
        handle: &Handle,
        expected: ObjectType,
        required: AccessMask,
        operation: impl FnOnce(&mut Model, ThreadId) -> Result<T, RuntimeError>,
    ) -> Result<T, RuntimeError> {
        let mut state = self.lock()?;
        let identity = self.resolve(&state, handle, Some(expected), required)?;
        let caller = state.caller()?;
        let model = state.model_mut(&identity)?;
        let transitioned_at = Instant::now();
        let result = operation(model, caller)?;
        state.satisfy_waiters(transitioned_at);
        self.shared.changed.notify_all();
        Ok(result)
    }

    /// Creates an unnamed manual-reset or auto-reset event with explicit rights.
    ///
    /// # Errors
    /// Returns poisoning or identifier-exhaustion errors.
    pub fn create_event(
        &self,
        kind: EventKind,
        initial_state: bool,
        access: AccessMask,
    ) -> Result<Handle, RuntimeError> {
        let mut state = self.lock()?;
        self.insert_object(
            &mut state,
            Model::Event(Event::new(kind, initial_state)),
            access,
        )
    }

    /// Creates an unnamed semaphore using the existing validated count model.
    ///
    /// # Errors
    /// Returns [`SyncError::InvalidParameter`] through [`RuntimeError::Sync`]
    /// for invalid counts, or poisoning/identifier-exhaustion errors.
    pub fn create_semaphore(
        &self,
        initial: i32,
        maximum: i32,
        access: AccessMask,
    ) -> Result<Handle, RuntimeError> {
        let semaphore = Semaphore::new(initial, maximum)?;
        let mut state = self.lock()?;
        self.insert_object(&mut state, Model::Semaphore(semaphore), access)
    }

    /// Creates a mutant, optionally owned by the calling host thread.
    /// Use query and/or synchronize rights; mutants have no modify-state bit.
    ///
    /// # Errors
    /// Returns invalid-mask, poisoning or identifier-exhaustion errors.
    pub fn create_mutex(
        &self,
        initially_owned: bool,
        access: AccessMask,
    ) -> Result<Handle, RuntimeError> {
        let mut state = self.lock()?;
        let initial_owner = if initially_owned {
            Some(state.caller()?)
        } else {
            None
        };
        self.insert_object(&mut state, Model::Mutex(Mutex::new(initial_owner)), access)
    }

    /// Creates a distinct table entry referencing the same live object.
    /// Rights must be a subset of the source entry's rights.
    ///
    /// # Errors
    /// Returns invalid-handle, access-denied, poisoning or exhaustion errors.
    pub fn duplicate(&self, handle: &Handle, access: AccessMask) -> Result<Handle, RuntimeError> {
        let mut state = self.lock()?;
        let identity = self.resolve(&state, handle, None, access)?;
        let value = state.insert_handle(identity, access)?;
        Ok(self.token(value))
    }

    /// Closes just this table entry, irrespective of granted access rights.
    /// Duplicates and already registered waits retain the same live object.
    ///
    /// # Errors
    /// Returns invalid-handle (including double close) or poisoning errors.
    pub fn close(&self, handle: &Handle) -> Result<(), RuntimeError> {
        let mut state = self.lock()?;
        // Drop this transient pin before collecting objects without owners.
        drop(self.resolve(&state, handle, None, AccessMask::NONE)?);
        drop(
            state
                .handles
                .remove(&handle.value)
                .ok_or(RuntimeError::InvalidHandle)?,
        );
        state.collect_objects();
        Ok(())
    }

    /// Sets an event and satisfies queued waits before returning its old state.
    ///
    /// # Errors
    /// Returns invalid-handle, type, access (`MODIFY_STATE`), poisoning or
    /// identifier-exhaustion errors.
    pub fn set_event(&self, handle: &Handle) -> Result<bool, RuntimeError> {
        self.operate(
            handle,
            ObjectType::Event,
            AccessMask::MODIFY_STATE,
            |model, _| match model {
                Model::Event(event) => Ok(event.set()),
                _ => Err(RuntimeError::InconsistentState),
            },
        )
    }

    /// Resets an event and returns its old state; completed waits stay completed.
    ///
    /// # Errors
    /// Returns the same handle/type/access and host errors as [`Self::set_event`].
    pub fn reset_event(&self, handle: &Handle) -> Result<bool, RuntimeError> {
        self.operate(
            handle,
            ObjectType::Event,
            AccessMask::MODIFY_STATE,
            |model, _| match model {
                Model::Event(event) => Ok(event.reset()),
                _ => Err(RuntimeError::InconsistentState),
            },
        )
    }

    /// Queries live event state, without an ABI buffer or information-class argument.
    ///
    /// # Errors
    /// Returns handle/type/access (`QUERY_STATE`) or host errors.
    pub fn query_event(&self, handle: &Handle) -> Result<EventBasicInformation, RuntimeError> {
        self.operate(
            handle,
            ObjectType::Event,
            AccessMask::QUERY_STATE,
            |model, _| match model {
                Model::Event(event) => Ok(EventBasicInformation {
                    event_type: event.kind(),
                    event_state: event.is_signaled(),
                }),
                _ => Err(RuntimeError::InconsistentState),
            },
        )
    }

    /// Releases positive semaphore units and returns the count before release.
    ///
    /// # Errors
    /// Invalid counts are checked before handles, as in `NtReleaseSemaphore`.
    /// Returns model parameter/limit errors, handle/type/access (`MODIFY_STATE`)
    /// errors, or host errors. Failed releases do not change the count.
    pub fn release_semaphore(&self, handle: &Handle, count: i32) -> Result<i32, RuntimeError> {
        if count <= 0 {
            return Err(SyncError::InvalidParameter.into());
        }
        self.operate(
            handle,
            ObjectType::Semaphore,
            AccessMask::MODIFY_STATE,
            |model, _| match model {
                Model::Semaphore(semaphore) => Ok(semaphore.release(count)?),
                _ => Err(RuntimeError::InconsistentState),
            },
        )
    }

    /// Queries the shared semaphore's current and maximum counts.
    ///
    /// # Errors
    /// Returns handle/type/access (`QUERY_STATE`) or host errors.
    pub fn query_semaphore(
        &self,
        handle: &Handle,
    ) -> Result<SemaphoreBasicInformation, RuntimeError> {
        self.operate(
            handle,
            ObjectType::Semaphore,
            AccessMask::QUERY_STATE,
            |model, _| match model {
                Model::Semaphore(semaphore) => Ok(SemaphoreBasicInformation {
                    current_count: semaphore.current_count(),
                    maximum_count: semaphore.maximum_count(),
                }),
                _ => Err(RuntimeError::InconsistentState),
            },
        )
    }

    /// Releases one recursion level owned by the calling host thread.
    /// Like `NtReleaseMutant`, this requires ownership but no access bits.
    /// Returns the previous model count (`1 - recursion_depth`).
    ///
    /// # Errors
    /// Returns handle/type, model ownership, or host errors.
    pub fn release_mutex(&self, handle: &Handle) -> Result<i32, RuntimeError> {
        self.operate(
            handle,
            ObjectType::Mutant,
            AccessMask::NONE,
            |model, caller| match model {
                Model::Mutex(mutex) => Ok(mutex.release(caller)?),
                _ => Err(RuntimeError::InconsistentState),
            },
        )
    }

    /// Explicitly abandons all recursion levels owned by this host thread.
    /// Returns false without changing state if the caller is not the owner.
    /// No access bits are required. This is not an NT syscall or an exit hook.
    ///
    /// # Errors
    /// Returns handle/type or host errors.
    pub fn abandon_mutex(&self, handle: &Handle) -> Result<bool, RuntimeError> {
        self.operate(
            handle,
            ObjectType::Mutant,
            AccessMask::NONE,
            |model, caller| match model {
                Model::Mutex(mutex) => Ok(mutex.abandon(caller)),
                _ => Err(RuntimeError::InconsistentState),
            },
        )
    }

    /// Queries mutant recursion, abandonment, and ownership by this host thread.
    ///
    /// # Errors
    /// Returns handle/type/access (`QUERY_STATE`) or host errors.
    pub fn query_mutex(&self, handle: &Handle) -> Result<MutantBasicInformation, RuntimeError> {
        self.operate(
            handle,
            ObjectType::Mutant,
            AccessMask::QUERY_STATE,
            |model, caller| match model {
                Model::Mutex(mutex) => Ok(MutantBasicInformation {
                    current_count: mutex.current_count(),
                    owned_by_caller: mutex.is_owned_by(caller),
                    abandoned_state: mutex.is_abandoned(),
                }),
                _ => Err(RuntimeError::InconsistentState),
            },
        )
    }

    /// Signals one object and checks/registers a wait on another under one lock.
    /// Events are set, semaphores gain one unit, and mutants release one recursion
    /// level owned by the caller. Existing queued waits are evaluated before the
    /// caller checks its target. The two handles may name the same object.
    ///
    /// Follows Wine's in-process path: validates signal existence/type/access,
    /// then the wait handle (`SYNCHRONIZE`), then signal state/ownership/limits.
    /// This matches the installed Wine 11.22 live probe; Wine's server path checks
    /// the wait handle first, so mixed-invalid errors are backend-dependent.
    /// Signaling events/semaphores requires `MODIFY_STATE`; signaling a mutant
    /// requires `SYNCHRONIZE`, even though [`Self::release_mutex`] permits a
    /// zero-rights owner handle.
    /// A failed handle/access check or failed signal changes neither object.
    /// After a successful signal, timeout or a later wait error does not undo it.
    /// Relative host timeout validation precedes both handle checks.
    ///
    /// No other runtime operation can slip between signaling and wait
    /// check/registration. This does not promise a host-thread handoff or native
    /// scheduling equivalence, and there are no alertable waits or APCs.
    ///
    /// # Errors
    /// Returns invalid-handle, access-denied, semaphore-limit or mutant-ownership
    /// errors before waiting, plus the model/host errors of [`Self::wait_multiple`].
    pub fn signal_and_wait(
        &self,
        signal: &Handle,
        wait: &Handle,
        timeout: WaitTimeout,
    ) -> Result<WaitResult, RuntimeError> {
        let deadline = timeout.deadline()?;
        let mut state = self.lock()?;
        let signal_identity = self.resolve(&state, signal, None, AccessMask::NONE)?;
        let required = match state.model_mut(&signal_identity)? {
            Model::Event(_) | Model::Semaphore(_) => AccessMask::MODIFY_STATE,
            Model::Mutex(_) => AccessMask::SYNCHRONIZE,
        };
        drop(self.resolve(&state, signal, None, required)?);
        let wait_identity = self.resolve(&state, wait, None, AccessMask::SYNCHRONIZE)?;
        let caller = state.caller()?;
        let model = state.model_mut(&signal_identity)?;
        let transitioned_at = Instant::now();
        match model {
            Model::Event(event) => {
                event.set();
            }
            Model::Semaphore(semaphore) => {
                semaphore.release(1)?;
            }
            Model::Mutex(mutex) => {
                mutex.release(caller)?;
            }
        }
        state.satisfy_waiters(transitioned_at);
        self.shared.changed.notify_all();
        drop(signal_identity);
        self.wait_locked(
            state,
            vec![WaitTarget {
                identity: wait_identity,
                original_index: 0,
            }],
            WaitMode::Any,
            caller,
            deadline,
        )
    }

    /// Waits for one object, consuming its existing model state on success.
    ///
    /// # Errors
    /// Returns the handle/access, model or host errors of [`Self::wait_multiple`].
    pub fn wait(&self, handle: &Handle, timeout: WaitTimeout) -> Result<WaitResult, RuntimeError> {
        self.wait_multiple(&[handle], WaitMode::Any, timeout)
    }

    /// Atomically waits for any/all of 1..=64 handles in supplied order.
    /// Wait-any deduplicates live objects but preserves their first original
    /// indices; wait-all requires distinct identities. Every token, including
    /// each alias's access rights, is validated before any object is consumed.
    /// Queued waits pin their objects even if another thread closes the tokens.
    /// Spurious wakes reuse the original deadline, never an extended timeout.
    ///
    /// # Errors
    /// Returns invalid-wait-count/model errors, invalid handles, access denied
    /// without `SYNCHRONIZE`, duplicate identities in wait-all, unrepresentable
    /// deadlines, poisoning, identifier exhaustion or internal invariant errors.
    pub fn wait_multiple(
        &self,
        handles: &[&Handle],
        mode: WaitMode,
        timeout: WaitTimeout,
    ) -> Result<WaitResult, RuntimeError> {
        if handles.is_empty() || handles.len() > MAXIMUM_WAIT_OBJECTS {
            return Err(SyncError::InvalidWaitCount.into());
        }
        let deadline = timeout.deadline()?;
        let mut state = self.lock()?;
        let mut targets: Vec<WaitTarget> = Vec::with_capacity(handles.len());
        for (original_position, handle) in handles.iter().enumerate() {
            let identity = self.resolve(&state, handle, None, AccessMask::SYNCHRONIZE)?;
            if targets
                .iter()
                .any(|known| Arc::ptr_eq(&known.identity, &identity))
            {
                if mode == WaitMode::All {
                    return Err(RuntimeError::DuplicateObject);
                }
                continue;
            }
            let original_index =
                u8::try_from(original_position).map_err(|_| RuntimeError::InconsistentState)?;
            targets.push(WaitTarget {
                identity,
                original_index,
            });
        }
        let caller = state.caller()?;
        self.wait_locked(state, targets, mode, caller, deadline)
    }

    fn wait_locked(
        &self,
        mut state: MutexGuard<'_, State>,
        targets: Vec<WaitTarget>,
        mode: WaitMode,
        caller: ThreadId,
        deadline: Option<Instant>,
    ) -> Result<WaitResult, RuntimeError> {
        if let Some(outcome) = try_wait(&mut state.objects, &targets, mode, caller)? {
            return Ok(WaitResult::Satisfied(outcome));
        }
        if deadline.is_some_and(|limit| Instant::now() >= limit) {
            return Ok(WaitResult::TimedOut);
        }
        let registration_id = state
            .wait_sequence
            .checked_add(1)
            .ok_or(RuntimeError::ResourceExhausted)?;
        state.wait_sequence = registration_id;
        drop(state.waiters.insert(
            registration_id,
            RegisteredWait {
                objects: targets,
                mode,
                caller,
                deadline,
                result: None,
            },
        ));
        loop {
            let completion = state
                .waiters
                .get(&registration_id)
                .ok_or(RuntimeError::InconsistentState)?
                .result;
            if let Some(result) = completion {
                state.finish_wait(registration_id)?;
                return result;
            }
            state = match deadline {
                None => self
                    .shared
                    .changed
                    .wait(state)
                    .map_err(|_| RuntimeError::Poisoned)?,
                Some(limit) => {
                    let remaining = limit.saturating_duration_since(Instant::now());
                    if remaining.is_zero() {
                        state.finish_wait(registration_id)?;
                        return Ok(WaitResult::TimedOut);
                    }
                    let (awakened_state, _timeout_result) = self
                        .shared
                        .changed
                        .wait_timeout(state, remaining)
                        .map_err(|_| RuntimeError::Poisoned)?;
                    awakened_state
                }
            };
        }
    }
}

impl Default for Runtime {
    fn default() -> Self {
        Self::new()
    }
}
