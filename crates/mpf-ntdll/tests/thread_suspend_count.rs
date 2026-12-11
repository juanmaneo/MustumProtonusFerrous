//! Public integration tests for Wine's `ThreadSuspendCount` query.

use mpf_ntdll::ntstatus::{STATUS_ACCESS_VIOLATION, STATUS_INFO_LENGTH_MISMATCH};
use mpf_ntdll::thread::{Thread, ThreadCreateFlags, ThreadError, ThreadQueryBuffer};

const CLASS_SUSPEND_COUNT: u32 = 35;
const SUSPEND_COUNT_LEN: usize = std::mem::size_of::<u32>();

fn query_suspend_count(thread: &Thread) -> u32 {
    let mut output = [0xcc_u8; SUSPEND_COUNT_LEN];
    let reported_length = thread
        .query_information(CLASS_SUSPEND_COUNT, ThreadQueryBuffer::Data(&mut output))
        .expect("an exact-size ThreadSuspendCount query should succeed");

    assert_eq!(
        reported_length, 0,
        "Wine does not write ret_len for ThreadSuspendCount"
    );
    u32::from_ne_bytes(output)
}

#[test]
fn thread_suspend_count_requires_an_exact_length() {
    let thread = Thread::new(ThreadCreateFlags::from_bits(0)).with_suspend_count(0x1234_5678);

    for length in [0_usize, 1, 3, 5, 8] {
        let mut output = [0xcc_u8; 8];
        let error = thread
            .query_information(
                CLASS_SUSPEND_COUNT,
                ThreadQueryBuffer::Data(&mut output[..length]),
            )
            .expect_err("a non-four-byte ThreadSuspendCount buffer must be rejected");
        assert_eq!(error.status(), STATUS_INFO_LENGTH_MISMATCH);
        assert_eq!(output, [0xcc_u8; 8], "length errors must not write output");

        let error = thread
            .query_information(CLASS_SUSPEND_COUNT, ThreadQueryBuffer::Null { length })
            .expect_err("a non-four-byte NULL ThreadSuspendCount buffer must be rejected");
        assert_eq!(error, ThreadError::InfoLengthMismatch);
        assert_eq!(error.status(), STATUS_INFO_LENGTH_MISMATCH);
    }
}

#[test]
fn thread_suspend_count_exact_length_null_buffer_is_access_violation() {
    let thread = Thread::new(ThreadCreateFlags::from_bits(0));
    let error = thread
        .query_information(
            CLASS_SUSPEND_COUNT,
            ThreadQueryBuffer::Null {
                length: SUSPEND_COUNT_LEN,
            },
        )
        .expect_err("an exact-size NULL ThreadSuspendCount buffer must fault");

    assert_eq!(error, ThreadError::NullBuffer);
    assert_eq!(error.status(), STATUS_ACCESS_VIOLATION);
}

#[test]
fn thread_suspend_count_writes_native_endian_ulong() {
    let count = 0x1234_5678_u32;
    let thread = Thread::new(ThreadCreateFlags::from_bits(0)).with_suspend_count(count);
    let mut output = [0xcc_u8; SUSPEND_COUNT_LEN];
    let reported_length = thread
        .query_information(CLASS_SUSPEND_COUNT, ThreadQueryBuffer::Data(&mut output))
        .expect("an exact-size ThreadSuspendCount query should succeed");

    assert_eq!(
        reported_length, 0,
        "Wine leaves ret_len untouched for class 35"
    );
    assert_eq!(output, count.to_ne_bytes());
    assert_eq!(u32::from_ne_bytes(output), count);
}

#[test]
fn thread_suspend_count_starts_from_creation_flags_and_can_be_supplied() {
    let running = Thread::new(ThreadCreateFlags::from_bits(0));
    let created_suspended = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED);
    let supplied_count = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED).with_suspend_count(3);

    assert_eq!(query_suspend_count(&running), 0);
    assert_eq!(query_suspend_count(&created_suspended), 1);
    assert_eq!(query_suspend_count(&supplied_count), 3);
}
