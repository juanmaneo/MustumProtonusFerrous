//! The text work behind `storage_item_get_Path` (`package.c`): `GetModuleFileNameW` into a
//! `MAX_PATH` buffer, `PathCchRemoveFileSpec` on it, and `WindowsCreateString` of the result.
//!
//! `PathCchRemoveFileSpec`, `PathCchSkipRoot` and their helpers come from
//! `dlls/kernelbase/path.c`; `GetModuleFileNameW` from `dlls/kernelbase/loader.c` with
//! `LdrGetDllFullName` (`dlls/ntdll/loader.c`) and `RtlCopyUnicodeString`
//! (`dlls/ntdll/rtlstr.c`); `WindowsCreateString` from `dlls/combase/string.c`.
//!
//! Paths are UTF-16 slices. A slice is read up to its first NUL, and reading past its end
//! yields NUL, which is what the C code sees in the terminated buffer.

use crate::com::{hresult_from_win32, Hresult, E_INVALIDARG, S_FALSE, S_OK};

/// `MAX_PATH`, the size of the buffer `storage_item_get_Path` uses.
pub const MAX_PATH: usize = 260;

const BACKSLASH: u16 = b'\\' as u16;
const COLON: u16 = b':' as u16;
const QUESTION: u16 = b'?' as u16;

fn at(path: &[u16], index: usize) -> u16 {
    path.get(index).copied().unwrap_or(0)
}

/// `wcslen`: the length up to the first NUL.
fn wcslen(path: &[u16]) -> usize {
    path.iter().position(|&c| c == 0).unwrap_or(path.len())
}

/// The ntdll `isalpha`, whose table only classifies ASCII letters.
fn is_alpha(c: u16) -> bool {
    u8::try_from(c).is_ok_and(|b| b.is_ascii_alphabetic())
}

/// The ntdll `isxdigit`, whose table only classifies ASCII hex digits.
fn is_xdigit(c: u16) -> bool {
    u8::try_from(c).is_ok_and(|b| b.is_ascii_hexdigit())
}

/// The ntdll `_wcsnicmp` folding: only `A`-`Z` are lowered.
fn fold(c: u16) -> u16 {
    if (u16::from(b'A')..=u16::from(b'Z')).contains(&c) {
        c + 32
    } else {
        c
    }
}

/// `!wcsnicmp(path, prefix, wcslen(prefix))`.
fn starts_with_nocase(path: &[u16], prefix: &str) -> bool {
    prefix
        .bytes()
        .enumerate()
        .all(|(i, b)| fold(at(path, i)) == fold(u16::from(b)))
}

/// `!wcsncmp(path, prefix, wcslen(prefix))`.
fn starts_with(path: &[u16], prefix: &str) -> bool {
    prefix
        .bytes()
        .enumerate()
        .all(|(i, b)| at(path, i) == u16::from(b))
}

fn is_drive_spec(path: &[u16], index: usize) -> bool {
    is_alpha(at(path, index)) && at(path, index + 1) == COLON
}

fn is_prefixed_unc(path: &[u16]) -> bool {
    starts_with_nocase(path, "\\\\?\\UNC\\")
}

fn is_prefixed_disk(path: &[u16]) -> bool {
    starts_with(path, "\\\\?\\") && is_drive_spec(path, 4)
}

/// `\\?\Volume{xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx}`, prefix case-insensitive.
fn is_prefixed_volume(path: &[u16]) -> bool {
    starts_with_nocase(path, "\\\\?\\Volume")
        && (0..=37).all(|i| {
            let c = at(path, 10 + i);
            match i {
                0 => c == u16::from(b'{'),
                9 | 14 | 19 | 24 => c == u16::from(b'-'),
                37 => c == u16::from(b'}'),
                _ => is_xdigit(c),
            }
        })
}

/// `get_next_segment`: the index after the next backslash, or of the terminating NUL.
fn next_segment(path: &[u16], mut index: usize) -> usize {
    while at(path, index) != 0 && at(path, index) != BACKSLASH {
        index += 1;
    }
    if at(path, index) == BACKSLASH {
        index + 1
    } else {
        index
    }
}

/// `get_root_end`: the index of the last character of the root, if there is a root.
fn root_end(path: &[u16]) -> Option<usize> {
    if is_prefixed_volume(path) {
        Some(if at(path, 48) == BACKSLASH { 48 } else { 47 })
    } else if is_prefixed_unc(path) {
        Some(7)
    } else if is_prefixed_disk(path) {
        Some(if at(path, 6) == BACKSLASH { 6 } else { 5 })
    } else if at(path, 0) == BACKSLASH && at(path, 1) == BACKSLASH {
        Some(1)
    } else if at(path, 0) == BACKSLASH {
        Some(0)
    } else if is_drive_spec(path, 0) {
        Some(if at(path, 2) == BACKSLASH { 2 } else { 1 })
    } else {
        None
    }
}

/// `PathCchSkipRoot`: the index just past the root, or `None` where the C function
/// returns `E_INVALIDARG`.
pub fn path_cch_skip_root(path: &[u16]) -> Option<usize> {
    if at(path, 0) == 0
        || (starts_with_nocase(path, "\\\\?")
            && !is_prefixed_volume(path)
            && !is_prefixed_unc(path)
            && !is_prefixed_disk(path))
    {
        return None;
    }
    let mut end = root_end(path)? + 1;
    if is_prefixed_unc(path) {
        end = next_segment(path, end);
        end = next_segment(path, end);
    } else if at(path, 0) == BACKSLASH && at(path, 1) == BACKSLASH && at(path, 2) != QUESTION {
        // Skip the share server; an empty mount point is not skipped.
        end = next_segment(path, end);
        if at(path, end) != BACKSLASH {
            end = next_segment(path, end);
        }
    }
    Some(end)
}

/// `PathCchRemoveFileSpec(path, MAX_PATH)`: cuts `path` at its last backslash past the root.
/// Returns `S_OK` when something was removed and `S_FALSE` when nothing was. `path` is first
/// cut at its first NUL. Returns `E_INVALIDARG` if the resulting terminator would be
/// outside the `MAX_PATH` buffer, matching the C helper's size check.
pub fn path_cch_remove_file_spec(path: &mut Vec<u16>) -> Hresult {
    path.truncate(wcslen(path));
    let mut root = path_cch_skip_root(path).unwrap_or(0);

    // The backslash at the end of UNC and \\* roots is not part of the root here.
    if root > 0
        && at(path, root - 1) == BACKSLASH
        && ((is_prefixed_unc(path) && at(path, 8) != 0)
            || (at(path, 0) == BACKSLASH
                && at(path, 1) == BACKSLASH
                && at(path, 2) != 0
                && at(path, 2) != QUESTION))
    {
        root -= 1;
    }

    let mut last = path
        .iter()
        .enumerate()
        .skip(root)
        .filter(|&(_, &c)| c == BACKSLASH)
        .map(|(i, _)| i)
        .next_back()
        .unwrap_or(root);
    if last > root && at(path, last - 1) == BACKSLASH && at(path, last + 1) != QUESTION {
        last -= 1;
    }
    if last >= MAX_PATH {
        return E_INVALIDARG;
    }
    if at(path, last) == 0 {
        return S_FALSE;
    }
    path.truncate(last);
    S_OK
}

/// What `GetModuleFileNameW(NULL, buffer, MAX_PATH)` leaves in `buffer`, up to its NUL.
/// `full_name` is the main module's full name; a name of `MAX_PATH` units or more is cut to
/// `MAX_PATH - 1` units, because the function then writes a NUL into the last slot.
#[must_use]
pub fn module_file_name_buffer(full_name: &[u16]) -> Vec<u16> {
    let kept = &full_name[..full_name.len().min(MAX_PATH - 1)];
    kept[..wcslen(kept)].to_vec()
}

/// `WindowsCreateString(buffer, wcslen(buffer), out)`. `None` for `out` is a NULL out
/// pointer; an empty string is the NULL `HSTRING`, `None`.
pub fn windows_create_string(buffer: &[u16], out: Option<&mut Option<Vec<u16>>>) -> Hresult {
    let Some(out) = out else {
        return E_INVALIDARG;
    };
    let len = wcslen(buffer);
    *out = (len != 0).then(|| buffer[..len].to_vec());
    S_OK
}

/// `storage_item_get_Path`. `module_file_name` is the main module's full name, or the
/// `GetLastError` code when the loader cannot report it.
///
/// An empty name makes `GetModuleFileNameW` return 0 with a last error of 0, so the method
/// returns `HRESULT_FROM_WIN32(0)`, which is `S_OK`, without writing `value`.
pub fn storage_item_path(
    module_file_name: Result<&[u16], u32>,
    value: Option<&mut Option<Vec<u16>>>,
) -> Hresult {
    let full_name = match module_file_name {
        Ok(name) if !name.is_empty() => name,
        Ok(_) => return hresult_from_win32(0),
        Err(last_error) => return hresult_from_win32(last_error),
    };
    let mut buffer = module_file_name_buffer(full_name);
    // Never fails for a MAX_PATH buffer, so the reference's FAILED check is not reached.
    path_cch_remove_file_spec(&mut buffer);
    windows_create_string(&buffer, value)
}
