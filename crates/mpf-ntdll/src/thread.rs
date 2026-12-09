//! Safe model of the pure parts of Wine's thread information handling: the
//! `ThreadHideFromDebugger` class of `NtQueryInformationThread` and
//! `NtSetInformationThread`, and the `THREAD_CREATE_FLAGS_*` bits that
//! `NtCreateThreadEx` gives a new thread.
//!
//! Source: `dlls/ntdll/unix/thread.c` (`NtCreateThreadEx`,
//! `NtQueryInformationThread`, `NtSetInformationThread`). The class numbers
//! and flag bits come from `include/winternl.h`.
//!
//! Port notes:
//! - [`Thread`] is the debug-hidden bit of one thread, held as an owned value.
//!   The C code keeps the bit on the wineserver thread object (`dbg_hidden`).
//! - A C output pointer is an `Option<&mut [u8]>`. `None` is a NULL pointer,
//!   and the slice length is the C `length` argument.
//! - [`Thread::query_information`] returns the number of bytes written, where
//!   the C code writes `*ret_len`.
//!
//! # Deviations
//!
//! - A NULL buffer reports [`ThreadError::NullBuffer`] whatever the length,
//!   because a NULL pointer has no length here. C checks the length first.
//! - [`Thread::query_information`] answers `NotImplemented` for every class
//!   other than 7, 13 and 17. Wine implements several of the others, so that
//!   answer is not Wine's for them.
//! - Only `ThreadHideFromDebugger` is settable. Wine's set path for other
//!   classes is not modelled, and [`Thread::set_hide_from_debugger`] is the
//!   only setter.
//! - [`ThreadCreateFlags`] keeps bits it does not name, and only
//!   `HIDE_FROM_DEBUGGER` affects the state. `CREATE_SUSPENDED` and the other
//!   flags have no effect here.
//!
//! # Out of scope
//!
//! - Thread creation: `NtCreateThreadEx`, `RtlCreateUserThread`, the start
//!   routine, the TEB and the TLS slots (`_errno` at slot 16). They need the
//!   scheduler and mapped memory.
//! - The wineserver thread object: the `get_thread_info` and
//!   `set_thread_info` requests, the handle table and access checks.
//! - Suspend and resume (`NtResumeThread`, `CREATE_SUSPENDED` as a state).
//! - Process creation and termination (`NtCreateUserProcess`,
//!   `NtTerminateProcess`) and their exit codes.
//! - APC queueing (`NtQueueApcThreadEx`, `NtQueueApcThreadEx2`) and reserve
//!   objects.
//! - `BYPASS_PROCESS_FREEZE` and `NtSuspendProcess`.
//! - `SKIP_THREAD_ATTACH` and `SKIP_LOADER_INIT`: their effect on DLL attach
//!   and on the TEB flags.
//! - Priority, base priority, affinity mask, ideal processor and stack size
//!   rounding. `tests/thread.c` does not exercise them, so they are not ported.
//! - `ret_len` being NULL, and the `FIXME` logging.

use std::fmt;
use std::ops::BitOr;

use crate::ntstatus::{
    NtStatus, STATUS_ACCESS_VIOLATION, STATUS_INVALID_INFO_CLASS, STATUS_NOT_IMPLEMENTED,
};

/// `STATUS_INFO_LENGTH_MISMATCH` from `include/ntstatus.h`. It is not in
/// `crate::ntstatus`, so it is defined here.
const STATUS_INFO_LENGTH_MISMATCH: NtStatus = 0xC000_0004u32.cast_signed();

/// `sizeof(BOOLEAN)`, the only buffer length `ThreadHideFromDebugger` accepts.
const BOOLEAN_LEN: usize = 1;

/// `ThreadEnableAlignmentFaultFixup` in `winternl.h`.
const CLASS_ENABLE_ALIGNMENT_FAULT_FIXUP: u32 = 7;
/// `ThreadIdealProcessor` in `winternl.h`.
const CLASS_IDEAL_PROCESSOR: u32 = 13;
/// `ThreadHideFromDebugger` in `winternl.h`.
const CLASS_HIDE_FROM_DEBUGGER: u32 = 17;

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

/// Why a thread information call failed. [`ThreadError::status`] gives the
/// NTSTATUS that Wine returns for each case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ThreadError {
    /// The buffer length does not match the class (`STATUS_INFO_LENGTH_MISMATCH`).
    InfoLengthMismatch,
    /// No output buffer was given (`STATUS_ACCESS_VIOLATION`).
    NullBuffer,
    /// The class cannot be queried (`STATUS_INVALID_INFO_CLASS`).
    InvalidInfoClass(u32),
    /// The class is not implemented (`STATUS_NOT_IMPLEMENTED`).
    NotImplemented(u32),
}

impl ThreadError {
    /// The NTSTATUS that Wine returns for this error.
    #[must_use]
    pub fn status(self) -> NtStatus {
        match self {
            Self::InfoLengthMismatch => STATUS_INFO_LENGTH_MISMATCH,
            Self::NullBuffer => STATUS_ACCESS_VIOLATION,
            Self::InvalidInfoClass(_) => STATUS_INVALID_INFO_CLASS,
            Self::NotImplemented(_) => STATUS_NOT_IMPLEMENTED,
        }
    }
}

impl fmt::Display for ThreadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InfoLengthMismatch => {
                f.write_str("buffer length does not match the information class")
            }
            Self::NullBuffer => f.write_str("no output buffer was given"),
            Self::InvalidInfoClass(class) => {
                write!(f, "information class {class} is not valid for a query")
            }
            Self::NotImplemented(class) => {
                write!(f, "information class {class} is not implemented")
            }
        }
    }
}

impl std::error::Error for ThreadError {}

/// The debug-hidden state of one thread, as `ThreadHideFromDebugger` reads
/// and writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thread {
    hidden_from_debugger: bool,
}

impl Thread {
    /// Creates a thread with the given `NtCreateThreadEx` flags. The thread is
    /// hidden from the debugger when `HIDE_FROM_DEBUGGER` is set.
    #[must_use]
    pub fn new(flags: ThreadCreateFlags) -> Self {
        Self {
            hidden_from_debugger: flags.contains(ThreadCreateFlags::HIDE_FROM_DEBUGGER),
        }
    }

    /// Queries an information class into `data`, as `NtQueryInformationThread`
    /// does. Returns the number of bytes written.
    ///
    /// Only classes 7, 13 and 17 are modelled. Class 17 is `ThreadHideFromDebugger`
    /// and writes one `BOOLEAN`, `0` or `1`.
    ///
    /// # Errors
    ///
    /// - [`ThreadError::InvalidInfoClass`] for classes 7 and 13, which Wine
    ///   cannot query. The class is checked before the buffer.
    /// - [`ThreadError::NotImplemented`] for every other class.
    /// - [`ThreadError::NullBuffer`] for class 17 when `data` is `None`.
    /// - [`ThreadError::InfoLengthMismatch`] for class 17 when `data` is not
    ///   exactly one byte long.
    pub fn query_information(
        &self,
        class: u32,
        data: Option<&mut [u8]>,
    ) -> Result<usize, ThreadError> {
        match class {
            CLASS_HIDE_FROM_DEBUGGER => self.query_hide_from_debugger(data),
            CLASS_ENABLE_ALIGNMENT_FAULT_FIXUP | CLASS_IDEAL_PROCESSOR => {
                Err(ThreadError::InvalidInfoClass(class))
            }
            _ => Err(ThreadError::NotImplemented(class)),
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

    fn query_hide_from_debugger(&self, data: Option<&mut [u8]>) -> Result<usize, ThreadError> {
        let Some(out) = data else {
            return Err(ThreadError::NullBuffer);
        };
        let [slot] = out else {
            return Err(ThreadError::InfoLengthMismatch);
        };
        *slot = u8::from(self.hidden_from_debugger);
        Ok(BOOLEAN_LEN)
    }
}
