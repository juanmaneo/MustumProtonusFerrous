//! Safe model of the pure parts of Wine's thread information handling:
//! queries for `ThreadBasicInformation`, `ThreadAffinityMask`,
//! `ThreadIsIoPending`, `ThreadIsTerminated`, `ThreadPriorityBoost`,
//! `ThreadHideFromDebugger`, `ThreadIdealProcessorEx`,
//! `ThreadQuerySetWin32StartAddress`, and `ThreadSuspendCount`;
//! `ThreadHideFromDebugger`, `ThreadPriorityBoost`, and
//! `ThreadQuerySetWin32StartAddress` settings; validation-only setters for
//! `ThreadIdealProcessor`, `ThreadEnableAlignmentFaultFixup`, and
//! `ThreadPowerThrottlingState`; and the `THREAD_CREATE_FLAGS_*` bits that
//! `NtCreateThreadEx` gives a new thread; and modeled suspend/resume count
//! transitions. This module does not create or schedule host threads.
//!
//! Source: `dlls/ntdll/unix/thread.c` (`NtCreateThreadEx`,
//! `NtQueryInformationThread`, `NtSetInformationThread`). The class numbers
//! and flag bits come from `include/winternl.h`.
//! `ThreadIsTerminated` follows Wine tag `wine-11.22`,
//! `dlls/ntdll/unix/thread.c:2372-2389` and
//! `dlls/ntdll/tests/info.c:4262-4298`. `ThreadSuspendCount` follows the
//! `NtQueryInformationThread` and `new_thread` implementations in
//! `dlls/ntdll/unix/thread.c` and `server/thread.c` at the same tag.
//! Suspend/resume count transitions follow `wine-11.22`:
//! - `server/thread.c:929-951` (`suspend_thread`, `resume_thread`) and
//!   `server/thread.c:1894-1916` (their request handlers).
//! - `dlls/ntdll/unix/thread.c:1748-1782` (`NtSuspendThread`, `NtResumeThread`),
//!   which write the optional previous-count output only on success.
//! - `include/winnt.h:2506` (`MAXIMUM_SUSPEND_COUNT`, 127) and
//!   `include/ntstatus.h:352` (`STATUS_SUSPEND_COUNT_EXCEEDED`, `0xC000004A`).
//!
//! Port notes:
//! - [`Thread`] holds the debug-hidden, priority-boost-disabled, basic
//!   information, Win32-start-address, and suspend-count state. The start
//!   address can be supplied initially or changed by its setter; the
//!   suspend-count snapshot can be supplied explicitly or changed by
//!   [`Thread::suspend`] and [`Thread::resume`]. Wine stores corresponding
//!   values in its thread object. These methods return the previous count
//!   rather than taking Wine's optional output pointer.
//! - [`ThreadState`] supplies Wine's server-side lifecycle state explicitly.
//!   `ThreadIsTerminated` reads that state, never `basic_information.exit_status`:
//!   even a terminated thread can have `STATUS_PENDING` as its exit code.
//! - [`ThreadQueryBuffer`] represents a C output pointer and its `length`.
//!   [`ThreadQueryBuffer::Data`] uses the slice length;
//!   [`ThreadQueryBuffer::Null`] carries the length separately.
//! - [`Thread::query_information`] returns the value Wine writes to `*ret_len`,
//!   or zero when Wine leaves it untouched (class 35). A query with a NULL data
//!   pointer can still report a nonzero length.
//!
//! # Deviations
//!
//! - [`Thread::query_information`] answers `NotImplemented` for every class
//!   outside 0, 4, 7, 9, 13, 14, 16, 17, 20, 33 and 35. Wine implements several
//!   of the others, so that answer is not Wine's for them.
//! - `ThreadAmILastThread` (12) remains unsupported because the model has no
//!   process user-thread count. It cannot be inferred from a single thread.
//! - `ThreadHideFromDebugger`, `ThreadPriorityBoost`, and
//!   `ThreadQuerySetWin32StartAddress` mutate model state.
//!   `ThreadIdealProcessor`, `ThreadEnableAlignmentFaultFixup`, and
//!   `ThreadPowerThrottlingState` are modelled only as validation-only setters;
//!   other set-information classes are not.
//! - [`ThreadCreateFlags`] keeps bits it does not name. `HIDE_FROM_DEBUGGER`
//!   initializes the hidden state and `CREATE_SUSPENDED` initializes the
//!   suspend count to one; the other flags have no effect here.
//!
//! # Out of scope
//!
//! - Thread creation: `NtCreateThreadEx`, `RtlCreateUserThread`, the start
//!   routine, the TEB and the TLS slots (`_errno` at slot 16). They need the
//!   scheduler and mapped memory.
//! - The wineserver thread object: the `get_thread_info` and
//!   `set_thread_info` requests, the handle table and access checks.
//! - Host suspend/resume scheduling effects, signals, context capture,
//!   debugger-event delivery and wakeups. Only the per-thread count changes
//!   of `NtSuspendThread` and `NtResumeThread` are modeled; process suspension
//!   and cooperative suspension are not represented.
//! - Process creation and termination (`NtCreateUserProcess`,
//!   `NtTerminateProcess`) and their exit codes.
//! - APC queueing (`NtQueueApcThreadEx`, `NtQueueApcThreadEx2`) and reserve
//!   objects.
//! - `BYPASS_PROCESS_FREEZE` and `NtSuspendProcess`.
//! - `SKIP_THREAD_ATTACH` and `SKIP_LOADER_INIT`: their effect on DLL attach
//!   and on the TEB flags.
//! - `ThreadPriority`, `ThreadBasePriority`, setting affinity masks, actual
//!   ideal processor selection, and stack-size rounding.
//! - `ret_len` being NULL, and the `FIXME` logging.

use std::fmt;
use std::ops::BitOr;

use crate::ntstatus::{
    NtStatus, STATUS_ACCESS_DENIED, STATUS_ACCESS_VIOLATION, STATUS_INFO_LENGTH_MISMATCH,
    STATUS_INVALID_INFO_CLASS, STATUS_INVALID_PARAMETER, STATUS_NOT_IMPLEMENTED,
    STATUS_SUSPEND_COUNT_EXCEEDED,
};

/// `sizeof(BOOLEAN)`, the only buffer length `ThreadHideFromDebugger` accepts.
const BOOLEAN_LEN: usize = 1;
/// `sizeof(ULONG)` and `sizeof(DWORD)` for `ThreadPriorityBoost`.
const ULONG_LEN: usize = std::mem::size_of::<u32>();
/// Three `ULONG` fields in `THREAD_POWER_THROTTLING_STATE`.
const POWER_THROTTLING_STATE_LEN: usize = std::mem::size_of::<[u32; 3]>();
/// `MAXIMUM_PROCESSORS` follows `MAXIMUM_PROC_PER_GROUP` in `winnt.h`.
const MAXIMUM_PROCESSORS: u32 = if usize::BITS == 64 { 64 } else { 32 };
/// `sizeof(BOOL)`, the only buffer length `ThreadIsIoPending` accepts.
const BOOL_LEN: usize = std::mem::size_of::<i32>();
/// `sizeof(PROCESSOR_NUMBER)`, the only buffer length `ThreadIdealProcessorEx` accepts.
const PROCESSOR_NUMBER_LEN: usize = 4;
/// Wine 11.22's `include/winnt.h:2506` limit on per-thread suspend counts.
const MAXIMUM_SUSPEND_COUNT: u32 = 127;

/// `ThreadEnableAlignmentFaultFixup` in `winternl.h`.
const CLASS_ENABLE_ALIGNMENT_FAULT_FIXUP: u32 = 7;
/// `ThreadIdealProcessor` in `winternl.h`.
const CLASS_IDEAL_PROCESSOR: u32 = 13;
/// `ThreadPriorityBoost` in `winternl.h`.
const CLASS_PRIORITY_BOOST: u32 = 14;
/// `ThreadIsIoPending` in `winternl.h`.
const CLASS_IS_IO_PENDING: u32 = 16;
/// `ThreadHideFromDebugger` in `winternl.h`.
const CLASS_HIDE_FROM_DEBUGGER: u32 = 17;
/// `ThreadIsTerminated` in `winternl.h`.
const CLASS_IS_TERMINATED: u32 = 20;
/// `ThreadIdealProcessorEx` in `winternl.h`.
const CLASS_IDEAL_PROCESSOR_EX: u32 = 33;
/// `ThreadQuerySetWin32StartAddress` in `winternl.h`.
const CLASS_QUERY_SET_WIN32_START_ADDRESS: u32 = 9;
/// `ThreadBasicInformation` in `winternl.h`.
const CLASS_BASIC_INFORMATION: u32 = 0;
/// `ThreadAffinityMask` in `winternl.h`.
const CLASS_AFFINITY_MASK: u32 = 4;
/// `ThreadSuspendCount` in `winternl.h`.
const CLASS_SUSPEND_COUNT: u32 = 35;

/// `THREAD_CREATE_FLAGS_*` bits from `include/winternl.h`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThreadCreateFlags(u32);

impl ThreadCreateFlags {
    /// `THREAD_CREATE_FLAGS_CREATE_SUSPENDED`.
    pub const CREATE_SUSPENDED: Self = Self(0x0000_0001);
    /// `THREAD_CREATE_FLAGS_SKIP_THREAD_ATTACH`.
    pub const SKIP_THREAD_ATTACH: Self = Self(0x0000_0002);
    /// `THREAD_CREATE_FLAGS_HIDE_FROM_DEBUGGER`.
    pub const HIDE_FROM_DEBUGGER: Self = Self(0x0000_0004);
    /// `THREAD_CREATE_FLAGS_SKIP_LOADER_INIT`.
    pub const SKIP_LOADER_INIT: Self = Self(0x0000_0020);
    /// `THREAD_CREATE_FLAGS_BYPASS_PROCESS_FREEZE`.
    pub const BYPASS_PROCESS_FREEZE: Self = Self(0x0000_0040);

    /// Keeps every bit, including bits this module does not name. Wine logs
    /// unsupported bits and carries on, so they are not an error.
    #[must_use]
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// Whether every bit of `other` is set in `self`.
    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl BitOr for ThreadCreateFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

/// A safe representation of the output pointer and `length` for
/// `NtQueryInformationThread`.
///
/// A non-null buffer uses [`Self::Data`], where the slice length is the C
/// `length` argument. [`Self::Null`] carries that length separately so Wine's
/// length-before-pointer checks can be represented.
#[derive(Debug)]
#[non_exhaustive]
pub enum ThreadQueryBuffer<'a> {
    /// A NULL C output pointer and its `length` argument.
    Null { length: usize },
    /// A non-null C output pointer; the slice length is the C `length` argument.
    Data(&'a mut [u8]),
}

/// A safe representation of the input pointer and `length` for
/// `NtSetInformationThread`.
///
/// A non-null input buffer uses [`Self::Data`], where the slice length is the C
/// `length` argument. [`Self::Null`] carries that length separately.
#[derive(Debug)]
#[non_exhaustive]
pub enum ThreadSetBuffer<'a> {
    /// A NULL C input pointer and its `length` argument.
    Null { length: usize },
    /// A non-null C input pointer; the slice length is the C `length` argument.
    Data(&'a [u8]),
}

/// The output fields for `ThreadBasicInformation`, in native Windows C ABI
/// order. Pointer-sized values use `usize` to match the target bitness; the
/// caller supplies live thread and system-affinity state explicitly. Query
/// output zeroes C padding rather than exposing uninitialized stack bytes.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ThreadBasicInformation {
    /// The thread's exit status.
    pub exit_status: NtStatus,
    /// The thread's TEB address.
    pub teb_base_address: usize,
    /// The process identifier in the thread's `CLIENT_ID`.
    pub client_process_id: usize,
    /// The thread identifier in the thread's `CLIENT_ID`.
    pub client_thread_id: usize,
    /// The thread affinity after masking to the system affinity.
    pub affinity_mask: usize,
    /// The thread's current priority.
    pub priority: i32,
    /// The thread's base priority.
    pub base_priority: i32,
}

impl ThreadBasicInformation {
    fn write_to(&self, output: &mut [u8]) -> usize {
        let written = output.len().min(std::mem::size_of::<Self>());
        output[..written].fill(0);
        Self::write_field(
            output,
            std::mem::offset_of!(Self, exit_status),
            &self.exit_status.to_ne_bytes(),
        );
        Self::write_field(
            output,
            std::mem::offset_of!(Self, teb_base_address),
            &self.teb_base_address.to_ne_bytes(),
        );
        Self::write_field(
            output,
            std::mem::offset_of!(Self, client_process_id),
            &self.client_process_id.to_ne_bytes(),
        );
        Self::write_field(
            output,
            std::mem::offset_of!(Self, client_thread_id),
            &self.client_thread_id.to_ne_bytes(),
        );
        Self::write_field(
            output,
            std::mem::offset_of!(Self, affinity_mask),
            &self.affinity_mask.to_ne_bytes(),
        );
        Self::write_field(
            output,
            std::mem::offset_of!(Self, priority),
            &self.priority.to_ne_bytes(),
        );
        Self::write_field(
            output,
            std::mem::offset_of!(Self, base_priority),
            &self.base_priority.to_ne_bytes(),
        );
        written
    }

    fn write_field(output: &mut [u8], offset: usize, value: &[u8]) {
        let copy_length = value.len().min(output.len().saturating_sub(offset));
        if copy_length > 0 {
            let end = offset + copy_length;
            output[offset..end].copy_from_slice(&value[..copy_length]);
        }
    }
}

/// Why a thread information or suspend call failed. [`ThreadError::status`] gives the
/// status code Wine returns, or the access-violation code raised by a pointer fault.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ThreadError {
    /// The buffer length is invalid for the information class (`STATUS_INFO_LENGTH_MISMATCH`).
    InfoLengthMismatch,
    /// An input parameter is invalid for a set operation (`STATUS_INVALID_PARAMETER`).
    InvalidParameter,
    /// A required input or output buffer was NULL (`STATUS_ACCESS_VIOLATION`).
    NullBuffer,
    /// No output buffer was given (`STATUS_ACCESS_DENIED`).
    NullBufferAccessDenied,
    /// The class cannot be queried (`STATUS_INVALID_INFO_CLASS`).
    InvalidInfoClass(u32),
    /// The class is not implemented (`STATUS_NOT_IMPLEMENTED`).
    NotImplemented(u32),
    /// The count is at or above 127 (`STATUS_SUSPEND_COUNT_EXCEEDED`).
    SuspendCountExceeded,
    /// A terminated thread cannot be suspended (`STATUS_ACCESS_DENIED`).
    /// Resuming a terminated thread remains permitted.
    Terminated,
}

impl ThreadError {
    /// The status code Wine returns or raises for this error.
    #[must_use]
    pub fn status(self) -> NtStatus {
        match self {
            Self::InfoLengthMismatch => STATUS_INFO_LENGTH_MISMATCH,
            Self::InvalidParameter => STATUS_INVALID_PARAMETER,
            Self::NullBuffer => STATUS_ACCESS_VIOLATION,
            Self::NullBufferAccessDenied => STATUS_ACCESS_DENIED,
            Self::InvalidInfoClass(_) => STATUS_INVALID_INFO_CLASS,
            Self::NotImplemented(_) => STATUS_NOT_IMPLEMENTED,
            Self::SuspendCountExceeded => STATUS_SUSPEND_COUNT_EXCEEDED,
            Self::Terminated => STATUS_ACCESS_DENIED,
        }
    }
}

impl fmt::Display for ThreadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InfoLengthMismatch => {
                f.write_str("buffer length does not match the information class")
            }
            Self::InvalidParameter => {
                f.write_str("an input parameter is invalid for the information class")
            }
            Self::NullBuffer => f.write_str("a required buffer was not given"),
            Self::NullBufferAccessDenied => {
                f.write_str("no output buffer was given (access denied)")
            }
            Self::InvalidInfoClass(class) => {
                write!(f, "information class {class} is not valid for a query")
            }
            Self::NotImplemented(class) => {
                write!(f, "information class {class} is not implemented")
            }
            Self::SuspendCountExceeded => f.write_str("the suspend count is at or above 127"),
            Self::Terminated => f.write_str("a terminated thread cannot be suspended"),
        }
    }
}

impl std::error::Error for ThreadError {}

/// Wine's server-side thread lifecycle state, independent of its exit code.
///
/// This is supplied model state, not a query of a host thread. In Wine 11.22's
/// `server/thread.c:get_thread_info`, only `TERMINATED` sets
/// `GET_THREAD_INFO_FLAG_TERMINATED`; an exit code of `STATUS_PENDING` does not
/// distinguish the two states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ThreadState {
    /// Not terminated; this does not describe scheduling or suspension.
    Running,
    /// Terminated, regardless of the value in `ThreadBasicInformation::exit_status`.
    Terminated,
}

/// The modeled information and suspend-count state of one thread.
///
/// This is not a host thread: constructing it or changing its suspend count
/// does not create, stop or wake any executing thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thread {
    hidden_from_debugger: bool,
    priority_boost_disabled: bool,
    basic_information: ThreadBasicInformation,
    win32_start_address: usize,
    state: ThreadState,
    suspend_count: u32,
}

impl Thread {
    /// Creates a thread-information model from the given `NtCreateThreadEx`
    /// flags, not an NT or host thread. The modeled thread is hidden from
    /// the debugger when `HIDE_FROM_DEBUGGER` is set; its
    /// priority-boost-disabled, basic-information, and Win32-start-address
    /// states start at zero. Its lifecycle starts at [`ThreadState::Running`],
    /// as Wine initializes a new server thread. Its suspend count starts at
    /// one when `CREATE_SUSPENDED` is set, and at zero otherwise.
    #[must_use]
    pub fn new(flags: ThreadCreateFlags) -> Self {
        Self {
            hidden_from_debugger: flags.contains(ThreadCreateFlags::HIDE_FROM_DEBUGGER),
            priority_boost_disabled: false,
            basic_information: ThreadBasicInformation::default(),
            win32_start_address: 0,
            state: ThreadState::Running,
            suspend_count: u32::from(flags.contains(ThreadCreateFlags::CREATE_SUSPENDED)),
        }
    }

    /// Supplies the live thread fields returned by `ThreadBasicInformation`.
    /// `affinity_mask` must already be masked to the system affinity, as Wine
    /// does before writing the result.
    #[must_use]
    pub fn with_basic_information(mut self, information: ThreadBasicInformation) -> Self {
        self.basic_information = information;
        self
    }

    /// Supplies the server-side lifecycle state used by `ThreadIsTerminated`.
    ///
    /// Like [`Self::with_basic_information`], this supplies a model snapshot;
    /// it does not terminate or resume a host thread. The basic-information
    /// snapshot, including its exit status, is left unchanged. Callers supply
    /// both snapshots explicitly rather than deriving lifecycle from an exit
    /// code, since a terminated thread may also have `STATUS_PENDING`.
    #[must_use]
    pub fn with_state(mut self, state: ThreadState) -> Self {
        self.state = state;
        self
    }

    /// Supplies the modeled suspend-count snapshot returned by
    /// `ThreadSuspendCount` (class 35). This does not suspend or resume a host
    /// thread; it replaces the count initialized from `CREATE_SUSPENDED`.
    ///
    /// For compatibility with existing snapshots, any `u32` is preserved,
    /// including counts above Wine's maximum of 127. [`Self::suspend`] rejects
    /// counts at or above that maximum without changing them;
    /// [`Self::resume`] decrements any nonzero supplied count without clamping.
    #[must_use]
    pub fn with_suspend_count(mut self, suspend_count: u32) -> Self {
        self.suspend_count = suspend_count;
        self
    }

    /// Models `NtSuspendThread`'s per-thread count increment, returning the
    /// previous count on success.
    ///
    /// Only the suspend count changes. Lifecycle and information snapshots
    /// remain unchanged; a suspended thread is still [`ThreadState::Running`].
    /// No host scheduling, signals or context capture take place.
    ///
    /// # Errors
    ///
    /// Returns [`ThreadError::Terminated`] (`STATUS_ACCESS_DENIED`) for a
    /// terminated thread, checked before the count limit. Otherwise returns
    /// [`ThreadError::SuspendCountExceeded`] (`STATUS_SUSPEND_COUNT_EXCEEDED`)
    /// when the count is at or above Wine's maximum of 127. Errors leave all
    /// model state unchanged and return no previous count, matching Wine's
    /// success-only write to the optional output pointer.
    pub fn suspend(&mut self) -> Result<u32, ThreadError> {
        if self.state == ThreadState::Terminated {
            return Err(ThreadError::Terminated);
        }
        if self.suspend_count >= MAXIMUM_SUSPEND_COUNT {
            return Err(ThreadError::SuspendCountExceeded);
        }

        let previous_count = self.suspend_count;
        self.suspend_count += 1;
        Ok(previous_count)
    }

    /// Models `NtResumeThread`'s per-thread count decrement, returning the
    /// previous count. A zero count remains zero and returns zero.
    ///
    /// Wine's resume handler does not reject terminated threads, so this also
    /// decrements their nonzero counts without changing their lifecycle or
    /// exit status. No host thread is scheduled, woken or resurrected.
    ///
    /// This operation is infallible in this model: handles, access checks and
    /// server calls are not represented. Only the suspend count changes.
    #[must_use]
    pub fn resume(&mut self) -> u32 {
        let previous_count = self.suspend_count;
        if self.suspend_count > 0 {
            self.suspend_count -= 1;
        }
        previous_count
    }

    /// Supplies the modeled thread's initial `Win32StartAddress`.
    ///
    /// Wine obtains this value from the wineserver. The safe model takes it as
    /// input instead of querying a live thread.
    #[must_use]
    pub fn with_win32_start_address(mut self, start_address: usize) -> Self {
        self.win32_start_address = start_address;
        self
    }

    /// Queries an information class, as `NtQueryInformationThread` does.
    /// Returns the value Wine writes to `*ret_len`, which can be nonzero even
    /// when the class accepts a NULL output pointer.
    ///
    /// Classes 0, 4, 9, 14, 16, 17, 20, 33 and 35 are modelled. Class 0 is
    /// `ThreadBasicInformation`; it copies up to the output length and reports
    /// the copied byte count. Class 4 is `ThreadAffinityMask`; it copies the
    /// system-masked affinity up to the native pointer width and reports the
    /// copied byte count. Class 9 is `ThreadQuerySetWin32StartAddress`; it
    /// copies the stored native pointer value up to the output length and
    /// reports the copied byte count. Class 14 is `ThreadPriorityBoost`; it
    /// writes a four-byte `ULONG` containing zero or one when an output buffer
    /// is present. Class 16 is `ThreadIsIoPending` and writes a four-byte
    /// `BOOL` set to `FALSE`. Class 17 is `ThreadHideFromDebugger` and writes
    /// one `BOOLEAN`, `0` or `1`. Class 20 is `ThreadIsTerminated`; it requires
    /// exactly four bytes and writes a native-endian `ULONG`, one only for
    /// [`ThreadState::Terminated`], otherwise zero. It reports four bytes only
    /// on success. Class 33 is `ThreadIdealProcessorEx` and writes a zeroed
    /// four-byte `PROCESSOR_NUMBER`. Class 35 is `ThreadSuspendCount`; it
    /// requires exactly four bytes and writes the suspend count as a
    /// native-endian `ULONG`. Wine does not write `ret_len` for this class, so
    /// this model returns `Ok(0)` on success to represent that no length was
    /// reported.
    ///
    /// `ThreadQueryBuffer::Null` retains the C `length` argument so Wine's
    /// length checks run before any NULL-buffer behavior.
    ///
    /// # Errors
    ///
    /// - [`ThreadError::InvalidInfoClass`] for classes 7 and 13, checked before
    ///   the buffer.
    /// - [`ThreadError::NotImplemented`] for classes outside 0, 4, 7, 9, 13,
    ///   14, 16, 17, 20, 33 and 35.
    /// - [`ThreadError::InfoLengthMismatch`] when classes 14, 16, 20, 33 or 35
    ///   get a length other than four bytes, or class 17 gets a length other than one.
    /// - [`ThreadError::NullBufferAccessDenied`] for class 16 with an exactly
    ///   four-byte length and a NULL buffer.
    /// - [`ThreadError::NullBuffer`] for class 17 with a one-byte length and a
    ///   NULL buffer, class 20 or 35 with an exactly four-byte length and a
    ///   NULL buffer, or class 33 when its zero-fill faults on a NULL buffer.
    ///
    /// Errors and successful queries leave the modeled thread unchanged.
    /// Handles, server errors and writable `ret_len` pointer checks are not
    /// modeled. In Wine, class 20 checks length, fetches server state, then
    /// dereferences the output pointer and finally writes `ret_len`.
    pub fn query_information(
        &self,
        class: u32,
        data: ThreadQueryBuffer<'_>,
    ) -> Result<usize, ThreadError> {
        match class {
            CLASS_BASIC_INFORMATION => self.query_basic_information(data),
            CLASS_AFFINITY_MASK => self.query_affinity_mask(data),
            CLASS_QUERY_SET_WIN32_START_ADDRESS => self.query_win32_start_address(data),
            CLASS_PRIORITY_BOOST => self.query_priority_boost(data),
            CLASS_IS_IO_PENDING => Self::query_is_io_pending(data),
            CLASS_HIDE_FROM_DEBUGGER => self.query_hide_from_debugger(data),
            CLASS_IS_TERMINATED => self.query_is_terminated(data),
            CLASS_IDEAL_PROCESSOR_EX => Self::query_ideal_processor_ex(data),
            CLASS_SUSPEND_COUNT => self.query_suspend_count(data),
            CLASS_ENABLE_ALIGNMENT_FAULT_FIXUP | CLASS_IDEAL_PROCESSOR => {
                Err(ThreadError::InvalidInfoClass(class))
            }
            _ => Err(ThreadError::NotImplemented(class)),
        }
    }

    fn query_basic_information(&self, output: ThreadQueryBuffer<'_>) -> Result<usize, ThreadError> {
        let information_size = std::mem::size_of::<ThreadBasicInformation>();
        match output {
            ThreadQueryBuffer::Null { length } => Ok(length.min(information_size)),
            ThreadQueryBuffer::Data(output_bytes) => {
                Ok(self.basic_information.write_to(output_bytes))
            }
        }
    }

    fn query_affinity_mask(&self, output: ThreadQueryBuffer<'_>) -> Result<usize, ThreadError> {
        let affinity_bytes = self.basic_information.affinity_mask.to_ne_bytes();
        match output {
            ThreadQueryBuffer::Null { length } => Ok(length.min(affinity_bytes.len())),
            ThreadQueryBuffer::Data(output_bytes) => {
                let bytes_written = output_bytes.len().min(affinity_bytes.len());
                output_bytes[..bytes_written].copy_from_slice(&affinity_bytes[..bytes_written]);
                Ok(bytes_written)
            }
        }
    }

    fn query_win32_start_address(
        &self,
        output: ThreadQueryBuffer<'_>,
    ) -> Result<usize, ThreadError> {
        let start_address_bytes = self.win32_start_address.to_ne_bytes();
        match output {
            ThreadQueryBuffer::Null { length } => Ok(length.min(start_address_bytes.len())),
            ThreadQueryBuffer::Data(output_bytes) => {
                let address_bytes_written = output_bytes.len().min(start_address_bytes.len());
                output_bytes[..address_bytes_written]
                    .copy_from_slice(&start_address_bytes[..address_bytes_written]);
                Ok(address_bytes_written)
            }
        }
    }

    /// Sets `ThreadQuerySetWin32StartAddress` (class 9), as Wine 11.22's
    /// `NtSetInformationThread` does. The input contains one native-sized
    /// pointer in native byte order. The stored address is returned by
    /// [`Self::query_information`]; it is not dereferenced or validated, so a
    /// zero address in a non-null buffer is accepted.
    ///
    /// # Errors
    ///
    /// - [`ThreadError::InvalidParameter`] when the input length is not the
    ///   native pointer size. Wine checks this before dereferencing the input.
    /// - [`ThreadError::NullBuffer`] when an exact-size NULL input faults at
    ///   Wine's `*entry` dereference, before the `set_thread_info` server call.
    ///
    /// Errors leave the modeled thread unchanged. Handle and server access
    /// checks are outside this model.
    pub fn set_win32_start_address(
        &mut self,
        input: ThreadSetBuffer<'_>,
    ) -> Result<(), ThreadError> {
        match input {
            ThreadSetBuffer::Null {
                length: actual_length,
            } if actual_length != std::mem::size_of::<usize>() => {
                Err(ThreadError::InvalidParameter)
            }
            ThreadSetBuffer::Null { .. } => Err(ThreadError::NullBuffer),
            ThreadSetBuffer::Data(input_bytes) => {
                let address_bytes: [u8; std::mem::size_of::<usize>()] = input_bytes
                    .try_into()
                    .map_err(|_| ThreadError::InvalidParameter)?;
                self.win32_start_address = usize::from_ne_bytes(address_bytes);
                Ok(())
            }
        }
    }

    /// Validates Wine's `ThreadPowerThrottlingState` setter stub. Its
    /// three-`ULONG` payload is ignored when a valid input pointer is supplied.
    ///
    /// # Errors
    ///
    /// - [`ThreadError::InfoLengthMismatch`] when the input length is not the
    ///   size of `THREAD_POWER_THROTTLING_STATE`.
    /// - [`ThreadError::NullBuffer`] when the pointer is NULL after the length
    ///   check.
    pub fn set_power_throttling_state(input: ThreadSetBuffer<'_>) -> Result<(), ThreadError> {
        match input {
            ThreadSetBuffer::Null {
                length: actual_length,
            } if actual_length != POWER_THROTTLING_STATE_LEN => {
                Err(ThreadError::InfoLengthMismatch)
            }
            ThreadSetBuffer::Null { .. } => Err(ThreadError::NullBuffer),
            ThreadSetBuffer::Data(input_bytes)
                if input_bytes.len() != POWER_THROTTLING_STATE_LEN =>
            {
                Err(ThreadError::InfoLengthMismatch)
            }
            ThreadSetBuffer::Data(_) => Ok(()),
        }
    }

    /// Validates Wine's `ThreadEnableAlignmentFaultFixup` setter stub. Any
    /// one-byte value succeeds; Wine does not inspect it.
    ///
    /// # Errors
    ///
    /// - [`ThreadError::InfoLengthMismatch`] when the input length is not one
    ///   byte.
    /// - [`ThreadError::NullBuffer`] when a NULL one-byte input pointer faults.
    pub fn set_enable_alignment_fault_fixup(input: ThreadSetBuffer<'_>) -> Result<(), ThreadError> {
        match input {
            ThreadSetBuffer::Null {
                length: actual_length,
            } if actual_length != BOOLEAN_LEN => Err(ThreadError::InfoLengthMismatch),
            ThreadSetBuffer::Null { .. } => Err(ThreadError::NullBuffer),
            ThreadSetBuffer::Data(input_bytes) if input_bytes.len() != BOOLEAN_LEN => {
                Err(ThreadError::InfoLengthMismatch)
            }
            ThreadSetBuffer::Data(_) => Ok(()),
        }
    }

    /// Validates Wine's `ThreadIdealProcessor` setter stub. Processor numbers
    /// from zero through `MAXIMUM_PROCESSORS` succeed without changing state.
    ///
    /// # Errors
    ///
    /// - [`ThreadError::InfoLengthMismatch`] when the input length is not four
    ///   bytes.
    /// - [`ThreadError::InvalidParameter`] when the processor number exceeds
    ///   `MAXIMUM_PROCESSORS`.
    /// - [`ThreadError::NullBuffer`] for a NULL four-byte input whose pointer
    ///   dereference faults.
    pub fn set_ideal_processor(input: ThreadSetBuffer<'_>) -> Result<(), ThreadError> {
        match input {
            ThreadSetBuffer::Null {
                length: actual_length,
            } if actual_length != ULONG_LEN => Err(ThreadError::InfoLengthMismatch),
            ThreadSetBuffer::Null { .. } => Err(ThreadError::NullBuffer),
            ThreadSetBuffer::Data(input_bytes) => {
                let [first, second, third, fourth] = input_bytes else {
                    return Err(ThreadError::InfoLengthMismatch);
                };
                let processor_number = u32::from_le_bytes([*first, *second, *third, *fourth]);
                if processor_number > MAXIMUM_PROCESSORS {
                    return Err(ThreadError::InvalidParameter);
                }
                Ok(())
            }
        }
    }

    /// Sets `ThreadPriorityBoost`, as `NtSetInformationThread` does. Any
    /// nonzero four-byte DWORD disables priority boosting; zero enables it.
    ///
    /// # Errors
    ///
    /// - [`ThreadError::InvalidParameter`] when the input length is not four
    ///   bytes. Wine checks the length before using the input pointer.
    /// - [`ThreadError::NullBuffer`] when a NULL input pointer has a four-byte
    ///   length and Wine's input dereference faults.
    pub fn set_priority_boost_disabled(
        &mut self,
        input: ThreadSetBuffer<'_>,
    ) -> Result<(), ThreadError> {
        match input {
            ThreadSetBuffer::Null {
                length: actual_length,
            } if actual_length != ULONG_LEN => Err(ThreadError::InvalidParameter),
            ThreadSetBuffer::Null { .. } => Err(ThreadError::NullBuffer),
            ThreadSetBuffer::Data(input_bytes) => {
                let [first, second, third, fourth] = input_bytes else {
                    return Err(ThreadError::InvalidParameter);
                };
                self.priority_boost_disabled =
                    u32::from_le_bytes([*first, *second, *third, *fourth]) != 0;
                Ok(())
            }
        }
    }

    /// Sets `ThreadHideFromDebugger`, as `NtSetInformationThread` does. The
    /// flag cannot be cleared again.
    ///
    /// # Errors
    ///
    /// Returns [`ThreadError::InfoLengthMismatch`] when `data` is not empty.
    /// Wine takes no input for this class.
    pub fn set_hide_from_debugger(&mut self, data: &[u8]) -> Result<(), ThreadError> {
        if !data.is_empty() {
            return Err(ThreadError::InfoLengthMismatch);
        }
        self.hidden_from_debugger = true;
        Ok(())
    }

    fn query_priority_boost(&self, output: ThreadQueryBuffer<'_>) -> Result<usize, ThreadError> {
        match output {
            ThreadQueryBuffer::Null {
                length: actual_length,
            } if actual_length != ULONG_LEN => Err(ThreadError::InfoLengthMismatch),
            ThreadQueryBuffer::Null { .. } => Ok(ULONG_LEN),
            ThreadQueryBuffer::Data(buffer) if buffer.len() != ULONG_LEN => {
                Err(ThreadError::InfoLengthMismatch)
            }
            ThreadQueryBuffer::Data(output_bytes) => {
                let disabled = if self.priority_boost_disabled {
                    1_u32
                } else {
                    0_u32
                };
                output_bytes.copy_from_slice(&disabled.to_le_bytes());
                Ok(ULONG_LEN)
            }
        }
    }

    fn query_is_io_pending(output: ThreadQueryBuffer<'_>) -> Result<usize, ThreadError> {
        match output {
            ThreadQueryBuffer::Null {
                length: actual_length,
            } if actual_length != BOOL_LEN => Err(ThreadError::InfoLengthMismatch),
            ThreadQueryBuffer::Null { .. } => Err(ThreadError::NullBufferAccessDenied),
            ThreadQueryBuffer::Data(buffer) if buffer.len() != BOOL_LEN => {
                Err(ThreadError::InfoLengthMismatch)
            }
            ThreadQueryBuffer::Data(output_bytes) => {
                output_bytes.fill(0);
                Ok(BOOL_LEN)
            }
        }
    }

    fn query_is_terminated(&self, output: ThreadQueryBuffer<'_>) -> Result<usize, ThreadError> {
        match output {
            ThreadQueryBuffer::Null {
                length: actual_length,
            } if actual_length != ULONG_LEN => Err(ThreadError::InfoLengthMismatch),
            ThreadQueryBuffer::Null { .. } => Err(ThreadError::NullBuffer),
            ThreadQueryBuffer::Data(buffer) if buffer.len() != ULONG_LEN => {
                Err(ThreadError::InfoLengthMismatch)
            }
            ThreadQueryBuffer::Data(output_bytes) => {
                let terminated = u32::from(self.state == ThreadState::Terminated);
                output_bytes.copy_from_slice(&terminated.to_ne_bytes());
                Ok(ULONG_LEN)
            }
        }
    }

    fn query_suspend_count(&self, output: ThreadQueryBuffer<'_>) -> Result<usize, ThreadError> {
        match output {
            ThreadQueryBuffer::Null { length } if length != ULONG_LEN => {
                Err(ThreadError::InfoLengthMismatch)
            }
            ThreadQueryBuffer::Null { .. } => Err(ThreadError::NullBuffer),
            ThreadQueryBuffer::Data(buffer) if buffer.len() != ULONG_LEN => {
                Err(ThreadError::InfoLengthMismatch)
            }
            ThreadQueryBuffer::Data(buffer) => {
                buffer.copy_from_slice(&self.suspend_count.to_ne_bytes());
                Ok(0)
            }
        }
    }

    fn query_ideal_processor_ex(output: ThreadQueryBuffer<'_>) -> Result<usize, ThreadError> {
        match output {
            ThreadQueryBuffer::Null {
                length: actual_length,
            } if actual_length != PROCESSOR_NUMBER_LEN => Err(ThreadError::InfoLengthMismatch),
            ThreadQueryBuffer::Null { .. } => Err(ThreadError::NullBuffer),
            ThreadQueryBuffer::Data(buffer) if buffer.len() != PROCESSOR_NUMBER_LEN => {
                Err(ThreadError::InfoLengthMismatch)
            }
            ThreadQueryBuffer::Data(output_bytes) => {
                output_bytes.fill(0);
                Ok(PROCESSOR_NUMBER_LEN)
            }
        }
    }

    fn query_hide_from_debugger(
        &self,
        output: ThreadQueryBuffer<'_>,
    ) -> Result<usize, ThreadError> {
        match output {
            ThreadQueryBuffer::Null {
                length: actual_length,
            } if actual_length != BOOLEAN_LEN => Err(ThreadError::InfoLengthMismatch),
            ThreadQueryBuffer::Null { .. } => Err(ThreadError::NullBuffer),
            ThreadQueryBuffer::Data(output_bytes) => {
                let [slot] = output_bytes else {
                    return Err(ThreadError::InfoLengthMismatch);
                };
                *slot = u8::from(self.hidden_from_debugger);
                Ok(BOOLEAN_LEN)
            }
        }
    }
}
