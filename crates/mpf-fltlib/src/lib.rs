//! Port of the portable logic in Wine's `dlls/fltlib/fltlib.c`.
//!
//! Ported:
//! - `HRESULT_FROM_WIN32` (`winerror.h`): [`hresult_from_win32`]
//! - Return values of the stubs `FilterConnectCommunicationPort`, `FilterFindFirst`,
//!   `FilterFindClose`, `FilterLoad` and `FilterUnload` (including its NULL name check):
//!   [`filter_connect_communication_port`], [`filter_find_first`], [`filter_find_close`],
//!   [`filter_load`], [`filter_unload`]
//!
//! Skipped:
//! - The 22 `@ stub` exports in `fltlib.spec` (`FilterAttach`, `FilterCreate`,
//!   `FilterInstance*`, `FilterVolume*`, `FilterGetMessage`, ...). Wine has no C body for them,
//!   so there is no reference return value to model.
//! - The `FIXME` trace calls, which have no observable effect.
//! - The Wine ABI itself and FIXME tracing are not reproduced. Pointer inputs are represented by
//!   safe slices/optional borrows, and output parameters by mutable references where Wine writes
//!   them. `FilterFindFirst`'s output parameters remain unchanged, as in the C body.

mod filter;
mod hresult;

pub use filter::{
    filter_connect_communication_port, filter_find_close, filter_find_first, filter_load,
    filter_unload,
};
pub use hresult::{
    hresult_from_win32, ERROR_INVALID_PARAMETER, ERROR_NOT_SUPPORTED, ERROR_NO_MORE_ITEMS,
    E_NOTIMPL, FACILITY_WIN32, INVALID_HANDLE_VALUE, S_OK,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
