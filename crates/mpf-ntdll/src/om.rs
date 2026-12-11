//! Object-manager name rules, modelled as a pure in-memory namespace.
//!
//! `dlls/ntdll/om.c` is not in the reference tree (Wine 11.22 has no file at
//! that path). The rules it relies on live in the files below, and this module
//! mirrors them:
//!
//! - `dlls/ntdll/unix/sync.c`, `validate_open_object_attributes`: the
//!   `OBJECT_ATTRIBUTES` length, and a root directory without a name.
//! - `server/request.c`, `get_object_attributes`: odd name lengths, the 65534
//!   byte limit, and a root directory that is ignored when the name is empty.
//! - `server/object.c`, `lookup_named_object` and `create_object_with_name`, and
//!   `server/symlink.c`, `symlink_lookup_name`: path syntax, recursive
//!   symbolic-link expansion and its depth limit, and create/open outcomes.
//! - `server/directory.c`, `directory_lookup_name` and `find_object_index`:
//!   per-element lookup, including the trailing-separator and double-separator
//!   rules, and the ordering of directory enumeration.
//! - `server/object.c`, `namespace_add`, `find_object_index`, and
//!   `server/unicode.c`, `hash_strW`: the default seven-bucket directory
//!   enumeration order.
//! - `server/handle.c`, `open_object`: opening a parent with an empty name.
//! - `include/winternl.h`: the `OBJ_*` attribute bits and the size of
//!   `OBJECT_ATTRIBUTES`.
//!
//! Lookup is exact unless `OBJ_CASE_INSENSITIVE` is set. Then the newest
//! matching entry wins, as the server's hash lookup does. Directory enumeration
//! visits default-size hash buckets in ascending order and entries within each
//! bucket newest-first. Symbolic-link targets resolve independently before an
//! original path suffix is resumed; target paths must be absolute, so relative
//! targets fail with `STATUS_OBJECT_PATH_SYNTAX_BAD`.
//!
//! # Deviations from Wine
//!
//! - `OBJECT_ATTRIBUTES` uses the 64-bit layout, 48 bytes.
//! - Wine passes the root directory as a handle. Here it is the canonical path
//!   of a directory in the [`Namespace`]. The handle table lives in
//!   `crate::object`, and this module does not call into it.
//! - A name buffer shorter than its `Length` is reported as
//!   [`ObjectError::AccessViolation`]. Wine takes a fault instead.
//! - Name comparison and hash folding use the crate's Unicode case mappings,
//!   which cover ASCII and Latin-1 only.
//! - Directories use Wine's default seven-bucket hash size; special directories
//!   created with a different hash size are not represented.
//! - A create under a non-directory parent is rejected with
//!   [`ObjectError::PathNotFound`]. Wine links the new object under that parent
//!   without a type check, because `directory_link_name` assumes a directory.
//! - Unknown `OBJ_*` bits are accepted, as the Wine path does.
//! - The `\BaseNamedObjects` prefix and the other namespace roots are not
//!   special. They are ordinary directories that the caller creates.
//!
//! # Out of scope
//!
//! - Live kernel objects, handle allocation, handle lifetime, close, and
//!   deletion. These need the server's handle and object lifecycle. The handle
//!   table is `crate::object`.
//! - Relative symbolic-link targets are rejected with
//!   `STATUS_OBJECT_PATH_SYNTAX_BAD`; resolving relative targets is not modelled.
//!   `\??\`, `\DosDevices\`, and `\GLOBAL??\` are ordinary names, not aliases
//!   to an OS namespace.
//! - Security descriptors (`sd_len`, `default_set_sd`). They need the OS
//!   security model.
//! - Pointer validation and alignment (`STATUS_DATATYPE_MISALIGNMENT`). Slices
//!   are always aligned.
//! - Permanence, exclusive access, and kernel handles. They only have meaning
//!   for live handles.
//! - Syscalls and Win32 wrappers.

use crate::ntstatus::{
    NtStatus, STATUS_ACCESS_VIOLATION, STATUS_BUFFER_TOO_SMALL, STATUS_INVALID_HANDLE,
    STATUS_INVALID_PARAMETER, STATUS_NO_MORE_ENTRIES, STATUS_OBJECT_NAME_COLLISION,
    STATUS_OBJECT_NAME_EXISTS, STATUS_OBJECT_NAME_INVALID, STATUS_OBJECT_NAME_NOT_FOUND,
    STATUS_OBJECT_PATH_NOT_FOUND, STATUS_OBJECT_PATH_SYNTAX_BAD, STATUS_OBJECT_TYPE_MISMATCH,
    STATUS_SUCCESS,
};
use crate::unicode::{rtl_downcase_unicode_char, rtl_upcase_unicode_char};
use std::fmt;

/// `sizeof(OBJECT_ATTRIBUTES)` on 64-bit targets (`include/winternl.h:2702`).
pub const OBJECT_ATTRIBUTES_SIZE: u32 = 48;

/// Name lengths in bytes at or above this value are rejected (`server/request.c`).
pub const OBJECT_NAME_LENGTH_LIMIT: u16 = 65534;

/// The x64 size of Wine's `DIRECTORY_BASIC_INFORMATION` record.
pub const DIRECTORY_BASIC_INFORMATION_SIZE: usize = 32;

const WCHAR_SIZE: usize = std::mem::size_of::<u16>();
const DIRECTORY_HASH_SIZE: u32 = 7;
// `ntstatus` does not expose this success status, which directory queries use for partial pages.
const STATUS_MORE_ENTRIES: NtStatus = 0x0000_0105;
/// Wine's `lookup_named_object` rejects symbolic-link expansion past this depth.
const SYMBOLIC_LINK_RECURSION_LIMIT: usize = 32;

/// `OBJ_PERMANENT` from `include/winternl.h:3522`.
pub const OBJ_PERMANENT: u32 = 0x0000_0010;
/// `OBJ_EXCLUSIVE` from `include/winternl.h:3523`.
pub const OBJ_EXCLUSIVE: u32 = 0x0000_0020;
/// `OBJ_CASE_INSENSITIVE` from `include/winternl.h:3524`.
pub const OBJ_CASE_INSENSITIVE: u32 = 0x0000_0040;
/// `OBJ_OPENIF` from `include/winternl.h:3525`.
pub const OBJ_OPENIF: u32 = 0x0000_0080;
/// `OBJ_OPENLINK` from `include/winternl.h:3526`.
pub const OBJ_OPENLINK: u32 = 0x0000_0100;
/// `OBJ_KERNEL_HANDLE` from `include/winternl.h:3527`.
pub const OBJ_KERNEL_HANDLE: u32 = 0x0000_0200;

/// Path separator `\`.
const BACKSLASH: u16 = 0x005C;

/// The root directory `\`, which always exists.
const ROOT: &[u16] = &[BACKSLASH];

/// Errors from the name rules. Each maps to one NTSTATUS via [`ObjectError::status`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectError {
    /// The attributes pointer is absent, `Length` is not `OBJECT_ATTRIBUTES_SIZE`, a
    /// symbolic-link target is empty or omitted, or resolution exceeds Wine's
    /// 32-link limit.
    InvalidParameter,
    /// The name has an odd length, reaches the length limit, or is a root
    /// directory without a name. Also a double or trailing separator.
    NameInvalid,
    /// A name with a root must not start with `\`, and a name without a root
    /// must start with `\`. A symbolic-link target used for resolution must also
    /// be absolute.
    PathSyntaxBad,
    /// An intermediate element or a symbolic-link target does not resolve.
    PathNotFound,
    /// The final element of an open does not exist.
    NameNotFound,
    /// The final element of a create already exists.
    NameCollision,
    /// The existing entry has a different kind from the one requested.
    TypeMismatch,
    /// The name buffer is shorter than the name's `Length`.
    AccessViolation,
    /// The root directory does not exist in the namespace.
    InvalidHandle,
}

impl ObjectError {
    /// The NTSTATUS that ntdll returns for this error.
    pub fn status(self) -> NtStatus {
        match self {
            Self::InvalidParameter => STATUS_INVALID_PARAMETER,
            Self::NameInvalid => STATUS_OBJECT_NAME_INVALID,
            Self::PathSyntaxBad => STATUS_OBJECT_PATH_SYNTAX_BAD,
            Self::PathNotFound => STATUS_OBJECT_PATH_NOT_FOUND,
            Self::NameNotFound => STATUS_OBJECT_NAME_NOT_FOUND,
            Self::NameCollision => STATUS_OBJECT_NAME_COLLISION,
            Self::TypeMismatch => STATUS_OBJECT_TYPE_MISMATCH,
            Self::AccessViolation => STATUS_ACCESS_VIOLATION,
            Self::InvalidHandle => STATUS_INVALID_HANDLE,
        }
    }
}

impl fmt::Display for ObjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameter => write!(f, "object attributes are invalid"),
            Self::NameInvalid => write!(f, "object name is invalid"),
            Self::PathSyntaxBad => write!(f, "object path syntax is bad"),
            Self::PathNotFound => write!(f, "object path element not found"),
            Self::NameNotFound => write!(f, "object name not found"),
            Self::NameCollision => write!(f, "object name already exists"),
            Self::TypeMismatch => write!(f, "object type does not match the existing entry"),
            Self::AccessViolation => write!(f, "name buffer is shorter than its length"),
            Self::InvalidHandle => write!(f, "root directory does not exist"),
        }
    }
}

impl std::error::Error for ObjectError {}

/// A `UNICODE_STRING` used as an object name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectName<'a> {
    /// Name length in bytes. Must be even.
    pub length: u16,
    /// The buffer that `length` refers to. The first `length / 2` units are the name.
    pub buffer: &'a [u16],
}

/// The fields of `OBJECT_ATTRIBUTES` that the name rules read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectAttributes<'a> {
    /// The `Length` field. Must equal [`OBJECT_ATTRIBUTES_SIZE`].
    pub length: u32,
    /// The root directory's canonical path, standing in for `RootDirectory`.
    pub root_directory: Option<&'a [u16]>,
    /// The name, or `None` for an anonymous object.
    pub object_name: Option<ObjectName<'a>>,
    /// The `OBJ_*` flags.
    pub attributes: u32,
}

impl<'a> ObjectAttributes<'a> {
    /// Builds attributes with `length` set to [`OBJECT_ATTRIBUTES_SIZE`].
    pub fn new(
        object_name: Option<ObjectName<'a>>,
        root_directory: Option<&'a [u16]>,
        attributes: u32,
    ) -> Self {
        Self {
            length: OBJECT_ATTRIBUTES_SIZE,
            root_directory,
            object_name,
            attributes,
        }
    }
}

/// The kind of a namespace entry. Two entries match only when their kinds are equal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    /// A directory, which can hold other entries.
    Directory,
    /// A non-directory object with an opaque type tag.
    Object(u32),
    /// A symbolic link, created with [`Namespace::create_symbolic_link`].
    SymbolicLink,
}

/// The outcome of a successful create.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CreateOutcome {
    /// No name was given, so nothing is stored.
    Anonymous,
    /// A new entry was stored at this canonical path.
    Created(Vec<u16>),
    /// `OBJ_OPENIF` found an entry of the same kind at this canonical path.
    Existing(Vec<u16>),
}

impl CreateOutcome {
    /// The NTSTATUS for this outcome: `STATUS_OBJECT_NAME_EXISTS` for
    /// `Existing`, and `STATUS_SUCCESS` otherwise.
    pub fn status(&self) -> NtStatus {
        match self {
            Self::Existing(_) => STATUS_OBJECT_NAME_EXISTS,
            Self::Anonymous | Self::Created(_) => STATUS_SUCCESS,
        }
    }
}

/// Whether a directory query returns one entry or every entry that fits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectoryQueryMode {
    /// Return at most one entry. An undersized buffer produces `STATUS_BUFFER_TOO_SMALL`.
    SingleEntry,
    /// Return all complete entries that fit. A partial page produces `STATUS_MORE_ENTRIES`.
    AllEntries,
}

/// Whether a query starts at the beginning or continues at its supplied context.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectoryQueryScan {
    /// Continue at the zero-based entry offset in `context`.
    Continue,
    /// Start at the first entry, ignoring `context` for this query.
    Restart,
}

/// The result status of a directory query.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectoryQueryStatus {
    /// At least one complete entry was returned.
    Success,
    /// A multi-entry query's buffer could not fit all remaining entries.
    MoreEntries,
    /// A single-entry query could not fit its next entry.
    BufferTooSmall,
    /// No entries remain at the requested context.
    NoMoreEntries,
}

impl DirectoryQueryStatus {
    /// The NTSTATUS corresponding to this query status.
    pub fn status(self) -> NtStatus {
        match self {
            Self::Success => STATUS_SUCCESS,
            Self::MoreEntries => STATUS_MORE_ENTRIES,
            Self::BufferTooSmall => STATUS_BUFFER_TOO_SMALL,
            Self::NoMoreEntries => STATUS_NO_MORE_ENTRIES,
        }
    }
}

/// A direct child returned by [`Namespace::query_directory`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectoryQueryEntry {
    /// The stored leaf name, in UTF-16 and with its original casing.
    pub name: Vec<u16>,
    /// The stored object kind. Symbolic links are reported without following them.
    pub kind: EntryKind,
}

/// A safe in-memory result for a directory enumeration request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectoryQueryResult {
    /// The complete entries returned by the query; no raw output buffer is exposed.
    pub entries: Vec<DirectoryQueryEntry>,
    /// The updated zero-based context. It is unchanged for `NoMoreEntries` and
    /// `BufferTooSmall`; a restarted multi-entry query that fits no records sets it to zero.
    pub context: usize,
    /// Bytes used or required using the modeled x64 directory-information layout.
    pub return_length: usize,
    /// The result status, including buffer and pagination outcomes.
    pub status: DirectoryQueryStatus,
}

/// An in-memory object namespace. The root `\` always exists as a directory.
///
/// Entries are stored by canonical parent path and leaf name. Lookups scan
/// newest first. Opening a final symbolic link as [`EntryKind::SymbolicLink`]
/// or with [`OBJ_OPENLINK`] returns the link itself; otherwise it follows link
/// targets recursively, up to Wine's recursion limit. Directory queries enumerate
/// direct stored children in Wine's default hash-bucket order and do not follow
/// child symbolic links.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Namespace {
    entries: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    parent: Vec<u16>,
    name: Vec<u16>,
    data: EntryData,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum EntryData {
    Directory,
    Object(u32),
    SymbolicLink { target: Vec<u16> },
}

impl EntryData {
    fn kind(&self) -> EntryKind {
        match self {
            Self::Directory => EntryKind::Directory,
            Self::Object(object_type) => EntryKind::Object(*object_type),
            Self::SymbolicLink { .. } => EntryKind::SymbolicLink,
        }
    }
}

/// The state of a walk: how far the name resolved and what is left.
struct Walk {
    /// Canonical path of the last entry reached.
    reached: Vec<u16>,
    data: EntryData,
    /// The unresolved remainder of the name. Empty when the whole name resolved.
    left: Vec<u16>,
}

/// The parts of `OBJECT_ATTRIBUTES` that remain after validation.
struct Parts<'a> {
    attributes: u32,
    root: Option<&'a [u16]>,
    name: &'a [u16],
}

impl Namespace {
    /// Creates a namespace that contains only the root directory `\`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an object of `kind` at the name in `attrs`, following `NtCreate*` rules.
    ///
    /// `None`, or a name of length zero, gives an anonymous object, and the
    /// root directory is ignored. `OBJ_OPENIF` returns the existing entry when
    /// it has the same kind. `OBJ_CASE_INSENSITIVE` makes the lookup fold case.
    /// Final symbolic links are followed unless `OBJ_OPENLINK` is set. Use
    /// [`Namespace::create_symbolic_link`] to create a link with a target. Link
    /// targets are recursively resolved up to Wine's 32-link recursion limit.
    ///
    /// # Errors
    ///
    /// Returns [`ObjectError::InvalidParameter`] when `kind` is
    /// [`EntryKind::SymbolicLink`], because this method has no target argument,
    /// or when symbolic-link resolution exceeds Wine's recursion limit.
    /// Also returns the validation errors of [`validate_object_attributes`],
    /// [`ObjectError::InvalidHandle`] and [`ObjectError::PathSyntaxBad`] from the
    /// walk, [`ObjectError::TypeMismatch`] when a relative name uses a
    /// non-directory root or `OBJ_OPENIF` finds a different kind,
    /// [`ObjectError::PathNotFound`] for a missing intermediate element or a
    /// non-directory parent inside the name, [`ObjectError::NameInvalid`] for
    /// an empty element, and [`ObjectError::NameCollision`] when the final
    /// element exists.
    pub fn create(
        &mut self,
        attrs: Option<&ObjectAttributes>,
        kind: EntryKind,
    ) -> Result<CreateOutcome, ObjectError> {
        let data = match kind {
            EntryKind::Directory => EntryData::Directory,
            EntryKind::Object(object_type) => EntryData::Object(object_type),
            EntryKind::SymbolicLink => return Err(ObjectError::InvalidParameter),
        };
        self.create_with_data(attrs, data, true)
    }

    /// Creates a symbolic link whose target is a UTF-16 object path.
    ///
    /// The target need not exist when the link is created. Resolution follows
    /// link chains recursively, up to Wine's 32-link limit, and requires an
    /// absolute target path. With no root directory, an absent or zero-length
    /// object name has the same anonymous outcome as [`Namespace::create`].
    /// `OBJ_OPENIF` returns an existing
    /// symbolic link without replacing its target.
    ///
    /// # Errors
    ///
    /// Returns [`ObjectError::InvalidParameter`] for an empty target or when
    /// symbolic-link resolution exceeds Wine's recursion limit. Otherwise
    /// returns the validation and walk errors documented by [`Namespace::create`],
    /// except that this method creates a link and does not follow a final link
    /// already present at the requested name.
    pub fn create_symbolic_link(
        &mut self,
        attrs: Option<&ObjectAttributes>,
        target: &[u16],
    ) -> Result<CreateOutcome, ObjectError> {
        if target.is_empty() {
            return Err(ObjectError::InvalidParameter);
        }
        self.create_with_data(
            attrs,
            EntryData::SymbolicLink {
                target: target.to_vec(),
            },
            false,
        )
    }

    fn create_with_data(
        &mut self,
        attrs: Option<&ObjectAttributes>,
        data: EntryData,
        follow_final_link_by_default: bool,
    ) -> Result<CreateOutcome, ObjectError> {
        if attrs.is_none() {
            return Ok(CreateOutcome::Anonymous);
        }
        let parts = checked_parts(attrs)?;
        if parts.name.is_empty() {
            return Ok(CreateOutcome::Anonymous);
        }
        let case_insensitive = parts.attributes & OBJ_CASE_INSENSITIVE != 0;
        let should_follow_final_link =
            follow_final_link_by_default && (parts.attributes & OBJ_OPENLINK == 0);
        let resolved = self.walk_resolving_symbolic_links(
            parts.root,
            parts.name,
            case_insensitive,
            should_follow_final_link,
            0,
        )?;
        let requested_kind = data.kind();

        if !resolved.left.is_empty() {
            if let Some(root) = parts.root {
                if self.kind_of(root) != Some(EntryKind::Directory) {
                    return Err(ObjectError::TypeMismatch);
                }
            }
            if resolved.data.kind() != EntryKind::Directory {
                return Err(ObjectError::PathNotFound);
            }
            let canonical_path = child_path(&resolved.reached, &resolved.left);
            self.entries.push(Entry {
                parent: resolved.reached,
                name: resolved.left,
                data,
            });
            return Ok(CreateOutcome::Created(canonical_path));
        }

        if parts.attributes & OBJ_OPENIF != 0 {
            if resolved.data.kind() == requested_kind {
                return Ok(CreateOutcome::Existing(resolved.reached));
            }
            return Err(ObjectError::TypeMismatch);
        }
        Err(ObjectError::NameCollision)
    }

    /// Opens an existing entry of `kind` at the name in `attrs`.
    ///
    /// An empty name with a root directory opens the root itself. Otherwise
    /// the whole name must resolve. Returns the canonical path of the entry.
    /// A final symbolic link is opened directly when `kind` is
    /// [`EntryKind::SymbolicLink`] or `OBJ_OPENLINK` is set; otherwise it
    /// follows link chains recursively, up to Wine's recursion limit. A
    /// symbolic link supplied as the root directory is never followed.
    ///
    /// # Errors
    ///
    /// Returns [`ObjectError::InvalidParameter`] when `attrs` is `None` or
    /// symbolic-link resolution exceeds Wine's recursion limit, and the
    /// validation errors of [`validate_object_attributes`]. Returns the walk
    /// errors of [`Namespace::create`], including [`ObjectError::NameNotFound`]
    /// when the final element does not exist, or
    /// [`ObjectError::TypeMismatch`] when the root is not a directory or the
    /// entry has a different kind.
    pub fn open(
        &self,
        attrs: Option<&ObjectAttributes>,
        kind: EntryKind,
    ) -> Result<Vec<u16>, ObjectError> {
        let parts = checked_parts(attrs)?;
        let case_insensitive = parts.attributes & OBJ_CASE_INSENSITIVE != 0;
        let should_follow_final_link =
            kind != EntryKind::SymbolicLink && (parts.attributes & OBJ_OPENLINK == 0);
        let resolved = self.walk_resolving_symbolic_links(
            parts.root,
            parts.name,
            case_insensitive,
            should_follow_final_link,
            0,
        )?;

        if !resolved.left.is_empty() {
            if let Some(root) = parts.root {
                if self.kind_of(root) != Some(EntryKind::Directory) {
                    return Err(ObjectError::TypeMismatch);
                }
            }
            return Err(ObjectError::NameNotFound);
        }
        if resolved.data.kind() != kind {
            return Err(ObjectError::TypeMismatch);
        }
        Ok(resolved.reached)
    }

    /// Enumerates the direct children of an exact canonical directory path.
    ///
    /// Entries use Wine's default seven-bucket hash order, with newest entries
    /// first within a bucket, and retain their stored leaf-name casing. A child
    /// symbolic link is reported as a link;
    /// neither the directory path nor its children are followed through links.
    /// `context` is a zero-based entry offset. `Restart` ignores it to choose the
    /// first entry, while a result of `Success` or `MoreEntries` updates it to
    /// the next offset.
    ///
    /// `buffer_length` is measured against the modeled x64
    /// [`DIRECTORY_BASIC_INFORMATION_SIZE`] layout. The returned entries are
    /// typed Rust values, not an ABI byte buffer. Object-type tags are opaque;
    /// size accounting reserves six UTF-16 units for their type-name slot, which
    /// matches Wine's `Mutant` rows used by this in-memory subset.
    ///
    /// # Errors
    ///
    /// Returns [`ObjectError::InvalidHandle`] when `directory` does not name an
    /// existing entry, or [`ObjectError::TypeMismatch`] when it names a
    /// non-directory entry.
    pub fn query_directory(
        &self,
        directory: &[u16],
        context: usize,
        scan: DirectoryQueryScan,
        mode: DirectoryQueryMode,
        buffer_length: usize,
    ) -> Result<DirectoryQueryResult, ObjectError> {
        let directory_kind = self.kind_of(directory).ok_or(ObjectError::InvalidHandle)?;
        if directory_kind != EntryKind::Directory {
            return Err(ObjectError::TypeMismatch);
        }

        let starting_context = match scan {
            DirectoryQueryScan::Continue => context,
            DirectoryQueryScan::Restart => 0,
        };
        let mut directory_entries: Vec<&Entry> = self
            .entries
            .iter()
            .rev()
            .filter(|entry| entry.parent.as_slice() == directory)
            .collect();
        directory_entries.sort_by_key(|entry| directory_entry_bucket(&entry.name));
        let mut remaining_entries = directory_entries.into_iter().skip(starting_context);
        let first_entry = match remaining_entries.next() {
            Some(entry) => entry,
            None => {
                return Ok(DirectoryQueryResult {
                    entries: Vec::new(),
                    context,
                    return_length: DIRECTORY_BASIC_INFORMATION_SIZE,
                    status: DirectoryQueryStatus::NoMoreEntries,
                });
            }
        };

        match mode {
            DirectoryQueryMode::SingleEntry => {
                let required_length =
                    DIRECTORY_BASIC_INFORMATION_SIZE + directory_query_entry_size(first_entry);
                if buffer_length < required_length {
                    return Ok(DirectoryQueryResult {
                        entries: Vec::new(),
                        context,
                        return_length: required_length,
                        status: DirectoryQueryStatus::BufferTooSmall,
                    });
                }
                Ok(DirectoryQueryResult {
                    entries: vec![DirectoryQueryEntry {
                        name: first_entry.name.clone(),
                        kind: first_entry.data.kind(),
                    }],
                    context: starting_context + 1,
                    return_length: required_length,
                    status: DirectoryQueryStatus::Success,
                })
            }
            DirectoryQueryMode::AllEntries => {
                let mut returned_entries = Vec::new();
                let mut return_length = DIRECTORY_BASIC_INFORMATION_SIZE;
                let mut query_status = DirectoryQueryStatus::Success;
                for entry in std::iter::once(first_entry).chain(remaining_entries) {
                    let entry_size = directory_query_entry_size(entry);
                    if return_length > buffer_length || entry_size > buffer_length - return_length {
                        query_status = DirectoryQueryStatus::MoreEntries;
                        break;
                    }
                    return_length += entry_size;
                    returned_entries.push(DirectoryQueryEntry {
                        name: entry.name.clone(),
                        kind: entry.data.kind(),
                    });
                }
                let next_context = starting_context + returned_entries.len();
                Ok(DirectoryQueryResult {
                    entries: returned_entries,
                    context: next_context,
                    return_length,
                    status: query_status,
                })
            }
        }
    }

    /// The canonical path's entry data, or `None` if no entry has that path.
    fn entry_data_of(&self, path: &[u16]) -> Option<EntryData> {
        if path == ROOT {
            return Some(EntryData::Directory);
        }
        self.entries
            .iter()
            .rev()
            .find(|entry| child_path(&entry.parent, &entry.name) == path)
            .map(|entry| entry.data.clone())
    }

    /// The canonical path's kind, or `None` if no entry has that path.
    fn kind_of(&self, path: &[u16]) -> Option<EntryKind> {
        self.entry_data_of(path).map(|data| data.kind())
    }

    /// The newest entry named `element` directly under `dir`.
    fn find_child(&self, dir: &[u16], element: &[u16], case_insensitive: bool) -> Option<&Entry> {
        self.entries.iter().rev().find(|entry| {
            entry.parent == dir && names_equal(&entry.name, element, case_insensitive)
        })
    }

    /// Resolves each link target independently before resuming its original suffix.
    fn walk_resolving_symbolic_links(
        &self,
        root: Option<&[u16]>,
        name: &[u16],
        case_insensitive: bool,
        follow_final_link: bool,
        recursion_depth: usize,
    ) -> Result<Walk, ObjectError> {
        let initial_walk = self.walk(root, name, case_insensitive)?;
        let root_is_symbolic_link = match root {
            Some(root_path) => {
                initial_walk.reached.as_slice() == root_path
                    && initial_walk.data.kind() == EntryKind::SymbolicLink
            }
            None => false,
        };
        let has_suffix = !initial_walk.left.is_empty();
        let should_follow_link = matches!(&initial_walk.data, EntryData::SymbolicLink { .. })
            && !root_is_symbolic_link
            && (has_suffix || follow_final_link);

        if !should_follow_link {
            return Ok(initial_walk);
        }
        if recursion_depth >= SYMBOLIC_LINK_RECURSION_LIMIT {
            return Err(ObjectError::InvalidParameter);
        }
        if let EntryData::SymbolicLink { target } = &initial_walk.data {
            let next_recursion_depth = recursion_depth + 1;
            let resolved_target = self.walk_resolving_symbolic_links(
                None,
                target,
                case_insensitive,
                follow_final_link,
                next_recursion_depth,
            )?;
            if !resolved_target.left.is_empty() {
                return Err(ObjectError::PathNotFound);
            }
            if has_suffix {
                let expanded_name = child_path(&resolved_target.reached, &initial_walk.left);
                // The nested target lookup has returned, so the original suffix resumes at this depth.
                return self.walk_resolving_symbolic_links(
                    None,
                    &expanded_name,
                    case_insensitive,
                    follow_final_link,
                    recursion_depth,
                );
            }
            return Ok(resolved_target);
        }
        Ok(initial_walk)
    }

    /// Resolves as much of `name` as exists, mirroring `lookup_named_object`.
    fn walk(
        &self,
        root: Option<&[u16]>,
        name: &[u16],
        case_insensitive: bool,
    ) -> Result<Walk, ObjectError> {
        let (mut reached, mut data, mut rest) = match root {
            Some(root_path) => {
                let root_data = self
                    .entry_data_of(root_path)
                    .ok_or(ObjectError::InvalidHandle)?;
                if name.first() == Some(&BACKSLASH) {
                    return Err(ObjectError::PathSyntaxBad);
                }
                (root_path.to_vec(), root_data, non_empty(name))
            }
            None => match name.split_first() {
                Some((&BACKSLASH, tail)) => (ROOT.to_vec(), EntryData::Directory, non_empty(tail)),
                _ => return Err(ObjectError::PathSyntaxBad),
            },
        };

        // Wine's `lookup_named_object` sets TYPE_MISMATCH for an empty path
        // whose start is not a directory. Only the start of the walk can be
        // empty here. A separator consumed earlier leaves `Some(&[])` instead.
        if rest.is_none() && data.kind() != EntryKind::Directory {
            return Err(ObjectError::TypeMismatch);
        }

        while let Some(remaining) = rest {
            if data.kind() != EntryKind::Directory {
                break;
            }
            let (element, after) = match remaining.iter().position(|unit| *unit == BACKSLASH) {
                Some(index) => (&remaining[..index], Some(&remaining[index + 1..])),
                None => (remaining, None),
            };
            if let Some(entry) = self.find_child(&reached, element, case_insensitive) {
                reached = child_path(&reached, &entry.name);
                data = entry.data.clone();
                rest = after;
            } else if element.is_empty() {
                return Err(ObjectError::NameInvalid);
            } else if after.is_some() {
                return Err(ObjectError::PathNotFound);
            } else {
                break;
            }
        }

        Ok(Walk {
            reached,
            data,
            left: rest.unwrap_or(&[]).to_vec(),
        })
    }
}

fn directory_entry_bucket(name: &[u16]) -> u32 {
    name.iter().fold(0_u32, |hash, unit| {
        hash.wrapping_mul(65_599)
            .wrapping_add(u32::from(rtl_downcase_unicode_char(*unit)))
    }) % DIRECTORY_HASH_SIZE
}

fn directory_query_entry_size(entry: &Entry) -> usize {
    let type_name_units = match entry.data.kind() {
        EntryKind::Directory => "Directory".encode_utf16().count(),
        EntryKind::Object(_) => "Object".encode_utf16().count(),
        EntryKind::SymbolicLink => "SymbolicLink".encode_utf16().count(),
    };
    DIRECTORY_BASIC_INFORMATION_SIZE
        + entry.name.len() * WCHAR_SIZE
        + type_name_units * WCHAR_SIZE
        + 2 * WCHAR_SIZE
}

/// Checks the attributes that Wine validates before a name is used.
///
/// # Errors
///
/// Returns [`ObjectError::InvalidParameter`] when `attrs` is `None` or its
/// `length` is not [`OBJECT_ATTRIBUTES_SIZE`]. Returns
/// [`ObjectError::NameInvalid`] for a root directory without a name, an odd
/// name length, or a length at or above [`OBJECT_NAME_LENGTH_LIMIT`]. Returns
/// [`ObjectError::AccessViolation`] when the buffer is shorter than the length.
pub fn validate_object_attributes(attrs: Option<&ObjectAttributes>) -> Result<(), ObjectError> {
    checked_parts(attrs).map(|_| ())
}

/// Compares two names, as `RtlEqualUnicodeString` does.
///
/// With `case_insensitive`, each unit is folded with `rtl_upcase_unicode_char`.
/// Names of different lengths are never equal.
pub fn names_equal(a: &[u16], b: &[u16], case_insensitive: bool) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            if case_insensitive {
                rtl_upcase_unicode_char(*x) == rtl_upcase_unicode_char(*y)
            } else {
                x == y
            }
        })
}

fn checked_parts<'a>(attrs: Option<&ObjectAttributes<'a>>) -> Result<Parts<'a>, ObjectError> {
    let oa = attrs.ok_or(ObjectError::InvalidParameter)?;
    if oa.length != OBJECT_ATTRIBUTES_SIZE {
        return Err(ObjectError::InvalidParameter);
    }
    let name: &'a [u16] = match oa.object_name {
        None if oa.root_directory.is_some() => return Err(ObjectError::NameInvalid),
        None => &[],
        Some(object_name) => {
            if !object_name.length.is_multiple_of(2) {
                return Err(ObjectError::NameInvalid);
            }
            if object_name.length >= OBJECT_NAME_LENGTH_LIMIT {
                return Err(ObjectError::NameInvalid);
            }
            object_name
                .buffer
                .get(..usize::from(object_name.length / 2))
                .ok_or(ObjectError::AccessViolation)?
        }
    };
    Ok(Parts {
        attributes: oa.attributes,
        root: oa.root_directory,
        name,
    })
}

/// `parent` joined to `name` with a separator, without doubling a trailing `\`.
fn child_path(parent: &[u16], name: &[u16]) -> Vec<u16> {
    let mut path = parent.to_vec();
    if path.last() != Some(&BACKSLASH) {
        path.push(BACKSLASH);
    }
    path.extend_from_slice(name);
    path
}

fn non_empty(path: &[u16]) -> Option<&[u16]> {
    (!path.is_empty()).then_some(path)
}
