//! The HRESULT values that `blob.c` returns, and the mapping from I/O errors that
//! `D3DReadFileToBlob` and `D3DWriteBlobToFile` need.

use std::io;

/// `D3DERR_INVALIDCALL` from `d3d9.h`: the argument checks of the blob functions.
pub(crate) const D3DERR_INVALIDCALL: u32 = 0x8876_086c;

/// `E_FAIL`: a parse, read or write failure.
pub(crate) const E_FAIL: u32 = 0x8000_4005;

pub(crate) const ERROR_FILE_NOT_FOUND: u32 = 2;
pub(crate) const ERROR_ACCESS_DENIED: u32 = 5;
pub(crate) const ERROR_FILE_EXISTS: u32 = 0x50;

/// `HRESULT_FROM_WIN32`: the facility-7 HRESULT that carries a Win32 error code.
pub(crate) const fn hresult_from_win32(code: u32) -> u32 {
    0x8007_0000 | code
}

/// The HRESULT for an open failure. Kinds not listed here (such as `IsADirectory`) give
/// `E_FAIL`. Wine reports whatever Win32 code its host maps the failure to, and this table
/// only covers the kinds the blob file tests exercise.
pub(crate) fn hresult_from_io(kind: io::ErrorKind) -> u32 {
    match kind {
        io::ErrorKind::NotFound => hresult_from_win32(ERROR_FILE_NOT_FOUND),
        io::ErrorKind::PermissionDenied => hresult_from_win32(ERROR_ACCESS_DENIED),
        io::ErrorKind::AlreadyExists => hresult_from_win32(ERROR_FILE_EXISTS),
        _ => E_FAIL,
    }
}
