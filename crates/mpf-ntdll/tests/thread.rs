//! Integration tests for `mpf_ntdll::thread`.
//!
//! Tests named `test_nt_thread_*` port one case from Wine's
//! `dlls/ntdll/tests/thread.c`, except the `ThreadBasicInformation`, Win32
//! start-address and `ThreadIsTerminated` cases from `dlls/ntdll/tests/info.c`.
//! Tests named `ours_*` check behaviour of `dlls/ntdll/unix/thread.c` that the
//! Wine test does not reach.
//! Class 20 follows Wine tag `wine-11.22`, `unix/thread.c:2372-2389` and
//! `tests/info.c:4262-4298`. Its event, scheduler and closed-handle cases are
//! outside this model; lifecycle and exit status are supplied via the public API.
//!
//! # Skipped Wine cases
//!
//! - `test_dbg_hidden_thread_creation`, lines 83-127: the `NtCreateThreadEx`,
//!   `NtResumeThread` and `WaitForSingleObject` calls need real threads. The
//!   flag checks of lines 104-107 and 119-122 are ported as
//!   `test_nt_thread_dbg_hidden_*`.
//! - `test_dbg_hidden_thread_creation`, lines 129-162: the `NtCreateUserProcess`
//!   half. It needs process creation, and its `STATUS_INVALID_PARAMETER` answer
//!   for `HIDE_FROM_DEBUGGER` comes from the process path.
//! - `test_unique_teb`, lines 164-221: real threads and their TEBs.
//! - `test_errno`, lines 223-239: the TLS slot 16 and `_errno`.
//! - `test_NtCreateUserProcess`, lines 241-277: process creation.
//! - `terminate_subprocess` and `test_NtTerminateProcess`, lines 279-330:
//!   process termination and exit codes.
//! - `test_thread_bypass_process_freeze`, lines 332-364:
//!   `BYPASS_PROCESS_FREEZE` with `NtSuspendProcess`.
//! - `test_NtQueueApcThreadEx`, lines 366-425: the APC queue and reserve objects.
//! - `test_skip_thread_attach`, lines 427-510, and
//!   `test_arm64_skip_loader_init`, lines 512-571: DLL attach and the TEB
//!   flags.
//! - `START_TEST`, lines 573-615: the WOW64 and ARM64 detection, and the
//!   dispatch to the tests above.

use std::error::Error;

use mpf_ntdll::ntstatus::{
    NtStatus, STATUS_ACCESS_DENIED, STATUS_ACCESS_VIOLATION, STATUS_INFO_LENGTH_MISMATCH,
    STATUS_INVALID_INFO_CLASS, STATUS_INVALID_PARAMETER, STATUS_NOT_IMPLEMENTED, STATUS_SUCCESS,
    STATUS_UNSUCCESSFUL,
};
use mpf_ntdll::thread::{
    Thread, ThreadBasicInformation, ThreadCreateFlags, ThreadError, ThreadQueryBuffer,
    ThreadSetBuffer, ThreadState,
};

/// `ThreadBasicInformation` from `include/winternl.h`.
const CLASS_BASIC_INFORMATION: u32 = 0;
/// `ThreadAffinityMask` from `include/winternl.h`.
const CLASS_AFFINITY_MASK: u32 = 4;
/// `ThreadQuerySetWin32StartAddress` from `include/winternl.h`.
const CLASS_QUERY_SET_WIN32_START_ADDRESS: u32 = 9;
/// Native `PRTL_THREAD_START_ROUTINE` width for `ThreadQuerySetWin32StartAddress`.
const WIN32_START_ADDRESS_LEN: usize = std::mem::size_of::<usize>();
/// Native `ULONG_PTR` width for `ThreadAffinityMask`.
const AFFINITY_MASK_LEN: usize = std::mem::size_of::<usize>();
/// `ThreadPriorityBoost` from `include/winternl.h`.
const CLASS_PRIORITY_BOOST: u32 = 14;
/// `sizeof(ULONG)`/`sizeof(DWORD)` for `ThreadPriorityBoost`.
const PRIORITY_BOOST_LEN: usize = std::mem::size_of::<u32>();
/// Three `ULONG` fields in `THREAD_POWER_THROTTLING_STATE`.
const POWER_THROTTLING_STATE_LEN: usize = std::mem::size_of::<[u32; 3]>();
/// `ThreadHideFromDebugger` from `include/winternl.h`.
const CLASS_HIDE_FROM_DEBUGGER: u32 = 17;
/// `ThreadIsTerminated` from Wine 11.22's `include/winternl.h`.
const CLASS_IS_TERMINATED: u32 = 20;
/// Native Windows `ULONG` width for `ThreadIsTerminated`.
const IS_TERMINATED_LEN: usize = std::mem::size_of::<u32>();
/// Wine's thread routine in `tests/info.c` exits with this status deliberately.
const STATUS_PENDING: NtStatus = 0x0000_0103;
/// `ThreadIdealProcessor` from `include/winternl.h`.
const CLASS_IDEAL_PROCESSOR: u32 = 13;
/// `MAXIMUM_PROCESSORS` from `include/winnt.h` for the test target's bitness.
const MAXIMUM_PROCESSOR_NUMBER: u32 = if usize::BITS == 64 { 64 } else { 32 };
/// `ThreadIsIoPending` from `include/winternl.h`.
const CLASS_IS_IO_PENDING: u32 = 16;
/// `ThreadIdealProcessorEx` from `include/winternl.h`.
const CLASS_IDEAL_PROCESSOR_EX: u32 = 33;
/// `sizeof(PROCESSOR_NUMBER)` from `include/winnt.h`.
const PROCESSOR_NUMBER_LEN: usize = 4;
/// `ThreadEnableAlignmentFaultFixup` from `include/winternl.h`.
const CLASS_ENABLE_ALIGNMENT_FAULT_FIXUP: u32 = 7;

/// Queries `ThreadHideFromDebugger` through a one-byte buffer that starts at
/// `0xcc`, as the Wine test does, and returns the byte the query wrote.
fn query_hidden(thread: &Thread) -> u8 {
    let mut buf = [0xcc_u8];
    let written = thread
        .query_information(CLASS_HIDE_FROM_DEBUGGER, ThreadQueryBuffer::Data(&mut buf))
        .expect("a one-byte ThreadHideFromDebugger query should succeed");
    assert_eq!(
        written, 1,
        "ThreadHideFromDebugger should write one BOOLEAN"
    );
    buf[0]
}

/// Queries whether priority boosting is disabled through the public thread model.
fn query_priority_boost_disabled(thread: &Thread) -> u32 {
    let mut buf = [0xcc_u8; PRIORITY_BOOST_LEN];
    let written = thread
        .query_information(CLASS_PRIORITY_BOOST, ThreadQueryBuffer::Data(&mut buf))
        .expect("ThreadPriorityBoost should accept a four-byte output buffer");
    assert_eq!(
        written, PRIORITY_BOOST_LEN,
        "ThreadPriorityBoost should report one ULONG"
    );
    u32::from_le_bytes(buf)
}

/// Queries the stored Win32 start address through the public class-9 API.
fn query_win32_start_address(thread: &Thread) -> usize {
    let mut output = [0xcc_u8; WIN32_START_ADDRESS_LEN];
    let written = thread
        .query_information(
            CLASS_QUERY_SET_WIN32_START_ADDRESS,
            ThreadQueryBuffer::Data(&mut output),
        )
        .expect("ThreadQuerySetWin32StartAddress should accept a native-sized output");
    assert_eq!(
        written, WIN32_START_ADDRESS_LEN,
        "ThreadQuerySetWin32StartAddress should report the native pointer size"
    );
    usize::from_ne_bytes(output)
}

/// Queries the lifecycle flag through the public class-20 API.
fn query_is_terminated(thread: &Thread) -> u32 {
    let mut output = [0xcc_u8; IS_TERMINATED_LEN];
    let written = thread
        .query_information(CLASS_IS_TERMINATED, ThreadQueryBuffer::Data(&mut output))
        .expect("ThreadIsTerminated should accept exactly one ULONG");
    assert_eq!(
        written, IS_TERMINATED_LEN,
        "ThreadIsTerminated should report exactly four bytes on success"
    );
    u32::from_ne_bytes(output)
}

#[test]
fn test_nt_thread_is_terminated_distinguishes_lifecycle_with_pending_exit_status() {
    let running = Thread::new(ThreadCreateFlags::from_bits(0)).with_basic_information(
        ThreadBasicInformation {
            exit_status: STATUS_PENDING,
            ..ThreadBasicInformation::default()
        },
    );
    assert_eq!(
        query_is_terminated(&running),
        0,
        "Wine's waiting thread should not be terminated"
    );

    let terminated = running.with_state(ThreadState::Terminated);
    assert_eq!(
        query_is_terminated(&terminated),
        1,
        "Wine's thread should be terminated even when it exits with STATUS_PENDING"
    );
    assert_eq!(
        query_is_terminated(&terminated),
        1,
        "querying termination repeatedly should not consume or reset the state"
    );

    let mut exit_status = [0xcc_u8; IS_TERMINATED_LEN];
    assert_eq!(
        terminated.query_information(
            CLASS_BASIC_INFORMATION,
            ThreadQueryBuffer::Data(&mut exit_status),
        ),
        Ok(IS_TERMINATED_LEN),
        "the basic-information prefix should still return the exit status"
    );
    assert_eq!(
        exit_status,
        STATUS_PENDING.to_ne_bytes(),
        "supplying terminated state must not rewrite the supplied exit status"
    );
}

#[test]
fn ours_thread_is_terminated_starts_clear_independent_of_creation_flags() {
    for flags in [
        ThreadCreateFlags::from_bits(0),
        ThreadCreateFlags::CREATE_SUSPENDED,
        ThreadCreateFlags::HIDE_FROM_DEBUGGER,
        ThreadCreateFlags::CREATE_SUSPENDED | ThreadCreateFlags::HIDE_FROM_DEBUGGER,
        ThreadCreateFlags::from_bits(u32::MAX),
    ] {
        let thread = Thread::new(flags);
        assert_eq!(
            query_is_terminated(&thread),
            0,
            "a new thread should be running regardless of its creation flags or zero exit status"
        );
    }
}

#[test]
fn ours_thread_is_terminated_uses_explicit_state_not_basic_information_exit_status() {
    for state in [ThreadState::Running, ThreadState::Terminated] {
        for exit_status in [STATUS_PENDING, STATUS_SUCCESS, STATUS_UNSUCCESSFUL] {
            let information = ThreadBasicInformation {
                exit_status,
                ..ThreadBasicInformation::default()
            };
            let thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED)
                .with_state(state)
                .with_basic_information(information);
            assert_eq!(
                query_is_terminated(&thread),
                u32::from(state == ThreadState::Terminated),
                "{state:?} should determine termination independently of exit status {exit_status:#x}"
            );
            let mut basic_output = [0xcc_u8; IS_TERMINATED_LEN];
            assert_eq!(
                thread.query_information(
                    CLASS_BASIC_INFORMATION,
                    ThreadQueryBuffer::Data(&mut basic_output),
                ),
                Ok(IS_TERMINATED_LEN),
                "basic information should continue to support a partial output"
            );
            assert_eq!(
                basic_output,
                exit_status.to_ne_bytes(),
                "a lifecycle query must not alter the supplied basic-information snapshot"
            );
        }
    }
}

#[test]
fn ours_thread_is_terminated_requires_exact_length_without_partial_writes_or_mutation() {
    for state in [ThreadState::Running, ThreadState::Terminated] {
        let thread = Thread::new(ThreadCreateFlags::HIDE_FROM_DEBUGGER)
            .with_basic_information(ThreadBasicInformation {
                exit_status: STATUS_PENDING,
                affinity_mask: 0x55,
                ..ThreadBasicInformation::default()
            })
            .with_win32_start_address(0x1234)
            .with_state(state);
        let original = thread.clone();
        for length in 0..=IS_TERMINATED_LEN * 2 {
            let mut output = [0xcc_u8; IS_TERMINATED_LEN * 2 + 2];
            let result = thread.query_information(
                CLASS_IS_TERMINATED,
                ThreadQueryBuffer::Data(&mut output[1..1 + length]),
            );
            if length == IS_TERMINATED_LEN {
                assert_eq!(
                    result,
                    Ok(IS_TERMINATED_LEN),
                    "an exact-size class-20 query should report one ULONG"
                );
                assert_eq!(
                    &output[1..1 + IS_TERMINATED_LEN],
                    &u32::from(state == ThreadState::Terminated).to_ne_bytes(),
                    "class 20 should write native-endian zero or one for {state:?}"
                );
                assert_eq!(output[0], 0xcc, "the leading guard must remain untouched");
                assert!(
                    output[1 + IS_TERMINATED_LEN..]
                        .iter()
                        .all(|byte| *byte == 0xcc),
                    "class 20 must not write beyond its four-byte output"
                );
            } else {
                assert_eq!(
                    result,
                    Err(ThreadError::InfoLengthMismatch),
                    "a {length}-byte class-20 buffer must be rejected, not partially filled"
                );
                assert_eq!(
                    result
                        .expect_err("a non-exact class-20 length must fail")
                        .status(),
                    STATUS_INFO_LENGTH_MISMATCH,
                    "wrong class-20 lengths should map to STATUS_INFO_LENGTH_MISMATCH"
                );
                assert_eq!(
                    output,
                    [0xcc_u8; IS_TERMINATED_LEN * 2 + 2],
                    "a rejected class-20 query must leave all output and guard bytes untouched"
                );
            }
            assert_eq!(
                thread, original,
                "class-20 queries must not change any thread state"
            );
        }
    }
}

#[test]
fn ours_thread_is_terminated_checks_length_before_null_buffer() {
    for state in [ThreadState::Running, ThreadState::Terminated] {
        let thread = Thread::new(ThreadCreateFlags::from_bits(0)).with_state(state);
        let original = thread.clone();
        for length in [0_usize, 1, 2, 3, 5, 6, 7, 8, usize::MAX] {
            let result =
                thread.query_information(CLASS_IS_TERMINATED, ThreadQueryBuffer::Null { length });
            assert_eq!(
                result,
                Err(ThreadError::InfoLengthMismatch),
                "class 20 must reject a {length}-byte length before dereferencing NULL"
            );
            assert_eq!(
                result
                    .expect_err("wrong NULL-buffer lengths must fail")
                    .status(),
                STATUS_INFO_LENGTH_MISMATCH,
                "length mismatch must take precedence over an access violation"
            );
            assert_eq!(
                thread, original,
                "rejected NULL queries must not change lifecycle state"
            );
        }
    }
}

#[test]
fn ours_thread_is_terminated_exact_size_null_buffer_faults_without_mutation() {
    for state in [ThreadState::Running, ThreadState::Terminated] {
        let thread = Thread::new(ThreadCreateFlags::from_bits(0)).with_state(state);
        let original = thread.clone();
        let result = thread.query_information(
            CLASS_IS_TERMINATED,
            ThreadQueryBuffer::Null {
                length: IS_TERMINATED_LEN,
            },
        );
        assert_eq!(
            result,
            Err(ThreadError::NullBuffer),
            "Wine's class-20 ULONG write should fault on NULL after a successful server lookup"
        );
        assert_eq!(
            result
                .expect_err("an exact-size NULL class-20 output must fail")
                .status(),
            STATUS_ACCESS_VIOLATION,
            "a NULL class-20 output must map to STATUS_ACCESS_VIOLATION, not STATUS_ACCESS_DENIED"
        );
        assert_eq!(
            thread, original,
            "a NULL-output fault must not alter lifecycle state"
        );
    }
}

#[test]
fn ours_thread_last_thread_and_suspend_count_remain_unmodeled() {
    let thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED);
    for class in [12_u32, 35] {
        for length in [0_usize, 3, 4, 5, 8] {
            let mut output = [0xcc_u8; 8];
            assert_eq!(
                thread.query_information(class, ThreadQueryBuffer::Data(&mut output[..length])),
                Err(ThreadError::NotImplemented(class)),
                "class {class} must not invent process thread counts or suspension state"
            );
            assert_eq!(
                output, [0xcc_u8; 8],
                "unsupported classes must not write output"
            );
            assert_eq!(
                thread.query_information(class, ThreadQueryBuffer::Null { length }),
                Err(ThreadError::NotImplemented(class)),
                "unsupported class {class} should be selected before buffer validation"
            );
        }
    }
}

#[test]
fn test_nt_thread_dbg_hidden_default_clear() {
    let thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED);
    assert_eq!(
        query_hidden(&thread),
        0,
        "a thread created without HIDE_FROM_DEBUGGER should not be hidden"
    );
}

#[test]
fn test_nt_thread_dbg_hidden_creation_flag() {
    let flags = ThreadCreateFlags::CREATE_SUSPENDED | ThreadCreateFlags::HIDE_FROM_DEBUGGER;
    let thread = Thread::new(flags);
    assert_eq!(
        query_hidden(&thread),
        1,
        "a thread created with HIDE_FROM_DEBUGGER should be hidden"
    );
}

#[test]
fn ours_thread_priority_boost_starts_enabled() {
    let thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED);
    assert_eq!(
        query_priority_boost_disabled(&thread),
        0,
        "a new thread should start with priority boosting enabled"
    );
}

#[test]
fn ours_thread_priority_boost_set_and_query_normalize_dword_values() {
    let mut thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED);

    for (input, expected) in [
        ([0_u8, 0, 0, 0], 0_u32),
        ([2_u8, 0, 0, 0], 1_u32),
        ([0_u8, 0, 0, 0], 0_u32),
    ] {
        assert_eq!(
            thread.set_priority_boost_disabled(ThreadSetBuffer::Data(&input)),
            Ok(()),
            "a four-byte ThreadPriorityBoost DWORD should be accepted"
        );
        assert_eq!(
            query_priority_boost_disabled(&thread),
            expected,
            "ThreadPriorityBoost should normalize its DWORD to zero or one"
        );
    }
}

#[test]
fn ours_thread_priority_boost_query_accepts_null_output() {
    let thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED);
    assert_eq!(
        thread.query_information(
            CLASS_PRIORITY_BOOST,
            ThreadQueryBuffer::Null {
                length: PRIORITY_BOOST_LEN,
            },
        ),
        Ok(PRIORITY_BOOST_LEN),
        "Wine should report the ULONG length even when ThreadPriorityBoost has no output buffer"
    );
}

#[test]
fn ours_thread_priority_boost_query_rejects_wrong_lengths_without_writing() {
    let thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED);

    for length in [0_usize, 3, 5, 8] {
        let mut buffer = vec![0xcc_u8; length];
        let result =
            thread.query_information(CLASS_PRIORITY_BOOST, ThreadQueryBuffer::Data(&mut buffer));
        assert_eq!(
            result,
            Err(ThreadError::InfoLengthMismatch),
            "a {length}-byte ThreadPriorityBoost output buffer should be rejected"
        );
        assert!(
            buffer.iter().all(|&byte| byte == 0xcc),
            "a rejected {length}-byte ThreadPriorityBoost output buffer should remain untouched"
        );
    }
}

#[test]
fn ours_thread_priority_boost_set_rejects_wrong_lengths_without_mutation() {
    let mut thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED);
    let initially_disabled = [1_u8, 0, 0, 0];
    thread
        .set_priority_boost_disabled(ThreadSetBuffer::Data(&initially_disabled))
        .expect("a four-byte setup value should be accepted");

    for length in [0_usize, 3, 5, 8] {
        let input = vec![0_u8; length];
        assert_eq!(
            thread.set_priority_boost_disabled(ThreadSetBuffer::Data(&input)),
            Err(ThreadError::InvalidParameter),
            "a {length}-byte ThreadPriorityBoost input should be invalid"
        );
    }
    assert_eq!(
        query_priority_boost_disabled(&thread),
        1,
        "rejected ThreadPriorityBoost inputs should not change the disabled state"
    );
}

#[test]
fn ours_thread_priority_boost_set_null_buffer_is_access_violation() {
    let mut thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED);
    let result = thread.set_priority_boost_disabled(ThreadSetBuffer::Null {
        length: PRIORITY_BOOST_LEN,
    });

    assert_eq!(
        result,
        Err(ThreadError::NullBuffer),
        "Wine's exact-size ThreadPriorityBoost input dereference should fault on NULL"
    );
    assert_eq!(
        result
            .expect_err("a NULL ThreadPriorityBoost input should fail")
            .status(),
        STATUS_ACCESS_VIOLATION,
        "a NULL ThreadPriorityBoost input should be reported as an access violation"
    );
}

#[test]
fn ours_thread_priority_boost_set_checks_length_before_null_buffer() {
    let mut thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED);
    assert_eq!(
        thread.set_priority_boost_disabled(ThreadSetBuffer::Null {
            length: PRIORITY_BOOST_LEN - 1,
        }),
        Err(ThreadError::InvalidParameter),
        "Wine should reject the wrong ThreadPriorityBoost length before dereferencing NULL"
    );
}

#[test]
fn ours_thread_is_io_pending_reports_false() {
    let thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED);
    let mut buffer = [0xcc_u8; std::mem::size_of::<i32>()];

    let written = thread
        .query_information(CLASS_IS_IO_PENDING, ThreadQueryBuffer::Data(&mut buffer))
        .expect("ThreadIsIoPending should return successfully for a four-byte buffer");

    assert_eq!(
        written,
        std::mem::size_of::<i32>(),
        "ThreadIsIoPending should write one four-byte BOOL"
    );
    assert_eq!(
        buffer,
        [0_u8; std::mem::size_of::<i32>()],
        "Wine's ThreadIsIoPending stub should write FALSE"
    );
}

#[test]
fn ours_thread_create_flags_match_winternl() {
    assert_eq!(
        ThreadCreateFlags::from_bits(0x0000_0001),
        ThreadCreateFlags::CREATE_SUSPENDED,
        "CREATE_SUSPENDED should be bit 0x1"
    );
    assert_eq!(
        ThreadCreateFlags::from_bits(0x0000_0002),
        ThreadCreateFlags::SKIP_THREAD_ATTACH,
        "SKIP_THREAD_ATTACH should be bit 0x2"
    );
    assert_eq!(
        ThreadCreateFlags::from_bits(0x0000_0004),
        ThreadCreateFlags::HIDE_FROM_DEBUGGER,
        "HIDE_FROM_DEBUGGER should be bit 0x4"
    );
    assert_eq!(
        ThreadCreateFlags::from_bits(0x0000_0020),
        ThreadCreateFlags::SKIP_LOADER_INIT,
        "SKIP_LOADER_INIT should be bit 0x20"
    );
    assert_eq!(
        ThreadCreateFlags::from_bits(0x0000_0040),
        ThreadCreateFlags::BYPASS_PROCESS_FREEZE,
        "BYPASS_PROCESS_FREEZE should be bit 0x40"
    );
}

#[test]
fn ours_thread_create_flags_bitor_and_contains() {
    let flags = ThreadCreateFlags::CREATE_SUSPENDED | ThreadCreateFlags::HIDE_FROM_DEBUGGER;
    assert_eq!(
        flags,
        ThreadCreateFlags::from_bits(0x5),
        "the union of CREATE_SUSPENDED and HIDE_FROM_DEBUGGER should be 0x5"
    );
    assert!(
        flags.contains(ThreadCreateFlags::HIDE_FROM_DEBUGGER),
        "the union should contain HIDE_FROM_DEBUGGER"
    );
    assert!(
        !flags.contains(ThreadCreateFlags::SKIP_THREAD_ATTACH),
        "the union should not contain SKIP_THREAD_ATTACH"
    );
}

#[test]
fn ours_thread_create_unknown_bits_do_not_hide() {
    let unknown = Thread::new(ThreadCreateFlags::from_bits(0x8000_0030));
    assert_eq!(
        query_hidden(&unknown),
        0,
        "bits this module does not name should not hide the thread"
    );

    let all_but_hide = Thread::new(ThreadCreateFlags::from_bits(0xFFFF_FFFB));
    assert_eq!(
        query_hidden(&all_but_hide),
        0,
        "every bit except HIDE_FROM_DEBUGGER should leave the thread visible"
    );

    let all_bits = Thread::new(ThreadCreateFlags::from_bits(0xFFFF_FFFF));
    assert_eq!(
        query_hidden(&all_bits),
        1,
        "every bit set, including HIDE_FROM_DEBUGGER, should hide the thread"
    );
}

#[test]
fn ours_thread_query_rejects_wrong_length_and_keeps_buffer() {
    let thread = Thread::new(ThreadCreateFlags::HIDE_FROM_DEBUGGER);
    for len in [0_usize, 2, 8] {
        let mut buf = vec![0xcc_u8; len];
        let result =
            thread.query_information(CLASS_HIDE_FROM_DEBUGGER, ThreadQueryBuffer::Data(&mut buf));
        assert_eq!(
            result,
            Err(ThreadError::InfoLengthMismatch),
            "a {len}-byte buffer should be rejected for ThreadHideFromDebugger"
        );
        assert!(
            buf.iter().all(|&byte| byte == 0xcc),
            "a rejected {len}-byte buffer should not be written"
        );
    }
}

#[test]
fn ours_thread_io_pending_rejects_wrong_lengths_without_writing() {
    let thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED);

    for length in [0_usize, 1, 3, 8] {
        let mut buffer = vec![0xcc_u8; length];
        let result =
            thread.query_information(CLASS_IS_IO_PENDING, ThreadQueryBuffer::Data(&mut buffer));
        assert_eq!(
            result,
            Err(ThreadError::InfoLengthMismatch),
            "a {length}-byte ThreadIsIoPending buffer should be rejected"
        );
        assert!(
            buffer.iter().all(|&byte| byte == 0xcc),
            "a rejected {length}-byte ThreadIsIoPending buffer should remain untouched"
        );
    }
}

#[test]
fn ours_thread_io_pending_null_buffer_is_access_denied() {
    let thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED);
    let result = thread.query_information(
        CLASS_IS_IO_PENDING,
        ThreadQueryBuffer::Null {
            length: std::mem::size_of::<i32>(),
        },
    );

    assert_eq!(
        result,
        Err(ThreadError::NullBufferAccessDenied),
        "a correctly sized NULL ThreadIsIoPending buffer should be denied"
    );
    assert_eq!(
        result
            .expect_err("a NULL ThreadIsIoPending buffer should fail")
            .status(),
        STATUS_ACCESS_DENIED,
        "Wine should report STATUS_ACCESS_DENIED for a NULL ThreadIsIoPending buffer"
    );
}

#[test]
fn ours_thread_ideal_processor_ex_returns_zeroed_processor_number() {
    let thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED);
    let mut buffer = [0xcc_u8; PROCESSOR_NUMBER_LEN];

    let written = thread
        .query_information(
            CLASS_IDEAL_PROCESSOR_EX,
            ThreadQueryBuffer::Data(&mut buffer),
        )
        .expect("ThreadIdealProcessorEx should succeed with a four-byte buffer");

    assert_eq!(
        written, PROCESSOR_NUMBER_LEN,
        "ThreadIdealProcessorEx should write one PROCESSOR_NUMBER"
    );
    assert_eq!(
        buffer, [0_u8; PROCESSOR_NUMBER_LEN],
        "Wine's ThreadIdealProcessorEx stub should zero the PROCESSOR_NUMBER"
    );
}

#[test]
fn ours_thread_ideal_processor_ex_rejects_wrong_lengths_without_writing() {
    let thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED);

    for length in [0_usize, 3, 5, 8] {
        let mut buffer = vec![0xcc_u8; length];
        let result = thread.query_information(
            CLASS_IDEAL_PROCESSOR_EX,
            ThreadQueryBuffer::Data(&mut buffer),
        );
        assert_eq!(
            result,
            Err(ThreadError::InfoLengthMismatch),
            "a {length}-byte ThreadIdealProcessorEx buffer should be rejected"
        );
        assert!(
            buffer.iter().all(|&byte| byte == 0xcc),
            "a rejected {length}-byte ThreadIdealProcessorEx buffer should remain untouched"
        );
    }
}

#[test]
fn ours_thread_ideal_processor_ex_null_buffer_is_access_violation() {
    let thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED);
    let result = thread.query_information(
        CLASS_IDEAL_PROCESSOR_EX,
        ThreadQueryBuffer::Null {
            length: PROCESSOR_NUMBER_LEN,
        },
    );

    assert_eq!(
        result,
        Err(ThreadError::NullBuffer),
        "Wine's zero-fill through a NULL PROCESSOR_NUMBER pointer should fault"
    );
    assert_eq!(
        result
            .expect_err("a NULL ThreadIdealProcessorEx buffer should fail")
            .status(),
        STATUS_ACCESS_VIOLATION,
        "the NULL PROCESSOR_NUMBER write should be reported as an access violation"
    );
}

#[test]
fn ours_thread_query_null_buffer_checks_length_before_pointer() {
    let thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED);

    for (class, length) in [
        (CLASS_HIDE_FROM_DEBUGGER, 0_usize),
        (CLASS_PRIORITY_BOOST, PRIORITY_BOOST_LEN - 1),
        (CLASS_IS_IO_PENDING, std::mem::size_of::<i32>() - 1),
        (CLASS_IDEAL_PROCESSOR_EX, PROCESSOR_NUMBER_LEN + 1),
    ] {
        assert_eq!(
            thread.query_information(class, ThreadQueryBuffer::Null { length }),
            Err(ThreadError::InfoLengthMismatch),
            "class {class} should reject its wrong length before checking its NULL buffer"
        );
    }
}

#[test]
fn ours_thread_query_null_buffer_is_access_violation() {
    let thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED);
    let result = thread.query_information(
        CLASS_HIDE_FROM_DEBUGGER,
        ThreadQueryBuffer::Null { length: 1 },
    );
    assert_eq!(
        result,
        Err(ThreadError::NullBuffer),
        "a NULL buffer should be reported as NullBuffer"
    );
    let status = result.expect_err("a NULL buffer should fail").status();
    assert_eq!(
        status, STATUS_ACCESS_VIOLATION,
        "a NULL buffer should map to STATUS_ACCESS_VIOLATION"
    );
}

#[test]
fn ours_thread_error_status_matches_ntstatus() {
    assert_eq!(
        ThreadError::InfoLengthMismatch.status(),
        STATUS_INFO_LENGTH_MISMATCH,
        "InfoLengthMismatch should map to STATUS_INFO_LENGTH_MISMATCH"
    );
    assert_eq!(
        ThreadError::InvalidParameter.status(),
        STATUS_INVALID_PARAMETER,
        "InvalidParameter should map to STATUS_INVALID_PARAMETER"
    );
    assert_eq!(
        ThreadError::NullBufferAccessDenied.status(),
        STATUS_ACCESS_DENIED,
        "NullBufferAccessDenied should map to STATUS_ACCESS_DENIED"
    );
    assert_eq!(
        ThreadError::NullBuffer.status(),
        STATUS_ACCESS_VIOLATION,
        "NullBuffer should map to STATUS_ACCESS_VIOLATION"
    );
    assert_eq!(
        ThreadError::InvalidInfoClass(CLASS_IDEAL_PROCESSOR).status(),
        STATUS_INVALID_INFO_CLASS,
        "InvalidInfoClass should map to STATUS_INVALID_INFO_CLASS"
    );
    assert_eq!(
        ThreadError::NotImplemented(0).status(),
        STATUS_NOT_IMPLEMENTED,
        "NotImplemented should map to STATUS_NOT_IMPLEMENTED"
    );
}

#[test]
fn ours_thread_power_throttling_set_stub_accepts_the_full_structure() {
    let input = [0xcc_u8; POWER_THROTTLING_STATE_LEN];
    assert_eq!(
        Thread::set_power_throttling_state(ThreadSetBuffer::Data(&input)),
        Ok(()),
        "Wine should accept any non-NULL full-size power-throttling structure"
    );
}

#[test]
fn ours_thread_power_throttling_set_stub_checks_length_before_null() {
    for length in [
        0_usize,
        POWER_THROTTLING_STATE_LEN - 1,
        POWER_THROTTLING_STATE_LEN + 1,
    ] {
        assert_eq!(
            Thread::set_power_throttling_state(ThreadSetBuffer::Null { length }),
            Err(ThreadError::InfoLengthMismatch),
            "a {length}-byte NULL power-throttling input should fail its length check"
        );

        let input = vec![0xcc_u8; length];
        assert_eq!(
            Thread::set_power_throttling_state(ThreadSetBuffer::Data(&input)),
            Err(ThreadError::InfoLengthMismatch),
            "a {length}-byte power-throttling input should mismatch"
        );
    }
}

#[test]
fn ours_thread_power_throttling_set_stub_null_input_is_access_violation() {
    let result = Thread::set_power_throttling_state(ThreadSetBuffer::Null {
        length: POWER_THROTTLING_STATE_LEN,
    });
    assert_eq!(
        result,
        Err(ThreadError::NullBuffer),
        "Wine should reject a NULL power-throttling structure pointer"
    );
    assert_eq!(
        result
            .expect_err("a NULL power-throttling input should fail")
            .status(),
        STATUS_ACCESS_VIOLATION,
        "a NULL power-throttling input should map to STATUS_ACCESS_VIOLATION"
    );
}

#[test]
fn ours_thread_alignment_fault_fixup_set_stub_accepts_any_single_byte() {
    for value in [0_u8, 0xff] {
        let input = [value];
        assert_eq!(
            Thread::set_enable_alignment_fault_fixup(ThreadSetBuffer::Data(&input)),
            Ok(()),
            "a non-null one-byte alignment-fault-fixup input should succeed"
        );
    }
}

#[test]
fn ours_thread_alignment_fault_fixup_set_stub_checks_length_before_null() {
    for length in [0_usize, 2] {
        assert_eq!(
            Thread::set_enable_alignment_fault_fixup(ThreadSetBuffer::Null { length }),
            Err(ThreadError::InfoLengthMismatch),
            "a {length}-byte NULL alignment-fault-fixup input should fail its length check"
        );

        let input = vec![0_u8; length];
        assert_eq!(
            Thread::set_enable_alignment_fault_fixup(ThreadSetBuffer::Data(&input)),
            Err(ThreadError::InfoLengthMismatch),
            "a {length}-byte alignment-fault-fixup input should mismatch"
        );
    }
}

#[test]
fn ours_thread_alignment_fault_fixup_set_stub_null_input_faults() {
    let result = Thread::set_enable_alignment_fault_fixup(ThreadSetBuffer::Null { length: 1 });
    assert_eq!(
        result,
        Err(ThreadError::NullBuffer),
        "Wine's one-byte alignment-fault-fixup NULL check should fault"
    );
    assert_eq!(
        result
            .expect_err("a NULL alignment-fault-fixup input should fail")
            .status(),
        STATUS_ACCESS_VIOLATION,
        "the NULL alignment-fault-fixup input should map to STATUS_ACCESS_VIOLATION"
    );
}

#[test]
fn ours_thread_ideal_processor_set_stub_accepts_boundary_values() {
    for processor_number in [0_u32, MAXIMUM_PROCESSOR_NUMBER] {
        let input = processor_number.to_le_bytes();
        assert_eq!(
            Thread::set_ideal_processor(ThreadSetBuffer::Data(&input)),
            Ok(()),
            "processor number {processor_number} should be accepted by Wine's stub"
        );
    }
}

#[test]
fn ours_thread_ideal_processor_set_stub_rejects_numbers_above_maximum() {
    let processor_number = (MAXIMUM_PROCESSOR_NUMBER + 1).to_le_bytes();
    assert_eq!(
        Thread::set_ideal_processor(ThreadSetBuffer::Data(&processor_number)),
        Err(ThreadError::InvalidParameter),
        "a processor number above MAXIMUM_PROCESSORS should be invalid"
    );
}

#[test]
fn ours_thread_ideal_processor_set_stub_checks_length_before_null_pointer() {
    for length in [0_usize, 3, 5] {
        assert_eq!(
            Thread::set_ideal_processor(ThreadSetBuffer::Null { length }),
            Err(ThreadError::InfoLengthMismatch),
            "a {length}-byte NULL ThreadIdealProcessor input should fail the length check"
        );
    }

    let input = [0_u8; 3];
    assert_eq!(
        Thread::set_ideal_processor(ThreadSetBuffer::Data(&input)),
        Err(ThreadError::InfoLengthMismatch),
        "a three-byte ThreadIdealProcessor input should report length mismatch"
    );
}

#[test]
fn ours_thread_ideal_processor_set_stub_null_input_faults() {
    let result = Thread::set_ideal_processor(ThreadSetBuffer::Null {
        length: std::mem::size_of::<u32>(),
    });
    assert_eq!(
        result,
        Err(ThreadError::NullBuffer),
        "Wine's four-byte ThreadIdealProcessor input dereference should fault on NULL"
    );
    assert_eq!(
        result
            .expect_err("a NULL ThreadIdealProcessor input should fail")
            .status(),
        STATUS_ACCESS_VIOLATION,
        "the NULL ThreadIdealProcessor input should map to STATUS_ACCESS_VIOLATION"
    );
}

#[test]
fn ours_thread_query_invalid_class_checked_before_buffer() {
    let thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED);

    let mut buf = [0xcc_u8];
    assert_eq!(
        thread.query_information(CLASS_IDEAL_PROCESSOR, ThreadQueryBuffer::Data(&mut buf),),
        Err(ThreadError::InvalidInfoClass(CLASS_IDEAL_PROCESSOR)),
        "ThreadIdealProcessor should not be queryable"
    );
    assert_eq!(buf, [0xcc], "a rejected query should not write the buffer");

    assert_eq!(
        thread.query_information(
            CLASS_ENABLE_ALIGNMENT_FAULT_FIXUP,
            ThreadQueryBuffer::Null { length: 0 },
        ),
        Err(ThreadError::InvalidInfoClass(
            CLASS_ENABLE_ALIGNMENT_FAULT_FIXUP
        )),
        "ThreadEnableAlignmentFaultFixup should be rejected even with a NULL buffer"
    );
}

#[test]
fn test_nt_thread_basic_information_query_copies_the_native_layout() {
    let basic_information = ThreadBasicInformation {
        exit_status: STATUS_UNSUCCESSFUL,
        teb_base_address: 0x1234,
        client_process_id: 0x5678,
        client_thread_id: 0x9abc,
        affinity_mask: 0x55,
        priority: 8,
        base_priority: 6,
    };
    let thread =
        Thread::new(ThreadCreateFlags::CREATE_SUSPENDED).with_basic_information(basic_information);
    let mut output = [0xcc_u8; 64];
    let written = thread
        .query_information(
            CLASS_BASIC_INFORMATION,
            ThreadQueryBuffer::Data(&mut output),
        )
        .expect("ThreadBasicInformation should succeed for a modeled thread");
    let information_size = std::mem::size_of::<ThreadBasicInformation>();
    assert_eq!(
        written, information_size,
        "the query should report min(buffer length, native structure size)"
    );

    let exit_status_bytes = basic_information.exit_status.to_ne_bytes();
    let exit_status_offset = std::mem::offset_of!(ThreadBasicInformation, exit_status);
    assert_eq!(
        &output[exit_status_offset..exit_status_offset + exit_status_bytes.len()],
        &exit_status_bytes,
        "ExitStatus should match the configured thread status"
    );
    let teb_bytes = basic_information.teb_base_address.to_ne_bytes();
    let teb_offset = std::mem::offset_of!(ThreadBasicInformation, teb_base_address);
    let exit_status_end = exit_status_offset + exit_status_bytes.len();
    assert!(
        output[exit_status_end..teb_offset]
            .iter()
            .all(|byte| *byte == 0),
        "C ABI padding should be zeroed instead of exposing uninitialized bytes"
    );
    assert_eq!(
        &output[teb_offset..teb_offset + teb_bytes.len()],
        &teb_bytes,
        "TebBaseAddress should match the configured TEB address"
    );
    let process_id_bytes = basic_information.client_process_id.to_ne_bytes();
    let process_id_offset = std::mem::offset_of!(ThreadBasicInformation, client_process_id);
    assert_eq!(
        &output[process_id_offset..process_id_offset + process_id_bytes.len()],
        &process_id_bytes,
        "ClientId.UniqueProcess should match the configured process id"
    );
    let thread_id_bytes = basic_information.client_thread_id.to_ne_bytes();
    let thread_id_offset = std::mem::offset_of!(ThreadBasicInformation, client_thread_id);
    assert_eq!(
        &output[thread_id_offset..thread_id_offset + thread_id_bytes.len()],
        &thread_id_bytes,
        "ClientId.UniqueThread should match the configured thread id"
    );
    let affinity_bytes = basic_information.affinity_mask.to_ne_bytes();
    let affinity_offset = std::mem::offset_of!(ThreadBasicInformation, affinity_mask);
    assert_eq!(
        &output[affinity_offset..affinity_offset + affinity_bytes.len()],
        &affinity_bytes,
        "AffinityMask should match the supplied system-masked affinity"
    );
    let priority_bytes = basic_information.priority.to_ne_bytes();
    let priority_offset = std::mem::offset_of!(ThreadBasicInformation, priority);
    assert_eq!(
        &output[priority_offset..priority_offset + priority_bytes.len()],
        &priority_bytes,
        "Priority should match the configured thread priority"
    );
    let base_priority_bytes = basic_information.base_priority.to_ne_bytes();
    let base_priority_offset = std::mem::offset_of!(ThreadBasicInformation, base_priority);
    assert_eq!(
        &output[base_priority_offset..base_priority_offset + base_priority_bytes.len()],
        &base_priority_bytes,
        "BasePriority should match the configured thread base priority"
    );
    assert!(
        output[information_size..].iter().all(|byte| *byte == 0xcc),
        "bytes after the native structure should remain untouched"
    );

    let null_length = thread
        .query_information(
            CLASS_BASIC_INFORMATION,
            ThreadQueryBuffer::Null {
                length: information_size + 4,
            },
        )
        .expect("a NULL basic-information buffer should still report its copied length");
    assert_eq!(
        null_length, information_size,
        "a NULL buffer should report the lesser of its length and structure size"
    );

    let mut partial_output = [0xcc_u8; 5];
    let partial_length = thread
        .query_information(
            CLASS_BASIC_INFORMATION,
            ThreadQueryBuffer::Data(&mut partial_output),
        )
        .expect("a short basic-information buffer should receive a partial copy");
    assert_eq!(
        partial_length,
        partial_output.len(),
        "a short buffer should report the number of bytes copied"
    );
    assert_eq!(
        partial_output,
        output[..partial_output.len()],
        "a short buffer should receive the prefix of the native structure"
    );
}

#[test]
fn ours_thread_affinity_mask_query_matches_wine_pointer_width_and_partial_writes() {
    let affinity_mask = usize::MAX - 0x1234;
    let basic_information = ThreadBasicInformation {
        affinity_mask,
        ..ThreadBasicInformation::default()
    };
    let thread =
        Thread::new(ThreadCreateFlags::CREATE_SUSPENDED).with_basic_information(basic_information);
    let expected_bytes = affinity_mask.to_ne_bytes();

    let mut full_output = [0xcc_u8; AFFINITY_MASK_LEN + 2];
    let full_written = thread
        .query_information(
            CLASS_AFFINITY_MASK,
            ThreadQueryBuffer::Data(&mut full_output),
        )
        .expect("ThreadAffinityMask should accept an output larger than ULONG_PTR");
    assert_eq!(
        full_written, AFFINITY_MASK_LEN,
        "the query should report the native pointer-width byte count"
    );
    assert_eq!(
        &full_output[..AFFINITY_MASK_LEN],
        &expected_bytes,
        "the query should copy the native-endian system-masked affinity"
    );
    assert!(
        full_output[AFFINITY_MASK_LEN..]
            .iter()
            .all(|byte| *byte == 0xcc),
        "bytes beyond the native pointer width should remain untouched"
    );

    let mut partial_output = [0xcc_u8; AFFINITY_MASK_LEN - 1];
    let partial_written = thread
        .query_information(
            CLASS_AFFINITY_MASK,
            ThreadQueryBuffer::Data(&mut partial_output),
        )
        .expect("ThreadAffinityMask should accept a short output");
    assert_eq!(
        partial_written,
        AFFINITY_MASK_LEN - 1,
        "a short output should report the number of bytes copied"
    );
    assert_eq!(
        &partial_output,
        &expected_bytes[..partial_output.len()],
        "a short output should receive the native-endian affinity prefix"
    );

    for length in [0_usize, AFFINITY_MASK_LEN - 1, AFFINITY_MASK_LEN + 1] {
        let reported_length = thread
            .query_information(CLASS_AFFINITY_MASK, ThreadQueryBuffer::Null { length })
            .expect("ThreadAffinityMask should accept a NULL output at any length");
        assert_eq!(
            reported_length,
            length.min(AFFINITY_MASK_LEN),
            "a NULL output should report min(length, sizeof(ULONG_PTR))"
        );
    }
}

#[test]
fn test_nt_thread_win32_start_address_query_matches_native_pointer_width_and_partial_writes() {
    let start_address_value = usize::MAX - 0x1234;
    let expected_start_address_bytes = start_address_value.to_ne_bytes();
    let modeled_thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED)
        .with_win32_start_address(start_address_value);

    let mut full_output = vec![0xcc_u8; expected_start_address_bytes.len() + 2];
    let full_written = modeled_thread
        .query_information(
            CLASS_QUERY_SET_WIN32_START_ADDRESS,
            ThreadQueryBuffer::Data(&mut full_output),
        )
        .expect("ThreadQuerySetWin32StartAddress should accept a larger output buffer");
    assert_eq!(
        full_written,
        expected_start_address_bytes.len(),
        "the query should report the native pointer width"
    );
    assert_eq!(
        &full_output[..expected_start_address_bytes.len()],
        expected_start_address_bytes.as_slice(),
        "the query should copy the start address in native byte order"
    );
    assert!(
        full_output[expected_start_address_bytes.len()..]
            .iter()
            .all(|byte| *byte == 0xcc),
        "bytes beyond the native pointer width should remain untouched"
    );

    let partial_length = expected_start_address_bytes.len() - 1;
    let mut partial_output = vec![0xcc_u8; partial_length];
    let partial_written = modeled_thread
        .query_information(
            CLASS_QUERY_SET_WIN32_START_ADDRESS,
            ThreadQueryBuffer::Data(&mut partial_output),
        )
        .expect("ThreadQuerySetWin32StartAddress should accept a short output buffer");
    assert_eq!(
        partial_written, partial_length,
        "a short buffer should report the number of bytes copied"
    );
    assert_eq!(
        partial_output.as_slice(),
        &expected_start_address_bytes[..partial_length],
        "a short buffer should receive the native pointer prefix"
    );

    let null_reported_length = modeled_thread
        .query_information(
            CLASS_QUERY_SET_WIN32_START_ADDRESS,
            ThreadQueryBuffer::Null {
                length: expected_start_address_bytes.len() + 1,
            },
        )
        .expect("a NULL buffer should still report the copied length");
    assert_eq!(
        null_reported_length,
        expected_start_address_bytes.len(),
        "a NULL buffer should report min(length, sizeof(pointer))"
    );
}

// Wine 11.22 tests/info.c:3726-3740 checks the successful setter/query roundtrip.
#[test]
fn test_nt_thread_win32_start_address_set_and_query_roundtrip() {
    let mut thread =
        Thread::new(ThreadCreateFlags::CREATE_SUSPENDED).with_win32_start_address(0x1234);
    let replacement_address = 0xdead_beef_usize;

    thread
        .set_win32_start_address(ThreadSetBuffer::Data(&replacement_address.to_ne_bytes()))
        .expect("Wine should accept a native-sized Win32 start-address input");

    assert_eq!(
        query_win32_start_address(&thread),
        replacement_address,
        "the class-9 query should return the start address persisted by the setter"
    );
}

#[test]
fn ours_thread_win32_start_address_set_accepts_native_pointer_bits_and_zero() {
    let mut thread =
        Thread::new(ThreadCreateFlags::CREATE_SUSPENDED).with_win32_start_address(0x1234);

    for address in [usize::MAX - 0x1234, usize::MAX, 0, 1] {
        thread
            .set_win32_start_address(ThreadSetBuffer::Data(&address.to_ne_bytes()))
            .expect("every native pointer bit pattern, including zero, should be accepted");
        assert_eq!(
            query_win32_start_address(&thread),
            address,
            "the setter should replace the full native-sized address without validating its value"
        );
    }
}

#[test]
fn ours_thread_win32_start_address_set_rejects_wrong_lengths_without_mutation() {
    let original_address = usize::MAX - 0x1234;
    let mut thread = Thread::new(ThreadCreateFlags::HIDE_FROM_DEBUGGER)
        .with_win32_start_address(original_address);
    let input = [0_u8; WIN32_START_ADDRESS_LEN * 2];

    for length in 0..=input.len() {
        if length == WIN32_START_ADDRESS_LEN {
            continue;
        }
        let error = thread
            .set_win32_start_address(ThreadSetBuffer::Data(&input[..length]))
            .expect_err("a non-native-sized Win32 start-address input should fail");
        assert_eq!(
            error,
            ThreadError::InvalidParameter,
            "a {length}-byte input should be InvalidParameter, not InfoLengthMismatch"
        );
        assert_eq!(
            error.status(),
            STATUS_INVALID_PARAMETER,
            "Wine should return STATUS_INVALID_PARAMETER for a {length}-byte input"
        );
        assert_eq!(
            query_win32_start_address(&thread),
            original_address,
            "rejecting a {length}-byte input should preserve the previous start address"
        );
    }
}

#[test]
fn ours_thread_win32_start_address_set_checks_length_before_null_buffer() {
    let original_address = usize::MAX - 0x1234;
    let mut thread =
        Thread::new(ThreadCreateFlags::CREATE_SUSPENDED).with_win32_start_address(original_address);

    for length in (0..=WIN32_START_ADDRESS_LEN * 2).chain([usize::MAX]) {
        if length == WIN32_START_ADDRESS_LEN {
            continue;
        }
        let error = thread
            .set_win32_start_address(ThreadSetBuffer::Null { length })
            .expect_err("Wine should reject the wrong length before dereferencing NULL");
        assert_eq!(
            error,
            ThreadError::InvalidParameter,
            "a {length}-byte NULL input should fail the length check before the pointer fault"
        );
        assert_eq!(
            error.status(),
            STATUS_INVALID_PARAMETER,
            "a {length}-byte NULL input should return STATUS_INVALID_PARAMETER"
        );
        assert_eq!(
            query_win32_start_address(&thread),
            original_address,
            "a rejected NULL input should preserve the previous start address"
        );
    }
}

#[test]
fn ours_thread_win32_start_address_set_exact_size_null_buffer_faults_without_mutation() {
    let original_address = usize::MAX - 0x1234;
    let mut thread =
        Thread::new(ThreadCreateFlags::CREATE_SUSPENDED).with_win32_start_address(original_address);
    let error = thread
        .set_win32_start_address(ThreadSetBuffer::Null {
            length: WIN32_START_ADDRESS_LEN,
        })
        .expect_err("an exact-size NULL input should fault at Wine's *entry dereference");

    assert_eq!(
        error,
        ThreadError::NullBuffer,
        "a NULL input buffer is not a request to store a zero start address"
    );
    assert_eq!(
        error.status(),
        STATUS_ACCESS_VIOLATION,
        "Wine's NULL input dereference should be modeled as an access violation"
    );
    assert_eq!(
        query_win32_start_address(&thread),
        original_address,
        "a NULL input fault should leave the previous start address unchanged"
    );
}

#[test]
fn ours_thread_win32_start_address_set_is_visible_to_partial_and_null_queries() {
    let mut thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED);
    let address = usize::MAX - 0x1234;
    let expected_bytes = address.to_ne_bytes();
    thread
        .set_win32_start_address(ThreadSetBuffer::Data(&expected_bytes))
        .expect("a native-sized input should set the Win32 start address");

    for length in 0..=WIN32_START_ADDRESS_LEN + 2 {
        let mut output = [0xcc_u8; WIN32_START_ADDRESS_LEN + 2];
        let expected_written = length.min(WIN32_START_ADDRESS_LEN);
        let written = thread
            .query_information(
                CLASS_QUERY_SET_WIN32_START_ADDRESS,
                ThreadQueryBuffer::Data(&mut output[..length]),
            )
            .expect("the updated start address should support any query output length");
        assert_eq!(
            written, expected_written,
            "a {length}-byte query should report min(length, sizeof(pointer)) after setting"
        );
        assert_eq!(
            &output[..written],
            &expected_bytes[..written],
            "a {length}-byte query should return the updated address in native byte order"
        );
        assert!(
            output[written..].iter().all(|byte| *byte == 0xcc),
            "a {length}-byte query should leave bytes beyond the copied pointer prefix untouched"
        );
        assert_eq!(
            thread.query_information(
                CLASS_QUERY_SET_WIN32_START_ADDRESS,
                ThreadQueryBuffer::Null { length },
            ),
            Ok(expected_written),
            "a {length}-byte NULL query should still report the pointer prefix length after setting"
        );
    }
}

#[test]
fn ours_thread_basic_information_defaults_to_zero() {
    let thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED);
    let mut output = [0xcc_u8; 64];
    let written = thread
        .query_information(
            CLASS_BASIC_INFORMATION,
            ThreadQueryBuffer::Data(&mut output),
        )
        .expect("a new thread should support ThreadBasicInformation queries");
    assert_eq!(
        written,
        std::mem::size_of::<ThreadBasicInformation>(),
        "the zero-valued basic information should have the native structure size"
    );
    assert!(
        output[..written].iter().all(|byte| *byte == 0),
        "a new modeled thread should report zeroed basic information"
    );
}

#[test]
fn ours_thread_query_unknown_class_not_implemented() {
    let thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED);
    assert_eq!(
        thread.query_information(0x1234, ThreadQueryBuffer::Null { length: 0 }),
        Err(ThreadError::NotImplemented(0x1234)),
        "an unknown class number should be NotImplemented"
    );
}

#[test]
fn ours_thread_set_hides_from_debugger() {
    let mut thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED);
    assert_eq!(query_hidden(&thread), 0, "the thread should start visible");

    assert_eq!(
        thread.set_hide_from_debugger(&[]),
        Ok(()),
        "an empty input should be accepted for ThreadHideFromDebugger"
    );
    assert_eq!(
        query_hidden(&thread),
        1,
        "set_hide_from_debugger should hide the thread"
    );

    assert_eq!(
        thread.set_hide_from_debugger(&[]),
        Ok(()),
        "setting the flag twice should succeed"
    );
    assert_eq!(
        query_hidden(&thread),
        1,
        "the hidden flag should stay set once it is set"
    );
}

#[test]
fn ours_thread_set_rejects_input_and_keeps_state() {
    let mut thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED);
    assert_eq!(
        thread.set_hide_from_debugger(&[0]),
        Err(ThreadError::InfoLengthMismatch),
        "a one-byte input should be rejected for ThreadHideFromDebugger"
    );
    assert_eq!(
        query_hidden(&thread),
        0,
        "a rejected set should leave the thread visible"
    );
}

#[test]
fn ours_thread_error_display_names_the_problem() {
    let errors = [
        ThreadError::InfoLengthMismatch,
        ThreadError::InvalidParameter,
        ThreadError::NullBuffer,
        ThreadError::NullBufferAccessDenied,
        ThreadError::InvalidInfoClass(CLASS_IDEAL_PROCESSOR),
        ThreadError::NotImplemented(0x1234),
    ];
    for error in &errors {
        let source: &dyn Error = error;
        assert!(
            !source.to_string().is_empty(),
            "{error:?} should have a non-empty message"
        );
    }
    assert!(
        ThreadError::NotImplemented(0x1234)
            .to_string()
            .contains("4660"),
        "NotImplemented should name its class number in decimal, as Wine's %d does"
    );
    assert!(
        ThreadError::InvalidInfoClass(CLASS_IDEAL_PROCESSOR)
            .to_string()
            .contains("13"),
        "InvalidInfoClass should name its class number"
    );
}
