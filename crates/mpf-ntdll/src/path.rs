//! Safe model of Wine `dlls/ntdll/path.c`: DOS path classification, DOS device
//! names, `RtlGetFullPathName_UEx` normalization, DOS to NT path conversion,
//! `RtlIsNameLegalDOS8Dot3`, `RtlGetCurrentDirectory_U` and `RtlDosSearchPath_U`.
//!
//! Port notes:
//! - Lengths, offsets, indices and `size` are UTF-16 code units, not bytes. A
//!   `size` is a buffer capacity that includes the terminating NUL, and the
//!   `required` count in [`PathError::BufferTooSmall`] includes it too.
//! - Inputs are read up to their first NUL, as the C string functions do. Reads
//!   past the end yield NUL, so no index can panic.
//! - The process current directory and the `=X:` environment variables are
//!   replaced by the explicit [`CurrentDirectory`] parameter.
//! - [`rtl_dos_search_path`] takes a mandatory fallible existence provider in
//!   place of `RtlDoesFileExists_U`. It searches only the supplied path list;
//!   it neither reads the host filesystem nor supplies a default provider.
//! - `RtlDosPathNameToRelativeNtPathName_U[_WithStatus]` behaves like
//!   `RtlDosPathNameToNtPathName_U` in Wine (it never fills the relative name),
//!   so it maps to [`rtl_dos_path_name_to_nt_path_name`]. `RtlReleaseRelativeName`
//!   is a no-op in Wine and has no counterpart.
//! - BOOLEAN wrappers are replaced by `Result::is_ok` and `Option::is_some`.
//! - `RtlGetFullPathName_UEx` returns the path type through its `type` output.
//!   Here it is [`FullPath::path_type`].
//!
//! # Environment-dependent behavior
//! - Wine's `get_unix_full_path` (`\\\\.\\unix\\...` and `/`-rooted names) uses
//!   `NtOpenFile`/`NtQueryObject` to resolve a Unix name to its NT object path.
//!   [`rtl_get_full_path_name_with_unix_path_mapper`] makes that boundary explicit
//!   and models Wine's retry of the containing directory when the full name misses.
//!   If neither mapping resolves, it falls back to ordinary DOS path handling.
//!
//! # Out of scope
//! - The directory check for device names in DOS to NT conversion
//!   (`is_valid_directory`): needs `NtOpenFile`.
//! - `RtlDoesFileExists_U`: needs filesystem access. Search-path existence
//!   checks are delegated to the caller rather than implemented here.
//! - `RtlSetCurrentDirectory_U`: needs handles and the PEB.
//! - The `CURDIR` output of `RtlDosPathNameToNtPathName_U`: Wine never fills it
//!   (FIXME), so it is omitted.
//! - The OEM output buffer and code-page mapping of `RtlIsNameLegalDOS8Dot3`.
//!
//! # Deviations
//! - Search-provider errors are preserved as [`DosSearchError::Lookup`] instead
//!   of being collapsed to a missing file as `RtlDoesFileExists_U` does in Wine.
//! - A global-prefix name whose NT form does not fit the 16-bit `UNICODE_STRING`
//!   length returns [`PathError::NameTooLong`]. Wine silently truncates the length.
//! - Device names are not checked for an existing parent directory, so
//!   `C:\nonexistent\nul` converts to `\??\NUL`. Wine returns
//!   `STATUS_OBJECT_NAME_INVALID` there.
//! - An `=X:` value is used without checking that the directory exists. Wine
//!   has the same FIXME.
//! - `collapse_path` clamps its start index to the path length. Wine reads past
//!   the NUL when the current directory is empty.
//! - `get_current_directory` trims a current directory that is a single `\`
//!   to empty. Wine reads index -1 in that case.
//! - `RtlIsNameLegalDOS8Dot3` treats each unit as one byte. Wine converts to the
//!   OEM code page first, and characters it cannot map become `?`, which is
//!   illegal there. Here non-ASCII units above 0xFF are never illegal. 0xE5 is
//!   illegal, as in Wine's byte table.

use crate::ntstatus::{NtStatus, STATUS_BUFFER_TOO_SMALL, STATUS_OBJECT_NAME_INVALID};
use crate::unicode::{rtl_upcase_unicode_char, WideString};
use std::fmt;

const SEP: u16 = b'\\' as u16;
const SLASH: u16 = b'/' as u16;
const DOT: u16 = b'.' as u16;
const COLON: u16 = b':' as u16;
const QUESTION: u16 = b'?' as u16;
const SPACE: u16 = b' ' as u16;
const NUL: u16 = 0;

/// `MAX_NT_PATH_LENGTH` from Wine `dlls/ntdll/ntdll_misc.h`.
const MAX_NT_PATH_LENGTH: u32 = 277;
/// Largest byte count that fits the 16-bit `UNICODE_STRING` length (`MAXWORD`).
const MAX_NAME_BYTES: usize = 0xFFFF;
/// Bytes that are illegal in an 8.3 name, from `RtlIsNameLegalDOS8Dot3`.
const ILLEGAL_83: &[u8] = b"*?<>|\"+=,;[]:/\\\xE5";
const MAX_83_UNITS: usize = 12;

/// Path classification, Wine's `RTL_PATH_TYPE` without `RtlPathTypeUnknown`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathType {
    /// `\foo`: rooted on the current drive or share.
    Rooted,
    /// `\\server\share`.
    UncAbsolute,
    /// `c:\foo`.
    DriveAbsolute,
    /// `c:foo`: relative to the current directory of drive `c:`.
    DriveRelative,
    /// `foo`.
    Relative,
    /// `\\.\foo` or `\\?\foo`.
    LocalDevice,
    /// `\\.` or `\\?` on their own.
    RootLocalDevice,
}

/// A DOS device name found inside a DOS path, from [`rtl_is_dos_device_name`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DosDeviceName {
    /// Index of the first unit of the device name.
    pub offset: usize,
    /// Length of the device name in units, without trailing spaces or extension.
    pub len: usize,
}

/// A normalized path, from [`rtl_get_full_path_name`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FullPath {
    /// The normalized path, without a NUL terminator.
    pub path: WideString,
    /// Index of the file name inside `path`. `None` for device names and for
    /// paths without a file name.
    pub file_part: Option<usize>,
    /// Path type of the input name.
    pub path_type: PathType,
}

/// An NT path, from [`rtl_dos_path_name_to_nt_path_name`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NtPath {
    /// The NT path, without a NUL terminator. It starts with `\??\`.
    pub path: WideString,
    /// Index of the file name inside `path`, if there is one.
    pub file_part: Option<usize>,
}

/// A name that is legal as an 8.3 name, from [`rtl_is_name_legal_dos_8_dot_3`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dos83Name {
    /// The name contains embedded spaces (Wine's `spaces` output).
    pub has_spaces: bool,
}

/// The current directory, which every relative-path rule reads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CurrentDirectory {
    /// The DOS current directory, for example `C:\windows\`.
    pub dos_path: WideString,
    /// Values of the `=X:` environment variables as `(drive letter, directory)`.
    /// Drive letters match case-insensitively.
    pub drive_dirs: Vec<(u16, WideString)>,
}

/// Failure of a path conversion. [`PathError::status`] gives the NTSTATUS that
/// ntdll returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathError {
    /// The name is empty or consists only of spaces.
    EmptyName,
    /// The NT form does not fit the 16-bit `UNICODE_STRING` length.
    NameTooLong,
    /// The buffer capacity `size` cannot hold the result. `required` includes the NUL.
    BufferTooSmall { required: usize },
}

impl PathError {
    /// The NTSTATUS that ntdll returns for this error.
    pub fn status(self) -> NtStatus {
        match self {
            Self::EmptyName | Self::NameTooLong => STATUS_OBJECT_NAME_INVALID,
            Self::BufferTooSmall { .. } => STATUS_BUFFER_TOO_SMALL,
        }
    }
}

impl fmt::Display for PathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => write!(f, "path name is empty"),
            Self::NameTooLong => write!(f, "path name does not fit the 16-bit length"),
            Self::BufferTooSmall { required } => {
                write!(f, "buffer too small: {required} units required")
            }
        }
    }
}

impl std::error::Error for PathError {}

/// Failure of [`rtl_dos_search_path`], retaining either the provider's error or
/// the normalization error for the first candidate reported as existing.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DosSearchError<E> {
    /// The existence provider failed; no later candidates were checked.
    Lookup(E),
    /// The first existing candidate could not be normalized into the capacity.
    Path(PathError),
}

impl<E: fmt::Display> fmt::Display for DosSearchError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lookup(error) => write!(f, "DOS search path lookup failed: {error}"),
            Self::Path(error) => write!(f, "DOS search path normalization failed: {error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for DosSearchError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Lookup(error) => Some(error),
            Self::Path(error) => Some(error),
        }
    }
}

/// Mirrors `RtlDetermineDosPathNameType_U`.
pub fn rtl_determine_dos_path_name_type(path: &[u16]) -> PathType {
    determine(c_units(path))
}

/// Mirrors `RtlIsDosDeviceName_U`. Returns `None` where Wine returns 0.
///
/// The offset and length are in units. Wine returns them in bytes.
pub fn rtl_is_dos_device_name(dos_name: &[u16]) -> Option<DosDeviceName> {
    dos_device_name_span(c_units(dos_name)).map(|(offset, name)| DosDeviceName {
        offset,
        len: name.len(),
    })
}

/// Mirrors `RtlGetFullPathName_UEx` (and `RtlGetFullPathName_U`).
///
/// `size` is the buffer capacity in units, including the NUL.
///
/// # Errors
///
/// - [`PathError::EmptyName`] if `name` is empty or only spaces.
/// - [`PathError::BufferTooSmall`] if the normalized path plus its NUL does not
///   fit in `size`. `required` is that length plus one.
pub fn rtl_get_full_path_name(
    name: &[u16],
    size: usize,
    cd: &CurrentDirectory,
) -> Result<FullPath, PathError> {
    rtl_get_full_path_name_with_unix_path_mapper(name, size, cd, |_| None)
}

/// Mirrors `RtlGetFullPathName_UEx`, with the Unix path lookup supplied by the caller.
///
/// Wine calls `get_unix_full_path` for names beginning with `/` and for
/// `\\\\.\\unix` followed by either separator. The helper opens the Unix name
/// and queries the resulting NT object name, so this API leaves those
/// environment-dependent operations to `map_unix_path`. The callback receives the
/// NUL-free Unix path in UTF-16 units: the complete name for slash-rooted
/// inputs, or the suffix beginning at the separator after `unix` for device
/// inputs. It returns the full mapped path as Wine would expose it, or `None`
/// when resolution fails. After a miss, Wine retries the containing directory
/// (when it is beyond the Unix root); if that maps, this function appends the
/// final separator and component. If both lookups miss, it falls through to
/// ordinary DOS path handling. The special `unix` prefix comparison is
/// case-sensitive, matching Wine 11.22.
///
/// `size` is the output buffer capacity in UTF-16 units, including the NUL.
/// A mapped result is returned as-is because Wine's object query has already
/// resolved the filesystem path; ordinary path collapsing is not applied to it.
///
/// # Errors
///
/// Returns [`PathError::EmptyName`] for an empty or all-space input, or
/// [`PathError::BufferTooSmall`] when the selected output path plus its NUL does
/// not fit in `size`.
pub fn rtl_get_full_path_name_with_unix_path_mapper<F>(
    name: &[u16],
    size: usize,
    cd: &CurrentDirectory,
    mut map_unix_path: F,
) -> Result<FullPath, PathError>
where
    F: FnMut(&[u16]) -> Option<WideString>,
{
    let resolved = resolve_with_unix_path_mapper(name, cd, &mut map_unix_path)?;
    check_capacity(resolved.path.len(), size)?;
    Ok(FullPath {
        path: WideString::from_slice(&resolved.path),
        file_part: resolved.file_part,
        path_type: resolved.path_type,
    })
}

/// Mirrors `RtlDosPathNameToNtPathName_U_WithStatus`, the `cd` output excepted.
///
/// # Errors
///
/// - [`PathError::EmptyName`] if the name is empty or only spaces.
/// - [`PathError::NameTooLong`] if the NT path does not fit the 16-bit length.
pub fn rtl_dos_path_name_to_nt_path_name(
    dos_path: &[u16],
    cd: &CurrentDirectory,
) -> Result<NtPath, PathError> {
    let text = c_units(dos_path);
    if is_global_prefix(text) {
        check_name_length(text.len() + 1)?;
        let mut path = ascii(r"\??\");
        path.extend(text.iter().skip(4).copied());
        let file_part = last_separator_file_part(&path);
        return Ok(NtPath {
            path: WideString::from_slice(&path),
            file_part,
        });
    }

    let resolved = resolve(text, cd)?;
    check_name_length(resolved.path.len() + 9)?;
    let (prefix, skip) = match determine(&resolved.path) {
        PathType::UncAbsolute => (r"\??\UNC\", 2),
        PathType::LocalDevice => (r"\??\", 4),
        _ => (r"\??\", 0),
    };
    let mut path = ascii(prefix);
    let prefix_len = path.len();
    path.extend(resolved.path.iter().skip(skip).copied());
    // The file name never starts before the skipped `\\server` or `\\.\` prefix,
    // so this always yields a value. The checked form keeps the arithmetic safe.
    let file_part = resolved
        .file_part
        .and_then(|index| index.checked_sub(skip))
        .map(|rel| prefix_len + rel);
    Ok(NtPath {
        path: WideString::from_slice(&path),
        file_part,
    })
}

/// Models `RtlDosSearchPath_U` using an explicit existence provider.
///
/// For a relative `search`, tries the semicolon-separated `paths` in order.
/// Empty components search the current directory, but an empty list and the
/// empty component after a final semicolon add no candidates. A backslash is
/// appended to a nonempty component unless it already ends in a backslash
/// (a forward slash does not suppress it). Quotes and spaces are literal.
/// `extension` is appended verbatim only if `search` contains no dot anywhere,
/// including its directory components. Non-relative names, including `C:foo`,
/// are checked once without the list or extension.
///
/// `exists` receives each unnormalized, NUL-free DOS candidate. It must perform
/// the existence check in the same directory context as `cd`; it may report
/// directories as existing, as Wine does. `Ok(false)` continues the search.
/// The first `Ok(true)` candidate is normalized with [`rtl_get_full_path_name`]
/// and returned, without checking later candidates. `Ok(None)` means no match.
/// The returned path type describes that candidate, not the original `search`.
/// Inputs stop at their first NUL. `size` counts UTF-16 units including the NUL.
/// No host filesystem, environment, implicit current-directory search, or
/// `PATH`/`PATHEXT` lookup is provided.
///
/// # Errors
///
/// - [`DosSearchError::Lookup`] preserves an error from `exists` and stops.
/// - [`DosSearchError::Path`] preserves a normalization error for the first
///   existing candidate, including [`PathError::BufferTooSmall`]. A provider
///   reporting an empty or all-space candidate as existing can also cause
///   [`PathError::EmptyName`].
#[must_use = "inspect the search result or the lookup error"]
pub fn rtl_dos_search_path<E: std::error::Error + 'static>(
    paths: &[u16],
    search: &[u16],
    extension: Option<&[u16]>,
    size: usize,
    cd: &CurrentDirectory,
    mut exists: impl FnMut(&[u16]) -> Result<bool, E>,
) -> Result<Option<FullPath>, DosSearchError<E>> {
    for candidate in search_path_candidates(paths, search, extension) {
        if exists(&candidate).map_err(DosSearchError::Lookup)? {
            return rtl_get_full_path_name(&candidate, size, cd)
                .map(Some)
                .map_err(DosSearchError::Path);
        }
    }
    Ok(None)
}

/// Mirrors `RtlGetCurrentDirectory_U`. The result is the directory with its
/// trailing separator removed, unless the separator follows a drive letter.
///
/// `size` is the buffer capacity in units, including the NUL.
///
/// # Errors
///
/// [`PathError::BufferTooSmall`] if the directory plus its NUL does not fit in `size`.
pub fn rtl_get_current_directory(
    cd: &CurrentDirectory,
    size: usize,
) -> Result<WideString, PathError> {
    let text = c_units(cd.dos_path.as_slice());
    let mut len = text.len();
    let trailing_sep = len > 0 && unit(text, len - 1) == SEP;
    let drive_root = len >= 2 && unit(text, len - 2) == COLON;
    if trailing_sep && !drive_root {
        len -= 1;
    }
    check_capacity(len, size)?;
    Ok(WideString::from_slice(&text[..len]))
}

/// Mirrors `RtlGetLongestNtPathLength`.
pub fn rtl_get_longest_nt_path_length() -> u32 {
    MAX_NT_PATH_LENGTH
}

/// Mirrors `RtlIsNameLegalDOS8Dot3`, returning `None` where Wine returns FALSE.
///
/// Only legality and the `spaces` output are modeled. See the module-level
/// deviations for the OEM mapping.
pub fn rtl_is_name_legal_dos_8_dot_3(name: &[u16]) -> Option<Dos83Name> {
    let len = name.len();
    if len > MAX_83_UNITS {
        return None;
    }
    if name.first() == Some(&DOT) {
        let legal = len == 1 || (len == 2 && unit(name, 1) == DOT);
        return legal.then_some(Dos83Name { has_spaces: false });
    }

    let mut dot = None;
    let mut has_spaces = false;
    for (index, &c) in name.iter().enumerate() {
        if c == SPACE {
            if index == 0 || index == len - 1 || unit(name, index + 1) == DOT {
                return None;
            }
            has_spaces = true;
        } else if c == DOT {
            if dot.is_some() {
                return None;
            }
            dot = Some(index);
        } else if is_illegal_83_unit(c) {
            return None;
        }
    }

    let legal = match dot {
        None => len <= 8,
        Some(dot_index) => dot_index <= 8 && len - dot_index <= 4 && dot_index != len - 1,
    };
    legal.then_some(Dos83Name { has_spaces })
}

// Wine 11.22 dlls/ntdll/path.c, RtlDosSearchPath_U: lookup happens before
// normalization, so candidates retain quotes, spaces and mixed separators.
fn search_path_candidates<'a>(
    paths: &'a [u16],
    search: &'a [u16],
    extension: Option<&'a [u16]>,
) -> impl Iterator<Item = Vec<u16>> + 'a {
    let search_name = c_units(search);
    let direct = determine(search_name) != PathType::Relative;
    let mut direct_name = direct.then_some(search_name);
    let mut remaining_paths = c_units(paths);
    let suffix = extension
        .filter(|_| !search_name.contains(&DOT))
        .map(c_units);

    std::iter::from_fn(move || {
        if direct {
            return direct_name.take().map(<[u16]>::to_vec);
        }
        if remaining_paths.is_empty() {
            return None;
        }
        let end = remaining_paths
            .iter()
            .position(|&c| c == u16::from(b';'))
            .unwrap_or(remaining_paths.len());
        let mut candidate = remaining_paths[..end].to_vec();
        remaining_paths = if end < remaining_paths.len() {
            &remaining_paths[end + 1..]
        } else {
            &[]
        };
        if !candidate.is_empty() && candidate.last() != Some(&SEP) {
            candidate.push(SEP);
        }
        candidate.extend_from_slice(search_name);
        if let Some(file_extension) = suffix {
            candidate.extend_from_slice(file_extension);
        }
        Some(candidate)
    })
}

struct Resolved {
    path: Vec<u16>,
    path_type: PathType,
    file_part: Option<usize>,
}

/// The shared `RtlGetFullPathName_UEx` steps: device names, joining, collapsing.
fn resolve(name: &[u16], cd: &CurrentDirectory) -> Result<Resolved, PathError> {
    resolve_with_unix_path_mapper(name, cd, &mut |_| None)
}

fn resolve_with_unix_path_mapper<F>(
    name: &[u16],
    cd: &CurrentDirectory,
    map_unix_path: &mut F,
) -> Result<Resolved, PathError>
where
    F: FnMut(&[u16]) -> Option<WideString>,
{
    let text = c_units(name);
    if text.iter().all(|&c| c == SPACE) {
        return Err(PathError::EmptyName);
    }
    let path_type = determine(text);
    if let Some((_, device)) = dos_device_name_span(text) {
        let mut path = ascii(r"\\.\");
        path.extend_from_slice(device);
        return Ok(Resolved {
            path,
            path_type,
            file_part: None,
        });
    }

    if let Some(unix_name) = unix_path_for_full_path(text, path_type) {
        let mapped_path = map_unix_path(unix_name).or_else(|| {
            let (parent, suffix) = unix_path_parent(unix_name)?;
            let mapped_parent = map_unix_path(parent)?;
            let mut path = c_units(mapped_parent.as_slice()).to_vec();
            path.extend(suffix.iter().map(|&c| if c == SLASH { SEP } else { c }));
            Some(WideString::from_slice(&path))
        });
        if let Some(mapped_path) = mapped_path {
            let path = c_units(mapped_path.as_slice()).to_vec();
            let file_part = file_part_index(&path);
            return Ok(Resolved {
                path,
                path_type,
                file_part,
            });
        }
    }

    let (mut path, mark) = join(text, path_type, cd);
    collapse_path(&mut path, mark);
    if path.is_empty() {
        return Err(PathError::EmptyName);
    }
    let file_part = file_part_index(&path);
    Ok(Resolved {
        path,
        path_type,
        file_part,
    })
}

/// Returns the parent Unix path and unresolved final suffix for Wine's fallback
/// open in `get_unix_full_path`. Wine retries only when the parent lies beyond
/// the `\\??\\unix\\` root (its `i > 9` check).
fn unix_path_parent(text: &[u16]) -> Option<(&[u16], &[u16])> {
    let suffix_start = text.iter().rposition(|&c| is_sep(c))?;
    let mut parent_end = suffix_start;
    while parent_end > 0 && is_sep(unit(text, parent_end - 1)) {
        parent_end -= 1;
    }
    if parent_end <= 2 {
        return None;
    }
    Some((&text[..parent_end], &text[suffix_start..]))
}

/// Returns the Unix path passed to `get_unix_full_path`, when Wine dispatches it.
fn unix_path_for_full_path(text: &[u16], path_type: PathType) -> Option<&[u16]> {
    match path_type {
        PathType::LocalDevice
            if unit(text, 4) == u16::from(b'u')
                && unit(text, 5) == u16::from(b'n')
                && unit(text, 6) == u16::from(b'i')
                && unit(text, 7) == u16::from(b'x')
                && is_sep(unit(text, 8)) =>
        {
            Some(&text[8..])
        }
        PathType::Rooted if unit(text, 0) == SLASH => Some(text),
        _ => None,
    }
}

fn determine(text: &[u16]) -> PathType {
    if is_sep(unit(text, 0)) {
        determine_separator_path(text)
    } else if unit(text, 0) == NUL || unit(text, 1) != COLON {
        PathType::Relative
    } else if is_sep(unit(text, 2)) {
        PathType::DriveAbsolute
    } else {
        PathType::DriveRelative
    }
}

fn determine_separator_path(text: &[u16]) -> PathType {
    if !is_sep(unit(text, 1)) {
        return PathType::Rooted;
    }
    let third = unit(text, 2);
    if third != DOT && third != QUESTION {
        return PathType::UncAbsolute;
    }
    let fourth = unit(text, 3);
    if is_sep(fourth) {
        return PathType::LocalDevice;
    }
    if fourth != NUL {
        return PathType::UncAbsolute;
    }
    PathType::RootLocalDevice
}

/// Returns the offset and the name of a DOS device name in `text`, as
/// `RtlIsDosDeviceName_U` finds it.
fn dos_device_name_span(text: &[u16]) -> Option<(usize, &[u16])> {
    let scan_from = match determine(text) {
        PathType::UncAbsolute => return None,
        PathType::LocalDevice => {
            return text
                .get(4..)
                .filter(|_| matches_ci(text, r"\\.\CON"))
                .map(|name| (4, name));
        }
        PathType::DriveAbsolute | PathType::DriveRelative => 2,
        _ => 0,
    };

    let name_start = text
        .iter()
        .rposition(|&c| is_sep(c))
        .filter(|&sep| sep >= scan_from)
        .map_or(scan_from, |sep| sep + 1);
    let after = text.get(name_start..).unwrap_or(&[]);
    let name_len = after
        .iter()
        .position(|&c| c == DOT || c == COLON)
        .unwrap_or(after.len());
    let mut name = &after[..name_len];
    while let Some((&SPACE, rest)) = name.split_last() {
        name = rest;
    }

    if is_device_word(name) {
        Some((name_start, name))
    } else {
        None
    }
}

fn is_device_word(name: &[u16]) -> bool {
    match name.len() {
        3 => ["AUX", "CON", "NUL", "PRN"]
            .iter()
            .any(|word| matches_ci(name, word)),
        4 => {
            (starts_with_ci(name, "COM") || starts_with_ci(name, "LPT"))
                && name
                    .last()
                    .is_some_and(|&c| (u16::from(b'1')..=u16::from(b'9')).contains(&c))
        }
        6 => matches_ci(name, "CONIN$"),
        7 => matches_ci(name, "CONOUT$"),
        _ => false,
    }
}

/// Joins `text` onto the directory that `path_type` makes it relative to. It
/// returns the joined path and the index where `collapse_path` starts.
fn join(text: &[u16], path_type: PathType, cd: &CurrentDirectory) -> (Vec<u16>, usize) {
    let cwd = c_units(cd.dos_path.as_slice());
    let drive = unit(text, 0);
    let (prefix, skip, mark) = match path_type {
        PathType::UncAbsolute => (Vec::new(), 0, skip_unc_prefix(text)),
        PathType::LocalDevice => (Vec::new(), 0, 4),
        PathType::DriveAbsolute => (vec![drive], 1, 3),
        PathType::DriveRelative if eq_ci(unit(cwd, 0), drive) && unit(cwd, 1) == COLON => {
            current_directory_prefix(cwd, 2)
        }
        PathType::DriveRelative => (drive_prefix(cd, drive), 2, 3),
        PathType::Relative => current_directory_prefix(cwd, 0),
        PathType::Rooted => rooted_prefix(cwd),
        PathType::RootLocalDevice => (ascii(r"\\.\"), 3, 4),
    };
    let mut path = prefix;
    path.extend(text.iter().skip(skip).copied());
    (path, mark)
}

fn current_directory_prefix(cwd: &[u16], skip: usize) -> (Vec<u16>, usize, usize) {
    let mark = if unit(cwd, 1) == COLON {
        3
    } else {
        skip_unc_prefix(cwd)
    };
    (cwd.to_vec(), skip, mark)
}

fn rooted_prefix(cwd: &[u16]) -> (Vec<u16>, usize, usize) {
    if unit(cwd, 1) == COLON {
        (vec![unit(cwd, 0), COLON], 0, 3)
    } else {
        let end = skip_unc_prefix(cwd);
        (cwd.iter().take(end).copied().collect(), 0, end)
    }
}

fn drive_prefix(cd: &CurrentDirectory, drive: u16) -> Vec<u16> {
    match drive_dir(cd, drive) {
        Some(dir) => {
            let mut prefix = dir.to_vec();
            prefix.push(SEP);
            prefix
        }
        None => vec![drive, COLON, SEP],
    }
}

fn drive_dir(cd: &CurrentDirectory, drive: u16) -> Option<&[u16]> {
    cd.drive_dirs
        .iter()
        .find(|(letter, _)| eq_ci(*letter, drive))
        .map(|(_, dir)| c_units(dir.as_slice()))
}

/// Mirrors `collapse_path`. Converts `/` to `\`, removes duplicate separators,
/// and resolves `.` and `..` components at or after `requested_mark`.
fn collapse_path(path: &mut Vec<u16>, requested_mark: usize) {
    let mark = requested_mark.min(path.len());
    for c in path.iter_mut() {
        if *c == SLASH {
            *c = SEP;
        }
    }

    let start = mark.max(1).min(path.len());
    let mut collapsed = path[..start].to_vec();
    for &c in &path[start..] {
        if c != SEP || collapsed.last() != Some(&SEP) {
            collapsed.push(c);
        }
    }
    *path = collapsed;

    let mut pos = mark;
    while pos < path.len() {
        if path[pos] == DOT {
            let next = unit(path, pos + 1);
            if next == SEP {
                path.drain(pos..pos + 2);
                continue;
            }
            if next == NUL {
                if pos > mark {
                    pos -= 1;
                }
                path.truncate(pos);
                continue;
            }
            if next == DOT && unit(path, pos + 2) == SEP {
                let after = pos + 3;
                pos = previous_component(path, pos, mark);
                path.drain(pos..after);
                continue;
            }
            if next == DOT && unit(path, pos + 2) == NUL {
                let mut back = previous_component(path, pos, mark);
                if back > mark {
                    back -= 1;
                }
                path.truncate(back);
                pos = back;
                continue;
            }
        }

        while pos < path.len() && path[pos] != SEP {
            pos += 1;
        }
        if unit(path, pos) == SEP {
            // The separator moves left over the removed dot, so `pos` already
            // points past it.
            if pos > mark && path[pos - 1] == DOT {
                path.remove(pos - 1);
            } else {
                pos += 1;
            }
        }
    }

    while pos > mark && matches!(path[pos - 1], SPACE | DOT) {
        pos -= 1;
    }
    path.truncate(pos);
}

/// Steps back from `pos` to the start of the previous component, not going
/// below `mark`. Mirrors the `..` handling in `collapse_path`.
fn previous_component(path: &[u16], pos: usize, mark: usize) -> usize {
    if pos <= mark {
        return pos;
    }
    let mut back = pos - 1;
    while back > mark && unit(path, back - 1) != SEP {
        back -= 1;
    }
    back
}

/// Mirrors `skip_unc_prefix`: the index just past `\\share\dir\`.
fn skip_unc_prefix(text: &[u16]) -> usize {
    let mut index = 2;
    while unit(text, index) != NUL && !is_sep(unit(text, index)) {
        index += 1;
    }
    while is_sep(unit(text, index)) {
        index += 1;
    }
    while unit(text, index) != NUL && !is_sep(unit(text, index)) {
        index += 1;
    }
    while is_sep(unit(text, index)) {
        index += 1;
    }
    index.min(text.len())
}

fn is_global_prefix(text: &[u16]) -> bool {
    text.starts_with(&[SEP, SEP, QUESTION, SEP])
        || (text.starts_with(&[SEP, QUESTION, QUESTION, SEP]) && text.len() > 4)
        || matches_ci(text, r"\\.\CON")
}

/// Index of the file name, if it lies past the `\\server\` or `\\.\` prefix.
fn file_part_index(path: &[u16]) -> Option<usize> {
    last_separator_file_part(path).filter(|&start| start >= 3)
}

fn last_separator_file_part(path: &[u16]) -> Option<usize> {
    let sep = path.iter().rposition(|&c| c == SEP)?;
    let start = sep + 1;
    (start < path.len()).then_some(start)
}

fn check_capacity(len: usize, size: usize) -> Result<(), PathError> {
    let required = len + 1;
    if required > size {
        Err(PathError::BufferTooSmall { required })
    } else {
        Ok(())
    }
}

fn check_name_length(units: usize) -> Result<(), PathError> {
    if units.saturating_mul(2) > MAX_NAME_BYTES {
        Err(PathError::NameTooLong)
    } else {
        Ok(())
    }
}

fn is_illegal_83_unit(c: u16) -> bool {
    c == NUL || u8::try_from(c).is_ok_and(|byte| ILLEGAL_83.contains(&byte))
}

fn is_sep(c: u16) -> bool {
    c == SEP || c == SLASH
}

/// The unit at `index`, or NUL past the end, as the C reads it.
fn unit(text: &[u16], index: usize) -> u16 {
    text.get(index).copied().unwrap_or(NUL)
}

/// The text before its first NUL.
fn c_units(text: &[u16]) -> &[u16] {
    let len = text.iter().position(|&c| c == NUL).unwrap_or(text.len());
    &text[..len]
}

fn eq_ci(a: u16, b: u16) -> bool {
    rtl_upcase_unicode_char(a) == rtl_upcase_unicode_char(b)
}

/// Case-insensitive match of the whole `text` against an ASCII `word`.
fn matches_ci(text: &[u16], word: &str) -> bool {
    text.len() == word.len()
        && text
            .iter()
            .zip(word.bytes())
            .all(|(&c, byte)| eq_ci(c, u16::from(byte)))
}

fn starts_with_ci(text: &[u16], word: &str) -> bool {
    text.get(..word.len())
        .is_some_and(|head| matches_ci(head, word))
}

fn ascii(text: &str) -> Vec<u16> {
    text.bytes().map(u16::from).collect()
}
