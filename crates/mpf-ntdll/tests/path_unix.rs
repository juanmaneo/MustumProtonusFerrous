//! Public integration tests for Wine's Unix-path branch in `RtlGetFullPathName_U`.
//!
//! Wine 11.22 resolves these names through `NtOpenFile` and `NtQueryObject`.
//! This model accepts that environment-dependent resolution through its public
//! mapper API; `None` models Wine's ordinary-path fallback when lookup fails.
//! All test inputs and mapped outputs are shorter than `MAX_TEST_UNITS`, and
//! output capacities are explicit UTF-16-unit counts including the NUL.

use mpf_ntdll::path::{
    rtl_get_full_path_name_with_unix_path_mapper, CurrentDirectory, PathError, PathType,
};
use mpf_ntdll::unicode::WideString;

const MAX_TEST_UNITS: usize = 64;
const OUTPUT_CAPACITY: usize = MAX_TEST_UNITS;

fn wide(input: &str) -> Vec<u16> {
    let units: Vec<u16> = input.encode_utf16().collect();
    assert!(
        units.len() <= MAX_TEST_UNITS,
        "test input exceeds its bound"
    );
    units
}

fn text(units: &[u16]) -> String {
    String::from_utf16(units).expect("test path is valid UTF-16")
}

fn current_directory() -> CurrentDirectory {
    CurrentDirectory {
        dos_path: WideString::from_utf8("C:\\windows\\"),
        ..Default::default()
    }
}

#[test]
fn slash_rooted_path_uses_the_unix_mapper() {
    let input = wide("/tmp/../resolved/file.txt");
    let full = rtl_get_full_path_name_with_unix_path_mapper(
        &input,
        OUTPUT_CAPACITY,
        &current_directory(),
        |unix_path| {
            assert!(unix_path.len() <= MAX_TEST_UNITS);
            assert_eq!(text(unix_path), "/tmp/../resolved/file.txt");
            Some(WideString::from_utf8("Z:\\resolved\\file.txt"))
        },
    )
    .expect("mapped Unix path fits the explicit output bound");

    assert_eq!(text(full.path.as_slice()), "Z:\\resolved\\file.txt");
    assert_eq!(full.path_type, PathType::Rooted);
    assert_eq!(
        full.file_part
            .map(|index| text(&full.path.as_slice()[index..])),
        Some("file.txt".to_owned())
    );
}

#[test]
fn unix_device_prefix_passes_its_rooted_suffix_to_the_mapper() {
    let input = wide("\\\\.\\unix\\var\\log\\wine.log");
    let full = rtl_get_full_path_name_with_unix_path_mapper(
        &input,
        OUTPUT_CAPACITY,
        &current_directory(),
        |unix_path| {
            assert!(unix_path.len() <= MAX_TEST_UNITS);
            assert_eq!(text(unix_path), "\\var\\log\\wine.log");
            Some(WideString::from_utf8("Z:\\var\\log\\wine.log"))
        },
    )
    .expect("mapped Unix-device path fits the explicit output bound");

    assert_eq!(text(full.path.as_slice()), "Z:\\var\\log\\wine.log");
    assert_eq!(full.path_type, PathType::LocalDevice);
    assert_eq!(
        full.file_part
            .map(|index| text(&full.path.as_slice()[index..])),
        Some("wine.log".to_owned())
    );
}

#[test]
fn unix_device_prefix_accepts_forward_slash_as_its_separator() {
    let input = wide("\\\\.\\unix/var/log/wine.log");
    let full = rtl_get_full_path_name_with_unix_path_mapper(
        &input,
        OUTPUT_CAPACITY,
        &current_directory(),
        |unix_path| {
            assert_eq!(text(unix_path), "/var/log/wine.log");
            Some(WideString::from_utf8("Z:\\var\\log\\wine.log"))
        },
    )
    .expect("mapped Unix-device path fits the explicit output bound");

    assert_eq!(text(full.path.as_slice()), "Z:\\var\\log\\wine.log");
}

#[test]
fn missing_unix_mappings_fall_back_to_ordinary_path_handling() {
    let cd = current_directory();
    let rooted = rtl_get_full_path_name_with_unix_path_mapper(
        &wide("/tmp/missing"),
        OUTPUT_CAPACITY,
        &cd,
        |_| None,
    )
    .expect("ordinary rooted fallback fits the explicit output bound");
    assert_eq!(text(rooted.path.as_slice()), "C:\\tmp\\missing");

    let local_device = rtl_get_full_path_name_with_unix_path_mapper(
        &wide("\\\\.\\unix\\missing"),
        OUTPUT_CAPACITY,
        &cd,
        |_| None,
    )
    .expect("ordinary local-device fallback fits the explicit output bound");
    assert_eq!(text(local_device.path.as_slice()), "\\\\.\\unix\\missing");
}

#[test]
fn only_exact_unix_device_prefix_and_forward_slash_rooted_names_are_mapped() {
    let cd = current_directory();
    let mut mapper_called = false;
    let upper_case = rtl_get_full_path_name_with_unix_path_mapper(
        &wide("\\\\.\\UNIX\\var"),
        OUTPUT_CAPACITY,
        &cd,
        |_| {
            mapper_called = true;
            None
        },
    )
    .expect("non-Unix local-device path fits the explicit output bound");
    assert_eq!(text(upper_case.path.as_slice()), "\\\\.\\UNIX\\var");
    assert!(
        !mapper_called,
        "Wine's Unix-prefix comparison is case-sensitive"
    );

    let backslash_rooted =
        rtl_get_full_path_name_with_unix_path_mapper(&wide("\\var"), OUTPUT_CAPACITY, &cd, |_| {
            mapper_called = true;
            None
        })
        .expect("ordinary backslash-rooted path fits the explicit output bound");
    assert_eq!(text(backslash_rooted.path.as_slice()), "C:\\var");
    assert!(
        !mapper_called,
        "only forward-slash roots enter Wine's Unix branch"
    );
}

#[test]
fn mapped_path_capacity_includes_the_terminating_nul() {
    let input = wide("/file");
    let mapped = WideString::from_utf8("Z:\\mapped\\file");
    let mapped_len = mapped.len();
    assert!(mapped_len < MAX_TEST_UNITS);

    let too_small = rtl_get_full_path_name_with_unix_path_mapper(
        &input,
        mapped_len,
        &current_directory(),
        |_| Some(mapped.clone()),
    );
    assert_eq!(
        too_small,
        Err(PathError::BufferTooSmall {
            required: mapped_len + 1
        })
    );

    let full = rtl_get_full_path_name_with_unix_path_mapper(
        &input,
        mapped_len + 1,
        &current_directory(),
        |_| Some(mapped.clone()),
    )
    .expect("capacity for the mapped path and NUL is sufficient");
    assert_eq!(text(full.path.as_slice()), "Z:\\mapped\\file");
}
