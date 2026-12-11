//! File basics, mirroring `dlls/kernel32/file.c` (CreateFileW/ReadFile/
//! WriteFile/CloseHandle) over std::fs with a handle table, like ntdll's
//! object manager does for real handles.

use mpf_ntdll::object::ObjectManager;
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::sync::Mutex;

/// INVALID_HANDLE_VALUE
pub const INVALID_HANDLE_VALUE: u64 = u64::MAX;
pub const GENERIC_READ: u32 = 0x8000_0000;
pub const GENERIC_WRITE: u32 = 0x4000_0000;

/// Win32 error codes used here.
pub const ERROR_SUCCESS: u32 = 0;
pub const ERROR_FILE_NOT_FOUND: u32 = 2;
pub const ERROR_INVALID_HANDLE: u32 = 6;
pub const ERROR_GEN_FAILURE: u32 = 31;
pub const ERROR_INVALID_PARAMETER: u32 = 87;
pub const ERROR_NEGATIVE_SEEK: u32 = 131;

/// `SetFilePointerEx` move methods.
pub const FILE_BEGIN: u32 = 0;
pub const FILE_CURRENT: u32 = 1;
pub const FILE_END: u32 = 2;

struct FileTable {
    om: ObjectManager,
    files: HashMap<u64, File>,
}

static FILES: Mutex<Option<FileTable>> = Mutex::new(None);

fn with_table<R>(f: impl FnOnce(&mut FileTable) -> R) -> R {
    let mut guard = FILES.lock().unwrap();
    f(guard.get_or_insert(FileTable {
        om: ObjectManager::new(),
        files: HashMap::new(),
    }))
}

/// Converts a NUL-terminated UTF-16 path to a Rust String.
pub fn wide_to_string(path: &[u16]) -> String {
    let end = path.iter().position(|&c| c == 0).unwrap_or(path.len());
    String::from_utf16_lossy(&path[..end])
}

/// CreateFileW: opens `path` (read always; write if GENERIC_WRITE; created
/// if `create`). Returns a handle, or INVALID_HANDLE_VALUE on failure.
pub fn create_file_w(path: &[u16], desired_access: u32, create: bool) -> u64 {
    let path = wide_to_string(path);
    let mut options = OpenOptions::new();
    options.read(true);
    if desired_access & GENERIC_WRITE != 0 {
        options.write(true);
    }
    if create {
        options.create(true);
    }
    let file = match options.open(&path) {
        Ok(f) => f,
        Err(_) => return INVALID_HANDLE_VALUE,
    };
    with_table(|t| {
        let handle = t.om.allocate_handle(1);
        t.files.insert(handle, file);
        handle
    })
}

/// ReadFile: reads up to `buf.len()` bytes; returns the byte count.
pub fn read_file(handle: u64, buf: &mut [u8]) -> Result<usize, u32> {
    with_table(|t| match t.files.get_mut(&handle) {
        Some(f) => f.read(buf).map_err(|_| ERROR_INVALID_HANDLE),
        None => Err(ERROR_INVALID_HANDLE),
    })
}

/// WriteFile: writes `buf`; returns the byte count.
pub fn write_file(handle: u64, buf: &[u8]) -> Result<usize, u32> {
    with_table(|t| match t.files.get_mut(&handle) {
        Some(f) => f.write(buf).map_err(|_| ERROR_INVALID_HANDLE),
        None => Err(ERROR_INVALID_HANDLE),
    })
}

/// Moves a file handle's position like `SetFilePointerEx` and returns the
/// resulting absolute byte offset on success.
///
/// `FILE_BEGIN` uses offset zero, `FILE_CURRENT` uses the current position,
/// and `FILE_END` uses the file length as the base. Negative distances are
/// accepted when the resulting position is nonnegative. Seeking does not read,
/// write, or resize the file.
///
/// # Errors
///
/// Returns `ERROR_INVALID_HANDLE` for an unknown handle,
/// `ERROR_INVALID_PARAMETER` for an unsupported move method or a position
/// beyond the signed 64-bit Win32 file-pointer range, `ERROR_NEGATIVE_SEEK`
/// when the resulting position would be negative, and `ERROR_GEN_FAILURE` for
/// an underlying file I/O failure. For `FILE_BEGIN`, a negative distance is
/// rejected before the handle is accessed, matching Wine's validation order.
pub fn set_file_pointer_ex(handle: u64, distance: i64, move_method: u32) -> Result<u64, u32> {
    if !matches!(move_method, FILE_BEGIN | FILE_CURRENT | FILE_END) {
        return Err(ERROR_INVALID_PARAMETER);
    }
    if move_method == FILE_BEGIN && distance < 0 {
        return Err(ERROR_NEGATIVE_SEEK);
    }

    with_table(|t| {
        let Some(file) = t.files.get_mut(&handle) else {
            return Err(ERROR_INVALID_HANDLE);
        };

        let base = match move_method {
            FILE_BEGIN => 0,
            FILE_CURRENT => file.stream_position().map_err(|_| ERROR_GEN_FAILURE)?,
            FILE_END => file.metadata().map_err(|_| ERROR_GEN_FAILURE)?.len(),
            _ => return Err(ERROR_INVALID_PARAMETER),
        };

        let target = if distance < 0 {
            base.checked_sub(distance.unsigned_abs())
                .ok_or(ERROR_NEGATIVE_SEEK)?
        } else {
            base.checked_add(u64::try_from(distance).map_err(|_| ERROR_INVALID_PARAMETER)?)
                .ok_or(ERROR_INVALID_PARAMETER)?
        };
        if target > i64::MAX.unsigned_abs() {
            return Err(ERROR_INVALID_PARAMETER);
        }

        file.seek(SeekFrom::Start(target))
            .map_err(|_| ERROR_GEN_FAILURE)
    })
}

/// CloseHandle on a file handle.
pub fn close_handle(handle: u64) -> u32 {
    with_table(|t| match t.files.remove(&handle) {
        Some(_) => {
            t.om.close_handle(handle);
            ERROR_SUCCESS
        }
        None => ERROR_INVALID_HANDLE,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(name: &str) -> Vec<u16> {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let p = std::env::temp_dir().join(format!("mpf-k32-{name}-{nonce}.txt"));
        p.to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect()
    }

    #[test]
    fn wide_to_string_stops_at_nul() {
        let w: Vec<u16> = "C:\\temp\\x.txt\0garbage".encode_utf16().collect();
        assert_eq!(wide_to_string(&w), "C:\\temp\\x.txt");
        assert_eq!(wide_to_string(&[]), "");
    }

    #[test]
    fn wide_to_string_decodes_surrogate_pairs() {
        let wide: Vec<u16> = "A🙂B\0ignored".encode_utf16().collect();
        assert_eq!(wide_to_string(&wide), "A🙂B");
    }

    #[test]
    fn create_write_read_close_roundtrip() {
        let path = temp_path("rw");
        let h = create_file_w(&path, GENERIC_READ | GENERIC_WRITE, true);
        assert_ne!(h, INVALID_HANDLE_VALUE);
        assert_eq!(write_file(h, b"hello mpf").unwrap(), 9);
        assert_eq!(close_handle(h), ERROR_SUCCESS);

        let h = create_file_w(&path, GENERIC_READ, false);
        assert_ne!(h, INVALID_HANDLE_VALUE);
        let mut buf = [0u8; 16];
        let n = read_file(h, &mut buf).unwrap();
        assert_eq!(&buf[..n], b"hello mpf");
        assert_eq!(close_handle(h), ERROR_SUCCESS);
        std::fs::remove_file(wide_to_string(&path)).unwrap();
    }

    #[test]
    fn missing_file_without_create_fails() {
        let path = temp_path("missing");
        assert_eq!(
            create_file_w(&path, GENERIC_READ, false),
            INVALID_HANDLE_VALUE
        );
    }

    #[test]
    fn bad_handles_report_errors() {
        let mut buf = [0u8; 4];
        assert_eq!(read_file(9999, &mut buf), Err(ERROR_INVALID_HANDLE));
        assert_eq!(write_file(9999, b"x"), Err(ERROR_INVALID_HANDLE));
        assert_eq!(close_handle(9999), ERROR_INVALID_HANDLE);
    }
}
