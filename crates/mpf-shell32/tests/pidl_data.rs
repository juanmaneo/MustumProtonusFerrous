use std::error::Error;
use std::io;

use mpf_shell32::{sh_get_data_from_id_list_a, PidlDataError};

fn item(kind: u8, names: &[u8], date: u16, time: u16) -> Vec<u8> {
    let mut bytes = vec![0, 0, kind, 0];
    bytes.extend_from_slice(&0x1234_5678_u32.to_le_bytes());
    bytes.extend_from_slice(&date.to_le_bytes());
    bytes.extend_from_slice(&time.to_le_bytes());
    bytes.extend_from_slice(&0x4321_u16.to_le_bytes());
    bytes.extend_from_slice(names);
    let size = u16::try_from(bytes.len()).expect("fixture should fit in a WORD");
    bytes[..2].copy_from_slice(&size.to_le_bytes());
    bytes.extend_from_slice(&[0, 0]);
    bytes
}

#[test]
fn file_fields_follow_wine_layout() {
    let data = sh_get_data_from_id_list_a(&item(0x32, b"long\0SHORT\0", 0x21, 0))
        .expect("valid file item should extract");
    assert_eq!(
        data.file_attributes, 0x4321,
        "attributes must use the cached WORD"
    );
    assert_eq!(
        data.file_size_low, 0x1234_5678,
        "file size must use the cached DWORD"
    );
    assert_eq!(
        data.last_write_time, 119_600_064_000_000_000,
        "1980-01-01 must convert to FILETIME"
    );
    assert_eq!(&data.file_name[..5], b"long\0", "long name must be copied");
    assert_eq!(
        &data.alternate_file_name[..6],
        b"SHORT\0",
        "short name must be copied"
    );
    assert_eq!(
        (
            data.creation_time,
            data.last_access_time,
            data.file_size_high,
            data.reserved
        ),
        (0, 0, 0, [0, 0]),
        "uncached fields must be zero"
    );
}

#[test]
fn supported_types_only_supply_their_wine_fields() {
    for kind in [0x30, 0x31, 0x61, 0xb1] {
        let data = sh_get_data_from_id_list_a(&item(kind, b"name\0alt\0", 0x21, 0))
            .expect("supported item should extract");
        assert_eq!(
            data.file_size_low, 0,
            "folders and legacy types must not supply size"
        );
        assert_eq!(
            data.file_attributes,
            if kind == 0x31 { 0x4321 } else { 0 },
            "only a normal folder supplies attributes"
        );
        assert_eq!(
            data.last_write_time,
            if kind == 0x31 {
                119_600_064_000_000_000
            } else {
                0
            },
            "only a normal folder supplies a timestamp"
        );
        assert_eq!(
            data.alternate_file_name[0],
            if kind == 0x30 { 0 } else { b'a' },
            "folder1 has no short-name pointer"
        );
    }
}

#[test]
fn names_are_bounded_and_preserve_ansi_bytes() {
    let mut names = vec![0xe9; 300];
    names.push(0);
    names.extend_from_slice(&[0xf1; 20]);
    names.push(0);
    let data = sh_get_data_from_id_list_a(&item(0x32, &names, 0x21, 0))
        .expect("long names should be truncated");
    assert_eq!(
        &data.file_name[..259],
        &[0xe9; 259],
        "long name must preserve raw bytes"
    );
    assert_eq!(data.file_name[259], 0, "long name must be terminated");
    assert_eq!(
        &data.alternate_file_name[..13],
        &[0xf1; 13],
        "short name must preserve raw bytes"
    );
    assert_eq!(
        data.alternate_file_name[13], 0,
        "short name must be terminated"
    );
}

#[test]
fn first_item_is_used_but_entire_list_is_validated() {
    let mut bytes = item(0x30, b"first\0", 0, 0);
    bytes.truncate(bytes.len() - 2);
    bytes.extend_from_slice(&item(0x30, b"second\0", 0, 0));
    bytes.extend_from_slice(&[1, 0]);
    let data = sh_get_data_from_id_list_a(&bytes).expect("valid list should extract first item");
    assert_eq!(
        &data.file_name[..6],
        b"first\0",
        "later items must not replace the first name"
    );
    bytes.truncate(bytes.len() - 4);
    assert_eq!(
        sh_get_data_from_id_list_a(&bytes),
        Err(PidlDataError::InvalidPidl),
        "a missing list terminator must fail"
    );
}

#[test]
fn malformed_items_report_specific_errors() {
    let cases: Vec<(Vec<u8>, PidlDataError)> = vec![
        (vec![], PidlDataError::InvalidPidl),
        (vec![1, 0, 0, 0], PidlDataError::InvalidPidl),
        (vec![0, 0], PidlDataError::DesktopPidl),
        (
            vec![2, 0, 0, 0],
            PidlDataError::TruncatedFileItem { size: 2 },
        ),
        (
            vec![3, 0, 0x34, 0, 0],
            PidlDataError::UnsupportedItemType { item_type: 0x34 },
        ),
        (
            vec![3, 0, 0x31, 0, 0],
            PidlDataError::TruncatedFileItem { size: 3 },
        ),
        (
            item(0x30, b"name", 0, 0),
            PidlDataError::UnterminatedFileName,
        ),
        (
            item(0x31, b"name\0alt", 0x21, 0),
            PidlDataError::UnterminatedAlternateFileName,
        ),
        (
            vec![4, 0, 0x41, 0, 0, 0],
            PidlDataError::TruncatedFileItem { size: 4 },
        ),
        (
            network_item(0x42, b"\\\\host"),
            PidlDataError::UnterminatedFileName,
        ),
        (
            network_item(0x41, b"group\0provider"),
            PidlDataError::UnterminatedAlternateFileName,
        ),
    ];
    for (bytes, expected) in cases {
        assert_eq!(
            sh_get_data_from_id_list_a(&bytes),
            Err(expected),
            "invalid input must retain its precise error"
        );
    }
}

#[test]
fn invalid_date_and_time_components_leave_zero_timestamp() {
    for (date, time) in [
        (0x20, 0),
        (0x1a1, 0),
        (0x9f, 0),
        (0x21, 24 << 11),
        (0x21, 60 << 5),
        (0x21, 30),
    ] {
        let data = sh_get_data_from_id_list_a(&item(0x31, b"n\0\0", date, time))
            .expect("Wine ignores DOS conversion failure");
        assert_eq!(data.last_write_time, 0, "invalid DOS fields keep zero time");
        assert_eq!(data.file_attributes, 0x4321);
    }
}

fn network_item(kind: u8, names: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0, 0, kind, 0, 0];
    bytes.extend_from_slice(names);
    let size = u16::try_from(bytes.len()).expect("fixture should fit in a WORD");
    bytes[..2].copy_from_slice(&size.to_le_bytes());
    bytes.extend_from_slice(&[0, 0]);
    bytes
}

#[test]
fn supported_network_types_supply_cached_names() {
    for kind in [0x42, 0x46, 0x47, 0xc3] {
        let data =
            sh_get_data_from_id_list_a(&network_item(kind, b"\\\\server\\share\0provider\0"))
                .expect("Wine network types expose cached names");
        assert_eq!(&data.file_name[..15], b"\\\\server\\share\0");
        assert_eq!(
            data.alternate_file_name[0], 0,
            "only workgroups expose short names"
        );
        assert_eq!(data.file_attributes, 0);
        assert_eq!(data.last_write_time, 0);
        assert_eq!(data.file_size_low, 0);
    }

    let workgroup = sh_get_data_from_id_list_a(&network_item(0x41, b"group\0provider\0"))
        .expect("workgroup should extract");
    assert_eq!(&workgroup.file_name[..6], b"group\0");
    assert_eq!(&workgroup.alternate_file_name[..9], b"provider\0");
}

#[test]
fn drives_and_special_folders_are_rejected() {
    for kind in [0x1f, 0x23, 0x25, 0x29, 0x2e, 0x2f, 0x70] {
        assert_eq!(
            sh_get_data_from_id_list_a(&item(kind, b"n\0a\0", 0x21, 0)),
            Err(PidlDataError::UnsupportedItemType { item_type: kind }),
            "Wine returns E_INVALIDARG for drive and special-folder items"
        );
    }
}

#[test]
fn wine_accepts_non_leap_february_29() {
    let february = sh_get_data_from_id_list_a(&item(0x31, b"n\0\0", (1 << 9) | (2 << 5) | 29, 0))
        .expect("Wine accepts February 29 in 1981");
    let march = sh_get_data_from_id_list_a(&item(0x31, b"n\0\0", (1 << 9) | (3 << 5) | 1, 0))
        .expect("March 1 is valid");
    assert_eq!(
        february.last_write_time, march.last_write_time,
        "Wine normalizes non-leap February 29 to March 1"
    );
}

#[test]
fn errors_expose_kind_and_diagnostics() {
    for (error, kind) in [
        (PidlDataError::DesktopPidl, io::ErrorKind::InvalidInput),
        (
            PidlDataError::UnsupportedItemType { item_type: 0x34 },
            io::ErrorKind::Unsupported,
        ),
        (
            PidlDataError::UnterminatedFileName,
            io::ErrorKind::InvalidData,
        ),
    ] {
        assert_eq!(error.kind(), kind, "error kind must classify failure");
        assert_eq!(error.raw_os_error(), None, "parser errors have no OS code");
        assert!(
            error.source().is_none(),
            "parser errors have no underlying cause"
        );
        assert!(
            !error.to_string().is_empty(),
            "errors must describe the failure"
        );
    }
}
