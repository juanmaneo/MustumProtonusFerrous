//! Public integration tests for `SystemNativeBasicInformation` (class 114).
//!
//! Wine's `dlls/ntdll/unix/system.c` rejects this class when `is_win64` is
//! false. This flag describes the ntdll Unix runtime's pointer width, not the
//! Windows caller's bitness; a WOW64 caller under 64-bit Wine can still query
//! the class. Otherwise it falls through to `SystemBasicInformation` and calls
//! `virtual_get_system_info` with `wow64` set to false. Host-dependent fields
//! are supplied explicitly; these tests make no claims about the running host.

use mpf_ntdll::info::{
    basic_information, native_basic_information, BasicInformation, InfoError, QueryBuffer,
};
use mpf_ntdll::ntstatus::{
    STATUS_ACCESS_VIOLATION, STATUS_INFO_LENGTH_MISMATCH, STATUS_INVALID_INFO_CLASS,
};

const BASIC_INFORMATION_LEN: usize = 64;
const HOST: BasicInformation = BasicInformation {
    page_size: 0x1000,
    highest_physical_page: 0x0008_0000,
    allocation_granularity: 0x1_0000,
    user_space_limit: 0x0000_7FFF_FFFF_0000,
    wow64_user_space_limit: 0x0000_0000_8000_0000,
    active_processors_affinity_mask: 0xF,
    number_of_processors: 4,
};

#[test]
fn native_basic_information_matches_native_basic_information_path() {
    let mut native = [0xA5; BASIC_INFORMATION_LEN];
    let mut basic = [0x5A; BASIC_INFORMATION_LEN];

    assert_eq!(
        native_basic_information(QueryBuffer::Bytes(&mut native), HOST, true),
        Ok(BASIC_INFORMATION_LEN)
    );
    assert_eq!(
        basic_information(QueryBuffer::Bytes(&mut basic), HOST, false),
        Ok(BASIC_INFORMATION_LEN)
    );
    assert_eq!(native, basic);
}

#[test]
fn native_basic_information_rejects_non_win64_runtime_before_buffer_access() {
    let mut output = [0xA5; BASIC_INFORMATION_LEN];

    let error = native_basic_information(QueryBuffer::Bytes(&mut output), HOST, false)
        .expect_err("class 114 is unavailable when Wine's ntdll runtime is 32-bit");
    assert_eq!(error, InfoError::InvalidInfoClass);
    assert_eq!(error.status(), STATUS_INVALID_INFO_CLASS);
    assert_eq!(output, [0xA5; BASIC_INFORMATION_LEN]);

    let error = native_basic_information(QueryBuffer::Null { size: 0 }, HOST, false)
        .expect_err("the class check precedes buffer-size and pointer checks");
    assert_eq!(error, InfoError::InvalidInfoClass);
    assert_eq!(error.status(), STATUS_INVALID_INFO_CLASS);
}

#[test]
fn native_basic_information_preserves_basic_information_buffer_rules() {
    let mut short = [0xA5; BASIC_INFORMATION_LEN - 1];
    let error = native_basic_information(QueryBuffer::Bytes(&mut short), HOST, true)
        .expect_err("class 114 requires the complete basic-information record");
    assert_eq!(
        error,
        InfoError::InfoLengthMismatch {
            return_length: BASIC_INFORMATION_LEN
        }
    );
    assert_eq!(error.status(), STATUS_INFO_LENGTH_MISMATCH);
    assert_eq!(short, [0xA5; BASIC_INFORMATION_LEN - 1]);

    let error = native_basic_information(
        QueryBuffer::Null {
            size: BASIC_INFORMATION_LEN,
        },
        HOST,
        true,
    )
    .expect_err("a NULL buffer is an access violation at the required size");
    assert_eq!(
        error,
        InfoError::AccessViolationWithReturnLength {
            return_length: BASIC_INFORMATION_LEN
        }
    );
    assert_eq!(error.status(), STATUS_ACCESS_VIOLATION);

    let mut oversized = [0xA5; BASIC_INFORMATION_LEN + 1];
    let error = native_basic_information(QueryBuffer::Bytes(&mut oversized), HOST, true)
        .expect_err("the basic-information size rule is exact");
    assert_eq!(
        error,
        InfoError::InfoLengthMismatch {
            return_length: BASIC_INFORMATION_LEN
        }
    );
    assert_eq!(oversized, [0xA5; BASIC_INFORMATION_LEN + 1]);
}
