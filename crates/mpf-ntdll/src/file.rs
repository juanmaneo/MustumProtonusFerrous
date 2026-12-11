//! Safe model of the pure parts of Wine `dlls/ntdll/unix/file.c` and of the
//! file rules that the wineserver applies in `server/fd.c`.
//!
//! Port notes:
//! - An open file is a [`FileState`] (end of file and file pointer) and a
//!   file is an [`Object`]. Each call takes the state it works on and returns
//!   the new one. No handle table or global state is involved.
//! - [`check_create_request`] runs before the disposition checks, as
//!   `NtCreateFile` does. Both report `STATUS_INVALID_PARAMETER`.
//! - Explicit-offset I/O leaves the file pointer at `start + transferred`. The
//!   file-pointer form starts from the pointer and uses the same arithmetic.
//! - [`query_info_size`] is the size table of `NtQueryInformationFile`.
//!   Rename, Names and Stream subtract the trailing `WCHAR` that their C
//!   structs count, so the size is `sizeof - 2`.
//! - [`BasicInformation`] uses the 40-byte little-endian Windows record layout;
//!   its times and attributes are supplied values, not filesystem metadata.
//! - [`set_disposition_information`] models Wine's disposition checks and the
//!   effective close flags from explicit file facts; it does not unlink files.
//! - [`NameInformation::file_name_bytes`] retains the exact bytes copied to the
//!   name tail; [`NameInformation::file_name`] is the complete UTF-16-unit view.
//! - The NTSTATUS codes come from [`FileError::status`].
//!
//! # Deviations
//!
//! - Offsets are an `i64`, with `-2` for the file-pointer form (C's NULL
//!   pointer) and `-1` for "write to end". The caller maps the NULL pointer.
//! - Lengths and sizes are `u64` or `usize`, not `LARGE_INTEGER`. A negative
//!   length cannot be expressed.
//! - Replacing an existing directory with `Supersede`, `Overwrite` or
//!   `OverwriteIf` gives `STATUS_OBJECT_NAME_COLLISION`, as `server/fd.c`
//!   does after the directory is opened.
//!
//! # Out of scope
//!
//! - The real file system, handle table, and the wineserver. Opening a name
//!   and the server's reply are replaced by the rules in this module. The
//!   class-35 query consumes supplied record data; `None` represents an invalid
//!   handle rather than a filesystem lookup. Basic-information timestamps are
//!   explicit values; OS timestamp generation, conversion and rounding, actual
//!   disposition lifetime, and real file mutations are out of scope.
//! - Path resolution: trailing separators, invalid characters, device names,
//!   `FILE_OPEN_BY_FILE_ID`. `crate::path` converts DOS names, but file-name
//!   resolution is not reproduced here.
//! - Real reparse-point discovery and creation, sharing modes (`check_sharing`),
//!   extended attributes, streams, `alloc_size`, and directory enumeration.
//! - Read and write access checks other than the append-only rule.
//! - `FileAccessInformation`, `FileModeInformation` queries, and the query of
//!   class 13 without `DELETE`. The server answers these.
//! - I/O completion, APC, event and overlapped I/O, `FileCompletionInformation`,
//!   `FileValidDataLengthInformation`, `FileIoCompletionNotificationInformation`,
//!   `FileLinkInformation`, `FileRenameInformation`, and the alignment classes.
//! - Mailslots, pipes, WOW64, locale, and `STATUS_INVALID_USER_BUFFER`.
//! - Win32 wrappers and their last-error handling.

use std::fmt;

use crate::ntstatus::{
    NtStatus, STATUS_ACCESS_DENIED, STATUS_BUFFER_OVERFLOW, STATUS_CANNOT_DELETE,
    STATUS_DIRECTORY_NOT_EMPTY, STATUS_END_OF_FILE, STATUS_FILE_IS_A_DIRECTORY,
    STATUS_INFO_LENGTH_MISMATCH, STATUS_INVALID_HANDLE, STATUS_INVALID_INFO_CLASS,
    STATUS_INVALID_PARAMETER, STATUS_INVALID_PARAMETER_3, STATUS_NOT_A_DIRECTORY,
    STATUS_OBJECT_NAME_COLLISION, STATUS_OBJECT_NAME_NOT_FOUND, STATUS_OBJECT_TYPE_MISMATCH,
    STATUS_SUCCESS,
};

/// `DELETE` access right.
pub const DELETE: u32 = 0x0001_0000;
/// `SYNCHRONIZE` access right. Synchronous I/O needs it as a literal bit.
pub const SYNCHRONIZE: u32 = 0x0010_0000;
/// `MAXIMUM_ALLOWED`. It is not a literal access bit, so it does not satisfy
/// the `SYNCHRONIZE` check.
pub const MAXIMUM_ALLOWED: u32 = 0x0200_0000;
/// `GENERIC_ALL`. It includes `DELETE`.
pub const GENERIC_ALL: u32 = 0x1000_0000;
/// `FILE_READ_DATA` access right.
pub const FILE_READ_DATA: u32 = 0x1;
/// `FILE_WRITE_DATA` access right.
pub const FILE_WRITE_DATA: u32 = 0x2;
/// `FILE_APPEND_DATA` access right.
pub const FILE_APPEND_DATA: u32 = 0x4;

/// `FILE_DIRECTORY_FILE` create option.
pub const FILE_DIRECTORY_FILE: u32 = 0x1;
/// `FILE_WRITE_THROUGH` create option.
pub const FILE_WRITE_THROUGH: u32 = 0x2;
/// `FILE_SEQUENTIAL_ONLY` create option.
pub const FILE_SEQUENTIAL_ONLY: u32 = 0x4;
/// `FILE_NO_INTERMEDIATE_BUFFERING` create option.
pub const FILE_NO_INTERMEDIATE_BUFFERING: u32 = 0x8;
/// `FILE_SYNCHRONOUS_IO_ALERT` create option.
pub const FILE_SYNCHRONOUS_IO_ALERT: u32 = 0x10;
/// `FILE_SYNCHRONOUS_IO_NONALERT` create option.
pub const FILE_SYNCHRONOUS_IO_NONALERT: u32 = 0x20;
/// `FILE_NON_DIRECTORY_FILE` create option.
pub const FILE_NON_DIRECTORY_FILE: u32 = 0x40;
/// `FILE_RANDOM_ACCESS` create option.
pub const FILE_RANDOM_ACCESS: u32 = 0x800;
/// `FILE_DELETE_ON_CLOSE` create option.
pub const FILE_DELETE_ON_CLOSE: u32 = 0x1000;
/// `FILE_NO_COMPRESSION` create option.
pub const FILE_NO_COMPRESSION: u32 = 0x8000;

/// `FILE_ATTRIBUTE_READONLY`.
pub const FILE_ATTRIBUTE_READONLY: u32 = 0x1;
/// `FILE_ATTRIBUTE_HIDDEN`.
pub const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
/// `FILE_ATTRIBUTE_SYSTEM`.
pub const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
/// `FILE_ATTRIBUTE_ARCHIVE`.
pub const FILE_ATTRIBUTE_ARCHIVE: u32 = 0x20;
const FILE_ATTRIBUTE_SET_MASK: u32 =
    FILE_ATTRIBUTE_READONLY | FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM;
/// `FILE_ATTRIBUTE_VALID_SET_FLAGS`. Only these bits of a requested attribute
/// set are kept when a file is created or replaced.
pub const FILE_ATTRIBUTE_VALID_SET_FLAGS: u32 = 0x31a7;

/// Create options that set the file mode, as `FileModeInformation` reports
/// them (`server/fd.c` 2597-2602).
const MODE_MASK: u32 = FILE_WRITE_THROUGH
    | FILE_SEQUENTIAL_ONLY
    | FILE_NO_INTERMEDIATE_BUFFERING
    | FILE_SYNCHRONOUS_IO_ALERT
    | FILE_SYNCHRONOUS_IO_NONALERT;

/// `FILE_MAXIMUM_INFORMATION`: the first class number past the table.
const FILE_MAXIMUM_INFORMATION: usize = 77;
/// `FileBasicInformation`.
const FILE_BASIC_INFORMATION_CLASS: usize = 4;
/// Size in bytes of the Windows `FILE_BASIC_INFORMATION` record.
pub const BASIC_INFORMATION_SIZE: usize = 40;
/// `FileNameInformation`.
const FILE_NAME_INFORMATION: usize = 9;
/// `FileAllInformation`.
const FILE_ALL_INFORMATION: usize = 18;
/// `FileAttributeTagInformation`.
const FILE_ATTRIBUTE_TAG_INFORMATION_CLASS: usize = 35;
/// Size of `FILE_NAME_INFORMATION`'s `FileNameLength` field.
const NAME_HEADER: usize = 4;
/// Size of the fixed part of `FILE_ALL_INFORMATION` before its name: Basic 40,
/// Standard 24, Internal 8, Ea 4, Access 4, Position 8, Mode 4, Alignment 4.
const ALL_INFO_FIXED: usize = 96;

/// Failure of a file operation. [`FileError::status`] gives the NTSTATUS that
/// ntdll returns.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileError {
    /// An argument is invalid.
    InvalidParameter,
    /// The query was made with no valid file handle.
    InvalidHandle,
    /// A set call gave a buffer shorter than its class needs.
    InvalidParameter3,
    /// A query gave a buffer shorter than its class needs.
    InfoLengthMismatch,
    /// The information class is not supported.
    InvalidInfoClass,
    /// The object exists and the disposition does not allow it.
    ObjectNameCollision,
    /// The object does not exist and the disposition needs it.
    ObjectNameNotFound,
    /// The handle lacks the right the operation needs.
    AccessDenied,
    /// The handle does not refer to an inode-backed file or directory.
    ObjectTypeMismatch,
    /// Wine cannot mark the object for deletion, for example due to a mapping
    /// or its read-only state.
    CannotDelete,
    /// A directory marked for deletion is not empty.
    DirectoryNotEmpty,
    /// A directory was requested, but the object is not a directory.
    NotADirectory,
    /// A non-directory was requested, but the object is a directory.
    FileIsADirectory,
}

impl FileError {
    /// The NTSTATUS that ntdll returns for this error.
    #[must_use]
    pub fn status(self) -> NtStatus {
        match self {
            Self::InvalidParameter => STATUS_INVALID_PARAMETER,
            Self::InvalidHandle => STATUS_INVALID_HANDLE,
            Self::InvalidParameter3 => STATUS_INVALID_PARAMETER_3,
            Self::InfoLengthMismatch => STATUS_INFO_LENGTH_MISMATCH,
            Self::InvalidInfoClass => STATUS_INVALID_INFO_CLASS,
            Self::ObjectNameCollision => STATUS_OBJECT_NAME_COLLISION,
            Self::ObjectNameNotFound => STATUS_OBJECT_NAME_NOT_FOUND,
            Self::AccessDenied => STATUS_ACCESS_DENIED,
            Self::ObjectTypeMismatch => STATUS_OBJECT_TYPE_MISMATCH,
            Self::CannotDelete => STATUS_CANNOT_DELETE,
            Self::DirectoryNotEmpty => STATUS_DIRECTORY_NOT_EMPTY,
            Self::NotADirectory => STATUS_NOT_A_DIRECTORY,
            Self::FileIsADirectory => STATUS_FILE_IS_A_DIRECTORY,
        }
    }
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameter => write!(f, "invalid parameter"),
            Self::InvalidHandle => write!(f, "invalid handle"),
            Self::InvalidParameter3 => write!(f, "set buffer shorter than its class"),
            Self::InfoLengthMismatch => write!(f, "query buffer shorter than its class"),
            Self::InvalidInfoClass => write!(f, "information class is not supported"),
            Self::ObjectNameCollision => write!(f, "object name already exists"),
            Self::ObjectNameNotFound => write!(f, "object name not found"),
            Self::AccessDenied => write!(f, "access denied"),
            Self::ObjectTypeMismatch => write!(f, "object type does not support file disposition"),
            Self::CannotDelete => write!(f, "object cannot be deleted"),
            Self::DirectoryNotEmpty => write!(f, "directory is not empty"),
            Self::NotADirectory => write!(f, "object is not a directory"),
            Self::FileIsADirectory => write!(f, "object is a directory"),
        }
    }
}

impl std::error::Error for FileError {}

/// The `FILE_*` disposition of `NtCreateFile`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateDisposition {
    /// `FILE_SUPERSEDE` (0): replace the object, or create it.
    Supersede,
    /// `FILE_OPEN` (1): open an existing object.
    Open,
    /// `FILE_CREATE` (2): create a new object.
    Create,
    /// `FILE_OPEN_IF` (3): open an existing object, or create it.
    OpenIf,
    /// `FILE_OVERWRITE` (4): truncate an existing object.
    Overwrite,
    /// `FILE_OVERWRITE_IF` (5): truncate an existing object, or create it.
    OverwriteIf,
}

impl TryFrom<u32> for CreateDisposition {
    type Error = FileError;

    /// # Errors
    ///
    /// Gives [`FileError::InvalidParameter`] for a value above 5.
    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Supersede),
            1 => Ok(Self::Open),
            2 => Ok(Self::Create),
            3 => Ok(Self::OpenIf),
            4 => Ok(Self::Overwrite),
            5 => Ok(Self::OverwriteIf),
            _ => Err(FileError::InvalidParameter),
        }
    }
}

impl CreateDisposition {
    /// Whether the disposition replaces an existing object.
    fn replaces_existing(self) -> bool {
        matches!(self, Self::Supersede | Self::Overwrite | Self::OverwriteIf)
    }
}

/// What `NtCreateFile` reports in `IoStatus.Information`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateInformation {
    /// `FILE_SUPERSEDED` (0).
    Superseded,
    /// `FILE_OPENED` (1).
    Opened,
    /// `FILE_CREATED` (2).
    Created,
    /// `FILE_OVERWRITTEN` (3).
    Overwritten,
}

impl CreateInformation {
    /// The value that `IoStatus.Information` holds.
    #[must_use]
    pub const fn value(self) -> u64 {
        match self {
            Self::Superseded => 0,
            Self::Opened => 1,
            Self::Created => 2,
            Self::Overwritten => 3,
        }
    }
}

/// An object that a name can refer to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Object {
    /// No object has this name.
    Missing,
    /// A regular file with its attribute bits.
    File {
        /// The `FILE_ATTRIBUTE_*` bits of the file.
        attributes: u32,
    },
    /// A directory. Directories carry no attribute state in this model.
    Directory,
}

/// Checks the access and option combinations that `NtCreateFile` rejects
/// before it looks at the object.
///
/// # Errors
///
/// Gives [`FileError::InvalidParameter`] when a synchronous option is set
/// without the literal `SYNCHRONIZE` bit, or when `FILE_DELETE_ON_CLOSE` is
/// set without `DELETE` (or `GENERIC_ALL`).
pub fn check_create_request(access: u32, options: u32) -> Result<(), FileError> {
    let synchronous = FILE_SYNCHRONOUS_IO_ALERT | FILE_SYNCHRONOUS_IO_NONALERT;
    if options & synchronous != 0 && access & SYNCHRONIZE == 0 {
        return Err(FileError::InvalidParameter);
    }
    if options & FILE_DELETE_ON_CLOSE != 0 && !has_delete(access) {
        return Err(FileError::InvalidParameter);
    }
    Ok(())
}

/// Whether `access` allows deleting or changing the disposition.
fn has_delete(access: u32) -> bool {
    access & (DELETE | GENERIC_ALL) != 0
}

/// Applies the disposition rules of `NtCreateFile` to the object at a name.
/// It returns what the call reports and the object as it is afterwards.
///
/// `attributes` are the requested `FILE_ATTRIBUTE_*` bits. `current` is the
/// object at the name before the call.
///
/// # Errors
///
/// Gives [`FileError::InvalidParameter`] for a directory with a replacing
/// disposition. Gives [`FileError::ObjectNameNotFound`] and
/// [`FileError::ObjectNameCollision`] where the disposition needs the object
/// to be missing or present. Gives [`FileError::AccessDenied`] for an
/// overwrite of a read-only file. Gives [`FileError::NotADirectory`] or
/// [`FileError::FileIsADirectory`] when `options` names the other kind.
/// Gives [`FileError::ObjectNameCollision`] when a replacing disposition
/// meets an existing directory.
pub fn open_object(
    disposition: CreateDisposition,
    options: u32,
    attributes: u32,
    current: Object,
) -> Result<(CreateInformation, Object), FileError> {
    let (information, object) = if options & FILE_DIRECTORY_FILE != 0 {
        open_directory(disposition, current)?
    } else {
        open_non_directory(disposition, attributes, current)?
    };
    check_kind(options, object)?;
    if disposition.replaces_existing() && current == Object::Directory {
        return Err(FileError::ObjectNameCollision);
    }
    Ok((information, object))
}

/// The disposition rules for a directory create option.
fn open_directory(
    disposition: CreateDisposition,
    current: Object,
) -> Result<(CreateInformation, Object), FileError> {
    use CreateDisposition::*;
    match (disposition, current) {
        (Supersede | Overwrite | OverwriteIf, _) => Err(FileError::InvalidParameter),
        (Create | OpenIf, Object::Missing) => Ok((CreateInformation::Created, Object::Directory)),
        (Create, _) => Err(FileError::ObjectNameCollision),
        (Open, Object::Missing) => Err(FileError::ObjectNameNotFound),
        (Open | OpenIf, existing) => Ok((CreateInformation::Opened, existing)),
    }
}

/// The disposition rules for an object that is not created as a directory.
fn open_non_directory(
    disposition: CreateDisposition,
    attributes: u32,
    current: Object,
) -> Result<(CreateInformation, Object), FileError> {
    use CreateDisposition::*;
    match (disposition, current) {
        (Open | Overwrite, Object::Missing) => Err(FileError::ObjectNameNotFound),
        (Supersede | Create | OpenIf | OverwriteIf, Object::Missing) => {
            Ok((CreateInformation::Created, new_file(attributes)))
        }
        (Create, _) => Err(FileError::ObjectNameCollision),
        (Open | OpenIf, existing) => Ok((CreateInformation::Opened, existing)),
        (Supersede, Object::Directory) => Ok((CreateInformation::Superseded, Object::Directory)),
        (Supersede, Object::File { .. }) => {
            Ok((CreateInformation::Superseded, new_file(attributes)))
        }
        (Overwrite | OverwriteIf, Object::Directory) => {
            Ok((CreateInformation::Overwritten, Object::Directory))
        }
        (
            Overwrite | OverwriteIf,
            Object::File {
                attributes: existing,
            },
        ) if existing & FILE_ATTRIBUTE_READONLY != 0 => Err(FileError::AccessDenied),
        (Overwrite | OverwriteIf, Object::File { .. }) => {
            Ok((CreateInformation::Overwritten, new_file(attributes)))
        }
    }
}

/// A file that a create or replace leaves behind. Only the settable bits of
/// the request are kept, and `ARCHIVE` is always set.
fn new_file(attributes: u32) -> Object {
    Object::File {
        attributes: (attributes & FILE_ATTRIBUTE_VALID_SET_FLAGS) | FILE_ATTRIBUTE_ARCHIVE,
    }
}

/// Rejects an object of the wrong kind for the create options.
fn check_kind(options: u32, object: Object) -> Result<(), FileError> {
    let is_directory = object == Object::Directory;
    if options & FILE_DIRECTORY_FILE != 0 && !is_directory {
        Err(FileError::NotADirectory)
    } else if options & FILE_NON_DIRECTORY_FILE != 0 && is_directory {
        Err(FileError::FileIsADirectory)
    } else {
        Ok(())
    }
}

/// The value that `FileModeInformation` reports for create `options`.
#[must_use]
pub fn file_mode(options: u32) -> u32 {
    options & MODE_MASK
}

/// The fixed size of a `NtQueryInformationFile` class, from the table in
/// `unix/file.c`. `None` means the class is forwarded to the server, and the
/// model does not know its size.
///
/// # Errors
///
/// Gives [`FileError::InvalidInfoClass`] for class 0 and for classes at or
/// above `FileMaximumInformation`.
pub fn query_info_size(class: usize) -> Result<Option<usize>, FileError> {
    if class == 0 || class >= FILE_MAXIMUM_INFORMATION {
        return Err(FileError::InvalidInfoClass);
    }
    Ok(match class {
        1 | 2 => Some(72),
        3 => Some(96),
        FILE_BASIC_INFORMATION_CLASS => Some(BASIC_INFORMATION_SIZE),
        5 => Some(24),
        6 => Some(8),
        7 => Some(4),
        9 => Some(8),
        // Rename, Names and Stream: `sizeof` less the trailing `WCHAR`.
        10 => Some(22),
        12 => Some(14),
        13 => Some(1),
        14 => Some(8),
        15 => Some(12),
        17 => Some(4),
        18 => Some(104),
        19 | 20 => Some(8),
        22 => Some(30),
        23 => Some(8),
        24 => Some(40),
        26 => Some(24),
        34 => Some(56),
        FILE_ATTRIBUTE_TAG_INFORMATION_CLASS => Some(8),
        59 => Some(24),
        68 => Some(72),
        _ => None,
    })
}

/// Checks the buffer length of a `NtQueryInformationFile` call.
///
/// # Errors
///
/// Gives the errors of [`query_info_size`]. Gives
/// [`FileError::InfoLengthMismatch`] when `len` is below the class size.
pub fn check_query_length(class: usize, len: usize) -> Result<(), FileError> {
    match query_info_size(class)? {
        Some(size) if len < size => Err(FileError::InfoLengthMismatch),
        _ => Ok(()),
    }
}

/// The two fields returned by `FileAttributeTagInformation`.
///
/// The values are supplied to the model; it does not discover file attributes
/// or reparse tags from a real file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttributeTagInformation {
    /// `FILE_ATTRIBUTE_TAG_INFORMATION.FileAttributes`.
    pub file_attributes: u32,
    /// `FILE_ATTRIBUTE_TAG_INFORMATION.ReparseTag`.
    pub reparse_tag: u32,
}

/// Models a `FileAttributeTagInformation` query from supplied record data.
///
/// `Some(record)` represents a valid file object. `None` represents an invalid
/// handle; neither case opens or inspects a real file.
///
/// # Errors
///
/// Gives [`FileError::InfoLengthMismatch`] when `len` is below eight bytes.
/// The length check precedes handle validation, matching Wine. Gives
/// [`FileError::InvalidHandle`] when `len` is sufficient and `record` is `None`.
pub fn query_attribute_tag_information(
    record: Option<AttributeTagInformation>,
    len: usize,
) -> Result<AttributeTagInformation, FileError> {
    check_query_length(FILE_ATTRIBUTE_TAG_INFORMATION_CLASS, len)?;
    match record {
        Some(information) => Ok(information),
        None => Err(FileError::InvalidHandle),
    }
}

/// The classes of `NtSetInformationFile` that the model covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetInfoClass {
    /// `FileBasicInformation`.
    Basic,
    /// `FilePositionInformation`.
    Position,
    /// `FileDispositionInformation`.
    Disposition,
    /// `FileDispositionInformationEx`.
    DispositionEx,
    /// `FileIoPriorityHintInformation`.
    IoPriorityHint,
    /// `FileAllInformation`. It cannot be set.
    All,
}

/// Checks the buffer length of a `NtSetInformationFile` call.
///
/// # Errors
///
/// Gives [`FileError::InvalidInfoClass`] for [`SetInfoClass::All`]. Gives
/// [`FileError::InvalidParameter3`] for a short buffer, except for
/// `IoPriorityHint`, which gives [`FileError::InfoLengthMismatch`].
pub fn check_set_info_length(class: SetInfoClass, len: usize) -> Result<(), FileError> {
    let (min_len, error) = match class {
        SetInfoClass::Basic => (BASIC_INFORMATION_SIZE, FileError::InvalidParameter3),
        SetInfoClass::Position => (8, FileError::InvalidParameter3),
        SetInfoClass::Disposition => (1, FileError::InvalidParameter3),
        SetInfoClass::DispositionEx => (4, FileError::InvalidParameter3),
        SetInfoClass::IoPriorityHint => (4, FileError::InfoLengthMismatch),
        SetInfoClass::All => return Err(FileError::InvalidInfoClass),
    };
    if len < min_len {
        Err(error)
    } else {
        Ok(())
    }
}

/// The explicit values in a `FILE_BASIC_INFORMATION` record.
///
/// Times use the signed 100-nanosecond units of `LARGE_INTEGER`. The model
/// never obtains or converts timestamps through the operating system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BasicInformation {
    /// `CreationTime` in the Windows record.
    pub creation_time: i64,
    /// `LastAccessTime` in the Windows record.
    pub last_access_time: i64,
    /// `LastWriteTime` in the Windows record.
    pub last_write_time: i64,
    /// `ChangeTime` in the Windows record.
    pub change_time: i64,
    /// `FileAttributes` in the Windows record.
    pub file_attributes: u32,
}

impl BasicInformation {
    /// Encodes the record in the 40-byte little-endian Windows layout.
    ///
    /// The four times occupy bytes 0 through 31, attributes occupy bytes 32
    /// through 35, and the four trailing ABI padding bytes are zero.
    #[must_use]
    pub fn to_le_bytes(self) -> [u8; BASIC_INFORMATION_SIZE] {
        let mut bytes = [0; BASIC_INFORMATION_SIZE];
        bytes[0..8].copy_from_slice(&self.creation_time.to_le_bytes());
        bytes[8..16].copy_from_slice(&self.last_access_time.to_le_bytes());
        bytes[16..24].copy_from_slice(&self.last_write_time.to_le_bytes());
        bytes[24..32].copy_from_slice(&self.change_time.to_le_bytes());
        bytes[32..36].copy_from_slice(&self.file_attributes.to_le_bytes());
        bytes
    }
}

/// The successful result of a `FileBasicInformation` query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BasicInformationQuery {
    /// The explicit record returned by the query.
    pub record: BasicInformation,
    /// The `IoStatus.Information` byte count. It is always 40 on success.
    pub information: usize,
    /// The function status and `IoStatus.Status`; both are `STATUS_SUCCESS`.
    pub status: NtStatus,
}

/// Models `FileBasicInformation` from an explicit record and buffer length.
///
/// A buffer larger than the record is accepted, but the successful byte count
/// remains [`BASIC_INFORMATION_SIZE`]. The result status is both the function
/// status and `IoStatus.Status`. No filesystem lookup is performed.
///
/// # Errors
///
/// Gives [`FileError::InfoLengthMismatch`] when `len` is shorter than the
/// record.
pub fn query_basic_information(
    record: BasicInformation,
    len: usize,
) -> Result<BasicInformationQuery, FileError> {
    check_query_length(FILE_BASIC_INFORMATION_CLASS, len)?;
    Ok(BasicInformationQuery {
        record,
        information: BASIC_INFORMATION_SIZE,
        status: STATUS_SUCCESS,
    })
}

/// Applies a `FileBasicInformation` set request to an explicit record.
///
/// Nonzero access and write times other than `-1` replace their current values;
/// zero and `-1` mean no timestamp update. The request replaces the
/// `READONLY`, `HIDDEN`, and `SYSTEM` attribute bits while preserving other
/// current bits. Wine's Unix backend derives attributes such as `ARCHIVE` from
/// the file and does not store `FILE_ATTRIBUTE_NORMAL`. Creation and change
/// times are preserved because this operation does not set them directly. An
/// `Ok` result represents `STATUS_SUCCESS` for both the function return and
/// `IoStatus.Status`; the unasserted `IoStatus.Information` value is not
/// modeled. This model does not mutate a real file or emulate operating-system
/// timestamp side effects.
///
/// # Errors
///
/// Gives [`FileError::InvalidParameter3`] when `len` is shorter than the
/// record.
pub fn set_basic_information(
    current: BasicInformation,
    requested: BasicInformation,
    len: usize,
) -> Result<BasicInformation, FileError> {
    check_set_info_length(SetInfoClass::Basic, len)?;
    Ok(BasicInformation {
        creation_time: current.creation_time,
        last_access_time: update_basic_time(current.last_access_time, requested.last_access_time),
        last_write_time: update_basic_time(current.last_write_time, requested.last_write_time),
        change_time: current.change_time,
        file_attributes: (current.file_attributes & !FILE_ATTRIBUTE_SET_MASK)
            | (requested.file_attributes & FILE_ATTRIBUTE_SET_MASK),
    })
}

/// Applies a nonzero, non-sentinel timestamp from a set request.
fn update_basic_time(current: i64, requested: i64) -> i64 {
    match requested {
        0 | -1 => current,
        time => time,
    }
}

/// Checks that `access` allows a disposition change.
///
/// # Errors
///
/// Gives [`FileError::AccessDenied`] when `access` has neither `DELETE` nor
/// `GENERIC_ALL`.
pub fn check_disposition_access(access: u32) -> Result<(), FileError> {
    if has_delete(access) {
        Ok(())
    } else {
        Err(FileError::AccessDenied)
    }
}

/// `FILE_DISPOSITION_DELETE` in `FILE_DISPOSITION_INFORMATION_EX`.
pub const FILE_DISPOSITION_DELETE: u32 = 0x0000_0001;
/// `FILE_DISPOSITION_POSIX_SEMANTICS`.
pub const FILE_DISPOSITION_POSIX_SEMANTICS: u32 = 0x0000_0002;
/// `FILE_DISPOSITION_ON_CLOSE`.
pub const FILE_DISPOSITION_ON_CLOSE: u32 = 0x0000_0008;
/// `FILE_DISPOSITION_IGNORE_READONLY_ATTRIBUTE`.
pub const FILE_DISPOSITION_IGNORE_READONLY_ATTRIBUTE: u32 = 0x0000_0010;

/// The object facts needed by Wine's server-side disposition checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DispositionObject {
    /// A regular file; `read_only` reflects whether Wine's Unix backend sees
    /// any write permission bit on the file.
    File {
        /// The file has no Unix write permission bits.
        read_only: bool,
    },
    /// A directory and whether it has no entries other than `.` and `..`.
    Directory {
        /// The directory is empty.
        empty: bool,
    },
    /// An object that is neither a regular file nor a directory.
    Other,
}

/// The disposition state stored for a file descriptor by Wine's server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DispositionState {
    /// Whether the handle still carries the `FILE_DELETE_ON_CLOSE` open option.
    pub delete_on_close: bool,
    /// The effective `FILE_DISPOSITION_DELETE` and
    /// `FILE_DISPOSITION_POSIX_SEMANTICS` flags stored for close.
    pub disposition_flags: u32,
}

/// Applies Wine 11.22's `FileDispositionInformation` and
/// `FileDispositionInformationEx` rules to explicit state and object facts.
///
/// `flags` is the wineserver flag value; for the legacy one-byte information
/// class, `NtSetInformationFile` first translates its nonzero value to
/// [`FILE_DISPOSITION_DELETE`]. Wine requires `DELETE` access for both setting
/// and clearing disposition. Special objects without an inode-backed descriptor
/// fail with [`FileError::ObjectTypeMismatch`] before disposition checks. For
/// inode-backed files and directories, a requested deletion rejects mappings
/// first, then regular-file read-only state and non-empty directories.
/// `FILE_DISPOSITION_ON_CLOSE` clears the existing delete-on-close option. Other
/// request bits are not stored by Wine's server;
/// this does not implement ntdll's FIXME'd force-image-section-check option.
///
/// The returned state represents close metadata only. Actual handle sharing,
/// delete-pending visibility, and unlink timing are out of scope.
///
/// # Errors
///
/// Gives [`FileError::AccessDenied`] without delete access,
/// [`FileError::CannotDelete`] for an active mapping or a read-only file unless
/// [`FILE_DISPOSITION_IGNORE_READONLY_ATTRIBUTE`] is set,
/// [`FileError::DirectoryNotEmpty`] for a non-empty directory, and
/// [`FileError::ObjectTypeMismatch`] for a special object.
pub fn set_disposition_information(
    current: DispositionState,
    access: u32,
    object: DispositionObject,
    has_mapping: bool,
    flags: u32,
) -> Result<DispositionState, FileError> {
    check_disposition_access(access)?;

    if matches!(object, DispositionObject::Other) {
        return Err(FileError::ObjectTypeMismatch);
    }

    if flags & FILE_DISPOSITION_DELETE != 0 {
        if has_mapping {
            return Err(FileError::CannotDelete);
        }

        match object {
            DispositionObject::File { read_only: true }
                if flags & FILE_DISPOSITION_IGNORE_READONLY_ATTRIBUTE == 0 =>
            {
                return Err(FileError::CannotDelete);
            }
            DispositionObject::Directory { empty: false } => {
                return Err(FileError::DirectoryNotEmpty);
            }
            DispositionObject::Other => return Err(FileError::ObjectTypeMismatch),
            DispositionObject::File { .. } | DispositionObject::Directory { empty: true } => {}
        }
    }

    let delete_on_close = if flags & FILE_DISPOSITION_ON_CLOSE != 0 {
        false
    } else {
        current.delete_on_close
    };
    let mut disposition_flags =
        flags & (FILE_DISPOSITION_DELETE | FILE_DISPOSITION_POSIX_SEMANTICS);
    if delete_on_close {
        disposition_flags |= FILE_DISPOSITION_DELETE;
    }

    Ok(DispositionState {
        delete_on_close,
        disposition_flags,
    })
}

/// The `IO_PRIORITY_HINT` values that `FileIoPriorityHintInformation` accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriorityHint {
    /// `IoPriorityHintVeryLow` (0).
    VeryLow,
    /// `IoPriorityHintLow` (1).
    Low,
    /// `IoPriorityHintNormal` (2).
    Normal,
}

impl TryFrom<u32> for PriorityHint {
    type Error = FileError;

    /// # Errors
    ///
    /// Gives [`FileError::InvalidParameter`] for a value of 3 or more.
    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::VeryLow),
            1 => Ok(Self::Low),
            2 => Ok(Self::Normal),
            _ => Err(FileError::InvalidParameter),
        }
    }
}

/// The result of a name query. `file_name_bytes` holds the exact bytes copied
/// into the tail; `file_name` holds its complete UTF-16 units. `status` is
/// `STATUS_BUFFER_OVERFLOW` when the name was cut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameInformation {
    /// `FileNameLength` in bytes: the full name, cut or not.
    pub file_name_length: usize,
    /// The name units that were copied into the buffer. An odd trailing byte is
    /// available only through [`Self::file_name_bytes`].
    pub file_name: Vec<u16>,
    /// Exact little-endian bytes copied into the name tail, including any
    /// partial UTF-16 unit.
    pub file_name_bytes: Vec<u8>,
    /// The number of bytes that `IoStatus.Information` reports.
    pub information: usize,
    /// `STATUS_SUCCESS`, or `STATUS_BUFFER_OVERFLOW` when the name was cut.
    pub status: NtStatus,
}

/// Fits `name` into a buffer of `len` bytes whose name starts at `offset`.
/// The caller has checked that `len` is at least `offset`.
fn fit_name(name: &[u16], offset: usize, len: usize) -> NameInformation {
    let full = size_of_val(name);
    let avail = len.saturating_sub(offset);
    let copied = full.min(avail);
    let status = if avail < full {
        STATUS_BUFFER_OVERFLOW
    } else {
        STATUS_SUCCESS
    };
    let file_name_bytes: Vec<u8> = name
        .iter()
        .flat_map(|unit| unit.to_le_bytes())
        .take(copied)
        .collect();
    NameInformation {
        file_name_length: full,
        file_name: name.iter().take(copied / 2).copied().collect(),
        file_name_bytes,
        information: offset + copied,
        status,
    }
}

/// Models `FileNameInformation` for a buffer of `len` bytes.
///
/// # Errors
///
/// Gives [`FileError::InfoLengthMismatch`] when `len` is below the header
/// size.
pub fn query_name_information(name: &[u16], len: usize) -> Result<NameInformation, FileError> {
    check_query_length(FILE_NAME_INFORMATION, len)?;
    Ok(fit_name(name, NAME_HEADER, len))
}

/// Models the name part of `FileAllInformation` for a buffer of `len` bytes.
/// Only the name tail of the structure is modelled, not the fixed fields.
///
/// # Errors
///
/// Gives [`FileError::InfoLengthMismatch`] when `len` is below the fixed part
/// and the name header.
pub fn query_all_information(name: &[u16], len: usize) -> Result<NameInformation, FileError> {
    check_query_length(FILE_ALL_INFORMATION, len)?;
    Ok(fit_name(name, ALL_INFO_FIXED + NAME_HEADER, len))
}

/// Where a read or write starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offset {
    /// Use and advance the file pointer (`-2`, or a NULL offset in C).
    FilePointer,
    /// The end of the file (`-1`). Only writes accept it.
    ToEnd,
    /// An explicit byte offset.
    At(u64),
}

impl TryFrom<i64> for Offset {
    type Error = FileError;

    /// # Errors
    ///
    /// Gives [`FileError::InvalidParameter`] for a negative value other than
    /// `-1` or `-2`.
    fn try_from(value: i64) -> Result<Self, Self::Error> {
        match value {
            -2 => Ok(Self::FilePointer),
            -1 => Ok(Self::ToEnd),
            v if v < 0 => Err(FileError::InvalidParameter),
            v => Ok(Self::At(v.cast_unsigned())),
        }
    }
}

/// The part of an open file that reads and writes change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileState {
    /// The file size in bytes.
    pub end_of_file: u64,
    /// The file pointer.
    pub position: u64,
}

/// The result of a `FilePositionInformation` query.
///
/// `current_byte_offset` is `None` on failure. Wine 11.22 zeros
/// `IoStatus.Information` before checking the class size and handle, so
/// `information` is zero on failure and eight on success. The function and
/// `IoStatus.Status` have the same value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PositionInformationQuery {
    /// The current file pointer, when the query succeeds.
    pub current_byte_offset: Option<u64>,
    /// The `IoStatus.Information` byte count.
    pub information: usize,
    /// The function return status and `IoStatus.Status`.
    pub status: NtStatus,
}

/// The result of a `FilePositionInformation` set request.
///
/// Wine 11.22 looks up the handle before validating the buffer. An invalid
/// handle therefore writes its error to `IoStatus.Status` but leaves
/// `IoStatus.Information` untouched (`io_status` is `Some` and `information`
/// is `None`). Once the handle is valid, it writes `IoStatus.Information = 0`
/// and the resulting status, including on short buffers and invalid offsets. A
/// failed set preserves the supplied file state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PositionInformationSet {
    /// The file state, when the handle represented a modeled file.
    pub state: Option<FileState>,
    /// The function return status.
    pub status: NtStatus,
    /// `IoStatus.Status`, which Wine writes even when handle lookup fails.
    pub io_status: Option<NtStatus>,
    /// `IoStatus.Information`, or `None` when Wine returns before writing it.
    pub information: Option<usize>,
}

/// Models the query of `FilePositionInformation` (class 14).
///
/// The 8-byte size check precedes handle validation, matching Wine 11.22's
/// `NtQueryInformationFile`. `None` represents an invalid handle; a supplied
/// [`FileState`] represents a file descriptor for which `lseek` succeeds.
#[must_use]
pub fn query_position_information(
    state: Option<FileState>,
    len: usize,
) -> PositionInformationQuery {
    if let Err(error) = check_query_length(14, len) {
        return PositionInformationQuery {
            current_byte_offset: None,
            information: 0,
            status: error.status(),
        };
    }

    match state {
        Some(state) => PositionInformationQuery {
            current_byte_offset: Some(state.position),
            information: 8,
            status: STATUS_SUCCESS,
        },
        None => PositionInformationQuery {
            current_byte_offset: None,
            information: 0,
            status: STATUS_INVALID_HANDLE,
        },
    }
}

/// Models the set of `FilePositionInformation` (class 14).
///
/// A valid handle with a full-size buffer accepts any nonnegative byte offset,
/// including one past EOF. A negative offset maps to `STATUS_INVALID_PARAMETER`
/// (`lseek` fails with `EINVAL`). Handle validation precedes buffer validation,
/// as it does in Wine 11.22's `NtSetInformationFile`.
#[must_use]
pub fn set_position_information(
    current: Option<FileState>,
    requested_offset: i64,
    len: usize,
) -> PositionInformationSet {
    let Some(current) = current else {
        return PositionInformationSet {
            state: None,
            status: STATUS_INVALID_HANDLE,
            io_status: Some(STATUS_INVALID_HANDLE),
            information: None,
        };
    };

    let status = match check_set_info_length(SetInfoClass::Position, len) {
        Err(error) => error.status(),
        Ok(()) if requested_offset < 0 => FileError::InvalidParameter.status(),
        Ok(()) => STATUS_SUCCESS,
    };
    let state = if status == STATUS_SUCCESS {
        FileState {
            end_of_file: current.end_of_file,
            position: requested_offset.cast_unsigned(),
        }
    } else {
        current
    };

    PositionInformationSet {
        state: Some(state),
        status,
        io_status: Some(status),
        information: Some(0),
    }
}

/// The outcome of a read or write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transfer {
    /// The NTSTATUS of the call.
    pub status: NtStatus,
    /// The bytes transferred.
    pub information: u64,
    /// The file after the call.
    pub state: FileState,
}

/// Writes `len` bytes at `offset`. A handle with `FILE_APPEND_DATA` and
/// without `FILE_WRITE_DATA` always writes at the end of the file.
///
/// # Errors
///
/// Gives [`FileError::InvalidParameter`] when the write would end past
/// `u64::MAX`.
pub fn write(
    state: FileState,
    access: u32,
    offset: Offset,
    len: u64,
) -> Result<Transfer, FileError> {
    let append_only = access & FILE_APPEND_DATA != 0 && access & FILE_WRITE_DATA == 0;
    let start = if append_only {
        state.end_of_file
    } else {
        match offset {
            Offset::FilePointer => state.position,
            Offset::ToEnd => state.end_of_file,
            Offset::At(at) => at,
        }
    };
    let end = start.checked_add(len).ok_or(FileError::InvalidParameter)?;
    Ok(Transfer {
        status: STATUS_SUCCESS,
        information: len,
        state: FileState {
            end_of_file: state.end_of_file.max(end),
            position: end,
        },
    })
}

/// Reads up to `len` bytes at `offset`. A read that starts at or past the
/// end of the file transfers nothing.
///
/// # Errors
///
/// Gives [`FileError::InvalidParameter`] for [`Offset::ToEnd`].
pub fn read(state: FileState, offset: Offset, len: u64) -> Result<Transfer, FileError> {
    let start = match offset {
        Offset::ToEnd => return Err(FileError::InvalidParameter),
        Offset::FilePointer => state.position,
        Offset::At(at) => at,
    };
    let available = state.end_of_file.saturating_sub(start);
    let total = len.min(available);
    // `total` is at most `end_of_file - start`, so this sum stays within
    // `end_of_file`, and it cannot overflow.
    let position = start + total;
    let status = if total > 0 || len == 0 {
        STATUS_SUCCESS
    } else {
        STATUS_END_OF_FILE
    };
    Ok(Transfer {
        status,
        information: total,
        state: FileState {
            end_of_file: state.end_of_file,
            position,
        },
    })
}
