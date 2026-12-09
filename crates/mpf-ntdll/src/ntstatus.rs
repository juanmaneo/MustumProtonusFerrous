//! NTSTATUS codes, mirroring `winternl.h` / `dlls/ntdll/unixlib.h`.

pub type NtStatus = i32;

pub const STATUS_SUCCESS: NtStatus = 0x0000_0000;
pub const STATUS_BUFFER_ALL_ZEROS: NtStatus = 0x0000_0117;
pub const STATUS_OBJECT_NAME_EXISTS: NtStatus = 0x4000_0000;
pub const STATUS_BUFFER_OVERFLOW: NtStatus = 0x8000_0005u32.cast_signed();
pub const STATUS_NO_MORE_ENTRIES: NtStatus = 0x8000_001Au32.cast_signed();
pub const STATUS_UNSUCCESSFUL: NtStatus = 0xC000_0001u32.cast_signed();
pub const STATUS_NOT_IMPLEMENTED: NtStatus = 0xC000_0002u32.cast_signed();
pub const STATUS_INVALID_INFO_CLASS: NtStatus = 0xC000_0003u32.cast_signed();
pub const STATUS_ACCESS_VIOLATION: NtStatus = 0xC000_0005u32.cast_signed();
pub const STATUS_INVALID_HANDLE: NtStatus = 0xC000_0008u32.cast_signed();
pub const STATUS_INVALID_PARAMETER: NtStatus = 0xC000_000Du32.cast_signed();
pub const STATUS_NO_SUCH_DEVICE: NtStatus = 0xC000_000Eu32.cast_signed();
pub const STATUS_NO_SUCH_FILE: NtStatus = 0xC000_000Fu32.cast_signed();
pub const STATUS_INVALID_DEVICE_REQUEST: NtStatus = 0xC000_0010u32.cast_signed();
pub const STATUS_END_OF_FILE: NtStatus = 0xC000_0011u32.cast_signed();
pub const STATUS_NO_MEMORY: NtStatus = 0xC000_0017u32.cast_signed();
pub const STATUS_INVALID_SYSTEM_SERVICE: NtStatus = 0xC000_001Cu32.cast_signed();
pub const STATUS_ACCESS_DENIED: NtStatus = 0xC000_0022u32.cast_signed();
pub const STATUS_BUFFER_TOO_SMALL: NtStatus = 0xC000_0023u32.cast_signed();
pub const STATUS_OBJECT_TYPE_MISMATCH: NtStatus = 0xC000_0024u32.cast_signed();
pub const STATUS_INVALID_PARAMETER_MIX: NtStatus = 0xC000_0030u32.cast_signed();
pub const STATUS_OBJECT_NAME_INVALID: NtStatus = 0xC000_0033u32.cast_signed();
pub const STATUS_OBJECT_NAME_NOT_FOUND: NtStatus = 0xC000_0034u32.cast_signed();
pub const STATUS_OBJECT_NAME_COLLISION: NtStatus = 0xC000_0035u32.cast_signed();
pub const STATUS_OBJECT_PATH_NOT_FOUND: NtStatus = 0xC000_003Au32.cast_signed();
pub const STATUS_DATA_ERROR: NtStatus = 0xC000_003Eu32.cast_signed();
pub const STATUS_PRIVILEGE_NOT_HELD: NtStatus = 0xC000_0061u32.cast_signed();
pub const STATUS_PROCEDURE_NOT_FOUND: NtStatus = 0xC000_007Au32.cast_signed();
pub const STATUS_INTEGER_OVERFLOW: NtStatus = 0xC000_0095u32.cast_signed();
pub const STATUS_INSUFFICIENT_RESOURCES: NtStatus = 0xC000_009Au32.cast_signed();
pub const STATUS_ILLEGAL_FUNCTION: NtStatus = 0xC000_00AFu32.cast_signed();
pub const STATUS_NOT_SUPPORTED: NtStatus = 0xC000_00BBu32.cast_signed();
pub const STATUS_INVALID_PARAMETER_1: NtStatus = 0xC000_00EFu32.cast_signed();
pub const STATUS_VARIABLE_NOT_FOUND: NtStatus = 0xC000_0100u32.cast_signed();
pub const STATUS_DIRECTORY_NOT_EMPTY: NtStatus = 0xC000_0101u32.cast_signed();
pub const STATUS_NOT_A_DIRECTORY: NtStatus = 0xC000_0103u32.cast_signed();
pub const STATUS_NAME_TOO_LONG: NtStatus = 0xC000_0106u32.cast_signed();
pub const STATUS_CANNOT_DELETE: NtStatus = 0xC000_0121u32.cast_signed();
pub const STATUS_INVALID_COMPUTER_NAME: NtStatus = 0xC000_0122u32.cast_signed();
pub const STATUS_INVALID_ADDRESS: NtStatus = 0xC000_0141u32.cast_signed();
pub const STATUS_ILLEGAL_CHARACTER: NtStatus = 0xC000_0161u32.cast_signed();
pub const STATUS_NOT_FOUND: NtStatus = 0xC000_0225u32.cast_signed();
pub const STATUS_NO_MATCH: NtStatus = 0xC000_0272u32.cast_signed();
pub const STATUS_INVALID_CRUNTIME_PARAMETER: NtStatus = 0xC000_0417u32.cast_signed();
pub const STATUS_BAD_DATA: NtStatus = 0xC000_090Bu32.cast_signed();

/// NTSTATUS severity: 0 = success, 1 = informational, 2 = warning, 3 = error.
pub fn severity(status: NtStatus) -> u32 {
    status.cast_unsigned() >> 30
}

pub fn is_success(status: NtStatus) -> bool {
    status >= 0
}

pub fn is_warning(status: NtStatus) -> bool {
    severity(status) == 2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn severity_bits() {
        assert!(is_success(STATUS_SUCCESS));
        assert!(!is_success(STATUS_INVALID_HANDLE));
        assert!(is_warning(STATUS_BUFFER_OVERFLOW));
        assert_eq!(severity(STATUS_BUFFER_TOO_SMALL), 3);
    }
}
