//! Wine 11.22's Unix-path lookup retries the containing directory when the
//! complete path cannot be opened, then appends the unresolved final suffix.

use mpf_ntdll::path::{
    rtl_get_full_path_name_with_unix_path_mapper, CurrentDirectory, PathError, PathType,
};
use mpf_ntdll::unicode::WideString;

const OUTPUT_CAPACITY: usize = 128;

fn wide(input: &str) -> Vec<u16> {
    input.encode_utf16().collect()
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
fn missing_unix_leaf_uses_the_mapped_parent_and_reports_capacity_errors() {
    let input = wide("/tmp/missing/file.txt");
    let expected = wide("Z:\\resolved\\file.txt");
    let mut attempts = Vec::new();
    let full = rtl_get_full_path_name_with_unix_path_mapper(
        &input,
        expected.len() + 1,
        &current_directory(),
        |unix_path| {
            attempts.push(text(unix_path));
            match text(unix_path).as_str() {
                "/tmp/missing/file.txt" => None,
                "/tmp/missing" => Some(WideString::from_utf8("Z:\\resolved")),
                _ => None,
            }
        },
    )
    .expect("the mapped parent plus final component fits");

    assert_eq!(attempts, ["/tmp/missing/file.txt", "/tmp/missing"]);
    assert_eq!(full.path.as_slice(), expected);
    assert_eq!(full.path_type, PathType::Rooted);
    assert_eq!(full.file_part, Some(wide("Z:\\resolved\\").len()));

    let mut attempts = Vec::new();
    assert_eq!(
        rtl_get_full_path_name_with_unix_path_mapper(
            &input,
            expected.len(),
            &current_directory(),
            |unix_path| {
                attempts.push(text(unix_path));
                match text(unix_path).as_str() {
                    "/tmp/missing/file.txt" => None,
                    "/tmp/missing" => Some(WideString::from_utf8("Z:\\resolved")),
                    _ => None,
                }
            },
        ),
        Err(PathError::BufferTooSmall {
            required: expected.len() + 1,
        })
    );
    assert_eq!(attempts, ["/tmp/missing/file.txt", "/tmp/missing"]);
}

#[test]
fn failed_unix_parent_lookup_falls_back_to_dos_path_handling() {
    let mut attempts = Vec::new();
    let full = rtl_get_full_path_name_with_unix_path_mapper(
        &wide("/tmp/missing/file"),
        OUTPUT_CAPACITY,
        &current_directory(),
        |unix_path| {
            attempts.push(text(unix_path));
            None
        },
    )
    .expect("ordinary DOS fallback fits");

    assert_eq!(attempts, ["/tmp/missing/file", "/tmp/missing"]);
    assert_eq!(text(full.path.as_slice()), "C:\\tmp\\missing\\file");
    assert_eq!(full.path_type, PathType::Rooted);
}

#[test]
fn unix_parent_retry_does_not_open_a_parent_at_the_root_boundary() {
    let mut attempts = Vec::new();
    let full = rtl_get_full_path_name_with_unix_path_mapper(
        &wide("/a/file"),
        OUTPUT_CAPACITY,
        &current_directory(),
        |unix_path| {
            attempts.push(text(unix_path));
            None
        },
    )
    .expect("ordinary DOS fallback fits");

    assert_eq!(attempts, ["/a/file"]);
    assert_eq!(text(full.path.as_slice()), "C:\\a\\file");
}
