use crate::nt::{Handle, Nt, NtStatus};
use crate::transaction::NtCreateTransactionArgs;

/// `STATUS_ACCESS_VIOLATION` from `include/ntstatus.h`.
const STATUS_ACCESS_VIOLATION: u32 = 0xC000_0005;
/// `ERROR_NOACCESS`, the `dlls/ntdll/error.h` mapping of `STATUS_ACCESS_VIOLATION`.
const ERROR_NOACCESS: u32 = 998;
/// `ERROR_MR_MID_NOT_FOUND`, the fallback of `RtlNtStatusToDosError` for unmapped statuses.
const ERROR_MR_MID_NOT_FOUND: u32 = 317;
/// Statuses with this bit are already DOS errors for `RtlNtStatusToDosError`.
const DOS_ERROR_BIT: u32 = 0x2000_0000;

/// The `Nt` implementation of Wine 11.22: the transaction stubs of `dlls/ntdll/unix/sync.c`.
/// `RtlNtStatusToDosError` knows only the statuses these stubs produce; others map to
/// `ERROR_MR_MID_NOT_FOUND`, as unmapped statuses do in Wine.
#[derive(Debug, Default)]
pub struct WineStubNt {
    /// The value of the last `RtlSetLastWin32Error` call, `None` before the first.
    pub last_error: Option<u32>,
}

impl Nt for WineStubNt {
    fn nt_status_to_dos_error(&mut self, status: NtStatus) -> u32 {
        let mut bits = u32::from_ne_bytes(status.to_ne_bytes());
        if bits == 0 || bits & DOS_ERROR_BIT != 0 {
            return bits;
        }
        // 0xd... is equivalent to 0xc..., as in `RtlNtStatusToDosError`.
        if bits & 0xF000_0000 == 0xD000_0000 {
            bits &= !0x1000_0000;
        }
        if matches!(bits >> 16, 0xC001 | 0x8007 | 0xC007) {
            bits & 0xFFFF
        } else if bits == STATUS_ACCESS_VIOLATION {
            ERROR_NOACCESS
        } else {
            ERROR_MR_MID_NOT_FOUND
        }
    }

    fn set_last_error(&mut self, error: u32) {
        self.last_error = Some(error);
    }

    fn nt_commit_transaction(&mut self, _transaction: Handle, _wait: bool) -> NtStatus {
        0
    }

    fn nt_rollback_transaction(&mut self, _transaction: Handle, _wait: bool) -> NtStatus {
        i32::from_ne_bytes(STATUS_ACCESS_VIOLATION.to_ne_bytes())
    }

    fn nt_create_transaction(&mut self, _args: &NtCreateTransactionArgs<'_>) -> (NtStatus, Handle) {
        (0, 1)
    }
}
