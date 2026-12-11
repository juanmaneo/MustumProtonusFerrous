//! Public integration tests for `SystemInterruptInformation` (class 23).
//!
//! Wine 11.22 returns one `SYSTEM_INTERRUPT_INFORMATION` row per CPU and fills
//! the row bytes with `get_random`. The CPU count and row values are explicit
//! inputs here, so the tests do not depend on the host or random state.

use mpf_ntdll::info::{interrupt_information, InfoError, InterruptInformation, QueryBuffer};
use mpf_ntdll::ntstatus::{STATUS_ACCESS_VIOLATION, STATUS_INFO_LENGTH_MISMATCH};

const INTERRUPT_INFORMATION_LEN: usize = 24;
const CPUS: [InterruptInformation; 2] = [
    InterruptInformation {
        context_switches: 0x0102_0304,
        dpc_count: 0x1112_1314,
        dpc_rate: 0x2122_2324,
        time_increment: 0x3132_3334,
        dpc_bypass_count: 0x4142_4344,
        apc_bypass_count: 0x5152_5354,
    },
    InterruptInformation {
        context_switches: 0x6162_6364,
        dpc_count: 0x7172_7374,
        dpc_rate: 0x8182_8384,
        time_increment: 0x9192_9394,
        dpc_bypass_count: 0xA1A2_A3A4,
        apc_bypass_count: 0xB1B2_B3B4,
    },
];

fn expected_bytes(cpus: &[InterruptInformation]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(cpus.len() * INTERRUPT_INFORMATION_LEN);
    for cpu in cpus {
        for field in [
            cpu.context_switches,
            cpu.dpc_count,
            cpu.dpc_rate,
            cpu.time_increment,
            cpu.dpc_bypass_count,
            cpu.apc_bypass_count,
        ] {
            bytes.extend_from_slice(&field.to_le_bytes());
        }
    }
    bytes
}

#[test]
fn interrupt_information_copies_supplied_rows_and_preserves_oversized_tail() {
    let required_len = CPUS.len() * INTERRUPT_INFORMATION_LEN;
    let expected = expected_bytes(&CPUS);
    let mut output = [0xA5; 2 * INTERRUPT_INFORMATION_LEN + 5];

    assert_eq!(
        interrupt_information(QueryBuffer::Bytes(&mut output), &CPUS),
        Ok(required_len)
    );
    assert_eq!(&output[..required_len], expected);
    assert_eq!(&output[required_len..], &[0xA5; 5]);
}

#[test]
fn interrupt_information_reports_required_size_before_null_or_write_errors() {
    let required_len = CPUS.len() * INTERRUPT_INFORMATION_LEN;
    let mut short = [0xA5; 2 * INTERRUPT_INFORMATION_LEN - 1];
    let error = interrupt_information(QueryBuffer::Bytes(&mut short), &CPUS)
        .expect_err("the full CPU row array must fit");
    assert_eq!(
        error,
        InfoError::InfoLengthMismatch {
            return_length: required_len
        }
    );
    assert_eq!(error.status(), STATUS_INFO_LENGTH_MISMATCH);
    assert_eq!(short, [0xA5; 2 * INTERRUPT_INFORMATION_LEN - 1]);

    let error = interrupt_information(
        QueryBuffer::Null {
            size: required_len - 1,
        },
        &CPUS,
    )
    .expect_err("undersized NULL buffers fail the size check first");
    assert_eq!(
        error,
        InfoError::InfoLengthMismatch {
            return_length: required_len
        }
    );
    assert_eq!(error.status(), STATUS_INFO_LENGTH_MISMATCH);

    let error = interrupt_information(QueryBuffer::Null { size: required_len }, &CPUS)
        .expect_err("a NULL buffer of sufficient size is an access violation");
    assert_eq!(
        error,
        InfoError::AccessViolationWithReturnLength {
            return_length: required_len
        }
    );
    assert_eq!(error.status(), STATUS_ACCESS_VIOLATION);
}
