//! Integration tests for `mpf_ntdll::change`.
//!
//! Tests named `test_nt_change_*` port one case from Wine's
//! `dlls/ntdll/tests/change.c`. Tests named `ours_*` check behaviour of
//! `dlls/ntdll/unix/file.c` that the Wine test does not reach.
//!
//! # Skipped Wine cases
//!
//! - `START_TEST` (lines 325-340). It loads `NtNotifyChangeDirectoryFile` and
//!   `NtCancelIoFile` with `GetProcAddress`. The port has no entry points.
//! - `test_ntncdf` and `test_ntncdf_async` (lines 37-323). Apart from the
//!   parts ported below, they use real directories and handles, wait on
//!   events and check the `iosb` that asynchronous completion writes. Lines
//!   45-62, 67-72, 157-161, 177-190, 196-200, 219-220, 237-238, 258-259 and
//!   273-274 are the directory and handle setup and cleanup.
//! - Lines 64-65 and 192-193: a NULL `iosb` gives `STATUS_ACCESS_VIOLATION`.
//!   It is an entry-point pointer check, and the model has no pointers.
//! - Lines 74-78 and 129-130: the handle and event checks that come with the
//!   invalid filter. The filter part is ported in
//!   `test_nt_change_ntncdf_filter_zero_is_invalid`.
//! - Lines 91-95: the `iosb` is left unchanged on error. That is an
//!   entry-point effect.
//! - Lines 97-115, 142-152, 212-226, 240-244, 261-262, 267-280, 283-294 and
//!   304-310: `STATUS_PENDING`, the timeouts, the event and the `iosb` set on
//!   completion, and the order of completions. They need asynchronous
//!   completion, which the port leaves out.
//! - Lines 299-300 and 314-317: `NtCancelIoFile` and `STATUS_CANCELLED`.
//!
//! The ported cases use the same expected values as the C file. The
//! `Information` of 0x12 (line 118) and the record layout (lines 121-124 and
//! 228-232) are checked on the bytes that `encode_notifications` writes.
//!
//! # Deviations from Wine
//!
//! - None in the ported cases. The `ours_*` tests describe where the port
//!   differs from `file.c`: padded records, the name limit, and an
//!   all-or-nothing buffer. See the `# Deviations` section of `src/change.rs`.

use mpf_ntdll::change::{
    encode_notifications, ChangeError, FileAction, Notification, NotifyFilter, FILE_NOTIFY_ALL,
    FILE_NOTIFY_CHANGE_ATTRIBUTES, FILE_NOTIFY_CHANGE_CREATION, FILE_NOTIFY_CHANGE_DIR_NAME,
    FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_ACCESS, FILE_NOTIFY_CHANGE_LAST_WRITE,
    FILE_NOTIFY_CHANGE_SECURITY, FILE_NOTIFY_CHANGE_SIZE,
};
use mpf_ntdll::ntstatus::{NtStatus, STATUS_INVALID_PARAMETER, STATUS_NAME_TOO_LONG};

/// `STATUS_NOTIFY_ENUM_DIR` from `include/ntstatus.h`. It is not in
/// `mpf_ntdll::ntstatus`.
const STATUS_NOTIFY_ENUM_DIR: NtStatus = 0x0000_010C;

/// Longest name in UTF-16 units, as the module documents.
const MAX_UNITS: usize = 32_767;

/// The UTF-16LE bytes of `text`, without a NUL.
fn utf16le(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

/// Reads the little-endian DWORD at byte offset `at`.
fn read_u32(bytes: &[u8], at: usize) -> u32 {
    let raw = bytes
        .get(at..at + 4)
        .expect("record field lies inside the encoded bytes");
    u32::from_le_bytes(raw.try_into().expect("slice has four bytes"))
}

/// Encodes `notifications` into a zeroed buffer of `capacity` bytes. Returns
/// the bytes written and the written prefix of the buffer.
fn encode_into(notifications: &[Notification], capacity: usize) -> (usize, Vec<u8>) {
    let mut buffer = vec![0_u8; capacity];
    let written =
        encode_notifications(notifications, &mut buffer).expect("buffer holds every record");
    buffer.truncate(written);
    (written, buffer)
}

#[test]
fn test_nt_change_ntncdf_filter_zero_is_invalid() {
    // Lines 74-78 and 126-130: a zero filter is INVALID_PARAMETER.
    let error = NotifyFilter::try_from(0_u32).expect_err("a zero filter must be rejected");
    assert_eq!(
        error,
        ChangeError::InvalidFilter(0),
        "a zero filter should be invalid"
    );
    assert_eq!(
        error.status(),
        STATUS_INVALID_PARAMETER,
        "a zero filter should return STATUS_INVALID_PARAMETER"
    );
}

#[test]
fn test_nt_change_ntncdf_filter_outside_all_is_invalid() {
    // Line 91: a filter of -1 sets bits outside FILE_NOTIFY_ALL.
    let error =
        NotifyFilter::try_from(0xFFFF_FFFF_u32).expect_err("a filter of -1 must be rejected");
    assert_eq!(
        error,
        ChangeError::InvalidFilter(0xFFFF_FFFF),
        "a filter of -1 should be invalid"
    );
    assert_eq!(
        error.status(),
        STATUS_INVALID_PARAMETER,
        "a filter of -1 should return STATUS_INVALID_PARAMETER"
    );
}

#[test]
fn test_nt_change_ntncdf_filter_masks_are_valid() {
    // Lines 80-88: all eight flags together. Line 132: SIZE alone.
    let all_flags = FILE_NOTIFY_CHANGE_FILE_NAME
        | FILE_NOTIFY_CHANGE_DIR_NAME
        | FILE_NOTIFY_CHANGE_ATTRIBUTES
        | FILE_NOTIFY_CHANGE_SIZE
        | FILE_NOTIFY_CHANGE_LAST_WRITE
        | FILE_NOTIFY_CHANGE_LAST_ACCESS
        | FILE_NOTIFY_CHANGE_CREATION
        | FILE_NOTIFY_CHANGE_SECURITY;
    assert_eq!(
        all_flags, FILE_NOTIFY_ALL,
        "the eight flags should be FILE_NOTIFY_ALL"
    );
    let filter = NotifyFilter::try_from(all_flags).expect("all eight flags form a valid filter");
    assert_eq!(filter.bits(), all_flags, "the filter should keep its bits");
    NotifyFilter::try_from(FILE_NOTIFY_CHANGE_SIZE).expect("SIZE alone should be a valid filter");
}

#[test]
fn test_nt_change_ntncdf_added_record() {
    // Lines 117-124: one ADDED record for "hoo" is 0x12 bytes long, with
    // NextEntryOffset 0, action 1, FileNameLength 6 and the UTF-16 name.
    let notification = Notification::new(FileAction::Added, "hoo").expect("a short name is valid");
    let (written, bytes) = encode_into(&[notification], 0x1000);
    assert_eq!(written, 0x12, "one record for hoo should be 0x12 bytes");
    assert_eq!(
        read_u32(&bytes, 0),
        0,
        "the only record should have NextEntryOffset 0"
    );
    assert_eq!(
        read_u32(&bytes, 4),
        1,
        "the record should have FILE_ACTION_ADDED"
    );
    assert_eq!(read_u32(&bytes, 8), 6, "FileNameLength should be 6 bytes");
    assert_eq!(
        bytes.get(12..18),
        Some(&utf16le("hoo")[..]),
        "the name should be the UTF-16LE of hoo"
    );
}

#[test]
fn test_nt_change_ntncdf_no_buffer_reports_enum_dir() {
    // Lines 154-155 and 264-265: with no buffer, the change is reported as
    // STATUS_NOTIFY_ENUM_DIR with Information 0. The model writes nothing and
    // reports BufferTooSmall.
    let notification = Notification::new(FileAction::Added, "hoo").expect("a short name is valid");
    let error = encode_notifications(&[notification], &mut [])
        .expect_err("an empty buffer cannot hold the record");
    assert_eq!(
        error,
        ChangeError::BufferTooSmall {
            needed: 0x14,
            available: 0,
        },
        "an empty buffer should need the record plus one spare WCHAR"
    );
    assert_eq!(
        error.status(),
        STATUS_NOTIFY_ENUM_DIR,
        "a missing buffer should return STATUS_NOTIFY_ENUM_DIR"
    );
}

#[test]
fn test_nt_change_async_removed_record() {
    // Lines 246-249: a REMOVED record for "hoo" has action 2 and the same
    // layout as the ADDED record.
    let notification =
        Notification::new(FileAction::Removed, "hoo").expect("a short name is valid");
    let (written, bytes) = encode_into(&[notification], 0x1000);
    assert_eq!(written, 0x12, "one record for hoo should be 0x12 bytes");
    assert_eq!(
        read_u32(&bytes, 0),
        0,
        "the only record should have NextEntryOffset 0"
    );
    assert_eq!(
        read_u32(&bytes, 4),
        2,
        "the record should have FILE_ACTION_REMOVED"
    );
    assert_eq!(read_u32(&bytes, 8), 6, "FileNameLength should be 6 bytes");
    assert_eq!(
        bytes.get(12..18),
        Some(&utf16le("hoo")[..]),
        "the name should be the UTF-16LE of hoo"
    );
}

#[test]
fn ours_change_action_codes_match_winnt() {
    // include/winnt.h: FILE_ACTION_ADDED .. FILE_ACTION_RENAMED_NEW_NAME.
    assert_eq!(FileAction::Added.to_raw(), 1, "ADDED should be 1");
    assert_eq!(FileAction::Removed.to_raw(), 2, "REMOVED should be 2");
    assert_eq!(FileAction::Modified.to_raw(), 3, "MODIFIED should be 3");
    assert_eq!(
        FileAction::RenamedOldName.to_raw(),
        4,
        "RENAMED_OLD_NAME should be 4"
    );
    assert_eq!(
        FileAction::RenamedNewName.to_raw(),
        5,
        "RENAMED_NEW_NAME should be 5"
    );
}

#[test]
fn ours_change_filter_rejects_ea_and_stream_bits() {
    // file.c FILE_NOTIFY_ALL leaves out EA (0x80) and the stream flags
    // (0x200, 0x400, 0x800), so they are invalid even next to a valid bit.
    for bits in [
        0x80_u32,
        0x200,
        0x400,
        0x800,
        FILE_NOTIFY_CHANGE_SIZE | 0x80,
    ] {
        let error = NotifyFilter::try_from(bits)
            .expect_err("a filter with an EA or stream bit must be rejected");
        assert_eq!(
            error,
            ChangeError::InvalidFilter(bits),
            "filter {bits:#x} should be rejected"
        );
    }
}

#[test]
fn ours_change_name_limit_is_32767_units() {
    // The name length is a u16 in bytes, so 32767 units (65534 bytes) is the
    // longest name. 32768 units is rejected.
    let at_limit = "a".repeat(MAX_UNITS);
    let notification =
        Notification::new(FileAction::Added, &at_limit).expect("32767 units should be accepted");
    let (written, bytes) = encode_into(&[notification], 0x2_0000);
    assert_eq!(
        written,
        12 + 65_534,
        "a record for a 32767-unit name should be 65546 bytes"
    );
    assert_eq!(
        read_u32(&bytes, 8),
        65_534,
        "FileNameLength should be 65534 bytes"
    );

    let too_long = "a".repeat(MAX_UNITS + 1);
    let error = Notification::new(FileAction::Added, &too_long)
        .expect_err("32768 units should be rejected");
    assert_eq!(
        error,
        ChangeError::NameTooLong {
            units: MAX_UNITS + 1,
        },
        "a name of 32768 units should be too long"
    );
    assert_eq!(
        error.status(),
        STATUS_NAME_TOO_LONG,
        "a long name should return STATUS_NAME_TOO_LONG"
    );
}

#[test]
fn ours_change_rename_rejects_long_old_name() {
    // The first `?` of rename_pair.
    let too_long = "a".repeat(MAX_UNITS + 1);
    let error = Notification::rename_pair(&too_long, "new")
        .expect_err("a too-long old name must fail the rename");
    assert_eq!(
        error,
        ChangeError::NameTooLong {
            units: MAX_UNITS + 1,
        },
        "the old name should be checked first"
    );
}

#[test]
fn ours_change_rename_rejects_long_new_name() {
    // The second `?` of rename_pair.
    let too_long = "a".repeat(MAX_UNITS + 1);
    let error = Notification::rename_pair("old", &too_long)
        .expect_err("a too-long new name must fail the rename");
    assert_eq!(
        error,
        ChangeError::NameTooLong {
            units: MAX_UNITS + 1,
        },
        "the new name should be checked too"
    );
}

#[test]
fn ours_change_slash_becomes_backslash() {
    // read_changes_apc turns '/' into '\' before the name is copied.
    let notification =
        Notification::new(FileAction::Added, "dir/hoo").expect("a short name is valid");
    let (written, bytes) = encode_into(&[notification], 0x1000);
    assert_eq!(written, 12 + 14, "the name dir\\hoo is 7 units");
    assert_eq!(
        read_u32(&bytes, 8),
        14,
        "FileNameLength should cover 14 bytes"
    );
    assert_eq!(
        bytes.get(12..),
        Some(&utf16le("dir\\hoo")[..]),
        "the separator should be a backslash"
    );
}

#[test]
fn ours_change_records_are_padded_except_last() {
    // "a" is a 14-byte record, so it is padded to 16. "xy" is a 16-byte
    // record that needs no padding. "abc" is last, so it is 18 bytes with
    // NextEntryOffset 0.
    let records = [
        Notification::new(FileAction::Added, "a").expect("a short name is valid"),
        Notification::new(FileAction::Modified, "xy").expect("a short name is valid"),
        Notification::new(FileAction::Removed, "abc").expect("a short name is valid"),
    ];
    let (written, bytes) = encode_into(&records, 0x1000);
    assert_eq!(written, 16 + 16 + 18, "the records should take 50 bytes");

    assert_eq!(
        read_u32(&bytes, 0),
        16,
        "the first record should point past its padding"
    );
    assert_eq!(read_u32(&bytes, 4), 1, "the first record should be ADDED");
    assert_eq!(read_u32(&bytes, 8), 2, "the first name should be 2 bytes");
    assert_eq!(
        bytes.get(12..14),
        Some(&utf16le("a")[..]),
        "the first name should be a"
    );
    assert_eq!(
        bytes.get(14..16),
        Some(&[0_u8, 0][..]),
        "the padding after the first name should be zero"
    );

    assert_eq!(
        read_u32(&bytes, 16),
        16,
        "a record with no padding should still point 16 bytes on"
    );
    assert_eq!(
        read_u32(&bytes, 20),
        3,
        "the second record should be MODIFIED"
    );
    assert_eq!(read_u32(&bytes, 24), 4, "the second name should be 4 bytes");

    assert_eq!(
        read_u32(&bytes, 32),
        0,
        "the last record should have NextEntryOffset 0"
    );
    assert_eq!(read_u32(&bytes, 36), 2, "the last record should be REMOVED");
    assert_eq!(read_u32(&bytes, 40), 6, "the last name should be 6 bytes");
    assert_eq!(
        bytes.get(44..50),
        Some(&utf16le("abc")[..]),
        "the last name should be abc"
    );
}

#[test]
fn ours_change_buffer_too_small_writes_nothing() {
    // Two "hoo" records need 20 + 18 = 38 bytes. The first record would fit
    // in 37 bytes, but the buffer must stay untouched: the caller gets
    // BufferTooSmall, not a partial record.
    let records = [
        Notification::new(FileAction::Added, "hoo").expect("a short name is valid"),
        Notification::new(FileAction::Added, "hoo").expect("a short name is valid"),
    ];
    let mut buffer = [0xAA_u8; 37];
    let error = encode_notifications(&records, &mut buffer)
        .expect_err("37 bytes cannot hold 38 bytes of records");
    assert_eq!(
        error,
        ChangeError::BufferTooSmall {
            needed: 38,
            available: 37,
        },
        "the error should give the needed and available sizes"
    );
    assert!(
        buffer.iter().all(|byte| *byte == 0xAA),
        "a failed encode should leave the buffer untouched"
    );
}

#[test]
fn ours_change_requires_spare_wchar_for_name_conversion() {
    let records = [Notification::new(FileAction::Added, "hoo").expect("a short name is valid")];
    let mut exact_record = [0xAA_u8; 18];
    let error = encode_notifications(&records, &mut exact_record)
        .expect_err("Wine treats a conversion that fills the whole WCHAR capacity as truncated");
    assert_eq!(
        error,
        ChangeError::BufferTooSmall {
            needed: 20,
            available: 18,
        },
        "a three-unit name needs one spare WCHAR beyond its record"
    );
    assert_eq!(
        error.status(),
        STATUS_NOTIFY_ENUM_DIR,
        "an exact-size conversion buffer should request a directory rescan"
    );
    assert!(
        exact_record.iter().all(|byte| *byte == 0xAA),
        "failed encoding should leave the destination untouched"
    );

    let mut with_spare_wchar = [0_u8; 20];
    let written = encode_notifications(&records, &mut with_spare_wchar)
        .expect("one spare WCHAR should let Wine convert the name");
    assert_eq!(written, 18, "the spare WCHAR is not part of Information");
}

#[test]
fn ours_change_exact_fit_is_accepted() {
    // A buffer of exactly the needed size is enough.
    let records = [
        Notification::new(FileAction::Added, "hoo").expect("a short name is valid"),
        Notification::new(FileAction::Added, "hoo").expect("a short name is valid"),
    ];
    let mut buffer = [0_u8; 38];
    let written =
        encode_notifications(&records, &mut buffer).expect("38 bytes hold two hoo records exactly");
    assert_eq!(written, 38, "both records should be written");
    assert_eq!(
        read_u32(&buffer, 0),
        20,
        "the first record should point 20 bytes on"
    );
    assert_eq!(
        read_u32(&buffer, 20),
        0,
        "the last record should have NextEntryOffset 0"
    );
}

#[test]
fn ours_change_empty_list_writes_nothing() {
    // With no events, the call succeeds with Information 0 and changes no byte.
    let mut buffer = [0xAA_u8; 4];
    let written = encode_notifications(&[], &mut buffer).expect("an empty list always encodes");
    assert_eq!(written, 0, "an empty list should write zero bytes");
    assert!(
        buffer.iter().all(|byte| *byte == 0xAA),
        "an empty list should leave the buffer untouched"
    );
}

#[test]
fn ours_change_rename_pair_old_then_new() {
    // A rename is two records in order: RENAMED_OLD_NAME, then
    // RENAMED_NEW_NAME. "old" is 6 bytes, so its record is padded to 20.
    let pair = Notification::rename_pair("old", "new").expect("short names are valid");
    let (written, bytes) = encode_into(&pair, 0x100);
    assert_eq!(written, 20 + 18, "the rename should take 38 bytes");

    assert_eq!(
        read_u32(&bytes, 0),
        20,
        "the old-name record should point 20 bytes on"
    );
    assert_eq!(
        read_u32(&bytes, 4),
        4,
        "the first record should be RENAMED_OLD_NAME"
    );
    assert_eq!(
        bytes.get(12..18),
        Some(&utf16le("old")[..]),
        "the first record should carry the old name"
    );

    assert_eq!(
        read_u32(&bytes, 20),
        0,
        "the new-name record should be last"
    );
    assert_eq!(
        read_u32(&bytes, 24),
        5,
        "the second record should be RENAMED_NEW_NAME"
    );
    assert_eq!(
        bytes.get(32..38),
        Some(&utf16le("new")[..]),
        "the second record should carry the new name"
    );
}

#[test]
fn ours_change_status_codes() {
    assert_eq!(
        ChangeError::InvalidFilter(0).status(),
        STATUS_INVALID_PARAMETER,
        "an invalid filter should be STATUS_INVALID_PARAMETER"
    );
    assert_eq!(
        ChangeError::NameTooLong { units: 40_000 }.status(),
        STATUS_NAME_TOO_LONG,
        "a long name should be STATUS_NAME_TOO_LONG"
    );
    assert_eq!(
        ChangeError::BufferTooSmall {
            needed: 38,
            available: 37,
        }
        .status(),
        STATUS_NOTIFY_ENUM_DIR,
        "a small buffer should be STATUS_NOTIFY_ENUM_DIR"
    );
}

#[test]
fn ours_change_error_display() {
    assert_eq!(
        ChangeError::InvalidFilter(0x80).to_string(),
        "invalid notify filter 0x80",
        "the invalid filter message should show the bits"
    );
    assert_eq!(
        ChangeError::NameTooLong { units: 40_000 }.to_string(),
        "name of 40000 UTF-16 units is too long",
        "the long name message should show the length"
    );
    assert_eq!(
        ChangeError::BufferTooSmall {
            needed: 38,
            available: 37,
        }
        .to_string(),
        "buffer too small: 38 bytes needed, 37 available",
        "the buffer message should show both sizes"
    );
}
