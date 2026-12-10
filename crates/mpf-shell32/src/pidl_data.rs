//! Cached FINDDATA extraction from Wine's ANSI filesystem and network PIDLs.

use std::error::Error;
use std::fmt;
use std::io;

use crate::il_get_size;

/// Owned fields of the `WIN32_FIND_DATAA` returned for `SHGDFIL_FINDDATA`.
///
/// Names are NUL-terminated ANSI byte arrays, not Rust strings. No code-page
/// decoding is performed. Times are unsigned FILETIME ticks (100 ns since
/// 1601-01-01); no local-time or UTC adjustment is applied. This is not an ABI
/// layout: it deliberately uses `u64` for each FILETIME.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PidlFindDataA {
    /// Cached 16-bit attributes, widened to a DWORD, or zero for legacy and network types.
    pub file_attributes: u32,
    /// Always zero: Wine does not populate the creation time here.
    pub creation_time: u64,
    /// Always zero: Wine does not populate the last-access time here.
    pub last_access_time: u64,
    /// Converted cached DOS date/time; zero for legacy and network types and for invalid DOS dates.
    pub last_write_time: u64,
    /// Always zero: Wine's PIDL cache stores only the low DWORD of file size.
    pub file_size_high: u32,
    /// Cached size for `PT_VALUE` only; all other supported types return zero.
    pub file_size_low: u32,
    /// Both reserved DWORDs are zero, including for reparse-point attributes.
    pub reserved: [u32; 2],
    /// Long name truncated to 259 bytes, followed by a NUL and zero padding.
    pub file_name: [u8; 260],
    /// Short name truncated to 13 bytes, followed by a NUL and zero padding.
    pub alternate_file_name: [u8; 14],
}

/// Failure to extract cached FINDDATA from an ANSI filesystem or network PIDL.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PidlDataError {
    /// Item lengths are malformed, truncated, or lack a two-byte terminator.
    InvalidPidl,
    /// The desktop PIDL has no filesystem item (`E_INVALIDARG` in Wine's A API).
    DesktopPidl,
    /// This item's type is outside the supported ANSI subset, including drive and special-folder items.
    UnsupportedItemType {
        /// The first item's type byte, including unsupported Unicode types.
        item_type: u8,
    },
    /// The first item cannot contain its type or fixed `FileStruct` fields.
    TruncatedFileItem {
        /// The item's declared byte size, including its `cb` header.
        size: usize,
    },
    /// The long name has no NUL within the first item's declared size.
    UnterminatedFileName,
    /// A required short name has no NUL within the first item's declared size.
    UnterminatedAlternateFileName,
}

impl PidlDataError {
    /// Returns `Unsupported` for item types outside this subset, `InvalidInput`
    /// for the desktop PIDL, or `InvalidData` for malformed cached data.
    #[must_use]
    pub fn kind(&self) -> io::ErrorKind {
        match self {
            Self::UnsupportedItemType { .. } => io::ErrorKind::Unsupported,
            Self::DesktopPidl => io::ErrorKind::InvalidInput,
            Self::InvalidPidl
            | Self::TruncatedFileItem { .. }
            | Self::UnterminatedFileName
            | Self::UnterminatedAlternateFileName => io::ErrorKind::InvalidData,
        }
    }

    /// Returns `None`: extraction does not call OS services.
    #[must_use]
    pub fn raw_os_error(&self) -> Option<i32> {
        None
    }
}

impl fmt::Display for PidlDataError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPidl => formatter.write_str("invalid or unterminated PIDL"),
            Self::DesktopPidl => formatter.write_str("the desktop PIDL has no filesystem FINDDATA"),
            Self::UnsupportedItemType { item_type } => {
                write!(formatter, "unsupported FINDDATA item type {item_type:#04x}")
            }
            Self::TruncatedFileItem { size } => {
                write!(formatter, "truncated filesystem PIDL item of {size} bytes")
            }
            Self::UnterminatedFileName => formatter.write_str("unterminated PIDL long file name"),
            Self::UnterminatedAlternateFileName => {
                formatter.write_str("unterminated PIDL alternate file name")
            }
        }
    }
}

impl Error for PidlDataError {}

/// Extracts `SHGetDataFromIDListA`'s `SHGDFIL_FINDDATA` from the first PIDL item.
///
/// Supports Wine 11.22's `PT_FOLDER1` (0x30), `PT_FOLDER` (0x31), `PT_VALUE`
/// (0x32), `PT_IESPECIAL1` (0x61), and `PT_IESPECIAL2` (0xb1) `FileStruct` layouts,
/// plus the network types `PT_WORKGRP` (0x41), `PT_COMP` (0x42), `PT_NETPROVIDER`
/// (0x46), `PT_NETWORK` (0x47), and `PT_SHARE` (0xc3), whose long name is read at
/// Wine's `szNames` offset. Only 0x31/0x32 supply attributes and last-write time;
/// only 0x32 supplies size. Types 0x31, 0x32, 0x41, 0x61, and 0xb1 require a
/// short name; type 0x30 and the other network types have none, even if extra
/// bytes follow their long name.
///
/// The complete PIDL is structurally validated using [`crate::il_get_size`],
/// but only the first item's contents are interpreted, just as in Wine. Bytes
/// after the PIDL terminator and extra bytes after the item's names are ignored.
/// Input is borrowed and never modified. Names remain raw ANSI bytes and use
/// Wine's 260/14-byte output capacities, including the terminating NUL.
///
/// This fixed-format, owned-value API needs no COM folder or output pointer:
/// Wine only checks those pointers for null in this operation. It does not
/// resolve a path, query the filesystem, or implement the W/code-page conversion,
/// NETRESOURCE, or DESCRIPTIONID variants.
///
/// # Errors
///
/// Returns [`PidlDataError`] for malformed PIDLs, unsupported item types (including
/// drive and special-folder items that Wine rejects), a desktop PIDL, truncated
/// fields, or unterminated names. Invalid DOS dates or times do not fail: as in
/// Wine, which ignores the conversion failure over a zeroed FINDDATA, the
/// timestamp is zero. February 29 in non-leap years is accepted and mapped to
/// March 1.
pub fn sh_get_data_from_id_list_a(pidl: &[u8]) -> Result<PidlFindDataA, PidlDataError> {
    let first_item = first_item_bytes(pidl)?;
    let first_size = first_item.len();
    let item_type = *first_item
        .get(2)
        .ok_or(PidlDataError::TruncatedFileItem { size: first_size })?;
    let names_offset = match item_type {
        0x30 | 0x31 | 0x32 | 0x61 | 0xb1 => 14,
        0x41 | 0x42 | 0x46 | 0x47 | 0xc3 => 5,
        _ => return Err(PidlDataError::UnsupportedItemType { item_type }),
    };
    let names = first_item
        .get(names_offset..)
        .ok_or(PidlDataError::TruncatedFileItem { size: first_size })?;
    let long_end = names
        .iter()
        .position(|byte| *byte == 0)
        .ok_or(PidlDataError::UnterminatedFileName)?;
    let long_name = &names[..long_end];
    let short_name = if matches!(item_type, 0x31 | 0x32 | 0x41 | 0x61 | 0xb1) {
        let remaining = &names[long_end + 1..];
        let short_end = remaining
            .iter()
            .position(|byte| *byte == 0)
            .ok_or(PidlDataError::UnterminatedAlternateFileName)?;
        &remaining[..short_end]
    } else {
        &[][..]
    };

    let mut result = PidlFindDataA {
        file_attributes: 0,
        creation_time: 0,
        last_access_time: 0,
        last_write_time: 0,
        file_size_high: 0,
        file_size_low: 0,
        reserved: [0; 2],
        file_name: [0; 260],
        alternate_file_name: [0; 14],
    };
    if matches!(item_type, 0x31 | 0x32) {
        let date = u16::from_le_bytes([first_item[8], first_item[9]]);
        let time = u16::from_le_bytes([first_item[10], first_item[11]]);
        result.last_write_time = dos_file_time(date, time);
        result.file_attributes = u32::from(u16::from_le_bytes([first_item[12], first_item[13]]));
    }
    if item_type == 0x32 {
        result.file_size_low =
            u32::from_le_bytes([first_item[4], first_item[5], first_item[6], first_item[7]]);
    }
    let long_count = long_name.len().min(result.file_name.len() - 1);
    result.file_name[..long_count].copy_from_slice(&long_name[..long_count]);
    let short_count = short_name.len().min(result.alternate_file_name.len() - 1);
    result.alternate_file_name[..short_count].copy_from_slice(&short_name[..short_count]);
    Ok(result)
}

/// Validates the whole PIDL and returns the bytes of its first item, `cb` header included.
///
/// Fails with [`PidlDataError::DesktopPidl`] when the first item is the terminator.
pub(crate) fn first_item_bytes(pidl: &[u8]) -> Result<&[u8], PidlDataError> {
    il_get_size(pidl).ok_or(PidlDataError::InvalidPidl)?;
    // Structural validation makes the cb header and entire first item in-bounds.
    let first_size = usize::from(u16::from_le_bytes([pidl[0], pidl[1]]));
    if first_size == 0 {
        return Err(PidlDataError::DesktopPidl);
    }
    Ok(&pidl[..first_size])
}

/// Returns the FILETIME ticks for a DOS date/time, or zero when the fields are invalid.
///
/// Zero is Wine's result: `_ILGetFileDateTime` ignores the failed
/// `DosDateTimeToFileTime` over a `ZeroMemory`'d FINDDATA.
fn dos_file_time(date: u16, time: u16) -> u64 {
    let year = u64::from(date >> 9) + 1980;
    let month = (date >> 5) & 0x0f;
    let day = u64::from(date & 0x1f);
    let hour = u64::from(time >> 11);
    let minute = u64::from((time >> 5) & 0x3f);
    let second = u64::from(time & 0x1f) * 2;
    let month_lengths = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    // Wine's RtlTimeFieldsToTime always selects the leap-year row for February.
    let Some(&month_length) = month
        .checked_sub(1)
        .and_then(|index| month_lengths.get(usize::from(index)))
    else {
        return 0;
    };
    if day == 0 || day > month_length || hour > 23 || minute > 59 || second > 59 {
        return 0;
    }

    // March-based day count from RtlTimeFieldsToTime. DOS fields bound all
    // arithmetic to 1980..=2107, so neither the subtraction nor ticks overflow.
    let (calendar_year, calendar_month) = if month < 3 {
        (year - 1, u64::from(month) + 13)
    } else {
        (year, u64::from(month) + 1)
    };
    let century_leaps = (3 * (calendar_year / 100)).div_ceil(4);
    let days =
        36525 * calendar_year / 100 - century_leaps + 1959 * calendar_month / 64 + day - 584817;
    (((days * 24 + hour) * 60 + minute) * 60 + second) * 10_000_000
}
