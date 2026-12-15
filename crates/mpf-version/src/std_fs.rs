//! A [`crate::VersionFileSystem`] over `std::fs`, with version-resource
//! loading from [`resource`].
//!
//! Paths are ANSI byte slices without a trailing NUL, matching the headless
//! `VerInstallFileA/W` API. On Unix the bytes are used as the native path
//! bytes; the Windows FFI layer will pass native paths instead.

use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::PathBuf;

#[cfg(unix)]
use std::os::unix::ffi::OsStringExt;

use crate::resource::{read_version_resource, version_info_size};
use crate::VersionFileSystem;
use mpf_lz32::LzReader;

/// The filesystem implementation used by the `version.dll` exports.
#[derive(Default)]
pub struct StdFs;

#[cfg(unix)]
fn native_path(bytes: &[u8]) -> PathBuf {
    let bytes: Vec<u8> = bytes
        .iter()
        .map(|&byte| if byte == b'\\' { b'/' } else { byte })
        .collect();
    PathBuf::from(std::ffi::OsString::from_vec(bytes))
}

#[cfg(not(unix))]
fn native_path(bytes: &[u8]) -> PathBuf {
    PathBuf::from(std::str::from_utf8(bytes).unwrap_or_default())
}

#[cfg(unix)]
fn temp_path_bytes(path: PathBuf) -> Vec<u8> {
    let mut bytes = path.into_os_string().into_vec();
    // VerInstallFileA locates the temp-name tail with strrchr(..., '\\').
    if let Some(separator) = bytes.iter_mut().rfind(|byte| **byte == b'/') {
        *separator = b'\\';
    }
    bytes
}

#[cfg(not(unix))]
fn temp_path_bytes(path: PathBuf) -> Vec<u8> {
    path.into_os_string()
        .to_string_lossy()
        .into_owned()
        .into_bytes()
}

/// The Win32 error code for an I/O error, mapping the common cases.
fn error_code(err: &std::io::Error) -> u32 {
    match err.kind() {
        std::io::ErrorKind::PermissionDenied => 5, // ERROR_ACCESS_DENIED
        std::io::ErrorKind::NotFound => 2,         // ERROR_FILE_NOT_FOUND
        _ => err.raw_os_error().map(|code| code as u32).unwrap_or(32),
    }
}

impl VersionFileSystem for StdFs {
    fn can_open_source(&mut self, path: &[u8]) -> bool {
        LzReader::open(native_path(path)).is_ok()
    }

    fn file_attributes(&mut self, path: &[u8]) -> Option<u32> {
        let metadata = std::fs::metadata(native_path(path)).ok()?;
        let mut attributes = 0;
        if metadata.is_dir() {
            attributes |= 0x10; // FILE_ATTRIBUTE_DIRECTORY
        }
        let permissions = metadata.permissions();
        if permissions.readonly() {
            attributes |= 0x1; // FILE_ATTRIBUTE_READONLY
        }
        Some(attributes)
    }

    fn temp_file_name(&mut self, dir: &[u8]) -> Vec<u8> {
        let dir = native_path(dir);
        // Wine's `GetTempFileNameW` builds `prefix + "%X.tmp"` from a unique
        // value and retries on collision; the value itself is time-based there
        // and only the shape is observable through `VerInstallFile`.
        let mut unique = 1u32;
        loop {
            let name = format!("ver{unique:X}.tmp");
            unique += 1;
            let full = dir.join(name);
            match OpenOptions::new().write(true).create_new(true).open(&full) {
                Ok(file) => {
                    drop(file);
                    return temp_path_bytes(full);
                }
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(_) => {
                    // Fall back to a name without creating it; `create_file`
                    // will report the failure.
                    return temp_path_bytes(full);
                }
            }
        }
    }

    fn create_file(&mut self, path: &[u8]) -> bool {
        OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(native_path(path))
            .is_ok()
    }

    fn lz_copy(&mut self, source: &[u8], dest: &[u8]) -> i32 {
        let Ok(mut source) = LzReader::open(native_path(source)) else {
            return -3; // LZERROR_READ
        };
        let Ok(mut dest) = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(native_path(dest))
        else {
            return -2; // LZERROR_BADOUTHANDLE
        };

        let mut copied = 0u64;
        let mut buffer = [0u8; 8192];
        loop {
            let count = match source.read(&mut buffer) {
                Ok(0) => return copied as i32,
                Ok(count) => count,
                Err(_) => return -3, // LZERROR_READ
            };
            if dest.write_all(&buffer[..count]).is_err() {
                return -4; // LZERROR_WRITE
            }
            copied += count as u64;
        }
    }

    fn version_info_block(&mut self, path: &[u8], capacity: u32) -> Option<Vec<u8>> {
        let data = std::fs::read(native_path(path)).ok()?;
        let block = read_version_resource(&data, true)?;
        Some(block.into_iter().take(capacity as usize).collect())
    }

    fn delete_file(&mut self, path: &[u8]) -> Result<(), u32> {
        match std::fs::remove_file(native_path(path)) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(error_code(&err)),
        }
    }

    fn move_file(&mut self, from: &[u8], to: &[u8]) -> Result<(), u32> {
        match std::fs::rename(native_path(from), native_path(to)) {
            Ok(()) => Ok(()),
            Err(err) => Err(error_code(&err)),
        }
    }
}

/// The size Wine reports for a block read through [`StdFs`].
pub fn fixture_size(path: &[u8]) -> Option<u32> {
    let data = std::fs::read(native_path(path)).ok()?;
    let block = read_version_resource(&data, true)?;
    version_info_size(&block)
}

/// `FILE_ATTRIBUTE_DIRECTORY`, which `CreateFile` without
/// `FILE_FLAG_BACKUP_SEMANTICS` refuses to open.
const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;

impl StdFs {
    /// Whether `path` names an openable non-directory, matching
    /// `file_exists*(path, file, FALSE)`. Wine opens with `CreateFileA`, which
    /// fails for directories, so a directory is reported as absent.
    pub fn file_exists(&mut self, path: &[u8]) -> bool {
        matches!(
            self.file_attributes(path),
            Some(attributes) if attributes & FILE_ATTRIBUTE_DIRECTORY == 0
        )
    }

    /// Whether `path` can be opened with no sharing, matching
    /// `file_exists*(path, file, TRUE)`. Directories are absent, as in
    /// `file_exists`. On Unix this only checks readability; advisory locks are
    /// not enforced, so a host-side `VFF_FILEINUSE` observation can differ from
    /// Wine's.
    pub fn file_exists_exclusive(&mut self, path: &[u8]) -> bool {
        let native = native_path(path);
        match std::fs::metadata(&native) {
            Ok(metadata) if !metadata.is_dir() => std::fs::File::open(&native).is_ok(),
            _ => false,
        }
    }
}
