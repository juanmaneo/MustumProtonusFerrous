//! Safe behavioral model of the implemented functions in Wine 11.22's
//! `dlls/qwave/main.c`.
//!
//! Modeled:
//! - `QOSCreateHandle`'s argument validation and return/error behavior:
//!   [`qos_create_handle_outcome`]. The existing [`qos_create_handle`] helper
//!   exposes only its `SetLastError` value.
//! - `QOSAddSocketToFlow`'s unconditional `FALSE` and `ERROR_NOT_SUPPORTED`.
//! - `QOSCloseHandle`'s unconditional `FALSE` and unchanged last-error value.
//!
//! Not modeled:
//! - Real QOS handle creation or socket/flow management. Wine 11.22 has no such
//!   implementation; `QOSCreateHandle`'s `TRUE` result is `todo_wine` in
//!   `tests/qos.c`.
//! - Spec-only stub exports with no implementation in `main.c` (including
//!   `QOSCancel`, `QOSEnumerateFlows`, `QOSQueryFlow`, and `ServiceMain`).
//! - Wine's `FIXME` tracing and the ABI/FFI boundary.

/// `ERROR_INVALID_PARAMETER` from `winerror.h`.
pub const ERROR_INVALID_PARAMETER: u32 = 87;
/// `ERROR_NOT_SUPPORTED` from `winerror.h`.
pub const ERROR_NOT_SUPPORTED: u32 = 50;
/// `ERROR_SERVICE_ALREADY_RUNNING` from `winerror.h`. Wine's placeholder result for valid input.
pub const ERROR_SERVICE_ALREADY_RUNNING: u32 = 1056;

/// Effect a qwave call has on the caller's thread-local last-error value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LastErrorEffect {
    /// The call invokes `SetLastError` with this value.
    Set(u32),
    /// The call does not invoke `SetLastError`; the previous value remains.
    Unchanged,
}

/// Observable result of one of Wine's implemented qwave calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QosCallOutcome {
    /// The returned Win32 `BOOL` value.
    pub return_value: bool,
    /// The call's effect on last error.
    pub last_error: LastErrorEffect,
}

impl QosCallOutcome {
    /// Apply the modeled last-error effect to a caller-provided prior value.
    pub fn last_error_after(self, previous: u32) -> u32 {
        match self.last_error {
            LastErrorEffect::Set(error) => error,
            LastErrorEffect::Unchanged => previous,
        }
    }
}

/// Arguments to `QOSAddSocketToFlow` in a pointer-free, safe representation.
///
/// `address` and `flow_id` encode pointer nullness/address values; Wine's stub
/// does not dereference or inspect any of these arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QosAddSocketToFlowArgs {
    pub handle: usize,
    pub socket: usize,
    pub address: Option<usize>,
    pub traffic_type: u32,
    pub flags: u32,
    pub flow_id: Option<usize>,
}

/// `QOS_VERSION` from `qos2.h`. A NULL `PQOS_VERSION` is `None`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QosVersion {
    pub major: u16,
    pub minor: u16,
}

/// `QOSCreateHandle`'s observable result, without performing OS calls.
///
/// `version` is the `PQOS_VERSION` argument (`None` for NULL). `handle_present`
/// says whether the `PHANDLE` output pointer is non-NULL. Wine always returns
/// `FALSE`; this outcome also records the exact `SetLastError` effect.
pub fn qos_create_handle_outcome(
    version: Option<QosVersion>,
    handle_present: bool,
) -> QosCallOutcome {
    QosCallOutcome {
        return_value: false,
        last_error: LastErrorEffect::Set(qos_create_handle(version, handle_present)),
    }
}

/// `QOSCreateHandle`'s `SetLastError` value, retained as the original API helper.
///
/// Returns the value Wine sets. For the complete BOOL and last-error behavior,
/// use [`qos_create_handle_outcome`].
pub fn qos_create_handle(version: Option<QosVersion>, handle_present: bool) -> u32 {
    match version {
        Some(QosVersion { major: 1, minor: 0 }) if handle_present => ERROR_SERVICE_ALREADY_RUNNING,
        _ => ERROR_INVALID_PARAMETER,
    }
}

/// Model Wine's `QOSAddSocketToFlow` stub.
///
/// Wine ignores all arguments, sets `ERROR_NOT_SUPPORTED`, and returns `FALSE`.
pub fn qos_add_socket_to_flow(_args: QosAddSocketToFlowArgs) -> QosCallOutcome {
    QosCallOutcome {
        return_value: false,
        last_error: LastErrorEffect::Set(ERROR_NOT_SUPPORTED),
    }
}

/// Model Wine's `QOSCloseHandle` stub. The handle is ignored and last error is
/// left unchanged.
pub fn qos_close_handle(_handle: usize) -> QosCallOutcome {
    QosCallOutcome {
        return_value: false,
        last_error: LastErrorEffect::Unchanged,
    }
}

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;
#[cfg(test)]
mod source_checks;
