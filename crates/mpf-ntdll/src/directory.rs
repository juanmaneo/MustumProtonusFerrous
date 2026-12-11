//! Safe model of the pure parts of Wine `dlls/ntdll/directory.c`.
//!
//! The model covers the directory information classes, the buffer rules of
//! `NtQueryDirectoryFile`, the wildcard matcher of `unix/file.c`
//! (`match_filename_part`), and the per-handle listing cache of
//! `get_cached_dir_data`.
//!
//! # Port notes
//!
//! - Entries come out in the order of Wine's sorted listing: `.` and `..`
//!   first, then the other names compared case-insensitively, with a
//!   case-sensitive tie break.
//! - [`DirCache`] stands for the listing cache that Wine keeps in the directory
//!   handle. The caller passes the directory's names in as `source` instead of
//!   reading them from the file system.
//! - A name that is not a legal 8.3 name is also listed when its generated
//!   short name matches the mask, as `append_entry` does (`unix/file.c` lines
//!   1296-1312). The short name is upper-cased before matching. Its hash folds
//!   case, because Wine's `is_case_sensitive` is a constant `FALSE`.
//! - The case fold approximates Wine's locale table with
//!   `char::to_uppercase` and `char::to_lowercase`.
//! - Class 29 (`FileObjectIdInformation`) has a safe, status-only output model
//!   through [`DirCache::query_raw_file_object_id`].
//!
//! # Deviations
//!
//! - [`DirectoryError::BufferTooLarge`] has no counterpart in Wine. It rejects
//!   lengths above `isize::MAX`, so the arithmetic in the model cannot
//!   overflow.
//! - [`DirInfoClass::from_raw`] is only a class mapper. [`DirCache::query_raw`]
//!   models the length-first invalid-class checks for classes 29, 32, and 33.
//!
//! # Out of scope
//!
//! - Opening directories, reading their entries, and handle duplication. These
//!   are the `unix/file.c` file-system code and the server requests.
//! - The `NtQueryDirectoryFile` syscall and wineserver handle state. The
//!   class-29 wrapper models only the observed response values, not a real
//!   `IO_STATUS_BLOCK` or an OS handle.
//! - Reparse points, redirection, and `NtSetEaFile`.
//! - Classes 32 (`FileQuotaInformation`) and 33
//!   (`FileReparsePointInformation`) are modelled only for their length-first
//!   invalid-class statuses. Class 29 additionally models the status-only
//!   output observed by Wine; none of these classes produces a directory entry.
//! - Directory classes that Wine implements and this model does not (see
//!   Deviations).

use std::cmp::Ordering;
use std::fmt;

use crate::ntstatus::{
    NtStatus, STATUS_BUFFER_OVERFLOW, STATUS_INFO_LENGTH_MISMATCH, STATUS_INVALID_INFO_CLASS,
    STATUS_INVALID_PARAMETER, STATUS_NO_MORE_FILES, STATUS_NO_SUCH_FILE, STATUS_SUCCESS,
};

/// Largest buffer that an allocation can hold. Each query checks the buffer
/// length against it before any arithmetic on it.
const MAX_BUFFER_LEN: usize = isize::MAX.cast_unsigned();
/// Raw `FILE_INFORMATION_CLASS` value for `FileObjectIdInformation`.
const FILE_OBJECT_ID_CLASS: u32 = 29;
/// `sizeof(FILE_OBJECTID_INFORMATION)`: a 64-bit reference and four 16-byte identifiers.
const FILE_OBJECT_ID_INFORMATION_SIZE: usize =
    std::mem::size_of::<i64>() + 4 * std::mem::size_of::<[u8; 16]>();
/// Raw `FILE_INFORMATION_CLASS` value for `FileQuotaInformation`.
const FILE_QUOTA_CLASS: u32 = 32;
/// `sizeof(FILE_QUOTA_INFORMATION)`: two `ULONG`s, four `LARGE_INTEGER`s and a
/// one-subauthority `SID`, rounded to the structure's 8-byte alignment.
const FILE_QUOTA_INFORMATION_SIZE: usize = align8(
    2 * std::mem::size_of::<u32>()
        + 4 * std::mem::size_of::<i64>()
        + std::mem::size_of::<[u8; 2]>()
        + std::mem::size_of::<[u8; 6]>()
        + std::mem::size_of::<[u32; 1]>(),
);
/// Raw `FILE_INFORMATION_CLASS` value for `FileReparsePointInformation`.
const FILE_REPARSE_POINT_CLASS: u32 = 33;
/// `sizeof(FILE_REPARSE_POINT_INFORMATION)`: a `LONGLONG` and `ULONG`, rounded
/// to the structure's 8-byte alignment.
const FILE_REPARSE_POINT_INFORMATION_SIZE: usize =
    align8(std::mem::size_of::<i64>() + std::mem::size_of::<u32>());

const STAR: u16 = b'*' as u16;
const QUESTION: u16 = b'?' as u16;
const LT: u16 = b'<' as u16;
const GT: u16 = b'>' as u16;
const QUOTE: u16 = b'"' as u16;
const DOT: u16 = b'.' as u16;
const TILDE: u16 = b'~' as u16;
const UNDERSCORE: u16 = b'_' as u16;

const DOT_NAME: &[u16] = &[DOT];
const DOTDOT_NAME: &[u16] = &[DOT, DOT];

/// Name comparison mode of a directory handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Case {
    /// Names and masks compare exactly.
    Sensitive,
    /// Names and masks compare after upper-casing both sides.
    Insensitive,
}

/// The directory information classes that `NtQueryDirectoryFile` supports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DirInfoClass {
    /// `FileDirectoryInformation` (1).
    Directory,
    /// `FileFullDirectoryInformation` (2).
    Full,
    /// `FileBothDirectoryInformation` (3).
    Both,
    /// `FileNamesInformation` (12).
    Names,
    /// `FileIdBothDirectoryInformation` (37).
    IdBoth,
    /// `FileIdFullDirectoryInformation` (38).
    IdFull,
    /// `FileIdGlobalTxDirectoryInformation` (50).
    IdGlobalTx,
    /// `FileIdExtdBothDirectoryInformation` (63).
    IdExtdBoth,
}

impl DirInfoClass {
    /// Maps a `FILE_INFORMATION_CLASS` value to a supported directory class.
    ///
    /// # Errors
    ///
    /// Returns [`DirectoryError::InvalidInfoClass`] for every value outside
    /// the supported set.
    pub fn from_raw(raw: u32) -> Result<Self, DirectoryError> {
        match raw {
            1 => Ok(Self::Directory),
            2 => Ok(Self::Full),
            3 => Ok(Self::Both),
            12 => Ok(Self::Names),
            37 => Ok(Self::IdBoth),
            38 => Ok(Self::IdFull),
            50 => Ok(Self::IdGlobalTx),
            63 => Ok(Self::IdExtdBoth),
            _ => Err(DirectoryError::InvalidInfoClass),
        }
    }

    /// Returns the byte offset of the name in one entry of this class, which is
    /// the size of the fixed part of the entry.
    pub const fn fixed_size(self) -> usize {
        match self {
            Self::Directory => 64,
            Self::Full => 68,
            Self::Both => 94,
            Self::Names => 12,
            Self::IdBoth => 104,
            Self::IdFull => 80,
            Self::IdGlobalTx => 92,
            Self::IdExtdBoth => 114,
        }
    }

    /// Returns the smallest buffer that holds one entry with a one-unit name.
    /// Wine uses `(offsetof(FileName[1]) + 7) & ~7`, which is the same value.
    pub const fn min_buffer_len(self) -> usize {
        align8(self.fixed_size() + 2)
    }
}

/// Where one entry lands in the caller's buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryPlacement {
    /// Byte offset of the entry header, which is 8-byte aligned.
    pub offset: usize,
    /// Name bytes copied into the buffer. This is less than the full name when
    /// `truncated` is set.
    pub name_bytes: usize,
    /// Byte offset just past the copied name. It is the used length after
    /// this entry.
    pub end: usize,
    /// True when the name did not fit in the buffer.
    pub truncated: bool,
}

/// One entry of a query result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEntry {
    /// The full name, in UTF-16 units without a NUL.
    pub name: Vec<u16>,
    /// Where the entry lands in the buffer.
    pub placement: EntryPlacement,
}

/// The result of a successful directory query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirQuery {
    /// The entries that fit in the buffer, in listing order.
    pub entries: Vec<DirEntry>,
    /// Bytes used in the buffer. Wine reports it as `IO_STATUS_BLOCK.Information`.
    pub information: usize,
    /// True when the last entry was cut short.
    pub truncated: bool,
}

impl DirQuery {
    /// Returns `STATUS_BUFFER_OVERFLOW` when the last entry was cut short, and
    /// `STATUS_SUCCESS` otherwise.
    #[must_use]
    pub fn status(&self) -> NtStatus {
        if self.truncated {
            STATUS_BUFFER_OVERFLOW
        } else {
            STATUS_SUCCESS
        }
    }
}

/// The listing cache of one directory handle.
///
/// The first query builds the listing from `source`. Later queries reuse it
/// until a restart with a different mask drops it.
#[derive(Debug)]
pub struct DirCache {
    case: Case,
    slot: Option<Listing>,
}

impl DirCache {
    /// Creates an empty cache for a handle that uses `case`.
    pub fn new(case: Case) -> Self {
        Self { case, slot: None }
    }

    /// Runs one `NtQueryDirectoryFile` step using a raw information-class value.
    ///
    /// Wine requires classes 29 (`FILE_OBJECTID_INFORMATION`), 32
    /// (`FILE_QUOTA_INFORMATION`) and 33 (`FILE_REPARSE_POINT_INFORMATION`) to
    /// have their exact structure sizes before it returns
    /// `STATUS_INVALID_INFO_CLASS`. Supported directory classes continue
    /// through [`DirCache::query`].
    ///
    /// # Errors
    ///
    /// - [`DirectoryError::InfoLengthMismatch`] for classes 29, 32, or 33 with
    ///   a non-exact length, or a supported class below its minimum buffer length.
    /// - [`DirectoryError::InvalidInfoClass`] for classes 29, 32, or 33 with
    ///   their exact sizes and for every other unsupported class.
    /// - [`DirectoryError::BufferTooLarge`], [`DirectoryError::NoSuchFile`] or
    ///   [`DirectoryError::NoMoreFiles`] as described by [`DirCache::query`].
    pub fn query_raw(
        &mut self,
        source: &[Vec<u16>],
        mask: Option<&[u16]>,
        raw_class: u32,
        buffer_len: usize,
        single_entry: bool,
        restart_scan: bool,
    ) -> Result<DirQuery, DirectoryError> {
        if raw_class == FILE_OBJECT_ID_CLASS {
            if buffer_len != FILE_OBJECT_ID_INFORMATION_SIZE {
                return Err(DirectoryError::InfoLengthMismatch);
            }
            return Err(DirectoryError::InvalidInfoClass);
        }
        if raw_class == FILE_QUOTA_CLASS {
            if buffer_len != FILE_QUOTA_INFORMATION_SIZE {
                return Err(DirectoryError::InfoLengthMismatch);
            }
            return Err(DirectoryError::InvalidInfoClass);
        }
        if raw_class == FILE_REPARSE_POINT_CLASS {
            if buffer_len != FILE_REPARSE_POINT_INFORMATION_SIZE {
                return Err(DirectoryError::InfoLengthMismatch);
            }
            return Err(DirectoryError::InvalidInfoClass);
        }

        let class = DirInfoClass::from_raw(raw_class)?;
        self.query(source, mask, class, buffer_len, single_entry, restart_scan)
    }

    /// Runs the raw class-29 query with a caller-owned output buffer.
    ///
    /// This uses [`DirCache::query_raw`] for the size-first status check. Its
    /// status-only response records the returned status, bytes written, and
    /// the modeled `IO_STATUS_BLOCK` update without modeling a pointer or
    /// handle. The buffer is left unchanged.
    ///
    /// # Errors
    ///
    /// Returns [`RawQueryStatus`] for a class-29 response that produces no
    /// directory entries. The current model rejects class 29 at every length.
    pub fn query_raw_file_object_id(
        &mut self,
        output_buffer: &mut [u8],
    ) -> Result<DirQuery, RawQueryStatus> {
        match self.query_raw(
            &[],
            None,
            FILE_OBJECT_ID_CLASS,
            output_buffer.len(),
            false,
            true,
        ) {
            Ok(query) => Ok(query),
            Err(error) => Err(RawQueryStatus {
                status: error.status(),
                bytes_written: 0,
                io_status_block: IoStatusBlockOutput::Unchanged,
            }),
        }
    }

    /// Runs one `NtQueryDirectoryFile` step against this cache.
    ///
    /// `source` holds the directory's current names without `.` and `..`, which
    /// the query adds itself. Cached names are revalidated against `source` as
    /// they are emitted, so names removed since the previous call are skipped.
    /// `mask` is `None` or an empty slice for no filter. A restart with a mask
    /// that differs from the cached one rebuilds the listing. A query that is
    /// not a restart keeps its position.
    ///
    /// # Errors
    ///
    /// - [`DirectoryError::InfoLengthMismatch`] when `buffer_len` is below
    ///   [`DirInfoClass::min_buffer_len`].
    /// - [`DirectoryError::BufferTooLarge`] when `buffer_len` exceeds
    ///   `isize::MAX`.
    /// - [`DirectoryError::NoSuchFile`] when a fresh handle has no name that
    ///   matches the mask.
    /// - [`DirectoryError::NoMoreFiles`] when the listing is exhausted, or when
    ///   a rebuilt listing has no match and the handle is not fresh.
    pub fn query(
        &mut self,
        source: &[Vec<u16>],
        mask: Option<&[u16]>,
        class: DirInfoClass,
        buffer_len: usize,
        single_entry: bool,
        restart_scan: bool,
    ) -> Result<DirQuery, DirectoryError> {
        if buffer_len < class.min_buffer_len() {
            return Err(DirectoryError::InfoLengthMismatch);
        }
        if buffer_len > MAX_BUFFER_LEN {
            return Err(DirectoryError::BufferTooLarge);
        }

        let active = mask.filter(|pattern| !pattern.is_empty());
        let case = self.case;
        let fresh = self.slot.is_none();
        let stale = restart_scan
            && active.is_some_and(|pattern| {
                self.slot
                    .as_ref()
                    .is_some_and(|listing| listing.mask.as_slice() != pattern)
            });
        if stale {
            self.slot = None;
        }

        let built = self.slot.is_none();
        let listing = self
            .slot
            .get_or_insert_with(|| Listing::from_source(source, active, case));
        // An empty listing stays cached, so a later query without a restart
        // reports NoMoreFiles rather than building it again.
        if built && listing.names.is_empty() {
            return Err(if fresh {
                DirectoryError::NoSuchFile
            } else {
                DirectoryError::NoMoreFiles
            });
        }
        if restart_scan {
            listing.pos = 0;
        }

        let mut used = 0;
        let mut truncated = false;
        let mut entries = Vec::new();
        while let Some(name) = listing.names.get(listing.pos) {
            if name != DOT_NAME
                && name != DOTDOT_NAME
                && !source.iter().any(|current_name| current_name == name)
            {
                // Wine rechecks each cached Unix path before serializing it.
                // A path that disappeared is consumed without producing an entry.
                listing.pos += 1;
                continue;
            }

            match place_entry(class, used, buffer_len, name, entries.is_empty()) {
                Fit::Full => break,
                Fit::Placed(placement) => {
                    used = placement.end;
                    truncated = placement.truncated;
                    entries.push(DirEntry {
                        name: name.clone(),
                        placement,
                    });
                    listing.pos += 1;
                    if truncated || single_entry {
                        break;
                    }
                }
            }
        }

        if entries.is_empty() {
            return Err(DirectoryError::NoMoreFiles);
        }
        Ok(DirQuery {
            entries,
            information: used,
            truncated,
        })
    }

    /// Runs a `FileNamesInformation` query and writes its records into `output`.
    ///
    /// The fields are serialized in the Windows record layout: each record has
    /// a `NextEntryOffset`, a zero `FileIndex`, a full `FileNameLength`, and the
    /// portion of the UTF-16 name that fits. Record padding is left unchanged,
    /// as in Wine's `get_dir_data_entry`.
    ///
    /// # Errors
    ///
    /// Returns the same errors as [`DirCache::query`]. `BufferTooLarge` is also
    /// returned when the output length or a source name cannot be represented
    /// by the 32-bit fields in `FILE_NAMES_INFORMATION`.
    pub fn query_names_into(
        &mut self,
        source: &[Vec<u16>],
        mask: Option<&[u16]>,
        output: &mut [u8],
        single_entry: bool,
        restart_scan: bool,
    ) -> Result<DirQuery, DirectoryError> {
        if output.len() < DirInfoClass::Names.min_buffer_len() {
            return Err(DirectoryError::InfoLengthMismatch);
        }

        let maximum_u32 = match usize::try_from(u32::MAX) {
            Ok(maximum) => maximum,
            Err(_) => return Err(DirectoryError::BufferTooLarge),
        };
        let max_name_units = maximum_u32 / std::mem::size_of::<u16>();
        let names_too_long = source.iter().any(|name| name.len() > max_name_units)
            || self.slot.as_ref().is_some_and(|listing| {
                listing.names.iter().any(|name| name.len() > max_name_units)
            });
        if output.len() > maximum_u32 || names_too_long {
            return Err(DirectoryError::BufferTooLarge);
        }

        let query = self.query(
            source,
            mask,
            DirInfoClass::Names,
            output.len(),
            single_entry,
            restart_scan,
        )?;

        for (index, entry) in query.entries.iter().enumerate() {
            let offset = entry.placement.offset;
            let next_entry_distance = query
                .entries
                .get(index + 1)
                .map_or(0, |next| next.placement.offset - offset);
            let next_entry_offset = match u32::try_from(next_entry_distance) {
                Ok(next_entry_offset) => next_entry_offset,
                Err(_) => return Err(DirectoryError::BufferTooLarge),
            };
            let name_length_bytes = std::mem::size_of_val(entry.name.as_slice());
            let name_length = match u32::try_from(name_length_bytes) {
                Ok(name_length) => name_length,
                Err(_) => return Err(DirectoryError::BufferTooLarge),
            };

            output[offset..offset + 4].copy_from_slice(&next_entry_offset.to_le_bytes());
            output[offset + 4..offset + 8].copy_from_slice(&0_u32.to_le_bytes());
            output[offset + 8..offset + 12].copy_from_slice(&name_length.to_le_bytes());

            let name_start = offset + DirInfoClass::Names.fixed_size();
            let name_end = name_start + entry.placement.name_bytes;
            let mut bytes = output[name_start..name_end].iter_mut();
            let units_to_copy = entry.placement.name_bytes.div_ceil(2);
            for unit in entry.name.iter().take(units_to_copy) {
                for byte in unit.to_le_bytes() {
                    let Some(destination) = bytes.next() else {
                        break;
                    };
                    *destination = byte;
                }
            }
        }

        Ok(query)
    }
}

/// Failure of a directory query. [`DirectoryError::status`] gives the
/// NTSTATUS that Wine returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DirectoryError {
    /// `STATUS_INVALID_INFO_CLASS`: the class is not a supported directory
    /// class.
    InvalidInfoClass,
    /// `STATUS_INFO_LENGTH_MISMATCH`: the buffer length violates the class-specific size rule.
    InfoLengthMismatch,
    /// `STATUS_NO_SUCH_FILE`: a fresh handle has no name that matches the mask.
    NoSuchFile,
    /// `STATUS_NO_MORE_FILES`: the listing is exhausted.
    NoMoreFiles,
    /// `STATUS_INVALID_PARAMETER`: the buffer is larger than an allocation can
    /// be. Wine has no such check. The model adds it so its arithmetic cannot
    /// overflow.
    BufferTooLarge,
}

impl DirectoryError {
    /// Returns the NTSTATUS code for this error.
    #[must_use]
    pub fn status(self) -> NtStatus {
        match self {
            Self::InvalidInfoClass => STATUS_INVALID_INFO_CLASS,
            Self::InfoLengthMismatch => STATUS_INFO_LENGTH_MISMATCH,
            Self::NoSuchFile => STATUS_NO_SUCH_FILE,
            Self::NoMoreFiles => STATUS_NO_MORE_FILES,
            Self::BufferTooLarge => STATUS_INVALID_PARAMETER,
        }
    }
}

/// What a raw query did to the caller's `IO_STATUS_BLOCK` values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum IoStatusBlockOutput {
    /// Wine's class-29 rejection leaves both `Status` and `Information` unchanged.
    Unchanged,
}

/// The status and output effects of a raw query that produced no entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawQueryStatus {
    /// NTSTATUS returned by the query.
    pub status: NtStatus,
    /// Number of bytes written to the caller's output buffer.
    pub bytes_written: usize,
    /// Whether Wine left the caller's status block unchanged.
    pub io_status_block: IoStatusBlockOutput,
}

impl fmt::Display for DirectoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInfoClass => f.write_str("invalid directory information class"),
            Self::InfoLengthMismatch => {
                f.write_str("buffer length does not match the information class")
            }
            Self::NoSuchFile => f.write_str("no file matches the mask"),
            Self::NoMoreFiles => f.write_str("no more files"),
            Self::BufferTooLarge => f.write_str("buffer is larger than an allocation can be"),
        }
    }
}

impl std::error::Error for DirectoryError {}

/// Upper-cases one UTF-16 unit for case-insensitive comparison.
fn upper(unit: u16) -> u16 {
    fold_unit(unit, char::to_uppercase)
}

/// Lower-cases one UTF-16 unit, as `towlower` does in the short-name hash.
fn lower(unit: u16) -> u16 {
    fold_unit(unit, char::to_lowercase)
}

fn fold_unit<I: Iterator<Item = char>>(unit: u16, map: fn(char) -> I) -> u16 {
    // A lone surrogate is not a scalar value, so it folds to itself.
    let Some(ch) = char::from_u32(u32::from(unit)) else {
        return unit;
    };
    let mut mapped = map(ch);
    match (mapped.next(), mapped.next()) {
        // A multi-char mapping such as 'ß' -> "SS" keeps the unit, as a
        // one-unit-per-char table does. No BMP char maps to a non-BMP one, so
        // the length guard only refuses a case that does not occur.
        (Some(single), None) if single.len_utf16() == 1 => {
            let mut buf = [0u16; 1];
            single.encode_utf16(&mut buf)[0]
        }
        _ => unit,
    }
}

fn units_equal(a: u16, b: u16, case: Case) -> bool {
    match case {
        Case::Sensitive => a == b,
        Case::Insensitive => upper(a) == upper(b),
    }
}

/// A mask quote matches a literal dot, as in DOS.
fn literal(unit: u16) -> u16 {
    if unit == QUOTE {
        DOT
    } else {
        unit
    }
}

fn is_wildcard(unit: u16) -> bool {
    matches!(unit, STAR | QUESTION | GT | LT | QUOTE)
}

/// Orders names for the listing. The order ignores case, and a case-sensitive
/// comparison breaks ties.
fn compare_names(a: &[u16], b: &[u16]) -> Ordering {
    a.iter()
        .map(|&unit| upper(unit))
        .cmp(b.iter().map(|&unit| upper(unit)))
        .then_with(|| a.cmp(b))
}

/// Returns the first index in `from..end` whose unit matches `c`, or `end`.
fn skip_to(name: &[u16], from: usize, end: usize, c: u16, case: Case) -> usize {
    let mut at = from;
    while at < end
        && name
            .get(at)
            .is_some_and(|&unit| !units_equal(unit, c, case))
    {
        at += 1;
    }
    at
}

/// Port of `match_filename_part` from `unix/file.c`. It matches the name from
/// `start` against the mask from `mask_start`.
fn match_part(name: &[u16], start: usize, mask: &[u16], mask_start: usize, case: Case) -> bool {
    let mut ni = start;
    let mut mi = mask_start;
    while let (Some(&n), Some(&m)) = (name.get(ni), mask.get(mi)) {
        match m {
            STAR => {
                mi += 1;
                while mask.get(mi) == Some(&STAR) {
                    mi += 1;
                }
                let Some(&next) = mask.get(mi) else {
                    return true;
                };
                let c = literal(next);
                while ni < name.len() {
                    if !is_wildcard(c) {
                        ni = skip_to(name, ni, name.len(), c, case);
                    }
                    if match_part(name, ni, mask, mi, case) {
                        return true;
                    }
                    ni += 1;
                }
            }
            LT => {
                mi += 1;
                let mut had_dot = false;
                while ni < name.len() {
                    let mut next_dot = ni;
                    while name.get(next_dot).is_some_and(|&unit| unit != DOT) {
                        next_dot += 1;
                    }
                    if next_dot == name.len() && had_dot {
                        break;
                    }
                    if next_dot < name.len() {
                        had_dot = true;
                        next_dot += 1;
                    }
                    if let Some(&next) = mask.get(mi) {
                        let c = literal(next);
                        while ni < next_dot {
                            if !is_wildcard(c) {
                                ni = skip_to(name, ni, next_dot, c, case);
                            }
                            if match_part(name, ni, mask, mi, case) {
                                return true;
                            }
                            ni += 1;
                        }
                    }
                    ni = next_dot;
                }
            }
            GT => {
                mi += 1;
                if n == DOT {
                    while mask.get(mi) == Some(&GT) {
                        mi += 1;
                    }
                    if mi == mask.len() {
                        ni += 1;
                    }
                } else {
                    ni += 1;
                }
            }
            QUESTION => {
                mi += 1;
                ni += 1;
            }
            _ => {
                if !units_equal(n, literal(m), case) {
                    return false;
                }
                mi += 1;
                ni += 1;
            }
        }
    }
    while mask
        .get(mi)
        .is_some_and(|&unit| matches!(unit, STAR | LT | QUOTE | GT))
    {
        mi += 1;
    }
    ni == name.len() && mi == mask.len()
}

/// `INVALID_DOS_CHARS` of `unix/file.c`, ASCII part. The non-ASCII entry is
/// covered by the `> 0x7f` checks.
const DOS_INVALID: &[u8] = b"*?<>|\"+=,; []";

/// The characters that `is_legal_8dot3_name` rejects in `unix/file.c`.
const LEGAL_8DOT3_INVALID: &[u8] = b"*?<>|\"+=,; []:/\\";

fn in_set(set: &[u8], unit: u16) -> bool {
    u8::try_from(unit).is_ok_and(|byte| set.contains(&byte))
}

/// `is_invalid_dos_char` in `unix/file.c`. It is true for `.` and `~` too, and
/// for every non-ASCII unit.
fn is_invalid_dos_char(unit: u16) -> bool {
    unit > 0x7f || unit == TILDE || unit == DOT || in_set(DOS_INVALID, unit)
}

fn short_char(unit: u16) -> u16 {
    if is_invalid_dos_char(unit) {
        UNDERSCORE
    } else {
        unit
    }
}

/// Maps the low 5 bits of `bits` to the alphabet `ABCDEFGHIJKLMNOPQRSTUVWXYZ012345`.
fn hash_char(bits: u16) -> u16 {
    let value = bits & 0x1f;
    if value < 26 {
        u16::from(b'A') + value
    } else {
        u16::from(b'0') + value - 26
    }
}

/// `is_legal_8dot3_name` in `unix/file.c`. A name that fails it gets a
/// generated short name.
fn is_legal_8dot3(name: &[u16]) -> bool {
    if name.len() > 12 {
        return false;
    }
    // A leading dot is legal only for `.` and `..`.
    if name.first() == Some(&DOT) {
        return name.len() == 1 || name == DOTDOT_NAME;
    }
    let mut dot = None;
    for (index, &unit) in name.iter().enumerate() {
        if unit > 0x7f || in_set(LEGAL_8DOT3_INVALID, unit) {
            return false;
        }
        if unit == DOT {
            if dot.is_some() {
                return false;
            }
            dot = Some(index);
        }
    }
    match dot {
        None => name.len() <= 8,
        Some(at) => at <= 8 && name.len() - at > 1 && name.len() - at < 5,
    }
}

/// `hash_short_file_name` in `unix/file.c`. It gives the 8.3 name of a name
/// that is not a legal 8.3 name, upper-cased as `append_entry` does before
/// matching. `None` means the name is legal and has no short name.
fn short_name(name: &[u16]) -> Option<Vec<u16>> {
    if is_legal_8dot3(name) {
        return None;
    }
    let &last = name.last()?;
    let mut hash: u16 = 0xbeef;
    for (&unit, &next) in name.iter().zip(name.iter().skip(1)) {
        hash = (hash << 3) ^ (hash >> 5) ^ lower(unit) ^ (lower(next) << 8);
    }
    hash = (hash << 3) ^ (hash >> 5) ^ lower(last);

    let first_non_dot = name
        .iter()
        .position(|&unit| unit != DOT)
        .unwrap_or(name.len());
    let mut ext = None;
    for (index, &unit) in name
        .iter()
        .enumerate()
        .take(name.len() - 1)
        .skip(first_non_dot + 1)
    {
        if unit == DOT {
            ext = Some(index);
        }
    }

    let mut short = Vec::with_capacity(12);
    let mut copied = 0;
    for (index, &unit) in name.iter().enumerate() {
        if copied == 4 || Some(index) == ext {
            break;
        }
        if unit != DOT {
            short.push(short_char(unit));
            copied += 1;
        }
    }
    short.resize(5, TILDE);
    short.push(hash_char(hash >> 10));
    short.push(hash_char(hash >> 5));
    short.push(hash_char(hash));
    if let Some(dot_at) = ext {
        short.push(DOT);
        short.extend(
            name.iter()
                .skip(dot_at + 1)
                .take(3)
                .map(|&unit| short_char(unit)),
        );
    }
    Some(short.into_iter().map(upper).collect())
}

/// Tells whether `name` is listed under `mask`. `..` is matched as `.`, as
/// `unix/file.c` does (line 1235). A name that fails the 8.3 rule is also
/// listed when its short name matches.
fn name_matches_mask(name: &[u16], mask: Option<&[u16]>, case: Case) -> bool {
    let Some(pattern) = mask else {
        return true;
    };
    let subject = if name == DOTDOT_NAME { DOT_NAME } else { name };
    match_part(subject, 0, pattern, 0, case)
        || short_name(name).is_some_and(|short| match_part(&short, 0, pattern, 0, case))
}

/// The names of one directory that match a mask, in listing order.
#[derive(Debug)]
struct Listing {
    mask: Vec<u16>,
    names: Vec<Vec<u16>>,
    pos: usize,
}

impl Listing {
    fn from_source(source: &[Vec<u16>], mask: Option<&[u16]>, case: Case) -> Self {
        let mut others: Vec<Vec<u16>> = source
            .iter()
            .filter(|name| name.as_slice() != DOT_NAME && name.as_slice() != DOTDOT_NAME)
            .cloned()
            .collect();
        others.sort_by(|a, b| compare_names(a, b));
        let names = [DOT_NAME, DOTDOT_NAME]
            .into_iter()
            .map(<[u16]>::to_vec)
            .chain(others)
            .filter(|name| name_matches_mask(name, mask, case))
            .collect();
        Self {
            mask: mask.unwrap_or(&[]).to_vec(),
            names,
            pos: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fit {
    Placed(EntryPlacement),
    Full,
}

/// Rounds `len` up to a multiple of 8. Entries start on 8-byte boundaries.
const fn align8(len: usize) -> usize {
    // `used` never exceeds the buffer length, so `+ 7` cannot overflow.
    (len + 7) & !7
}

/// Places one entry after `used` bytes. The first entry of a query is cut
/// short to fit. Later entries that do not fit whole are left for the next
/// query.
fn place_entry(
    class: DirInfoClass,
    used: usize,
    buffer_len: usize,
    name: &[u16],
    first: bool,
) -> Fit {
    let start = align8(used);
    let header_end = start + class.fixed_size();
    if header_end > buffer_len {
        return Fit::Full;
    }
    let room = buffer_len - header_end;
    let name_bytes = std::mem::size_of_val(name);
    if !first && name_bytes > room {
        return Fit::Full;
    }
    let copied = name_bytes.min(room);
    Fit::Placed(EntryPlacement {
        offset: start,
        name_bytes: copied,
        end: header_end + copied,
        truncated: name_bytes > room,
    })
}
