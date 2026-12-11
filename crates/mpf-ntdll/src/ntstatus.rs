//! NTSTATUS codes, mirroring `winternl.h` / `dlls/ntdll/unixlib.h`.

pub type NtStatus = i32;

pub const STATUS_SUCCESS: NtStatus = 0x0000_0000;
/// The wait was satisfied by the object at index 0 (`WAIT_OBJECT_0`).
pub const STATUS_WAIT_0: NtStatus = 0x0000_0000;
/// The wait was satisfied by an abandoned mutant at index 0.
pub const STATUS_ABANDONED_WAIT_0: NtStatus = 0x0000_0080;
/// The wait deadline elapsed before an object satisfied the wait.
pub const STATUS_TIMEOUT: NtStatus = 0x0000_0102;
/// Some input characters were replaced during conversion.
pub const STATUS_SOME_NOT_MAPPED: NtStatus = 0x0000_0107;
pub const STATUS_BUFFER_ALL_ZEROS: NtStatus = 0x0000_0117;
pub const STATUS_OBJECT_NAME_EXISTS: NtStatus = 0x4000_0000;
/// The object was already locked.
pub const STATUS_WAS_LOCKED: NtStatus = 0x4000_0019;
/// An emulator breakpoint was hit.
pub const STATUS_EMULATION_BREAKPOINT: NtStatus = 0x4000_0038;
/// A datatype misalignment fault occurred.
pub const STATUS_DATATYPE_MISALIGNMENT: NtStatus = 0x8000_0002u32.cast_signed();
/// A breakpoint was hit.
pub const STATUS_BREAKPOINT: NtStatus = 0x8000_0003u32.cast_signed();
pub const STATUS_BUFFER_OVERFLOW: NtStatus = 0x8000_0005u32.cast_signed();
/// No more files match the directory query.
pub const STATUS_NO_MORE_FILES: NtStatus = 0x8000_0006u32.cast_signed();
pub const STATUS_NO_MORE_ENTRIES: NtStatus = 0x8000_001Au32.cast_signed();
pub const STATUS_UNSUCCESSFUL: NtStatus = 0xC000_0001u32.cast_signed();
pub const STATUS_NOT_IMPLEMENTED: NtStatus = 0xC000_0002u32.cast_signed();
pub const STATUS_INVALID_INFO_CLASS: NtStatus = 0xC000_0003u32.cast_signed();
/// The buffer length does not match the requested information class.
pub const STATUS_INFO_LENGTH_MISMATCH: NtStatus = 0xC000_0004u32.cast_signed();
pub const STATUS_ACCESS_VIOLATION: NtStatus = 0xC000_0005u32.cast_signed();
pub const STATUS_INVALID_HANDLE: NtStatus = 0xC000_0008u32.cast_signed();
pub const STATUS_INVALID_PARAMETER: NtStatus = 0xC000_000Du32.cast_signed();
pub const STATUS_NO_SUCH_DEVICE: NtStatus = 0xC000_000Eu32.cast_signed();
pub const STATUS_NO_SUCH_FILE: NtStatus = 0xC000_000Fu32.cast_signed();
pub const STATUS_INVALID_DEVICE_REQUEST: NtStatus = 0xC000_0010u32.cast_signed();
pub const STATUS_END_OF_FILE: NtStatus = 0xC000_0011u32.cast_signed();
pub const STATUS_NO_MEMORY: NtStatus = 0xC000_0017u32.cast_signed();
/// The requested address range conflicts with an existing mapping.
pub const STATUS_CONFLICTING_ADDRESSES: NtStatus = 0xC000_0018u32.cast_signed();
/// The address is not the base of a mapped view.
pub const STATUS_NOT_MAPPED_VIEW: NtStatus = 0xC000_0019u32.cast_signed();
/// The virtual memory region could not be freed.
pub const STATUS_UNABLE_TO_FREE_VM: NtStatus = 0xC000_001Au32.cast_signed();
pub const STATUS_INVALID_SYSTEM_SERVICE: NtStatus = 0xC000_001Cu32.cast_signed();
pub const STATUS_ACCESS_DENIED: NtStatus = 0xC000_0022u32.cast_signed();
pub const STATUS_BUFFER_TOO_SMALL: NtStatus = 0xC000_0023u32.cast_signed();
pub const STATUS_OBJECT_TYPE_MISMATCH: NtStatus = 0xC000_0024u32.cast_signed();
/// The memory is not committed.
pub const STATUS_NOT_COMMITTED: NtStatus = 0xC000_002Du32.cast_signed();
pub const STATUS_INVALID_PARAMETER_MIX: NtStatus = 0xC000_0030u32.cast_signed();
pub const STATUS_OBJECT_NAME_INVALID: NtStatus = 0xC000_0033u32.cast_signed();
pub const STATUS_OBJECT_NAME_NOT_FOUND: NtStatus = 0xC000_0034u32.cast_signed();
pub const STATUS_OBJECT_NAME_COLLISION: NtStatus = 0xC000_0035u32.cast_signed();
pub const STATUS_OBJECT_PATH_NOT_FOUND: NtStatus = 0xC000_003Au32.cast_signed();
/// The object path syntax is invalid.
pub const STATUS_OBJECT_PATH_SYNTAX_BAD: NtStatus = 0xC000_003Bu32.cast_signed();
/// More data was supplied than fits in the destination.
pub const STATUS_DATA_OVERRUN: NtStatus = 0xC000_003Cu32.cast_signed();
pub const STATUS_DATA_ERROR: NtStatus = 0xC000_003Eu32.cast_signed();
/// The page protection value is invalid.
pub const STATUS_INVALID_PAGE_PROTECTION: NtStatus = 0xC000_0045u32.cast_signed();
/// The mutant is not owned by the calling thread.
pub const STATUS_MUTANT_NOT_OWNED: NtStatus = 0xC000_0046u32.cast_signed();
/// The semaphore release would exceed its maximum count.
pub const STATUS_SEMAPHORE_LIMIT_EXCEEDED: NtStatus = 0xC000_0047u32.cast_signed();
/// The port has already been set.
pub const STATUS_PORT_ALREADY_SET: NtStatus = 0xC000_0048u32.cast_signed();
/// The thread's suspend count has reached its maximum.
pub const STATUS_SUSPEND_COUNT_EXCEEDED: NtStatus = 0xC000_004Au32.cast_signed();
/// The control file is not supported.
pub const STATUS_CTL_FILE_NOT_SUPPORTED: NtStatus = 0xC000_0057u32.cast_signed();
/// The requested security descriptor revision is not supported.
pub const STATUS_UNKNOWN_REVISION: NtStatus = 0xC000_0058u32.cast_signed();
/// The ACL or ACE revision is not supported.
pub const STATUS_REVISION_MISMATCH: NtStatus = 0xC000_0059u32.cast_signed();
pub const STATUS_PRIVILEGE_NOT_HELD: NtStatus = 0xC000_0061u32.cast_signed();
/// The access control list (ACL) structure is invalid.
pub const STATUS_INVALID_ACL: NtStatus = 0xC000_0077u32.cast_signed();
/// The security descriptor is invalid for the requested operation.
pub const STATUS_INVALID_SECURITY_DESCR: NtStatus = 0xC000_0079u32.cast_signed();
pub const STATUS_PROCEDURE_NOT_FOUND: NtStatus = 0xC000_007Au32.cast_signed();
pub const STATUS_INTEGER_OVERFLOW: NtStatus = 0xC000_0095u32.cast_signed();
/// No free space remains for the requested ACL entries.
pub const STATUS_ALLOTTED_SPACE_EXCEEDED: NtStatus = 0xC000_0099u32.cast_signed();
pub const STATUS_INSUFFICIENT_RESOURCES: NtStatus = 0xC000_009Au32.cast_signed();
/// The freed region must start at the allocation base.
pub const STATUS_FREE_VM_NOT_AT_BASE: NtStatus = 0xC000_009Fu32.cast_signed();
/// The memory is not allocated.
pub const STATUS_MEMORY_NOT_ALLOCATED: NtStatus = 0xC000_00A0u32.cast_signed();
pub const STATUS_ILLEGAL_FUNCTION: NtStatus = 0xC000_00AFu32.cast_signed();
/// The operation is not valid on a directory.
pub const STATUS_FILE_IS_A_DIRECTORY: NtStatus = 0xC000_00BAu32.cast_signed();
pub const STATUS_NOT_SUPPORTED: NtStatus = 0xC000_00BBu32.cast_signed();
/// The security descriptor is in a format unsupported by the requested operation.
pub const STATUS_BAD_DESCRIPTOR_FORMAT: NtStatus = 0xC000_00E7u32.cast_signed();
pub const STATUS_INVALID_PARAMETER_1: NtStatus = 0xC000_00EFu32.cast_signed();
/// The third parameter is invalid.
pub const STATUS_INVALID_PARAMETER_3: NtStatus = 0xC000_00F1u32.cast_signed();
/// The fourth parameter is invalid.
pub const STATUS_INVALID_PARAMETER_4: NtStatus = 0xC000_00F2u32.cast_signed();
/// The function table is malformed.
pub const STATUS_BAD_FUNCTION_TABLE: NtStatus = 0xC000_00FFu32.cast_signed();
pub const STATUS_VARIABLE_NOT_FOUND: NtStatus = 0xC000_0100u32.cast_signed();
pub const STATUS_DIRECTORY_NOT_EMPTY: NtStatus = 0xC000_0101u32.cast_signed();
pub const STATUS_NOT_A_DIRECTORY: NtStatus = 0xC000_0103u32.cast_signed();
pub const STATUS_NAME_TOO_LONG: NtStatus = 0xC000_0106u32.cast_signed();
/// No message table entry matches the requested message ID.
pub const STATUS_MESSAGE_NOT_FOUND: NtStatus = 0xC000_0109u32.cast_signed();
pub const STATUS_CANNOT_DELETE: NtStatus = 0xC000_0121u32.cast_signed();
pub const STATUS_INVALID_COMPUTER_NAME: NtStatus = 0xC000_0122u32.cast_signed();
pub const STATUS_INVALID_ADDRESS: NtStatus = 0xC000_0141u32.cast_signed();
/// The security identifier (SID) structure is invalid.
pub const STATUS_INVALID_SID: NtStatus = 0xC000_0078u32.cast_signed();
pub const STATUS_ILLEGAL_CHARACTER: NtStatus = 0xC000_0161u32.cast_signed();
/// The mutant's recursion count would exceed its maximum.
pub const STATUS_MUTANT_LIMIT_EXCEEDED: NtStatus = 0xC000_0191u32.cast_signed();
pub const STATUS_NOT_FOUND: NtStatus = 0xC000_0225u32.cast_signed();
/// A read hit the stack guard page.
pub const STATUS_STACK_OVERFLOW_READ: NtStatus = 0xC000_0228u32.cast_signed();
/// The compressed buffer is invalid.
pub const STATUS_BAD_COMPRESSION_BUFFER: NtStatus = 0xC000_0242u32.cast_signed();
/// The LPC reply was lost.
pub const STATUS_LPC_REPLY_LOST: NtStatus = 0xC000_0253u32.cast_signed();
/// The compression format is not supported.
pub const STATUS_UNSUPPORTED_COMPRESSION: NtStatus = 0xC000_025Fu32.cast_signed();
pub const STATUS_NO_MATCH: NtStatus = 0xC000_0272u32.cast_signed();
/// A datatype misalignment error occurred.
pub const STATUS_DATATYPE_MISALIGNMENT_ERROR: NtStatus = 0xC000_02C5u32.cast_signed();
/// A fault occurred while handling another fault.
pub const STATUS_MULTIPLE_FAULT_VIOLATION: NtStatus = 0xC000_02E8u32.cast_signed();
/// The smart card certificate has been revoked.
pub const STATUS_SMARTCARD_CERT_REVOKED: NtStatus = 0xC000_0389u32.cast_signed();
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
