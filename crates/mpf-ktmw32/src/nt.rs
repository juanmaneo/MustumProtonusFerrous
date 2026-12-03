use crate::transaction::NtCreateTransactionArgs;

/// `NTSTATUS`, which Wine declares as `LONG` in `include/winnt.h`.
pub type NtStatus = i32;

/// `HANDLE` as an opaque value.
pub type Handle = usize;

/// `INVALID_HANDLE_VALUE` from `include/winbase.h`, `(HANDLE)~(ULONG_PTR)0`.
pub const INVALID_HANDLE_VALUE: Handle = usize::MAX;

/// The OS calls that `ktmw32_main.c` makes. The caller supplies them, so the port holds no OS state.
pub trait Nt {
    /// `RtlNtStatusToDosError`.
    fn nt_status_to_dos_error(&mut self, status: NtStatus) -> u32;

    /// `RtlSetLastWin32Error`.
    fn set_last_error(&mut self, error: u32);

    /// `NtCommitTransaction`, called with `Wait` = `TRUE`.
    fn nt_commit_transaction(&mut self, transaction: Handle, wait: bool) -> NtStatus;

    /// `NtRollbackTransaction`, called with `Wait` = `TRUE`.
    fn nt_rollback_transaction(&mut self, transaction: Handle, wait: bool) -> NtStatus;

    /// `NtCreateTransaction`. Returns the status and the handle that the call writes.
    fn nt_create_transaction(&mut self, args: &NtCreateTransactionArgs<'_>) -> (NtStatus, Handle);
}

/// A nonzero NT status and its mapped Win32 error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NtStatusError {
    /// Original NT status.
    pub status: NtStatus,
    /// Mapped Win32 error.
    pub win32_error: u32,
}

impl std::fmt::Display for NtStatusError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "NT status {:#010x}, Win32 error {}",
            u32::from_ne_bytes(self.status.to_ne_bytes()),
            self.win32_error
        )
    }
}

impl std::error::Error for NtStatusError {}

/// Checks a Wine transaction status and updates the Win32 last error on failure.
///
/// # Errors
/// Returns the original status and mapped Win32 error when the status is nonzero.
pub fn check_ntstatus(nt: &mut impl Nt, status: NtStatus) -> Result<(), NtStatusError> {
    if status == 0 {
        return Ok(());
    }
    let win32_error = nt.nt_status_to_dos_error(status);
    nt.set_last_error(win32_error);
    Err(NtStatusError {
        status,
        win32_error,
    })
}

/// `set_ntstatus` from `dlls/ktmw32/ktmw32_main.c`. A nonzero status sets the last error to its
/// DOS error and returns `FALSE`. Zero returns `TRUE`.
pub fn set_ntstatus(nt: &mut impl Nt, status: NtStatus) -> bool {
    match check_ntstatus(nt, status) {
        Ok(()) => true,
        Err(_error) => false,
    }
}
