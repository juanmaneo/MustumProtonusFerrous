//! Safe model of the pure parts of Wine's directory change notification code
//! in `dlls/ntdll/unix/file.c`: `NtNotifyChangeDirectoryFile` and
//! `read_changes_apc`.
//!
//! Port notes:
//! - [`NotifyFilter`] validates a `FILE_NOTIFY_CHANGE_*` mask against
//!   [`FILE_NOTIFY_ALL`]. The EA and stream flags are outside that mask.
//! - [`Notification`] is one change: an action and a name. The name is
//!   converted as `read_changes_apc` does, with `/` replaced by `\`.
//! - [`encode_notifications`] writes `FILE_NOTIFY_INFORMATION` records with
//!   little-endian fields. Every record except the last is padded to a 4-byte
//!   boundary, and its `NextEntryOffset` points at the next record. The last
//!   record has `NextEntryOffset` 0 and no padding, so the returned length is
//!   the size of the last record: `0x12` for the name `hoo`.
//! - Capacity checks follow `read_changes_apc`: each record starts with at
//!   least 16 bytes left, and a filename that fills the remaining UTF-16
//!   capacity is treated as truncated. When the records do not fit, this safe
//!   encoder leaves the buffer untouched and reports
//!   [`ChangeError::BufferTooSmall`], which maps to `STATUS_NOTIFY_ENUM_DIR`.
//!   Wine may write partial records before reporting the same status with
//!   `Information` 0.
//! - [`Notification::rename_pair`] builds the two events of a rename, old name
//!   first. The caller writes both in one call, so they stay together.
//!
//! # Deviations
//!
//! - Wine does not pad records: its `NextEntryOffset` is `12 + 2 * units`,
//!   which is not 4-byte aligned for an odd number of units. The layout of
//!   `FILE_NOTIFY_INFORMATION` requires alignment, so records here are padded.
//! - A name longer than 32767 UTF-16 units is rejected with
//!   [`ChangeError::NameTooLong`]. Wine's server limits names through its reply
//!   buffer instead.
//!
//! # Out of scope
//!
//! - Directory watches, inotify, and the wineserver requests
//!   `read_directory_changes` and `read_change`. Events are passed in as a slice.
//! - Asynchronous completion: the `async_fileio_read_changes` buffer, the APC,
//!   the `iosb` update, and the event that signals completion.
//! - Entry-point argument checks of `NtNotifyChangeDirectoryFile`: the handle,
//!   the event, the APC, the NULL `iosb` (`STATUS_ACCESS_VIOLATION`), and the
//!   `subtree` flag.
//! - Matching events against the filter, which the server does.
//! - Stream-related filter flags and event generation. The stream and ID-tunnelling
//!   action codes are represented because `read_changes_apc` copies the action unchanged.
//! - Conversion of Unix names (`ntdll_umbstowcs`). Names here are `&str`.
//! - The 4096-byte minimum size of the server reply buffer.
//! - `NtCancelIoFile` and `STATUS_CANCELLED`.

use std::fmt;

use crate::ntstatus::{NtStatus, STATUS_INVALID_PARAMETER, STATUS_NAME_TOO_LONG};

/// `FILE_NOTIFY_CHANGE_FILE_NAME` from `include/winnt.h`.
pub const FILE_NOTIFY_CHANGE_FILE_NAME: u32 = 0x0000_0001;
/// `FILE_NOTIFY_CHANGE_DIR_NAME` from `include/winnt.h`.
pub const FILE_NOTIFY_CHANGE_DIR_NAME: u32 = 0x0000_0002;
/// `FILE_NOTIFY_CHANGE_ATTRIBUTES` from `include/winnt.h`.
pub const FILE_NOTIFY_CHANGE_ATTRIBUTES: u32 = 0x0000_0004;
/// `FILE_NOTIFY_CHANGE_SIZE` from `include/winnt.h`.
pub const FILE_NOTIFY_CHANGE_SIZE: u32 = 0x0000_0008;
/// `FILE_NOTIFY_CHANGE_LAST_WRITE` from `include/winnt.h`.
pub const FILE_NOTIFY_CHANGE_LAST_WRITE: u32 = 0x0000_0010;
/// `FILE_NOTIFY_CHANGE_LAST_ACCESS` from `include/winnt.h`.
pub const FILE_NOTIFY_CHANGE_LAST_ACCESS: u32 = 0x0000_0020;
/// `FILE_NOTIFY_CHANGE_CREATION` from `include/winnt.h`.
pub const FILE_NOTIFY_CHANGE_CREATION: u32 = 0x0000_0040;
/// `FILE_NOTIFY_CHANGE_SECURITY` from `include/winnt.h`.
pub const FILE_NOTIFY_CHANGE_SECURITY: u32 = 0x0000_0100;

/// The filter bits Wine accepts (`FILE_NOTIFY_ALL` in `unix/file.c`).
pub const FILE_NOTIFY_ALL: u32 = FILE_NOTIFY_CHANGE_FILE_NAME
    | FILE_NOTIFY_CHANGE_DIR_NAME
    | FILE_NOTIFY_CHANGE_ATTRIBUTES
    | FILE_NOTIFY_CHANGE_SIZE
    | FILE_NOTIFY_CHANGE_LAST_WRITE
    | FILE_NOTIFY_CHANGE_LAST_ACCESS
    | FILE_NOTIFY_CHANGE_CREATION
    | FILE_NOTIFY_CHANGE_SECURITY;

/// `STATUS_NOTIFY_ENUM_DIR` from `include/ntstatus.h`. It is not in
/// `crate::ntstatus`, so it is defined privately here.
const STATUS_NOTIFY_ENUM_DIR: NtStatus = 0x0000_010C;

/// Size of the fixed part of `FILE_NOTIFY_INFORMATION`: three DWORDs before
/// the name.
const HEADER_LEN: u32 = 12;
/// The same header offset as `usize` for destination-capacity calculations.
const HEADER_LEN_BYTES: usize = 12;
/// `sizeof(FILE_NOTIFY_INFORMATION)` in Wine's NT ABI.
const MIN_NOTIFY_RECORD_SIZE: usize = 16;

/// A validated `FILE_NOTIFY_CHANGE_*` mask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotifyFilter(u32);

impl NotifyFilter {
    /// Returns the filter bits.
    pub fn bits(self) -> u32 {
        self.0
    }
}

impl TryFrom<u32> for NotifyFilter {
    type Error = ChangeError;

    /// Accepts a non-zero mask made only of [`FILE_NOTIFY_ALL`] bits.
    ///
    /// # Errors
    ///
    /// Returns [`ChangeError::InvalidFilter`] for a zero mask or for a bit
    /// outside [`FILE_NOTIFY_ALL`].
    fn try_from(bits: u32) -> Result<Self, Self::Error> {
        if bits == 0 || bits & !FILE_NOTIFY_ALL != 0 {
            Err(ChangeError::InvalidFilter(bits))
        } else {
            Ok(Self(bits))
        }
    }
}

/// The `FILE_ACTION_*` code of a [`Notification`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FileAction {
    /// `FILE_ACTION_ADDED`.
    Added,
    /// `FILE_ACTION_REMOVED`.
    Removed,
    /// `FILE_ACTION_MODIFIED`.
    Modified,
    /// `FILE_ACTION_RENAMED_OLD_NAME`, the first event of a rename.
    RenamedOldName,
    /// `FILE_ACTION_RENAMED_NEW_NAME`, the second event of a rename.
    RenamedNewName,
    /// `FILE_ACTION_ADDED_STREAM`.
    AddedStream,
    /// `FILE_ACTION_REMOVED_STREAM`.
    RemovedStream,
    /// `FILE_ACTION_MODIFIED_STREAM`.
    ModifiedStream,
    /// `FILE_ACTION_REMOVED_BY_DELETE`.
    RemovedByDelete,
    /// `FILE_ACTION_ID_NOT_TUNNELLED`.
    IdNotTunnelled,
    /// `FILE_ACTION_TUNNELLED_ID_COLLISION`.
    TunnelledIdCollision,
}

impl FileAction {
    /// Returns the `FILE_ACTION_*` value from `include/winnt.h`.
    pub fn to_raw(self) -> u32 {
        match self {
            Self::Added => 1,
            Self::Removed => 2,
            Self::Modified => 3,
            Self::RenamedOldName => 4,
            Self::RenamedNewName => 5,
            Self::AddedStream => 6,
            Self::RemovedStream => 7,
            Self::ModifiedStream => 8,
            Self::RemovedByDelete => 9,
            Self::IdNotTunnelled => 10,
            Self::TunnelledIdCollision => 11,
        }
    }
}

/// One change to a watched directory: an action and the name it applies to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    action: FileAction,
    /// The name as UTF-16LE bytes.
    name: Vec<u8>,
    /// `name.len()` as a `u16`. Kept beside `name` so the record header needs
    /// no conversion, and checked against the `u16` limit in [`Notification::new`].
    name_bytes: u16,
}

impl Notification {
    /// Creates a notification for `name`, with `/` replaced by `\`.
    ///
    /// # Errors
    ///
    /// Returns [`ChangeError::NameTooLong`] when the name has more than 32767
    /// UTF-16 units.
    pub fn new(action: FileAction, name: &str) -> Result<Self, ChangeError> {
        let units: Vec<u16> = name.replace('/', "\\").encode_utf16().collect();
        let name_bytes = u16::try_from(units.len() * 2)
            .map_err(|_| ChangeError::NameTooLong { units: units.len() })?;
        let bytes = units.iter().flat_map(|unit| unit.to_le_bytes()).collect();
        Ok(Self {
            action,
            name: bytes,
            name_bytes,
        })
    }

    /// Creates the two events of a rename: the old name, then the new name.
    ///
    /// # Errors
    ///
    /// Returns [`ChangeError::NameTooLong`] when either name is too long. See
    /// [`Notification::new`].
    pub fn rename_pair(from: &str, to: &str) -> Result<[Self; 2], ChangeError> {
        let old = Self::new(FileAction::RenamedOldName, from)?;
        let new = Self::new(FileAction::RenamedNewName, to)?;
        Ok([old, new])
    }
}

/// Failure of the pure notification model. [`ChangeError::status`] gives the
/// NTSTATUS that Wine returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ChangeError {
    /// `STATUS_INVALID_PARAMETER`: the filter is zero or has a bit outside
    /// [`FILE_NOTIFY_ALL`].
    InvalidFilter(u32),
    /// `STATUS_NAME_TOO_LONG`: the name is longer than 32767 UTF-16 units.
    NameTooLong {
        /// The name length in UTF-16 units.
        units: usize,
    },
    /// `STATUS_NOTIFY_ENUM_DIR`: the buffer cannot satisfy Wine's record-start
    /// and name-conversion checks or hold this port's aligned records.
    BufferTooSmall {
        /// Minimum buffer size required for the checks and this port's layout.
        needed: usize,
        /// Bytes the buffer has.
        available: usize,
    },
}

impl ChangeError {
    /// Returns the NTSTATUS code for this error.
    pub fn status(self) -> NtStatus {
        match self {
            Self::InvalidFilter(_) => STATUS_INVALID_PARAMETER,
            Self::NameTooLong { .. } => STATUS_NAME_TOO_LONG,
            Self::BufferTooSmall { .. } => STATUS_NOTIFY_ENUM_DIR,
        }
    }
}

impl fmt::Display for ChangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFilter(bits) => write!(f, "invalid notify filter {bits:#x}"),
            Self::NameTooLong { units } => {
                write!(f, "name of {units} UTF-16 units is too long")
            }
            Self::BufferTooSmall { needed, available } => write!(
                f,
                "buffer too small: {needed} bytes needed, {available} available"
            ),
        }
    }
}

impl std::error::Error for ChangeError {}

/// Writes `notifications` into `buffer` as `FILE_NOTIFY_INFORMATION` records.
///
/// Returns the number of bytes written, which is the `Information` of a
/// successful `NtNotifyChangeDirectoryFile`. An empty slice writes nothing.
///
/// # Errors
///
/// Returns [`ChangeError::BufferTooSmall`] when `buffer` fails Wine's 16-byte
/// record-start check, lacks the spare UTF-16 capacity used to detect a
/// truncated name, or cannot hold this port's aligned layout. Nothing is
/// written in that case.
pub fn encode_notifications(
    notifications: &[Notification],
    buffer: &mut [u8],
) -> Result<usize, ChangeError> {
    let encoded = encode_records(notifications);
    let available = buffer.len();
    let needed = encoded.len().max(minimum_wine_buffer_size(notifications));
    if available < needed {
        return Err(ChangeError::BufferTooSmall { needed, available });
    }

    let Some(dst) = buffer.get_mut(..encoded.len()) else {
        return Err(ChangeError::BufferTooSmall { needed, available });
    };
    dst.copy_from_slice(&encoded);
    Ok(encoded.len())
}

/// Returns the minimum buffer size that lets Wine's `read_changes_apc` process
/// all events. Wine advances by unpadded record lengths, requires 16 bytes to
/// start a record, and treats a conversion that fills the WCHAR capacity as
/// truncated, requiring one spare UTF-16 unit.
fn minimum_wine_buffer_size(notifications: &[Notification]) -> usize {
    let mut consumed = 0_usize;
    let mut needed = 0_usize;
    for notification in notifications {
        let record_len = HEADER_LEN_BYTES + usize::from(notification.name_bytes);
        let conversion_capacity = record_len.saturating_add(std::mem::size_of::<u16>());
        let record_capacity = MIN_NOTIFY_RECORD_SIZE.max(conversion_capacity);
        needed = needed.max(consumed.saturating_add(record_capacity));
        consumed = consumed.saturating_add(record_len);
    }
    needed
}

/// Lays out the records in memory. The header sizes are computed in `u32`,
/// which holds the largest record, so no narrowing is needed.
fn encode_records(notifications: &[Notification]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut rest = notifications.iter().peekable();
    while let Some(notification) = rest.next() {
        let has_next = rest.peek().is_some();
        let record_len = HEADER_LEN + u32::from(notification.name_bytes);
        let padding = record_len.next_multiple_of(4) - record_len;
        let next_offset = if has_next { record_len + padding } else { 0 };
        out.extend_from_slice(&next_offset.to_le_bytes());
        out.extend_from_slice(&notification.action.to_raw().to_le_bytes());
        out.extend_from_slice(&u32::from(notification.name_bytes).to_le_bytes());
        out.extend_from_slice(&notification.name);
        if has_next {
            let padding_len = if padding == 0 { 0_usize } else { 2_usize };
            out.resize(out.len() + padding_len, 0);
        }
    }
    out
}
