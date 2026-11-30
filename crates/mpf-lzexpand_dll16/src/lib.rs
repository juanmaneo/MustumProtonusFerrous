//! Deterministic routing logic from Wine's `dlls/lzexpand.dll16/lzexpand.c`.
//!
//! The Win16 wrappers delegate decompression and file I/O to Win32 APIs. This
//! crate models the local handle classification and return/forward decisions;
//! it does not perform host file I/O or decompression.

/// Number of allocated LZ handle slots reserved by `MAX_LZSTATES`.
pub const MAX_LZSTATES: u16 = 16;
/// First LZ handle value, matching `0x400` in the source.
pub const LZ_HANDLE_BASE: u16 = 0x400;
/// Number of named ordinal exports in `lzexpand.dll16.spec`.
pub const EXPORT_COUNT: usize = 10;

/// Whether a Win16 handle is in the LZ handle range tested by `IS_LZ_HANDLE`.
pub const fn is_lz_handle(handle: u16) -> bool {
    handle >= LZ_HANDLE_BASE && handle < LZ_HANDLE_BASE + MAX_LZSTATES
}

const fn is_lz_handle_result(handle: i32) -> bool {
    handle >= LZ_HANDLE_BASE as i32 && handle < (LZ_HANDLE_BASE + MAX_LZSTATES) as i32
}

/// Result of `LZInit16`: either an allocated compressed handle or the original
/// Win16 handle for an ordinary file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitResult {
    Compressed(i32),
    Ordinary(u16),
    Error(i32),
}

/// Select the source path taken by `LZRead16` and `LZSeek16`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleRoute {
    LzApi,
    DosFileApi,
}

/// `LZStart16` always returns 1.
pub const fn start() -> i16 {
    1
}

/// The wrapper keeps LZ handles and non-positive errors, otherwise it restores
/// the original Win16 handle for an ordinary file.
pub const fn init_result(original: u16, win32_result: i32) -> InitResult {
    if is_lz_handle_result(win32_result) {
        InitResult::Compressed(win32_result)
    } else if win32_result <= 0 {
        InitResult::Error(win32_result)
    } else {
        InitResult::Ordinary(original)
    }
}

/// `LZRead16` and `LZSeek16` choose the LZ API only for allocated LZ handles.
pub const fn route(handle: u16) -> HandleRoute {
    if is_lz_handle(handle) {
        HandleRoute::LzApi
    } else {
        HandleRoute::DosFileApi
    }
}

/// Model the return value of `LZOpenFile16`: errors and LZ handles are kept;
/// positive ordinary Win32 handles are converted to a Win16 DOS handle.
pub const fn open_result(win32_handle: i32, dos_handle: u16) -> i32 {
    if win32_handle <= 0 || is_lz_handle_result(win32_handle) {
        win32_handle
    } else {
        dos_handle as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_constants_and_start_result_match() {
        assert_eq!(MAX_LZSTATES, 16);
        assert_eq!(LZ_HANDLE_BASE, 0x400);
        assert_eq!(EXPORT_COUNT, 10);
        assert_eq!(start(), 1);
    }

    #[test]
    fn handle_range_is_inclusive_at_start_and_exclusive_at_end() {
        assert!(!is_lz_handle(0x3ff));
        assert!(is_lz_handle(0x400));
        assert!(is_lz_handle(0x40f));
        assert!(!is_lz_handle(0x410));
    }

    #[test]
    fn init_preserves_lz_errors_and_ordinary_file_handle() {
        assert_eq!(init_result(12, 0x400), InitResult::Compressed(0x400));
        assert_eq!(init_result(12, 0x40f), InitResult::Compressed(0x40f));
        assert_eq!(init_result(12, 0), InitResult::Error(0));
        assert_eq!(init_result(12, -3), InitResult::Error(-3));
        assert_eq!(init_result(12, 0x410), InitResult::Ordinary(12));
        assert_eq!(init_result(12, 0x1_0400), InitResult::Ordinary(12));
        assert_eq!(init_result(12, i32::MAX), InitResult::Ordinary(12));
    }

    #[test]
    fn read_and_seek_route_by_handle_kind() {
        assert_eq!(route(0x400), HandleRoute::LzApi);
        assert_eq!(route(0x40f), HandleRoute::LzApi);
        assert_eq!(route(0x3ff), HandleRoute::DosFileApi);
        assert_eq!(route(0x410), HandleRoute::DosFileApi);
    }

    #[test]
    fn open_preserves_errors_and_compressed_handles_but_maps_regular_handles() {
        assert_eq!(open_result(-1, 21), -1);
        assert_eq!(open_result(0x400, 21), 0x400);
        assert_eq!(open_result(0x40f, 21), 0x40f);
        assert_eq!(open_result(0x410, 21), 21);
        assert_eq!(open_result(0x1_0400, 21), 21);
        assert_eq!(open_result(i32::MAX, 21), 21);
    }
}
