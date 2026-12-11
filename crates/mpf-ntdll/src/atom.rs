//! Safe model of Wine `dlls/ntdll/atom.c`: the atom table behind
//! `RtlAddAtomToAtomTable`, `RtlLookupAtomInAtomTable`,
//! `RtlQueryAtomInAtomTable`, `RtlDeleteAtomFromAtomTable`,
//! `RtlPinAtomInAtomTable`, `RtlEmptyAtomTable` and `RtlDestroyAtomTable`.
//!
//! Port notes:
//! - The C `RTL_ATOM_TABLE` is a heap object guarded by a critical section.
//!   Here it is the owned value [`AtomTable`]. Mutating calls take `&mut self`.
//! - The C hash buckets are chains of entries with head insertion. Each bucket
//!   here is a list of atoms, newest first. [`AtomTable::empty`] walks the
//!   buckets in ascending order, as the C loop does.
//! - Atom values follow `handletable.c`. A freed handle goes on a LIFO free
//!   list and is reused before a fresh index is taken. At most `0x4000` handles
//!   exist, so the string atoms `0xC000..=0xFFFF` are the whole handle space.
//! - Integer atoms `1..0xC000` are never stored. The string `#123` is read as
//!   integer `123`, and the digits wrap at 16 bits as C's `USHORT` does.
//! - Names are compared and hashed with a case fold. The fold is Rust's simple
//!   upper-case mapping, kept only when it round-trips to the input. This
//!   approximates the Wine upcase table without the locale data.
//! - [`AtomTable::query`] preserves the reference and pin counts that C writes
//!   even when an empty name buffer returns `STATUS_BUFFER_TOO_SMALL`.
//! - The NTSTATUS codes come from [`AtomError::status`].
//!
//! # Deviations
//!
//! - A string name is read up to its first NUL unit, or to the end of the
//!   slice when there is no NUL. C reads a NUL-terminated string and has no
//!   length of its own.
//! - Buffer sizes are counted in UTF-16 units. [`AtomInfo::name_len`] and
//!   [`AtomError::BufferTooSmall`] are counted in bytes, as C's `Len` is.
//! - `name_len` is `0` when no buffer is given. C leaves `Len` unchanged when
//!   its `len` pointer is NULL.
//! - Integer-atom names are truncated by buffer units. C compares a byte count
//!   with a character count, which looks like a bug.
//! - Reference counts are `u16` and wrap, as C's `WORD` does. The pin flag is a
//!   `bool`, not a `UCHAR`.
//! - Case folding uses Rust's Unicode tables, not the locale tables that Wine
//!   loads, so a few characters may fold differently.
//! - `RtlCreateAtomTable` is not reused, and its `ret_table` out-parameter is
//!   not modelled. [`AtomTable::new`] applies the bucket-count clamp.
//! - There is no locking. The table is `&mut`, so the critical section is not
//!   needed.
//! - [`AtomTable::empty`] and [`AtomTable::pin`] return `()`. The export-shaped
//!   [`rtl_empty_atom_table`] and [`rtl_destroy_atom_table`] wrappers model a NULL table with
//!   `Option`; malformed native signatures cannot be represented by the owned type.
//!
//! # Out of scope
//!
//! - The process-wide atom table, and the `NtAddAtom`, `NtQueryInformationAtom`
//!   and `NtDeleteAtom` syscalls. They need process and kernel state, which an
//!   owned table does not have.
//! - The last-error slot in the TEB. It belongs to the Win32 wrappers.
//! - Threads and critical sections, including `RtlAtomTestThread`. The owned
//!   table has no sharing to test.
//! - Heap allocation failure. `Vec` and `BTreeMap` abort on out-of-memory, so
//!   only the 0x4000 handle limit is modelled.
//! - `TRACE` logging.
//! - Locale-table case folding (`RtlUpcaseUnicodeChar` in `locale.c`).

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;

use crate::ntstatus::{
    NtStatus, STATUS_BUFFER_TOO_SMALL, STATUS_INVALID_HANDLE, STATUS_INVALID_PARAMETER,
    STATUS_NO_MEMORY, STATUS_OBJECT_NAME_INVALID, STATUS_OBJECT_NAME_NOT_FOUND, STATUS_SUCCESS,
    STATUS_WAS_LOCKED,
};

const MAX_ATOM_LEN: usize = 255;
const MAX_ATOMS: u16 = 0x4000;
const HASH_SIZE: u32 = 37;
const MIN_HASH_SIZE: u32 = 4;
const MAX_HASH_SIZE: u32 = 0x200;

/// An atom value. Values `1..MAXINTATOM` are integer atoms. Values
/// `MAXINTATOM..=0xFFFF` are string atoms.
pub type RtlAtom = u16;

/// The first string atom. Integer atoms are below this value.
pub const MAXINTATOM: RtlAtom = 0xC000;

/// A name given to the table: an integer atom or a UTF-16 string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtomName<'a> {
    /// An integer atom, passed in C as a pointer value below `0x10000`.
    Integer(u16),
    /// A UTF-16 string. It is read up to the first NUL unit, or to the end of
    /// the slice when there is no NUL.
    Str(&'a [u16]),
}

/// Data reported by [`AtomTable::query`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AtomInfo {
    /// Reference count. Integer atoms report `1`.
    pub ref_count: u32,
    /// `1` when the atom is pinned, else `0`. Integer atoms report `1`.
    pub pin_count: u32,
    /// Bytes written to the buffer, not counting the NUL. `0` when no buffer
    /// was given.
    pub name_len: usize,
}

/// Controls which atoms [`rtl_empty_atom_table`] removes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum AtomTableEmptyMode {
    /// Remove unpinned atoms and retain pinned atoms, matching `delete_pinned = FALSE`.
    KeepPinned,
    /// Remove pinned and unpinned atoms, matching `delete_pinned = TRUE`.
    DeletePinned,
}

/// Failure of an atom table call. [`AtomError::status`] gives the NTSTATUS
/// that Wine returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum AtomError {
    /// `STATUS_INVALID_PARAMETER`: an integer atom or `#` number outside
    /// `1..MAXINTATOM`, or a string longer than 255 units.
    InvalidParameter,
    /// `STATUS_OBJECT_NAME_INVALID`: the name is empty.
    ObjectNameInvalid,
    /// `STATUS_OBJECT_NAME_NOT_FOUND`: no entry has this name.
    ObjectNameNotFound,
    /// `STATUS_INVALID_HANDLE`: the atom is zero, or it is not in use.
    InvalidHandle,
    /// `STATUS_WAS_LOCKED`: the atom is pinned and cannot be deleted.
    WasLocked,
    /// `STATUS_NO_MEMORY`: all 0x4000 string atoms are in use.
    NoMemory,
    /// `STATUS_BUFFER_TOO_SMALL`: the buffer has no room for the NUL.
    BufferTooSmall {
        /// Name size in bytes, not counting the NUL.
        required_len: usize,
        /// Reference count written by Wine before the buffer error.
        ref_count: u32,
        /// Pin count written by Wine before the buffer error.
        pin_count: u32,
    },
}

impl AtomError {
    /// Returns the NTSTATUS code for this error.
    pub fn status(self) -> NtStatus {
        match self {
            Self::InvalidParameter => STATUS_INVALID_PARAMETER,
            Self::ObjectNameInvalid => STATUS_OBJECT_NAME_INVALID,
            Self::ObjectNameNotFound => STATUS_OBJECT_NAME_NOT_FOUND,
            Self::InvalidHandle => STATUS_INVALID_HANDLE,
            Self::WasLocked => STATUS_WAS_LOCKED,
            Self::NoMemory => STATUS_NO_MEMORY,
            Self::BufferTooSmall { .. } => STATUS_BUFFER_TOO_SMALL,
        }
    }
}

impl fmt::Display for AtomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameter => f.write_str("invalid parameter"),
            Self::ObjectNameInvalid => f.write_str("object name is invalid"),
            Self::ObjectNameNotFound => f.write_str("object name not found"),
            Self::InvalidHandle => f.write_str("invalid atom handle"),
            Self::WasLocked => f.write_str("atom is pinned"),
            Self::NoMemory => f.write_str("atom table is full"),
            Self::BufferTooSmall { required_len, .. } => {
                write!(f, "buffer too small, {required_len} bytes required")
            }
        }
    }
}

impl std::error::Error for AtomError {}

/// An owned atom table, the model of `RTL_ATOM_TABLE`.
#[derive(Debug, Clone)]
pub struct AtomTable {
    bucket_count: u32,
    buckets: BTreeMap<u32, Vec<RtlAtom>>,
    entries: BTreeMap<RtlAtom, Entry>,
    free: Vec<RtlAtom>,
    fresh: u16,
}

#[derive(Debug, Clone)]
struct Entry {
    atom: RtlAtom,
    name: Vec<u16>,
    bucket: u32,
    ref_count: u16,
    pinned: bool,
}

enum Resolved<'a> {
    Integral(RtlAtom),
    Text(&'a [u16]),
}

impl AtomTable {
    /// Creates an empty table with `bucket_count` hash buckets, as
    /// `RtlCreateAtomTable` does. A count outside `4..=0x200` is replaced by 37.
    pub fn new(bucket_count: u32) -> Self {
        Self {
            bucket_count: clamp_bucket_count(bucket_count),
            buckets: BTreeMap::new(),
            entries: BTreeMap::new(),
            free: Vec::new(),
            fresh: 0,
        }
    }

    /// Adds `name` and returns its atom, as `RtlAddAtomToAtomTable` does. A
    /// string that is already present gains a reference and keeps its atom.
    /// An integer name is returned as it is and is not stored.
    ///
    /// # Errors
    ///
    /// Returns `ObjectNameInvalid` for an empty string. Returns
    /// `InvalidParameter` for an integer or `#` number outside `1..MAXINTATOM`,
    /// or for a string longer than 255 units. Returns `NoMemory` when all
    /// 0x4000 string atoms are in use.
    pub fn add(&mut self, name: AtomName<'_>) -> Result<RtlAtom, AtomError> {
        match classify(name)? {
            Resolved::Integral(atom) => Ok(atom),
            Resolved::Text(text) => self.add_text(text),
        }
    }

    /// Finds the atom for `name` without changing any count, as
    /// `RtlLookupAtomInAtomTable` does. Integer names are returned as they are.
    ///
    /// # Errors
    ///
    /// Returns the same name errors as [`AtomTable::add`]. Returns
    /// `ObjectNameNotFound` when no string entry has this name.
    pub fn lookup(&self, name: AtomName<'_>) -> Result<RtlAtom, AtomError> {
        match classify(name)? {
            Resolved::Integral(atom) => Ok(atom),
            Resolved::Text(text) => {
                let bucket = self.bucket_of(text);
                self.find(bucket, text)
                    .map(|entry| entry.atom)
                    .ok_or(AtomError::ObjectNameNotFound)
            }
        }
    }

    /// Drops one reference to `atom`, as `RtlDeleteAtomFromAtomTable` does. The
    /// entry is removed when its count reaches zero. Integer atoms are accepted
    /// and nothing is removed.
    ///
    /// # Errors
    ///
    /// Returns `InvalidHandle` for atom zero or an atom that is not in use.
    /// Returns `WasLocked` for a pinned atom.
    pub fn delete(&mut self, atom: RtlAtom) -> Result<(), AtomError> {
        if atom == 0 {
            return Err(AtomError::InvalidHandle);
        }
        if atom < MAXINTATOM {
            return Ok(());
        }
        let entry = self
            .entries
            .get_mut(&atom)
            .ok_or(AtomError::InvalidHandle)?;
        if entry.pinned {
            return Err(AtomError::WasLocked);
        }
        entry.ref_count = entry.ref_count.wrapping_sub(1);
        if entry.ref_count == 0 {
            self.release(atom);
        }
        Ok(())
    }

    /// Reads the counts and, when `buffer` is given, the name of `atom`, as
    /// `RtlQueryAtomInAtomTable` does. The name is copied with a NUL after it.
    /// If it does not fit, it is cut to the buffer.
    ///
    /// # Errors
    ///
    /// Returns `InvalidParameter` for atom zero and `InvalidHandle` for an
    /// atom that is not in use. Returns `BufferTooSmall` with the counts and
    /// required name length when `buffer` is empty.
    pub fn query(&self, atom: RtlAtom, buffer: Option<&mut [u16]>) -> Result<AtomInfo, AtomError> {
        if atom == 0 {
            return Err(AtomError::InvalidParameter);
        }
        let (ref_count, pin_count, name) = if atom < MAXINTATOM {
            (1, 1, Cow::Owned(integral_name(atom)))
        } else {
            let entry = self.entries.get(&atom).ok_or(AtomError::InvalidHandle)?;
            (
                u32::from(entry.ref_count),
                u32::from(entry.pinned),
                Cow::Borrowed(entry.name.as_slice()),
            )
        };
        let name_len = match buffer {
            Some(units) => copy_name(&name, units, ref_count, pin_count)?,
            None => 0,
        };
        Ok(AtomInfo {
            ref_count,
            pin_count,
            name_len,
        })
    }

    /// Pins `atom`, so that it survives `empty(false)` and cannot be deleted.
    /// Pinning an integer atom, or an atom that is not in use, does nothing.
    pub fn pin(&mut self, atom: RtlAtom) {
        if let Some(entry) = self.entries.get_mut(&atom) {
            entry.pinned = true;
        }
    }

    /// Removes every string entry, as `RtlEmptyAtomTable` does. Pinned entries
    /// stay unless `delete_pinned` is set. Entries are removed in bucket order,
    /// newest first within a bucket. Their atoms are reused in that order.
    pub fn empty(&mut self, delete_pinned: bool) {
        let mut doomed = Vec::new();
        let entries = &self.entries;
        for chain in self.buckets.values_mut() {
            chain.retain(|atom| {
                let keep = !delete_pinned && entries.get(atom).is_some_and(|entry| entry.pinned);
                if !keep {
                    doomed.push(*atom);
                }
                keep
            });
        }
        for atom in doomed {
            self.entries.remove(&atom);
            self.free.push(atom);
        }
    }

    fn add_text(&mut self, text: &[u16]) -> Result<RtlAtom, AtomError> {
        let bucket = self.bucket_of(text);
        if let Some(entry) = self.find_mut(bucket, text) {
            entry.ref_count = entry.ref_count.wrapping_add(1);
            return Ok(entry.atom);
        }
        let atom = self.allocate()?;
        self.buckets.entry(bucket).or_default().insert(0, atom);
        self.entries.insert(
            atom,
            Entry {
                atom,
                name: text.to_vec(),
                bucket,
                ref_count: 1,
                pinned: false,
            },
        );
        Ok(atom)
    }

    fn allocate(&mut self) -> Result<RtlAtom, AtomError> {
        if let Some(atom) = self.free.pop() {
            return Ok(atom);
        }
        if self.fresh >= MAX_ATOMS {
            return Err(AtomError::NoMemory);
        }
        let atom = MAXINTATOM
            .checked_add(self.fresh)
            .ok_or(AtomError::NoMemory)?;
        self.fresh += 1;
        Ok(atom)
    }

    fn release(&mut self, atom: RtlAtom) {
        let Some(entry) = self.entries.remove(&atom) else {
            return;
        };
        if let Some(chain) = self.buckets.get_mut(&entry.bucket) {
            chain.retain(|&member| member != atom);
        }
        self.free.push(atom);
    }

    fn bucket_of(&self, text: &[u16]) -> u32 {
        hash_name(text) % self.bucket_count
    }

    fn find_atom(&self, bucket: u32, text: &[u16]) -> Option<RtlAtom> {
        self.buckets.get(&bucket)?.iter().copied().find(|atom| {
            self.entries
                .get(atom)
                .is_some_and(|entry| same_name(&entry.name, text))
        })
    }

    fn find(&self, bucket: u32, text: &[u16]) -> Option<&Entry> {
        let atom = self.find_atom(bucket, text)?;
        self.entries.get(&atom)
    }

    fn find_mut(&mut self, bucket: u32, text: &[u16]) -> Option<&mut Entry> {
        let atom = self.find_atom(bucket, text)?;
        self.entries.get_mut(&atom)
    }
}

/// Pins an atom in an owned table and returns its NTSTATUS.
///
/// Mirrors Wine's `RtlPinAtomInAtomTable`: `None` models a null table pointer and returns
/// [`STATUS_INVALID_PARAMETER`]. For a valid table, pinning an integer atom or an atom that is not
/// in use is a no-op, and the function returns [`STATUS_SUCCESS`]. This safe owned model cannot
/// represent a non-null table with a corrupted native signature.
#[must_use]
pub fn rtl_pin_atom_in_atom_table(atom_table: Option<&mut AtomTable>, atom: RtlAtom) -> NtStatus {
    let Some(table_ref) = atom_table else {
        return STATUS_INVALID_PARAMETER;
    };
    table_ref.pin(atom);
    STATUS_SUCCESS
}

/// Empties an owned atom table and returns its NTSTATUS.
///
/// Mirrors Wine's `RtlEmptyAtomTable`: `None` models a null table pointer and returns
/// [`STATUS_INVALID_PARAMETER`]. For a valid table, [`AtomTableEmptyMode`] selects whether pinned
/// entries are retained, and the function returns [`STATUS_SUCCESS`]. This safe owned model cannot
/// represent a non-null table with a corrupted native signature.
///
/// # Returns
///
/// `STATUS_INVALID_PARAMETER` for `None`; otherwise `STATUS_SUCCESS`.
#[must_use]
pub fn rtl_empty_atom_table(
    atom_table: Option<&mut AtomTable>,
    mode: AtomTableEmptyMode,
) -> NtStatus {
    let Some(table_ref) = atom_table else {
        return STATUS_INVALID_PARAMETER;
    };
    table_ref.empty(matches!(mode, AtomTableEmptyMode::DeletePinned));
    STATUS_SUCCESS
}

/// Consumes and destroys an owned atom table.
///
/// Mirrors Wine's `RtlDestroyAtomTable`: `None` models a null table pointer and returns
/// [`STATUS_INVALID_PARAMETER`]. A valid table is consumed, dropping all of its entries, including
/// pinned atoms, and returns [`STATUS_SUCCESS`]. This safe owned model cannot represent a non-null
/// table with a corrupted native signature, which Wine also rejects as invalid.
#[must_use]
pub fn rtl_destroy_atom_table(atom_table: Option<AtomTable>) -> NtStatus {
    match atom_table {
        Some(_table) => STATUS_SUCCESS,
        None => STATUS_INVALID_PARAMETER,
    }
}

fn clamp_bucket_count(requested: u32) -> u32 {
    if (MIN_HASH_SIZE..=MAX_HASH_SIZE).contains(&requested) {
        requested
    } else {
        HASH_SIZE
    }
}

/// Applies the name rules of `is_integral_atom`. The `#` form is checked
/// before the length, so a long `#` number is still an integer atom error.
fn classify(name: AtomName<'_>) -> Result<Resolved<'_>, AtomError> {
    match name {
        AtomName::Integer(value) => integral_value(value).map(Resolved::Integral),
        AtomName::Str(units) => {
            let text = nul_terminated(units);
            if text.is_empty() {
                return Err(AtomError::ObjectNameInvalid);
            }
            if let Some(value) = parse_hash_form(text) {
                return integral_value(value).map(Resolved::Integral);
            }
            if text.len() > MAX_ATOM_LEN {
                return Err(AtomError::InvalidParameter);
            }
            Ok(Resolved::Text(text))
        }
    }
}

fn integral_value(value: u16) -> Result<RtlAtom, AtomError> {
    if (1..MAXINTATOM).contains(&value) {
        Ok(value)
    } else {
        Err(AtomError::InvalidParameter)
    }
}

fn nul_terminated(units: &[u16]) -> &[u16] {
    let end = units
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(units.len());
    &units[..end]
}

/// Parses `#` followed by one or more decimal digits. The value wraps at 16
/// bits, as C's `USHORT` does.
fn parse_hash_form(text: &[u16]) -> Option<u16> {
    let (&first, digits) = text.split_first()?;
    if first != u16::from(b'#') || digits.is_empty() {
        return None;
    }
    digits.iter().try_fold(0_u16, |value, &unit| {
        let digit = decimal_digit(unit)?;
        Some(value.wrapping_mul(10).wrapping_add(digit))
    })
}

fn decimal_digit(unit: u16) -> Option<u16> {
    match unit {
        0x30..=0x39 => Some(unit - 0x30),
        _ => None,
    }
}

fn integral_name(atom: RtlAtom) -> Vec<u16> {
    format!("#{atom}").encode_utf16().collect()
}

/// Copies `units` into `buffer` and adds a NUL. A name that does not fit is cut
/// to the buffer. Returns the number of bytes copied, not counting the NUL.
fn copy_name(
    units: &[u16],
    buffer: &mut [u16],
    ref_count: u32,
    pin_count: u32,
) -> Result<usize, AtomError> {
    let Some(room) = buffer.len().checked_sub(1) else {
        return Err(AtomError::BufferTooSmall {
            required_len: 2 * units.len(),
            ref_count,
            pin_count,
        });
    };
    let copied = units.len().min(room);
    buffer[..copied].copy_from_slice(&units[..copied]);
    buffer[copied] = 0;
    Ok(2 * copied)
}

fn hash_name(text: &[u16]) -> u32 {
    text.iter().fold(0_u32, |hash, &unit| {
        hash.wrapping_mul(65_599)
            .wrapping_add(u32::from(fold(unit)))
    })
}

fn same_name(stored: &[u16], text: &[u16]) -> bool {
    stored.len() == text.len() && stored.iter().zip(text).all(|(&a, &b)| fold(a) == fold(b))
}

/// Case-folds one UTF-16 unit. A surrogate or a unit that is not a scalar
/// value is returned unchanged.
fn fold(unit: u16) -> u16 {
    let Some(ch) = char::from_u32(u32::from(unit)) else {
        return unit;
    };
    let upper = simple_upper(ch);
    // Only a mapping that lower-cases back to `ch` is folded. Without this check
    // `ı` (U+0131) and `ſ` (U+017F) would fold onto `I` and `S`, which Wine's
    // table does not do.
    let round_trips = single_char(upper.to_lowercase()) == Some(ch);
    match u16::try_from(u32::from(upper)) {
        Ok(folded) if round_trips => folded,
        _ => unit,
    }
}

fn simple_upper(ch: char) -> char {
    // Wine's table maps these title-case characters to one upper-case unit.
    // Rust's `to_uppercase` expands them to two characters, so they are mapped
    // here.
    let mapped = match u32::from(ch) {
        0x1F80..=0x1F87 | 0x1F90..=0x1F97 | 0x1FA0..=0x1FA7 => Some(u32::from(ch) + 8),
        0x1FB3 => Some(0x1FBC),
        0x1FC3 => Some(0x1FCC),
        0x1FF3 => Some(0x1FFC),
        _ => None,
    };
    mapped
        .and_then(char::from_u32)
        .or_else(|| single_char(ch.to_uppercase()))
        .unwrap_or(ch)
}

fn single_char(mut chars: impl Iterator<Item = char>) -> Option<char> {
    let first = chars.next()?;
    chars.next().is_none().then_some(first)
}
