//! Bounded path extraction from Wine's ANSI filesystem PIDL subset.

use std::error::Error;
use std::fmt;
use std::io;

use crate::il_get_size;

/// Buffer capacity used by Wine's `SHGetPathFromIDListA`, including the NUL.
pub const SH_GET_PATH_FROM_ID_LIST_A_MAX_PATH: usize = 260;

const DRIVE_TYPES: [u8; 4] = [0x23, 0x25, 0x29, 0x2f];

/// Failure to extract a bounded path from the supported ANSI filesystem PIDL subset.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PidlPathError {
    /// Item lengths are malformed, truncated, or lack a two-byte terminator.
    InvalidPidl,
    /// The desktop PIDL requires shell state to resolve its directory path.
    DesktopPidl,
    /// The first item must be a drive item, but has another type.
    ExpectedDrive {
        /// The first item's type byte.
        item_type: u8,
    },
    /// The drive item's declared size does not include the complete `DriveStruct`.
    TruncatedDrive {
        /// The item's declared byte size, including its `cb` header.
        size: usize,
    },
    /// The drive string is not an ASCII letter followed by a colon and backslash.
    InvalidDrive,
    /// A later item is not an ordinary ANSI filesystem name item.
    UnsupportedItemType {
        /// The unsupported item's type byte.
        item_type: u8,
    },
    /// A filesystem item is too short to contain its fixed `FileStruct` fields.
    TruncatedFileItem {
        /// The item's declared byte size, including its `cb` header.
        size: usize,
    },
    /// A filesystem item's long name has no NUL within the declared item.
    UnterminatedFileName,
    /// A name is empty, dot-relative, or contains a path delimiter or drive colon.
    InvalidPathComponent,
    /// The path plus its NUL terminator would exceed the 260-byte output limit.
    PathTooLong,
}

impl PidlPathError {
    /// Returns `Unsupported` for item types outside the subset, `InvalidInput`
    /// for desktop paths or overlong output, and `InvalidData` for malformed PIDLs.
    #[must_use]
    pub fn kind(&self) -> io::ErrorKind {
        match self {
            Self::ExpectedDrive { .. } | Self::UnsupportedItemType { .. } => {
                io::ErrorKind::Unsupported
            }
            Self::DesktopPidl | Self::PathTooLong => io::ErrorKind::InvalidInput,
            Self::InvalidPidl
            | Self::TruncatedDrive { .. }
            | Self::InvalidDrive
            | Self::TruncatedFileItem { .. }
            | Self::UnterminatedFileName
            | Self::InvalidPathComponent => io::ErrorKind::InvalidData,
        }
    }

    /// Returns `None`: path extraction does not call OS services.
    #[must_use]
    pub fn raw_os_error(&self) -> Option<i32> {
        None
    }
}

impl fmt::Display for PidlPathError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPidl => formatter.write_str("invalid or unterminated PIDL"),
            Self::DesktopPidl => formatter.write_str("desktop PIDL path requires shell state"),
            Self::ExpectedDrive { item_type } => {
                write!(
                    formatter,
                    "expected a drive PIDL item, got {item_type:#04x}"
                )
            }
            Self::TruncatedDrive { size } => {
                write!(formatter, "truncated drive PIDL item of {size} bytes")
            }
            Self::InvalidDrive => formatter.write_str("invalid ANSI drive-root PIDL item"),
            Self::UnsupportedItemType { item_type } => {
                write!(
                    formatter,
                    "unsupported path PIDL item type {item_type:#04x}"
                )
            }
            Self::TruncatedFileItem { size } => {
                write!(formatter, "truncated filesystem PIDL item of {size} bytes")
            }
            Self::UnterminatedFileName => formatter.write_str("unterminated PIDL long file name"),
            Self::InvalidPathComponent => formatter.write_str("invalid PIDL path component"),
            Self::PathTooLong => write!(
                formatter,
                "PIDL path exceeds the {SH_GET_PATH_FROM_ID_LIST_A_MAX_PATH}-byte output limit"
            ),
        }
    }
}

impl Error for PidlPathError {}

/// Builds a NUL-terminated ANSI path from a drive-rooted filesystem PIDL.
///
/// This supports a first-item Wine `PT_DRIVE`/`PT_DRIVE1`/`PT_DRIVE2`/`PT_DRIVE3`
/// (`0x23`, `0x2f`, `0x25`, `0x29`) `DriveStruct` followed by zero or more ANSI
/// `PT_FOLDER1`, `PT_FOLDER`, or `PT_VALUE` (`0x30`, `0x31`, `0x32`) `FileStruct`
/// items. The drive field must contain an ASCII letter, colon, backslash, and
/// NUL; each later item's long name is read from offset 14 and must be NUL-
/// terminated inside that item's declared size. Components are joined using
/// backslashes, with no trailing separator added.
///
/// Input name bytes are preserved unchanged. No code-page conversion, shell
/// binding, filesystem access, alias resolution, or existence check is performed.
/// The returned vector includes its NUL terminator and is at most
/// [`SH_GET_PATH_FROM_ID_LIST_A_MAX_PATH`] bytes: at most 259 path bytes plus
/// the terminator, matching Wine's fixed `MAX_PATH` buffer capacity. Bytes after
/// the first PIDL terminator are ignored. The desktop PIDL, drive-relative or
/// virtual/network PIDLs, Unicode items, and non-filesystem items are outside
/// this supported subset.
///
/// For safe component-wise composition, empty names, `.`/`..`, and names
/// containing a slash, backslash, or colon are rejected rather than interpreted
/// as path syntax.
///
/// # Errors
///
/// Returns [`PidlPathError`] for malformed PIDLs, unsupported item layouts,
/// invalid drive roots or components, or paths that cannot fit in the bounded
/// output.
pub fn sh_get_path_from_id_list_a(pidl: &[u8]) -> Result<Vec<u8>, PidlPathError> {
    let pidl_size = il_get_size(pidl).ok_or(PidlPathError::InvalidPidl)?;
    let root_size = read_item_size(pidl, 0).ok_or(PidlPathError::InvalidPidl)?;
    if root_size == 0 {
        return Err(PidlPathError::DesktopPidl);
    }

    let root = pidl.get(..root_size).ok_or(PidlPathError::InvalidPidl)?;
    let root_type = *root
        .get(2)
        .ok_or(PidlPathError::TruncatedDrive { size: root_size })?;
    if !DRIVE_TYPES.contains(&root_type) {
        return Err(PidlPathError::ExpectedDrive {
            item_type: root_type,
        });
    }
    if root_size < 25 {
        return Err(PidlPathError::TruncatedDrive { size: root_size });
    }

    let drive_field = root.get(3..23).ok_or(PidlPathError::InvalidPidl)?;
    let drive_name_end = drive_field
        .iter()
        .position(|byte| *byte == 0)
        .ok_or(PidlPathError::InvalidDrive)?;
    let drive_name = &drive_field[..drive_name_end];
    if drive_name.len() != 3
        || !drive_name[0].is_ascii_alphabetic()
        || drive_name[1] != b':'
        || drive_name[2] != b'\\'
    {
        return Err(PidlPathError::InvalidDrive);
    }

    let mut path = Vec::with_capacity(SH_GET_PATH_FROM_ID_LIST_A_MAX_PATH);
    path.extend_from_slice(drive_name);
    let mut offset = root_size;
    while offset < pidl_size - 2 {
        let item_size = read_item_size(pidl, offset).ok_or(PidlPathError::InvalidPidl)?;
        let end = offset
            .checked_add(item_size)
            .ok_or(PidlPathError::InvalidPidl)?;
        let item = pidl.get(offset..end).ok_or(PidlPathError::InvalidPidl)?;
        let item_type = *item
            .get(2)
            .ok_or(PidlPathError::TruncatedFileItem { size: item_size })?;
        if !matches!(item_type, 0x30..=0x32) {
            return Err(PidlPathError::UnsupportedItemType { item_type });
        }

        let names = item
            .get(14..)
            .ok_or(PidlPathError::TruncatedFileItem { size: item_size })?;
        let name_end = names
            .iter()
            .position(|byte| *byte == 0)
            .ok_or(PidlPathError::UnterminatedFileName)?;
        let name = &names[..name_end];
        if name.is_empty()
            || name == b"."
            || name == b".."
            || name.iter().any(|byte| matches!(*byte, b'/' | b'\\' | b':'))
        {
            return Err(PidlPathError::InvalidPathComponent);
        }

        let separator_len = if path.last() == Some(&b'\\') { 0 } else { 1 };
        let required_len = path
            .len()
            .checked_add(separator_len)
            .and_then(|length| length.checked_add(name.len()))
            .and_then(|length| length.checked_add(1))
            .ok_or(PidlPathError::PathTooLong)?;
        if required_len > SH_GET_PATH_FROM_ID_LIST_A_MAX_PATH {
            return Err(PidlPathError::PathTooLong);
        }
        if separator_len != 0 {
            path.push(b'\\');
        }
        path.extend_from_slice(name);
        offset = end;
    }

    if path.len() + 1 > SH_GET_PATH_FROM_ID_LIST_A_MAX_PATH {
        return Err(PidlPathError::PathTooLong);
    }
    path.push(0);
    Ok(path)
}

fn read_item_size(pidl: &[u8], offset: usize) -> Option<usize> {
    let bytes = pidl.get(offset..)?.get(..2)?;
    Some(usize::from(u16::from_le_bytes([bytes[0], bytes[1]])))
}
