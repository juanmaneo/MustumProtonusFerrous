//! Integration tests for `mpf_ntdll::file`.
//!
//! Tests named `test_nt_file_*` port one case from Wine's
//! `dlls/ntdll/tests/file.c`. Tests named `ours_*` check behaviour of the port
//! that no Wine case reaches.
//!
//! # Skipped Wine cases
//!
//! The model has no file system, handles or wineserver, so these cases are not
//! ported. Line numbers refer to `dlls/ntdll/tests/file.c`.
//!
//! - `create_file_test` (137-383): the path-level rows, such as a trailing
//!   `\` on a file, invalid characters, `\\?\`, `\??\`, `\DosDevices\` and a
//!   missing parent. Name resolution is out of scope. The directory and sync
//!   rows are ported.
//! - `open_file_test` (384-618): real opens, sharing modes and handle use.
//! - `delete_file_test` (619-677): unlinking a real file.
//! - `read_file_test` (678-838): the overlapped handle (689-743), the APC
//!   counts checked around each call, and the `FILE_FLAG_NO_BUFFERING` handle
//!   (794-838). The offset and length rows are ported as `test_nt_file_read`.
//! - `nt_mailslot_test` (930-990).
//! - `test_set_io_completion` (997-1185), `test_file_io_completion` (1186-1380)
//!   and `test_set_io_completion_ex` (7386-7441): I/O completion ports.
//! - `test_file_full_size_information` (1381-1505), `test_file_basic_information`
//!   (1506-1605), and `test_file_all_information` (1607-1676): real-file
//!   creation, mutation, and OS timestamp behavior are skipped. The deterministic
//!   basic-record, layout, buffer, and attribute rows are ported.
//! - `test_file_rename_information` (1691-2364) and
//!   `test_file_rename_information_ex` (2365-2462): renames.
//! - `test_file_link_information` (2463-3221) and
//!   `test_file_link_information_ex` (3222-3313): hard links.
//! - `test_file_both_information` (3314-3329): a query on a real file.
//! - `test_file_disposition_information` (3355-3960): the real-file rows. The
//!   length and access rows are ported.
//! - The class 13 query without `DELETE` (3390-3391): the server answers it.
//! - `test_file_all_name_information` (4138-4273): the real-file rows. The
//!   length and overflow rows (4176-4196) are ported.
//! - `test_file_completion_information` (4274-4521): completion modes on real
//!   files.
//! - `test_file_id_information` (4522-4560).
//! - `test_file_access_information` (4561-4583): the server answers it.
//! - `test_file_attribute_tag_information` (4584-4629): live-file creation,
//!   attribute mutation, and real reparse-point setup are out of scope. The
//!   deterministic record fields, length, and invalid-handle status are ported.
//! - `test_file_stat_information` (4630-4680).
//! - `test_dotfile_file_attributes` (4707-4771).
//! - `test_query_volume_information_file` (4858-4950) and
//!   `test_query_attribute_information_file` (4951-4992).
//! - `test_NtCreateFile` (4993-5087): the trailing-slash path-error row in
//!   5073-5083. The table rows and the directory create are ported.
//! - `test_read_write` (5088-5845): the real-file rows. The offset rows
//!   (5160-5275) are ported.
//! - `test_ioctl` (5846-5876), `test_flush_buffers_file` (5877-5942),
//!   `test_query_ea` (5943-6022), `test_file_readonly_access` (6023-6103),
//!   `test_mailslot_name` (6104-6233), `test_reparse_points` (6234-7385),
//!   `test_file_map_large_size` (7442-7499) and `test_find_file` (7500-7583).
//! - The `START_TEST` driver (7584).
//!
//! # Deviations from Wine
//!
//! - `test_file_disposition_information` at line 3376-3377 expects
//!   `STATUS_INFO_LENGTH_MISMATCH` for a zero-length disposition buffer, and
//!   Wine marks it `todo_wine`. The port returns `STATUS_INVALID_PARAMETER_3`,
//!   the short-buffer rule for set calls. `test_nt_file_disposition_info_length`
//!   asserts the port's value.
//! - A replacing disposition on an existing directory gives
//!   `STATUS_OBJECT_NAME_COLLISION`, which `server/fd.c` 2046 returns. Wine's
//!   `create_file_test` (234-245) accepts a collision or an access-denied
//!   status there, so the port's value is within the range the test allows.

use std::collections::BTreeMap;

use mpf_ntdll::file::{
    check_create_request, check_disposition_access, check_query_length, check_set_info_length,
    file_mode, open_object, query_all_information, query_attribute_tag_information,
    query_basic_information, query_info_size, query_name_information, read, set_basic_information,
    write, AttributeTagInformation, BasicInformation, BasicInformationQuery, CreateDisposition,
    CreateInformation, FileError, FileState, Object, Offset, PriorityHint, SetInfoClass, Transfer,
    BASIC_INFORMATION_SIZE, DELETE, FILE_APPEND_DATA, FILE_ATTRIBUTE_ARCHIVE,
    FILE_ATTRIBUTE_READONLY, FILE_DELETE_ON_CLOSE, FILE_DIRECTORY_FILE, FILE_NON_DIRECTORY_FILE,
    FILE_NO_COMPRESSION, FILE_NO_INTERMEDIATE_BUFFERING, FILE_RANDOM_ACCESS, FILE_READ_DATA,
    FILE_SEQUENTIAL_ONLY, FILE_SYNCHRONOUS_IO_ALERT, FILE_SYNCHRONOUS_IO_NONALERT, FILE_WRITE_DATA,
    FILE_WRITE_THROUGH, GENERIC_ALL, MAXIMUM_ALLOWED, SYNCHRONIZE,
};
use mpf_ntdll::ntstatus::{
    STATUS_ACCESS_DENIED, STATUS_BUFFER_OVERFLOW, STATUS_END_OF_FILE, STATUS_FILE_IS_A_DIRECTORY,
    STATUS_INFO_LENGTH_MISMATCH, STATUS_INVALID_HANDLE, STATUS_INVALID_INFO_CLASS,
    STATUS_INVALID_PARAMETER, STATUS_INVALID_PARAMETER_3, STATUS_NOT_A_DIRECTORY,
    STATUS_OBJECT_NAME_COLLISION, STATUS_OBJECT_NAME_NOT_FOUND, STATUS_SUCCESS,
};

/// `GENERIC_READ` from `winnt.h`.
const GENERIC_READ: u32 = 0x8000_0000;
/// `FILE_ATTRIBUTE_DIRECTORY`. It is not a settable attribute.
const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
/// `FILE_ATTRIBUTE_DEVICE`. It is not a settable attribute.
const FILE_ATTRIBUTE_DEVICE: u32 = 0x40;
/// `FILE_ATTRIBUTE_TEMPORARY`. It is a settable attribute.
const FILE_ATTRIBUTE_TEMPORARY: u32 = 0x100;
/// `FILE_ATTRIBUTE_HIDDEN` from `winnt.h`.
const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
/// `FILE_ATTRIBUTE_SYSTEM` from `winnt.h`.
const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
/// `FILE_ATTRIBUTE_NORMAL` from `winnt.h`.
const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
/// `FILE_ATTRIBUTE_NOT_CONTENT_INDEXED` from `winnt.h`.
const FILE_ATTRIBUTE_NOT_CONTENT_INDEXED: u32 = 0x2000;

/// Access of a read-write handle.
const RW: u32 = FILE_READ_DATA | FILE_WRITE_DATA;
/// `SYNCHRONIZE` with `FILE_READ_DATA`. Synchronous I/O needs the literal
/// `SYNCHRONIZE` bit.
const SYNC_READ: u32 = SYNCHRONIZE | FILE_READ_DATA;
/// The name of the one object in the in-memory volume.
const NAME: &str = "file";

/// A file with the read-only and archive attributes.
const RO_FILE: Object = Object::File {
    attributes: FILE_ATTRIBUTE_ARCHIVE | FILE_ATTRIBUTE_READONLY,
};
/// A file with the archive attribute only.
const RW_FILE: Object = Object::File {
    attributes: FILE_ATTRIBUTE_ARCHIVE,
};

/// The UTF-16 units of `text`, without a NUL.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn basic_request(
    last_access_time: i64,
    last_write_time: i64,
    file_attributes: u32,
) -> BasicInformation {
    BasicInformation {
        creation_time: 0,
        last_access_time,
        last_write_time,
        change_time: 0,
        file_attributes,
    }
}

fn basic_information_query(record: BasicInformation) -> BasicInformationQuery {
    let query = query_basic_information(record, BASIC_INFORMATION_SIZE)
        .expect("a full-size basic-information buffer should be accepted");
    assert_eq!(
        query.status, STATUS_SUCCESS,
        "a full-size basic-information query should return SUCCESS"
    );
    assert_eq!(
        query.information, BASIC_INFORMATION_SIZE,
        "a successful basic-information query should return exactly 40 bytes"
    );
    query
}

/// An in-memory namespace that maps names to objects. It stands in for the
/// file system below the API, so a test can check the state a call leaves.
#[derive(Default)]
struct Volume {
    objects: BTreeMap<&'static str, Object>,
}

impl Volume {
    /// The object at `name`, or `Object::Missing`.
    fn object(&self, name: &str) -> Object {
        self.objects.get(name).copied().unwrap_or(Object::Missing)
    }

    /// Stores `object` at `name`. `Object::Missing` removes the name.
    fn set(&mut self, name: &'static str, object: Object) {
        if object == Object::Missing {
            self.objects.remove(name);
        } else {
            self.objects.insert(name, object);
        }
    }

    /// Runs the `NtCreateFile` checks on `name`. A failed call leaves the
    /// namespace unchanged.
    fn open(
        &mut self,
        name: &'static str,
        access: u32,
        disposition: CreateDisposition,
        options: u32,
        attributes: u32,
    ) -> Result<CreateInformation, FileError> {
        check_create_request(access, options)?;
        let (information, object) =
            open_object(disposition, options, attributes, self.object(name))?;
        self.set(name, object);
        Ok(information)
    }
}

#[test]
fn test_nt_file_create_table() {
    use CreateDisposition::*;
    // Each row gives the disposition, the requested attributes, the object
    // before the call, the expected `IoStatus.Information` or error, and the
    // object after the call. The rows follow `test_NtCreateFile` (4993-5086).
    let rows = [
        (
            Create,
            FILE_ATTRIBUTE_READONLY,
            Object::Missing,
            Ok(2),
            RO_FILE,
        ),
        (
            Create,
            0,
            RO_FILE,
            Err(FileError::ObjectNameCollision),
            RO_FILE,
        ),
        (Create, 0, Object::Missing, Ok(2), RW_FILE),
        (Open, FILE_ATTRIBUTE_READONLY, RW_FILE, Ok(1), RW_FILE),
        (
            Open,
            FILE_ATTRIBUTE_READONLY,
            Object::Missing,
            Err(FileError::ObjectNameNotFound),
            Object::Missing,
        ),
        (OpenIf, 0, Object::Missing, Ok(2), RW_FILE),
        (OpenIf, FILE_ATTRIBUTE_READONLY, RW_FILE, Ok(1), RW_FILE),
        (
            OpenIf,
            FILE_ATTRIBUTE_READONLY,
            Object::Missing,
            Ok(2),
            RO_FILE,
        ),
        (OpenIf, 0, RO_FILE, Ok(1), RO_FILE),
        (Overwrite, 0, RO_FILE, Err(FileError::AccessDenied), RO_FILE),
        (
            Overwrite,
            0,
            Object::Missing,
            Err(FileError::ObjectNameNotFound),
            Object::Missing,
        ),
        (Create, 0, Object::Missing, Ok(2), RW_FILE),
        (Overwrite, FILE_ATTRIBUTE_READONLY, RW_FILE, Ok(3), RO_FILE),
        (
            OverwriteIf,
            0,
            RO_FILE,
            Err(FileError::AccessDenied),
            RO_FILE,
        ),
        (OverwriteIf, 0, Object::Missing, Ok(2), RW_FILE),
        (
            OverwriteIf,
            FILE_ATTRIBUTE_READONLY,
            RW_FILE,
            Ok(3),
            RO_FILE,
        ),
        (Supersede, 0, RO_FILE, Ok(0), RW_FILE),
        (Supersede, FILE_ATTRIBUTE_READONLY, RW_FILE, Ok(0), RO_FILE),
        (Supersede, 0, Object::Missing, Ok(2), RW_FILE),
    ];
    for (index, (disposition, attributes, before, expected, after)) in rows.into_iter().enumerate()
    {
        let mut volume = Volume::default();
        volume.set(NAME, before);
        let actual = volume.open(NAME, RW, disposition, 0, attributes);
        assert_eq!(
            actual.map(CreateInformation::value),
            expected,
            "row {index}: the information should match the C table"
        );
        assert_eq!(
            volume.object(NAME),
            after,
            "row {index}: the object after the call should match the C table"
        );
    }
}

#[test]
fn test_nt_file_create_directory_missing() {
    let mut volume = Volume::default();
    let information = volume.open(NAME, RW, CreateDisposition::Create, FILE_DIRECTORY_FILE, 0);
    assert_eq!(
        information.map(CreateInformation::value),
        Ok(2),
        "CREATE with FILE_DIRECTORY_FILE on a missing name should create a directory"
    );
    assert_eq!(
        volume.object(NAME),
        Object::Directory,
        "the created name should be a directory"
    );
}

#[test]
fn test_nt_file_create_dir_option_existing_dir() {
    use CreateDisposition::*;
    let cases = [
        (Create, Err(FileError::ObjectNameCollision)),
        (OpenIf, Ok(1)),
        (Open, Ok(1)),
        (Supersede, Err(FileError::InvalidParameter)),
        (Overwrite, Err(FileError::InvalidParameter)),
        (OverwriteIf, Err(FileError::InvalidParameter)),
    ];
    for (disposition, expected) in cases {
        let actual = open_object(disposition, FILE_DIRECTORY_FILE, 0, Object::Directory)
            .map(|(information, _)| information.value());
        assert_eq!(
            actual, expected,
            "{disposition:?} with FILE_DIRECTORY_FILE on an existing directory"
        );
    }
}

#[test]
fn test_nt_file_create_no_option_existing_dir() {
    use CreateDisposition::*;
    let cases = [
        (Open, Ok(1)),
        (OpenIf, Ok(1)),
        (Create, Err(FileError::ObjectNameCollision)),
        (Supersede, Err(FileError::ObjectNameCollision)),
        (Overwrite, Err(FileError::ObjectNameCollision)),
        (OverwriteIf, Err(FileError::ObjectNameCollision)),
    ];
    for (disposition, expected) in cases {
        let actual = open_object(disposition, 0, 0, Object::Directory)
            .map(|(information, _)| information.value());
        assert_eq!(
            actual, expected,
            "{disposition:?} without options on an existing directory"
        );
    }
}

#[test]
fn test_nt_file_create_sync_checks() {
    let cases = [
        (
            FILE_APPEND_DATA,
            FILE_SYNCHRONOUS_IO_NONALERT,
            Err(FileError::InvalidParameter),
        ),
        (
            FILE_READ_DATA,
            FILE_SYNCHRONOUS_IO_NONALERT,
            Err(FileError::InvalidParameter),
        ),
        (SYNCHRONIZE, FILE_SYNCHRONOUS_IO_NONALERT, Ok(())),
        (
            GENERIC_READ,
            FILE_SYNCHRONOUS_IO_NONALERT,
            Err(FileError::InvalidParameter),
        ),
        (SYNC_READ, FILE_SYNCHRONOUS_IO_NONALERT, Ok(())),
        (
            GENERIC_READ,
            FILE_SYNCHRONOUS_IO_ALERT,
            Err(FileError::InvalidParameter),
        ),
        (
            MAXIMUM_ALLOWED,
            FILE_SYNCHRONOUS_IO_NONALERT,
            Err(FileError::InvalidParameter),
        ),
    ];
    for (access, options, expected) in cases {
        assert_eq!(
            check_create_request(access, options),
            expected,
            "access {access:#x} with options {options:#x}"
        );
    }
}

#[test]
fn test_nt_file_mode() {
    let cases = [
        (0, 0),
        (FILE_NON_DIRECTORY_FILE, 0),
        (
            FILE_NON_DIRECTORY_FILE | FILE_SEQUENTIAL_ONLY,
            FILE_SEQUENTIAL_ONLY,
        ),
        (FILE_WRITE_THROUGH, FILE_WRITE_THROUGH),
        (FILE_SYNCHRONOUS_IO_ALERT, FILE_SYNCHRONOUS_IO_ALERT),
        (
            FILE_NO_INTERMEDIATE_BUFFERING,
            FILE_NO_INTERMEDIATE_BUFFERING,
        ),
        (
            FILE_SYNCHRONOUS_IO_NONALERT | FILE_NON_DIRECTORY_FILE,
            FILE_SYNCHRONOUS_IO_NONALERT,
        ),
        (FILE_DELETE_ON_CLOSE, 0),
        (FILE_RANDOM_ACCESS | FILE_NO_COMPRESSION, 0),
    ];
    for (options, expected) in cases {
        assert_eq!(
            file_mode(options),
            expected,
            "options {options:#x} should give the file mode {expected:#x}"
        );
    }
}

#[test]
fn test_nt_file_disposition_info_length() {
    // Wine expects STATUS_INFO_LENGTH_MISMATCH here and marks it todo_wine
    // (3376-3377). The port follows the short-buffer rule for set calls.
    let short = check_set_info_length(SetInfoClass::Disposition, 0);
    assert_eq!(
        short.map_err(FileError::status),
        Err(STATUS_INVALID_PARAMETER_3),
        "a zero-length disposition buffer should be STATUS_INVALID_PARAMETER_3"
    );
    assert_eq!(
        check_set_info_length(SetInfoClass::Disposition, 4),
        Ok(()),
        "a four-byte disposition buffer should be accepted"
    );
}

#[test]
fn test_nt_file_disposition_access() {
    assert_eq!(
        check_disposition_access(FILE_READ_DATA | FILE_WRITE_DATA),
        Err(FileError::AccessDenied),
        "a disposition change without DELETE should be ACCESS_DENIED"
    );
    assert_eq!(
        check_disposition_access(FILE_READ_DATA | DELETE),
        Ok(()),
        "a disposition change with DELETE should be accepted"
    );
}

#[test]
fn test_nt_file_basic_information() {
    let initial_record = BasicInformation {
        creation_time: 100,
        last_access_time: 200,
        last_write_time: 300,
        change_time: 400,
        file_attributes: FILE_ATTRIBUTE_ARCHIVE,
    };

    assert_eq!(
        query_basic_information(initial_record, BASIC_INFORMATION_SIZE - 1)
            .map_err(FileError::status),
        Err(STATUS_INFO_LENGTH_MISMATCH),
        "a short basic-information query should return INFO_LENGTH_MISMATCH"
    );
    let default_query = basic_information_query(initial_record);
    assert_eq!(
        default_query.record.file_attributes & FILE_ATTRIBUTE_ARCHIVE,
        FILE_ATTRIBUTE_ARCHIVE,
        "the default basic record should include ARCHIVE"
    );

    let oversized_query = query_basic_information(initial_record, BASIC_INFORMATION_SIZE + 8)
        .expect("a larger basic-information buffer should be accepted");
    assert_eq!(
        oversized_query.status, STATUS_SUCCESS,
        "a larger basic-information query should return SUCCESS"
    );
    assert_eq!(
        oversized_query.information, BASIC_INFORMATION_SIZE,
        "a larger buffer should still report exactly the record size"
    );

    assert_eq!(
        set_basic_information(
            initial_record,
            basic_request(0, 0, 0),
            BASIC_INFORMATION_SIZE - 1,
        )
        .map_err(FileError::status),
        Err(STATUS_INVALID_PARAMETER_3),
        "a short basic-information set should return INVALID_PARAMETER_3"
    );

    let ignore_write_time = basic_request(0, -1, 0);
    let after_minus_one_write = set_basic_information(
        default_query.record,
        ignore_write_time,
        BASIC_INFORMATION_SIZE,
    )
    .expect("setting a minus-one write time should return SUCCESS");

    let requested_access_time = 0x0200_dead_cafe_beef;
    let access_update = basic_request(requested_access_time, 0, 0);
    let after_access_set =
        set_basic_information(after_minus_one_write, access_update, BASIC_INFORMATION_SIZE)
            .expect("setting the access time should return SUCCESS");
    let after_access_query = basic_information_query(after_access_set);
    assert_eq!(
        after_access_query.record.last_access_time, requested_access_time,
        "the query should return the requested access time"
    );
    let repeated_query = basic_information_query(after_access_set);
    assert_eq!(
        repeated_query.record.last_write_time, after_access_query.record.last_write_time,
        "a query should return the same write time as the preceding query"
    );

    let no_change_request = basic_request(0, 0, 0);
    let after_noop_set = set_basic_information(
        after_access_query.record,
        no_change_request,
        BASIC_INFORMATION_SIZE,
    )
    .expect("setting zero times and attributes should return SUCCESS");
    let after_noop_query = basic_information_query(after_noop_set);
    assert_eq!(
        after_noop_query.record.last_write_time, after_access_query.record.last_write_time,
        "a no-op set should preserve the write time"
    );

    let basic_attribute_mask =
        FILE_ATTRIBUTE_SYSTEM | FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_NORMAL;
    let system_set = set_basic_information(
        after_noop_query.record,
        basic_request(0, 0, FILE_ATTRIBUTE_SYSTEM),
        BASIC_INFORMATION_SIZE,
    )
    .expect("setting SYSTEM should return SUCCESS");
    let system_query = basic_information_query(system_set);
    assert_eq!(
        system_query.record.file_attributes & basic_attribute_mask,
        FILE_ATTRIBUTE_SYSTEM,
        "the SYSTEM query should return the expected attribute mask"
    );

    let hidden_set = set_basic_information(
        system_query.record,
        basic_request(0, 0, FILE_ATTRIBUTE_HIDDEN),
        BASIC_INFORMATION_SIZE,
    )
    .expect("setting HIDDEN should return SUCCESS");
    let hidden_query = basic_information_query(hidden_set);
    assert_eq!(
        hidden_query.record.file_attributes & basic_attribute_mask,
        FILE_ATTRIBUTE_HIDDEN,
        "the HIDDEN query should return the expected attribute mask"
    );

    let normal_set = set_basic_information(
        hidden_query.record,
        basic_request(0, 0, FILE_ATTRIBUTE_NORMAL),
        BASIC_INFORMATION_SIZE,
    )
    .expect("setting NORMAL should return SUCCESS");
    let normal_query = basic_information_query(normal_set);
    assert_eq!(
        normal_query.record.file_attributes, FILE_ATTRIBUTE_ARCHIVE,
        "Wine should preserve the derived ARCHIVE bit and not store NORMAL"
    );

    let readonly_set = set_basic_information(
        initial_record,
        basic_request(0, 0, FILE_ATTRIBUTE_READONLY),
        BASIC_INFORMATION_SIZE,
    )
    .expect("setting READONLY should return SUCCESS");
    assert_eq!(
        readonly_set.file_attributes,
        FILE_ATTRIBUTE_ARCHIVE | FILE_ATTRIBUTE_READONLY,
        "setting READONLY should replace its bit and preserve ARCHIVE"
    );

    let attributes_to_clear = BasicInformation {
        file_attributes: FILE_ATTRIBUTE_ARCHIVE
            | FILE_ATTRIBUTE_READONLY
            | FILE_ATTRIBUTE_HIDDEN
            | FILE_ATTRIBUTE_SYSTEM,
        ..initial_record
    };
    let cleared_attributes = set_basic_information(
        attributes_to_clear,
        basic_request(0, 0, 0),
        BASIC_INFORMATION_SIZE,
    )
    .expect("setting zero attributes should return SUCCESS");
    assert_eq!(
        cleared_attributes.file_attributes, FILE_ATTRIBUTE_ARCHIVE,
        "a zero request should clear stored flags while preserving ARCHIVE"
    );
}

#[test]
fn ours_basic_information_layout() {
    let record = BasicInformation {
        creation_time: 0x0807_0605_0403_0201,
        last_access_time: 0x1817_1615_1413_1211,
        last_write_time: 0x2827_2625_2423_2221,
        change_time: 0x3837_3635_3433_3231,
        file_attributes: 0x4443_4241,
    };
    assert_eq!(
        record.to_le_bytes(),
        [
            0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16,
            0x17, 0x18, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x31, 0x32, 0x33, 0x34,
            0x35, 0x36, 0x37, 0x38, 0x41, 0x42, 0x43, 0x44, 0x00, 0x00, 0x00, 0x00,
        ],
        "basic information bytes should follow the Windows little-endian layout"
    );
}

#[test]
fn test_nt_file_name_information() {
    let name = wide("foobar");
    assert_eq!(
        query_name_information(&name, 7).map(|info| info.status),
        Err(FileError::InfoLengthMismatch),
        "a seven-byte name query should be too short"
    );
    let cut = query_name_information(&name, 8).expect("an eight-byte buffer holds the header");
    assert_eq!(
        cut.status, STATUS_BUFFER_OVERFLOW,
        "a long name in an eight-byte buffer should overflow"
    );
    assert_eq!(
        cut.file_name_length, 12,
        "FileNameLength should be the full byte length of the name"
    );
    assert_eq!(
        cut.file_name,
        wide("fo"),
        "only the first two units should be copied"
    );
    assert_eq!(
        cut.file_name_bytes.as_slice(),
        b"f\0o\0",
        "the byte view should match the exact copied name prefix"
    );
    assert_eq!(
        cut.information, 8,
        "the reported length should be the buffer size"
    );
    let full = query_name_information(&name, 16).expect("a sixteen-byte buffer holds the name");
    assert_eq!(
        full.status, STATUS_SUCCESS,
        "a buffer of the full size should not overflow"
    );
    assert_eq!(full.file_name, name, "the whole name should be copied");
    assert_eq!(
        full.file_name_bytes.as_slice(),
        b"f\0o\0o\0b\0a\0r\0",
        "the byte view should preserve the full little-endian name"
    );
    assert_eq!(
        full.information, 16,
        "the reported length should be the header plus the name"
    );
}

#[test]
fn test_nt_file_all_information() {
    let name = wide("foobar");
    assert_eq!(
        query_all_information(&name, 103).map(|info| info.status),
        Err(FileError::InfoLengthMismatch),
        "a 103-byte FileAllInformation query should be too short"
    );
    let cut = query_all_information(&name, 104).expect("a 104-byte buffer holds the fixed part");
    assert_eq!(
        cut.status, STATUS_BUFFER_OVERFLOW,
        "a long name in a 104-byte buffer should overflow"
    );
    assert_eq!(
        cut.information, 104,
        "the reported length should be the buffer size"
    );
    let odd_cut = query_all_information(&name, 105)
        .expect("a 105-byte buffer holds one byte beyond the fixed fields");
    assert_eq!(
        odd_cut.file_name_bytes.as_slice(),
        b"f\0o\0o",
        "the byte view should retain the odd-length name prefix"
    );
    assert_eq!(
        odd_cut.file_name,
        wide("fo"),
        "the whole-unit view should omit the partial trailing byte"
    );
    assert_eq!(
        odd_cut.information, 105,
        "IoStatus.Information should include the copied partial byte"
    );
    assert_eq!(
        cut.file_name_length, 12,
        "FileNameLength should be the full byte length of the name"
    );
    let full = query_all_information(&name, 112).expect("a 112-byte buffer holds the name");
    assert_eq!(
        full.status, STATUS_SUCCESS,
        "a buffer of the full size should not overflow"
    );
    assert_eq!(
        full.information, 112,
        "the reported length should be the fixed part plus the name"
    );
}

#[test]
fn test_nt_file_attribute_tag_information() {
    assert_eq!(
        query_info_size(35),
        Ok(Some(8)),
        "FileAttributeTagInformation should be eight bytes"
    );
    let archive_record = AttributeTagInformation {
        file_attributes: FILE_ATTRIBUTE_ARCHIVE | FILE_ATTRIBUTE_NOT_CONTENT_INDEXED,
        reparse_tag: 0,
    };
    assert_eq!(
        query_attribute_tag_information(Some(archive_record), 7).map_err(FileError::status),
        Err(STATUS_INFO_LENGTH_MISMATCH),
        "a seven-byte AttributeTag query should return INFO_LENGTH_MISMATCH"
    );
    assert_eq!(
        query_attribute_tag_information(None, 7).map_err(FileError::status),
        Err(STATUS_INFO_LENGTH_MISMATCH),
        "a short buffer should be rejected before an invalid handle"
    );

    let rows = [
        ("archive", archive_record, FILE_ATTRIBUTE_ARCHIVE),
        (
            "system",
            AttributeTagInformation {
                file_attributes: FILE_ATTRIBUTE_SYSTEM,
                reparse_tag: 0,
            },
            FILE_ATTRIBUTE_SYSTEM,
        ),
        (
            "hidden",
            AttributeTagInformation {
                file_attributes: FILE_ATTRIBUTE_HIDDEN,
                reparse_tag: 0,
            },
            FILE_ATTRIBUTE_HIDDEN,
        ),
    ];
    for (name, expected_record, expected_attributes) in rows {
        let actual_record = query_attribute_tag_information(Some(expected_record), 8)
            .expect("an eight-byte AttributeTag query should return the record");
        assert_eq!(
            actual_record, expected_record,
            "the {name} query should return both record fields"
        );
        assert_eq!(
            actual_record.file_attributes & !FILE_ATTRIBUTE_NOT_CONTENT_INDEXED,
            expected_attributes,
            "the {name} attributes should match Wine's expected value"
        );
        assert_eq!(
            actual_record.reparse_tag, 0,
            "the {name} query should return a zero reparse tag"
        );
    }

    assert_eq!(
        query_attribute_tag_information(None, 8).map_err(FileError::status),
        Err(STATUS_INVALID_HANDLE),
        "a full-size query with no valid handle should return INVALID_HANDLE"
    );
}

#[test]
fn ours_attribute_tag_information_preserves_reparse_tag() {
    let expected_record = AttributeTagInformation {
        file_attributes: FILE_ATTRIBUTE_ARCHIVE,
        reparse_tag: 0xA000_000C,
    };
    assert_eq!(
        query_attribute_tag_information(Some(expected_record), 8),
        Ok(expected_record),
        "the query should preserve a supplied nonzero reparse tag"
    );
}

#[test]
fn test_nt_file_append() {
    let mut state = FileState {
        end_of_file: 0,
        position: 0,
    };
    // A handle without FILE_APPEND_DATA writes "fo" at offset 0.
    let fo =
        write(state, FILE_WRITE_DATA, Offset::At(0), 2).expect("writing \"fo\" should succeed");
    state = fo.state;
    assert_eq!(
        state,
        FileState {
            end_of_file: 2,
            position: 2
        },
        "after \"fo\" the file should be 2 bytes long"
    );

    // An append-only handle ignores the offset and writes at the end of file.
    let first = write(state, FILE_APPEND_DATA, Offset::At(1), 2).expect("append should succeed");
    state = first.state;
    assert_eq!(
        state,
        FileState {
            end_of_file: 4,
            position: 4
        },
        "the first append should land at 2..4"
    );

    let second = write(state, FILE_APPEND_DATA, Offset::At(3), 2).expect("append should succeed");
    state = second.state;
    assert_eq!(
        state,
        FileState {
            end_of_file: 6,
            position: 6
        },
        "the second append should land at 4..6"
    );

    // With FILE_WRITE_DATA as well, the handle is no longer append-only, so
    // the offset applies: "bar" lands at 0..3 and the file stays 6 bytes long.
    let with_write = write(
        state,
        FILE_READ_DATA | FILE_WRITE_DATA | FILE_APPEND_DATA,
        Offset::At(0),
        3,
    )
    .expect("an overwrite at offset 0 should succeed");
    assert_eq!(
        with_write.state,
        FileState {
            end_of_file: 6,
            position: 3
        },
        "an offset write on a read-write-append handle should land at 0..3"
    );
}

#[test]
fn test_nt_file_read() {
    let empty = FileState {
        end_of_file: 0,
        position: 0,
    };
    let written = write(empty, RW, Offset::At(0), 6).expect("writing \"foobar\" should succeed");
    let whole = read(written.state, Offset::At(0), 16).expect("reading the file should succeed");
    assert_eq!(
        whole.status, STATUS_SUCCESS,
        "a read of the whole file should succeed"
    );
    assert_eq!(
        whole.information, 6,
        "a read of 16 bytes from a 6-byte file should give 6"
    );

    let past = read(written.state, Offset::At(8), 2).expect("reading past the end should succeed");
    assert_eq!(
        past.status, STATUS_END_OF_FILE,
        "a read that starts past the end should be END_OF_FILE"
    );
    assert_eq!(
        past.information, 0,
        "a read past the end should transfer nothing"
    );

    let again =
        write(written.state, RW, Offset::At(0), 6).expect("repeating the write should succeed");
    assert_eq!(
        again.state.end_of_file, 6,
        "repeating the write should keep the file at 6 bytes"
    );
    let repeated = read(again.state, Offset::At(0), 16).expect("reading the file should succeed");
    assert_eq!(
        repeated.information, 6,
        "the repeated write should read back as 6 bytes"
    );
}

#[test]
fn test_nt_file_read_write_offsets() {
    let state = FileState {
        end_of_file: 6,
        position: 6,
    };

    let empty = read(state, Offset::FilePointer, 0).expect("a zero-length read should succeed");
    assert_eq!(
        empty.status, STATUS_SUCCESS,
        "a zero-length read should succeed"
    );
    assert_eq!(
        empty.information, 0,
        "a zero-length read should transfer nothing"
    );

    let at_eof = read(state, Offset::FilePointer, 4).expect("a read at EOF should not fail");
    assert_eq!(
        at_eof.status, STATUS_END_OF_FILE,
        "a read at EOF should be END_OF_FILE"
    );
    assert_eq!(
        at_eof.state, state,
        "a read at EOF should leave the file pointer unchanged"
    );

    let short = read(state, Offset::At(4), 10).expect("a short read at EOF should succeed");
    assert_eq!(
        short.status, STATUS_SUCCESS,
        "a read that returns fewer bytes than asked should succeed"
    );
    assert_eq!(
        short.information, 2,
        "the read should return the two bytes left"
    );
    assert_eq!(
        short.state.position, 6,
        "the file pointer should stop at EOF"
    );

    for value in -20_i64..=-3 {
        assert_eq!(
            Offset::try_from(value),
            Err(FileError::InvalidParameter),
            "offset {value} should be rejected"
        );
    }

    let to_end = Offset::try_from(-1_i64).expect("-1 is the write-to-end offset");
    assert_eq!(
        read(state, to_end, 1),
        Err(FileError::InvalidParameter),
        "a read at the end of file offset should be rejected"
    );
    let appended = write(state, RW, to_end, 2).expect("a write at the end offset should succeed");
    assert_eq!(
        appended.state,
        FileState {
            end_of_file: 8,
            position: 8
        },
        "a write at the end offset should extend the file"
    );
}

#[test]
fn ours_create_disposition_try_from() {
    use CreateDisposition::*;
    let cases = [
        (0, Ok(Supersede)),
        (1, Ok(Open)),
        (2, Ok(Create)),
        (3, Ok(OpenIf)),
        (4, Ok(Overwrite)),
        (5, Ok(OverwriteIf)),
        (6, Err(FileError::InvalidParameter)),
        (u32::MAX, Err(FileError::InvalidParameter)),
    ];
    for (value, expected) in cases {
        assert_eq!(
            CreateDisposition::try_from(value),
            expected,
            "disposition value {value} should map as the C header says"
        );
    }
}

#[test]
fn ours_create_information_values() {
    assert_eq!(
        CreateInformation::Superseded.value(),
        0,
        "FILE_SUPERSEDED is 0"
    );
    assert_eq!(CreateInformation::Opened.value(), 1, "FILE_OPENED is 1");
    assert_eq!(CreateInformation::Created.value(), 2, "FILE_CREATED is 2");
    assert_eq!(
        CreateInformation::Overwritten.value(),
        3,
        "FILE_OVERWRITTEN is 3"
    );
}

#[test]
fn ours_create_delete_on_close_needs_delete() {
    let cases = [
        (0, Err(FileError::InvalidParameter)),
        (SYNCHRONIZE, Err(FileError::InvalidParameter)),
        (DELETE, Ok(())),
        (GENERIC_ALL, Ok(())),
    ];
    for (access, expected) in cases {
        assert_eq!(
            check_create_request(access, FILE_DELETE_ON_CLOSE),
            expected,
            "delete-on-close with access {access:#x}"
        );
    }
}

#[test]
fn ours_create_not_a_directory() {
    let cases = [
        (
            CreateDisposition::Open,
            FILE_DIRECTORY_FILE,
            Err(FileError::NotADirectory),
        ),
        (
            CreateDisposition::OpenIf,
            FILE_DIRECTORY_FILE,
            Err(FileError::NotADirectory),
        ),
        (
            CreateDisposition::Create,
            FILE_DIRECTORY_FILE,
            Err(FileError::ObjectNameCollision),
        ),
    ];
    for (disposition, options, expected) in cases {
        assert_eq!(
            open_object(disposition, options, 0, RW_FILE).map(|(information, _)| information),
            expected,
            "{disposition:?} with a directory option on an existing file"
        );
    }
}

#[test]
fn ours_create_file_option_on_directory() {
    use CreateDisposition::*;
    for disposition in [Open, OpenIf, Supersede, Overwrite, OverwriteIf] {
        assert_eq!(
            open_object(disposition, FILE_NON_DIRECTORY_FILE, 0, Object::Directory),
            Err(FileError::FileIsADirectory),
            "{disposition:?} with FILE_NON_DIRECTORY_FILE on a directory should fail as a directory"
        );
    }
}

#[test]
fn ours_create_directory_open_missing() {
    assert_eq!(
        open_object(
            CreateDisposition::Open,
            FILE_DIRECTORY_FILE,
            0,
            Object::Missing
        ),
        Err(FileError::ObjectNameNotFound),
        "opening a missing directory should give OBJECT_NAME_NOT_FOUND"
    );
}

#[test]
fn ours_create_directory_then_collides() {
    let mut volume = Volume::default();
    assert_eq!(
        volume
            .open(NAME, RW, CreateDisposition::Create, FILE_DIRECTORY_FILE, 0)
            .map(CreateInformation::value),
        Ok(2),
        "the first directory create should succeed"
    );
    assert_eq!(
        volume.open(NAME, RW, CreateDisposition::Create, FILE_DIRECTORY_FILE, 0),
        Err(FileError::ObjectNameCollision),
        "a second directory create should collide"
    );
    assert_eq!(
        volume
            .open(NAME, RW, CreateDisposition::Open, FILE_DIRECTORY_FILE, 0)
            .map(CreateInformation::value),
        Ok(1),
        "opening the directory should succeed"
    );
}

#[test]
fn ours_create_keeps_settable_attributes() {
    let requested = FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_DEVICE | FILE_ATTRIBUTE_TEMPORARY;
    assert_eq!(
        open_object(CreateDisposition::Create, 0, requested, Object::Missing),
        Ok((
            CreateInformation::Created,
            Object::File {
                attributes: FILE_ATTRIBUTE_TEMPORARY | FILE_ATTRIBUTE_ARCHIVE,
            },
        )),
        "only the settable attribute bits should be kept on create"
    );
}

#[test]
fn ours_query_info_size_table() {
    let cases = [
        (1, Some(72)),
        (3, Some(96)),
        (4, Some(40)),
        (5, Some(24)),
        (6, Some(8)),
        (7, Some(4)),
        (10, Some(22)),
        (12, Some(14)),
        (13, Some(1)),
        (14, Some(8)),
        (15, Some(12)),
        (17, Some(4)),
        (18, Some(104)),
        (19, Some(8)),
        (20, Some(8)),
        (22, Some(30)),
        (23, Some(8)),
        (24, Some(40)),
        (26, Some(24)),
        (34, Some(56)),
        (59, Some(24)),
        (68, Some(72)),
        (8, None),
        (11, None),
        (76, None),
    ];
    for (class, expected) in cases {
        assert_eq!(
            query_info_size(class),
            Ok(expected),
            "information class {class} should have the size in the table"
        );
    }
}

#[test]
fn ours_query_info_size_rejects_out_of_range() {
    for class in [0, 77, usize::MAX] {
        assert_eq!(
            query_info_size(class),
            Err(FileError::InvalidInfoClass),
            "information class {class} should be invalid"
        );
    }
}

#[test]
fn ours_check_query_length_forwarded_and_invalid() {
    assert_eq!(
        check_query_length(0, 0),
        Err(FileError::InvalidInfoClass),
        "class 0 should be rejected before the length is checked"
    );
    assert_eq!(
        check_query_length(8, 0),
        Ok(()),
        "a class the model does not size is forwarded, so the length is not checked here"
    );
}

#[test]
fn ours_set_info_lengths() {
    let cases = [
        (SetInfoClass::Basic, 39, Err(FileError::InvalidParameter3)),
        (SetInfoClass::Basic, 40, Ok(())),
        (SetInfoClass::Position, 7, Err(FileError::InvalidParameter3)),
        (SetInfoClass::Position, 8, Ok(())),
        (
            SetInfoClass::DispositionEx,
            3,
            Err(FileError::InvalidParameter3),
        ),
        (SetInfoClass::DispositionEx, 4, Ok(())),
        (
            SetInfoClass::IoPriorityHint,
            3,
            Err(FileError::InfoLengthMismatch),
        ),
        (SetInfoClass::IoPriorityHint, 4, Ok(())),
    ];
    for (class, len, expected) in cases {
        assert_eq!(
            check_set_info_length(class, len),
            expected,
            "{class:?} with a {len}-byte buffer"
        );
    }
}

#[test]
fn ours_set_info_all_is_invalid_class() {
    assert_eq!(
        check_set_info_length(SetInfoClass::All, 1024),
        Err(FileError::InvalidInfoClass),
        "FileAllInformation cannot be set"
    );
}

#[test]
fn ours_priority_hint_values() {
    assert_eq!(PriorityHint::try_from(0), Ok(PriorityHint::VeryLow));
    assert_eq!(PriorityHint::try_from(1), Ok(PriorityHint::Low));
    assert_eq!(PriorityHint::try_from(2), Ok(PriorityHint::Normal));
    assert_eq!(
        PriorityHint::try_from(3),
        Err(FileError::InvalidParameter),
        "a priority hint of 3 is past MaximumIoPriorityHintType"
    );
    assert_eq!(
        PriorityHint::try_from(u32::MAX),
        Err(FileError::InvalidParameter),
        "the largest priority hint should be rejected"
    );
}

#[test]
fn ours_name_information_preserves_partial_unit_byte() {
    let name = wide("foobar");
    let info = query_name_information(&name, 9).expect("a nine-byte buffer holds the header");
    assert_eq!(
        info.file_name,
        wide("fo"),
        "the whole-unit view should omit the partial trailing unit"
    );
    assert_eq!(
        info.file_name_bytes.as_slice(),
        b"f\0o\0o",
        "the byte view should preserve Wine's partial little-endian UTF-16 byte"
    );
    assert_eq!(
        info.information, 9,
        "the reported length should still count the partial unit's byte"
    );
    assert_eq!(
        info.status, STATUS_BUFFER_OVERFLOW,
        "the name should be cut"
    );
}

#[test]
fn ours_offset_try_from() {
    assert_eq!(Offset::try_from(-2_i64), Ok(Offset::FilePointer));
    assert_eq!(Offset::try_from(-1_i64), Ok(Offset::ToEnd));
    assert_eq!(Offset::try_from(0_i64), Ok(Offset::At(0)));
    assert_eq!(
        Offset::try_from(i64::MAX),
        Ok(Offset::At(0x7FFF_FFFF_FFFF_FFFF)),
        "the largest non-negative offset should keep its value"
    );
    assert_eq!(
        Offset::try_from(i64::MIN),
        Err(FileError::InvalidParameter),
        "the smallest negative offset should be rejected"
    );
}

#[test]
fn ours_read_explicit_offset_moves_pointer() {
    let state = FileState {
        end_of_file: 6,
        position: 0,
    };
    let transfer = read(state, Offset::At(2), 3).expect("a read inside the file should succeed");
    assert_eq!(transfer.information, 3, "three bytes should be read");
    assert_eq!(
        transfer.state.position, 5,
        "an explicit-offset read should leave the pointer at start + transferred"
    );
    assert_eq!(
        transfer.state.end_of_file, 6,
        "a read should not change the file size"
    );
}

#[test]
fn ours_read_zero_length_past_end() {
    let state = FileState {
        end_of_file: 6,
        position: 6,
    };
    let transfer = read(state, Offset::At(100), 0).expect("a zero-length read should succeed");
    assert_eq!(
        transfer.status, STATUS_SUCCESS,
        "a zero-length read should succeed"
    );
    assert_eq!(
        transfer.information, 0,
        "a zero-length read should transfer nothing"
    );
}

#[test]
fn ours_read_max_offset_no_overflow() {
    let state = FileState {
        end_of_file: 6,
        position: 0,
    };
    let transfer =
        read(state, Offset::At(u64::MAX), 1).expect("a read at u64::MAX should not fail");
    assert_eq!(
        transfer,
        Transfer {
            status: STATUS_END_OF_FILE,
            information: 0,
            state: FileState {
                end_of_file: 6,
                position: u64::MAX,
            },
        },
        "a read far past the end should be END_OF_FILE without overflow"
    );
}

#[test]
fn ours_write_at_eof() {
    let state = FileState {
        end_of_file: 4,
        position: 4,
    };
    assert_eq!(
        write(state, RW, Offset::FilePointer, 2),
        Ok(Transfer {
            status: STATUS_SUCCESS,
            information: 2,
            state: FileState {
                end_of_file: 6,
                position: 6,
            },
        }),
        "a write at the file pointer at EOF should extend the file"
    );
}

#[test]
fn ours_write_extends_file() {
    let state = FileState {
        end_of_file: 4,
        position: 4,
    };
    assert_eq!(
        write(state, RW, Offset::At(10), 2),
        Ok(Transfer {
            status: STATUS_SUCCESS,
            information: 2,
            state: FileState {
                end_of_file: 12,
                position: 12,
            },
        }),
        "a write past EOF should extend the file to the end of the write"
    );
}

#[test]
fn ours_write_overflow_is_invalid_parameter() {
    let state = FileState {
        end_of_file: 4,
        position: 4,
    };
    assert_eq!(
        write(state, RW, Offset::At(u64::MAX), 1),
        Err(FileError::InvalidParameter),
        "a write whose end passes u64::MAX should be rejected"
    );
}

#[test]
fn ours_file_error_status_and_text() {
    let cases = [
        (FileError::InvalidParameter, STATUS_INVALID_PARAMETER),
        (FileError::InvalidHandle, STATUS_INVALID_HANDLE),
        (FileError::InvalidParameter3, STATUS_INVALID_PARAMETER_3),
        (FileError::InfoLengthMismatch, STATUS_INFO_LENGTH_MISMATCH),
        (FileError::InvalidInfoClass, STATUS_INVALID_INFO_CLASS),
        (FileError::ObjectNameCollision, STATUS_OBJECT_NAME_COLLISION),
        (FileError::ObjectNameNotFound, STATUS_OBJECT_NAME_NOT_FOUND),
        (FileError::AccessDenied, STATUS_ACCESS_DENIED),
        (FileError::NotADirectory, STATUS_NOT_A_DIRECTORY),
        (FileError::FileIsADirectory, STATUS_FILE_IS_A_DIRECTORY),
    ];
    for (error, status) in cases {
        assert_eq!(
            error.status(),
            status,
            "{error:?} should map to its NTSTATUS"
        );
        assert!(
            !error.to_string().is_empty(),
            "{error:?} should have a message"
        );
    }
}
