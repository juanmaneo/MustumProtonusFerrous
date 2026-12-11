//! Public integration coverage for Wine's `SystemPerformanceInformation` query.
//!
//! Wine zero-initializes the x64 structure and fills the four host-dependent
//! fields tested here; the test supplies those values so output is deterministic.

use mpf_ntdll::info::{performance_information, InfoError, PerformanceInformation, QueryBuffer};
use mpf_ntdll::ntstatus::{STATUS_ACCESS_VIOLATION, STATUS_INFO_LENGTH_MISMATCH};

const SYSTEM_PERFORMANCE_INFORMATION_LEN: usize = 312;
const INFO: PerformanceInformation = PerformanceInformation {
    idle_time: 0x0102_0304_0506_0708,
    available_pages: 0x1112_1314,
    total_committed_pages: 0x2122_2324,
    total_commit_limit: 0x3132_3334,
};

fn expected_record() -> Vec<u8> {
    let mut expected = vec![0; SYSTEM_PERFORMANCE_INFORMATION_LEN];
    expected[..8].copy_from_slice(&INFO.idle_time.to_le_bytes());
    expected[44..48].copy_from_slice(&INFO.available_pages.to_le_bytes());
    expected[48..52].copy_from_slice(&INFO.total_committed_pages.to_le_bytes());
    expected[52..56].copy_from_slice(&INFO.total_commit_limit.to_le_bytes());
    expected
}

#[test]
fn system_performance_information_serializes_wine_fields_and_preserves_tail() {
    let expected = expected_record();
    let mut output = vec![0xA5; SYSTEM_PERFORMANCE_INFORMATION_LEN + 3];

    assert_eq!(
        performance_information(QueryBuffer::Bytes(&mut output), INFO),
        Ok(SYSTEM_PERFORMANCE_INFORMATION_LEN)
    );
    assert_eq!(&output[..SYSTEM_PERFORMANCE_INFORMATION_LEN], expected);
    assert_eq!(&output[SYSTEM_PERFORMANCE_INFORMATION_LEN..], &[0xA5; 3]);
}

#[test]
fn system_performance_information_reports_short_and_null_buffer_errors() {
    let mut short = vec![0xA5; SYSTEM_PERFORMANCE_INFORMATION_LEN - 1];
    let error = performance_information(QueryBuffer::Bytes(&mut short), INFO)
        .expect_err("the complete performance-information record must fit");
    assert_eq!(
        error,
        InfoError::InfoLengthMismatch {
            return_length: SYSTEM_PERFORMANCE_INFORMATION_LEN,
        }
    );
    assert_eq!(error.status(), STATUS_INFO_LENGTH_MISMATCH);
    assert_eq!(short, vec![0xA5; SYSTEM_PERFORMANCE_INFORMATION_LEN - 1]);

    let error = performance_information(
        QueryBuffer::Null {
            size: SYSTEM_PERFORMANCE_INFORMATION_LEN - 1,
        },
        INFO,
    )
    .expect_err("an undersized NULL buffer fails the size check first");
    assert_eq!(
        error,
        InfoError::InfoLengthMismatch {
            return_length: SYSTEM_PERFORMANCE_INFORMATION_LEN,
        }
    );
    assert_eq!(error.status(), STATUS_INFO_LENGTH_MISMATCH);

    let error = performance_information(
        QueryBuffer::Null {
            size: SYSTEM_PERFORMANCE_INFORMATION_LEN,
        },
        INFO,
    )
    .expect_err("a NULL buffer of sufficient size is an access violation");
    assert_eq!(error, InfoError::AccessViolation);
    assert_eq!(error.status(), STATUS_ACCESS_VIOLATION);
}
