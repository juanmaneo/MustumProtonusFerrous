//! `VerFindFileA/W` with real filesystem lookups, from
//! `dlls/kernelbase/version.c`.
//!
//! The pure directory-selection logic lives in `lib.rs`; this module supplies
//! the facts by opening paths and mirrors the C's buffer writes, including
//! `VFF_BUFFTOOSMALL` and the required-length update. Paths are UTF-8/ANSI
//! bytes without a NUL; the wide entry points convert UTF-16 to UTF-8 and back,
//! which is lossless for valid text and lossy only for unpaired surrogates.

use crate::{StdFs, VFFF_ISSHAREDFILE, VFF_BUFFTOOSMALL, VFF_CURNEDEST, VFF_FILEINUSE};

/// Joins a directory and a file the way the C's `file_exists*` does: a
/// separator is added when the directory does not end in one, and an empty
/// directory becomes the drive root (`\`). On a non-Windows host the root is
/// not meaningful, so callers should pass absolute directories.
fn join(dir: &[u8], file: &[u8]) -> Vec<u8> {
    #[cfg(unix)]
    {
        let mut path = if dir.is_empty() {
            vec![b'/']
        } else {
            dir.to_vec()
        };
        if path.last() != Some(&b'/') {
            path.push(b'/');
        }
        path.extend_from_slice(file);
        path
    }
    #[cfg(windows)]
    {
        let mut path = if dir.is_empty() {
            vec![b'\\']
        } else {
            dir.to_vec()
        };
        if path.last() != Some(&b'\\') {
            path.push(b'\\');
        }
        path.extend_from_slice(file);
        path
    }
}

fn exists(fs: &mut StdFs, path: &[u8]) -> bool {
    fs.file_exists(path)
}

fn exists_exclusive(fs: &mut StdFs, path: &[u8]) -> bool {
    fs.file_exists_exclusive(path)
}

/// Copies at most `capacity - 1` units and always NUL-terminates, like
/// `lstrcpynA/W`, without exceeding either the declared or safe-slice capacity.
fn copy_a(buf: &mut [u8], capacity: u32, value: &[u8]) {
    let capacity = buf.len().min(capacity as usize);
    if capacity == 0 {
        return;
    }
    let n = capacity.saturating_sub(1).min(value.len());
    buf[..n].copy_from_slice(&value[..n]);
    buf[n] = 0;
}

fn copy_w(buf: &mut [u16], capacity: u32, value: &[u16]) {
    let capacity = buf.len().min(capacity as usize);
    if capacity == 0 {
        return;
    }
    let n = capacity.saturating_sub(1).min(value.len());
    buf[..n].copy_from_slice(&value[..n]);
    buf[n] = 0;
}

/// The subset of `SearchPathW(NULL, file, ...)` this port models: the current
/// directory plus the directories the caller supplies. Wine also searches the
/// application directory and `PATH`; those are process-state dependent and are
/// not modeled here.
fn search_path(fs: &mut StdFs, file: &[u8], dirs: &[&[u8]]) -> bool {
    if fs.file_exists(file) {
        return true;
    }
    dirs.iter().any(|dir| exists(fs, &join(dir, file)))
}

/// Result of the filesystem-backed `VerFindFile` calls: the two directory
/// strings the C writes to the caller, plus the accumulated flags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerFindFileFsResult {
    pub current_dir: Vec<u8>,
    pub destination_dir: Vec<u8>,
    pub flags: u32,
}

fn compute(
    fs: &mut StdFs,
    flags: u32,
    filename: Option<&[u8]>,
    windows_dir: &[u8],
    system_dir: &[u8],
    app_dir: Option<&[u8]>,
    wide: bool,
) -> VerFindFileFsResult {
    let shared = flags & VFFF_ISSHAREDFILE != 0;
    let app = app_dir.unwrap_or(b"");
    let mut current_dir: Vec<u8> = Vec::new();
    let destination_dir: Vec<u8> = if shared {
        system_dir.to_vec()
    } else {
        app.to_vec()
    };
    let mut out_flags = 0;

    if let Some(name) = filename {
        if shared {
            let in_system = exists(fs, &join(system_dir, name));
            if in_system {
                current_dir = system_dir.to_vec();
            } else if app_dir.is_some() && exists(fs, &join(app, name)) {
                current_dir = app.to_vec();
                if wide {
                    out_flags |= VFF_CURNEDEST;
                }
            }
            if !wide && !in_system {
                out_flags |= VFF_CURNEDEST;
            }
        } else {
            if exists(fs, &join(app, name)) {
                current_dir = app.to_vec();
            } else if exists(fs, &join(windows_dir, name)) {
                current_dir = windows_dir.to_vec();
                if wide {
                    out_flags |= VFF_CURNEDEST;
                }
            } else if exists(fs, &join(system_dir, name)) {
                current_dir = system_dir.to_vec();
                if wide {
                    out_flags |= VFF_CURNEDEST;
                }
            }

            if !wide {
                if !app.is_empty() {
                    if !exists(fs, &join(app, name)) {
                        out_flags |= VFF_CURNEDEST;
                    }
                } else if search_path(fs, name, &[windows_dir, system_dir]) {
                    out_flags |= VFF_CURNEDEST;
                }
            }
        }
    }

    if let Some(name) = filename {
        let path = join(&current_dir, name);
        let in_use = if wide {
            // W: no existence guard; a failed exclusive open is FILEINUSE.
            !exists_exclusive(fs, &path)
        } else if exists(fs, &path) && !exists_exclusive(fs, &path) {
            true
        } else {
            false
        };
        if in_use {
            out_flags |= VFF_FILEINUSE;
        }
    }

    VerFindFileFsResult {
        current_dir,
        destination_dir,
        flags: out_flags,
    }
}

fn wide_to_utf8(text: &[u16]) -> Vec<u8> {
    let text = &text[..text
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(text.len())];
    let mut out = String::new();
    for unit in char::decode_utf16(text.iter().copied()) {
        match unit {
            Ok(ch) => out.push(ch),
            Err(_) => out.push('\u{fffd}'),
        }
    }
    out.into_bytes()
}

fn utf8_to_wide(text: &[u8]) -> Vec<u16> {
    String::from_utf8_lossy(text).encode_utf16().collect()
}

/// `VerFindFileA` with real lookups and caller buffers.
///
/// `windows_dir` and `system_dir` are the values of `GetWindowsDirectoryA` and
/// `GetSystemDirectoryA`; `app_dir` is the `app_dir` argument (null means the
/// empty string, as in the C). `cur_dir`/`dest` receive the copied strings and
/// the lengths are updated to the required size including the NUL.
#[allow(clippy::too_many_arguments)]
pub fn ver_find_file_a_fs(
    fs: &mut StdFs,
    flags: u32,
    filename: Option<&[u8]>,
    windows_dir: &[u8],
    system_dir: &[u8],
    app_dir: Option<&[u8]>,
    mut cur_dir: Option<&mut [u8]>,
    curdir_len: &mut u32,
    mut dest: Option<&mut [u8]>,
    dest_len: &mut u32,
) -> VerFindFileFsResult {
    let result = compute(fs, flags, filename, windows_dir, system_dir, app_dir, false);
    let mut flags_out = result.flags;

    if let Some(buf) = dest.as_deref_mut() {
        let required = result.destination_dir.len() as u32 + 1;
        if (*dest_len as usize).min(buf.len()) < required as usize {
            flags_out |= VFF_BUFFTOOSMALL;
        }
        copy_a(buf, *dest_len, &result.destination_dir);
        *dest_len = required;
    }
    if let Some(buf) = cur_dir.as_deref_mut() {
        let required = result.current_dir.len() as u32 + 1;
        if (*curdir_len as usize).min(buf.len()) < required as usize {
            flags_out |= VFF_BUFFTOOSMALL;
        }
        copy_a(buf, *curdir_len, &result.current_dir);
        *curdir_len = required;
    }

    VerFindFileFsResult {
        current_dir: result.current_dir,
        destination_dir: result.destination_dir,
        flags: flags_out,
    }
}

/// `VerFindFileW` with real lookups and caller wide buffers.
#[allow(clippy::too_many_arguments)]
pub fn ver_find_file_w_fs(
    fs: &mut StdFs,
    flags: u32,
    filename: Option<&[u16]>,
    windows_dir: &[u16],
    system_dir: &[u16],
    app_dir: Option<&[u16]>,
    mut cur_dir: Option<&mut [u16]>,
    curdir_len: &mut u32,
    mut dest: Option<&mut [u16]>,
    dest_len: &mut u32,
) -> VerFindFileFsResult {
    let filename = filename.map(wide_to_utf8);
    let windows_dir = wide_to_utf8(windows_dir);
    let system_dir = wide_to_utf8(system_dir);
    let app_dir = app_dir.map(wide_to_utf8);
    let result = compute(
        fs,
        flags,
        filename.as_deref(),
        &windows_dir,
        &system_dir,
        app_dir.as_deref(),
        true,
    );

    let mut flags_out = result.flags;
    if let Some(buf) = dest.as_deref_mut() {
        let value = utf8_to_wide(&result.destination_dir);
        let required = value.len() as u32 + 1;
        if (*dest_len as usize).min(buf.len()) < required as usize {
            flags_out |= VFF_BUFFTOOSMALL;
        }
        copy_w(buf, *dest_len, &value);
        *dest_len = required;
    }
    if let Some(buf) = cur_dir.as_deref_mut() {
        let value = utf8_to_wide(&result.current_dir);
        let required = value.len() as u32 + 1;
        if (*curdir_len as usize).min(buf.len()) < required as usize {
            flags_out |= VFF_BUFFTOOSMALL;
        }
        copy_w(buf, *curdir_len, &value);
        *curdir_len = required;
    }

    VerFindFileFsResult {
        current_dir: result.current_dir,
        destination_dir: result.destination_dir,
        flags: flags_out,
    }
}
