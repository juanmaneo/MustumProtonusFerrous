//! Behavior of the fltlib filter-manager exports that Wine implements as stubs.

use crate::hresult::{
    hresult_from_win32, ERROR_INVALID_PARAMETER, ERROR_NOT_SUPPORTED, ERROR_NO_MORE_ITEMS,
    E_NOTIMPL, INVALID_HANDLE_VALUE, S_OK,
};

/// `FilterConnectCommunicationPort` ignores its inputs, stores
/// [`INVALID_HANDLE_VALUE`] in the required output slot, and returns [`E_NOTIMPL`].
///
/// The pointer-like input values are borrowed slices in this safe projection. The output slot is
/// required because Wine unconditionally dereferences `hPort`.
pub fn filter_connect_communication_port(
    _port_name: Option<&[u16]>,
    _options: u32,
    _context: Option<&[u8]>,
    _context_size: u32,
    _security_attributes: Option<&[u8]>,
    port: &mut isize,
) -> i32 {
    *port = INVALID_HANDLE_VALUE;
    E_NOTIMPL
}

/// `FilterFindFirst` returns `HRESULT_FROM_WIN32(ERROR_NO_MORE_ITEMS)` without writing any output
/// parameters. `None` represents a null pointer; all other pointer arguments use safe borrows.
pub fn filter_find_first(
    _class: u32,
    _buffer: Option<&mut [u8]>,
    _size: u32,
    _bytes_returned: Option<&mut u32>,
    _handle: Option<&mut isize>,
) -> i32 {
    hresult_from_win32(ERROR_NO_MORE_ITEMS)
}

/// `FilterFindClose` ignores its handle and returns `S_OK`.
pub fn filter_find_close(_handle: isize) -> i32 {
    S_OK
}

/// `FilterLoad` ignores its filter name and returns `HRESULT_FROM_WIN32(ERROR_NOT_SUPPORTED)`.
pub fn filter_load(_filtername: Option<&[u16]>) -> i32 {
    hresult_from_win32(ERROR_NOT_SUPPORTED)
}

/// `FilterUnload`: `HRESULT_FROM_WIN32(ERROR_INVALID_PARAMETER)` for a NULL name, else `S_OK`.
pub fn filter_unload(filtername: Option<&[u16]>) -> i32 {
    if filtername.is_none() {
        hresult_from_win32(ERROR_INVALID_PARAMETER)
    } else {
        S_OK
    }
}
