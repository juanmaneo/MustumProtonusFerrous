//! Cached file attributes from Wine's `_ILGetFileAttributes` (`pidl.c`).

use crate::pidl_data::{first_item_bytes, PidlDataError};

/// Wine's attribute letters: READONLY, HIDDEN, SYSTEM, ARCHIVE, COMPRESSED.
const FLAG_LETTERS: [(u32, char); 5] = [
    (0x0001, 'R'),
    (0x0002, 'H'),
    (0x0004, 'S'),
    (0x0020, 'A'),
    (0x0800, 'C'),
];

/// Cached attributes of a PIDL's first item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PidlFileAttributes {
    /// The cached 16-bit attributes widened to a DWORD; zero for other item types.
    pub attributes: u32,
    /// Letters from `R`, `H`, `S`, `A`, `C` in that order for each set attribute.
    pub flags: String,
}

/// Reads the cached attributes of the first item, as `_ILGetFileAttributes` does.
///
/// Only `PT_FOLDER` (0x31) and `PT_VALUE` (0x32) carry attributes, at item
/// offset 12. Every other type, and the desktop PIDL, yields zero and no
/// letters rather than an error, matching Wine. The complete PIDL is
/// structurally validated; only the first item is interpreted.
///
/// Wine writes the letters only when the caller's buffer holds six or more
/// bytes; here they are always returned and the caller decides whether to use
/// them.
///
/// # Errors
///
/// Returns [`PidlDataError::InvalidPidl`] for a malformed PIDL, or
/// [`PidlDataError::TruncatedFileItem`] when the first item lacks its type
/// byte or, for types 0x31 and 0x32, the attribute WORD (Wine would read out
/// of bounds).
pub fn il_get_file_attributes(pidl: &[u8]) -> Result<PidlFileAttributes, PidlDataError> {
    let attributes = match first_item_bytes(pidl) {
        Err(PidlDataError::DesktopPidl) => 0,
        Err(error) => return Err(error),
        Ok(item) => {
            let truncated = PidlDataError::TruncatedFileItem { size: item.len() };
            let Some(&item_type) = item.get(2) else {
                return Err(truncated);
            };
            match item_type {
                0x31 | 0x32 => {
                    let word = item.get(12..14).ok_or(truncated)?;
                    u32::from(u16::from_le_bytes([word[0], word[1]]))
                }
                _ => 0,
            }
        }
    };
    let flags = FLAG_LETTERS
        .iter()
        .filter(|(mask, _)| attributes & mask != 0)
        .map(|(_, letter)| *letter)
        .collect();
    Ok(PidlFileAttributes { attributes, flags })
}
