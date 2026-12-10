//! Integration tests for `mpf_ntdll::path`.
//!
//! The table tests are ported from Wine's `dlls/ntdll/tests/path.c`. Each Wine
//! test function maps to one test here, and the extra tests cover rules that
//! the Wine table does not reach. Wine's `alt_rname`, `alt_nt`, and `alt_rfile`
//! columns are Windows-version variants, so only the primary value is asserted.
//! Rows that Wine marks as `fails` are asserted with the strict value.
//! Search-path cases are derived from `RtlDosSearchPath_U` in Wine 11.22
//! `dlls/ntdll/path.c`; that version's `tests/path.c` has no search-path table.
//!
//! Skipped Wine cases:
//! - `test_nt_names` and `test_RtlSetCurrentDirectory_U` need the real file system.
//! - NULL inputs: Rust slices cannot be NULL.
//! - The `C:\nonexistent\nul` error and conversion rows need the directory check
//!   that `RtlDosPathNameToNtPathName_U` performs for device names.
//! - The OEM output of `RtlIsNameLegalDOS8Dot3` is not modeled.
//! - The `deadbeef` buffer-untouched checks: the API takes no caller buffer.

use mpf_ntdll::ntstatus::{STATUS_BUFFER_TOO_SMALL, STATUS_OBJECT_NAME_INVALID};
use mpf_ntdll::path::{
    rtl_determine_dos_path_name_type, rtl_dos_path_name_to_nt_path_name, rtl_dos_search_path,
    rtl_get_current_directory, rtl_get_full_path_name, rtl_get_longest_nt_path_length,
    rtl_is_dos_device_name, rtl_is_name_legal_dos_8_dot_3, CurrentDirectory, DosDeviceName,
    DosSearchError, FullPath, NtPath, PathError, PathType,
};
use mpf_ntdll::unicode::WideString;
use std::convert::Infallible;

/// `MAX_PATH`, the buffer size that Wine's GetFullPathName tests pass.
const MAX_PATH: usize = 260;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn text(units: &[u16]) -> String {
    String::from_utf16(units).expect("path output is valid UTF-16")
}

/// The current directory that Wine's tests set with `SetCurrentDirectoryA`.
fn cwd() -> CurrentDirectory {
    cwd_in("C:\\windows\\")
}

fn cwd_in(dir: &str) -> CurrentDirectory {
    CurrentDirectory {
        dos_path: WideString::from_utf8(dir),
        ..Default::default()
    }
}

fn full_path(path: &str, cd: &CurrentDirectory) -> FullPath {
    rtl_get_full_path_name(&wide(path), MAX_PATH, cd)
        .map_err(|err| format!("{path:?}: {err}"))
        .expect("GetFullPathName succeeds")
}

fn nt_path(dos: &str, cd: &CurrentDirectory) -> NtPath {
    rtl_dos_path_name_to_nt_path_name(&wide(dos), cd)
        .map_err(|err| format!("{dos:?}: {err}"))
        .expect("DOS to NT conversion succeeds")
}

fn assert_search_candidates(paths: &str, search: &str, extension: Option<&str>, expected: &[&str]) {
    let extension_units = extension.map(wide);
    let mut seen = Vec::new();
    let result = rtl_dos_search_path(
        &wide(paths),
        &wide(search),
        extension_units.as_deref(),
        0,
        &cwd(),
        |candidate| {
            seen.push(text(candidate));
            Ok::<bool, Infallible>(false)
        },
    );
    assert_eq!(
        result,
        Ok(None),
        "missing candidates should not require an output buffer for {paths:?}, {search:?}"
    );
    assert_eq!(
        seen.as_slice(),
        expected,
        "DOS candidates should retain Wine's order and spelling for {paths:?}, {search:?}"
    );
}

fn file_part_text(full: &FullPath) -> Option<String> {
    full.file_part
        .and_then(|index| full.path.as_slice().get(index..))
        .map(text)
}

#[test]
fn rtl_determine_dos_path_name_type_u() {
    let cases: &[(&str, PathType)] = &[
        ("\\\\foo", PathType::UncAbsolute),
        ("//foo", PathType::UncAbsolute),
        ("\\/foo", PathType::UncAbsolute),
        ("/\\foo", PathType::UncAbsolute),
        ("\\\\", PathType::UncAbsolute),
        ("//", PathType::UncAbsolute),
        ("c:\\foo", PathType::DriveAbsolute),
        ("c:/foo", PathType::DriveAbsolute),
        ("c://foo", PathType::DriveAbsolute),
        ("c:\\", PathType::DriveAbsolute),
        ("c:/", PathType::DriveAbsolute),
        ("c:foo", PathType::DriveRelative),
        ("c:f\\oo", PathType::DriveRelative),
        ("c:foo/bar", PathType::DriveRelative),
        ("\\foo", PathType::Rooted),
        ("/foo", PathType::Rooted),
        ("\\", PathType::Rooted),
        ("/", PathType::Rooted),
        ("foo", PathType::Relative),
        ("", PathType::Relative),
        ("\0:foo", PathType::Relative),
        ("\\\\.\\foo", PathType::LocalDevice),
        ("//./foo", PathType::LocalDevice),
        ("/\\./foo", PathType::LocalDevice),
        ("\\\\.foo", PathType::UncAbsolute),
        ("//.foo", PathType::UncAbsolute),
        ("\\\\.", PathType::RootLocalDevice),
        ("//.", PathType::RootLocalDevice),
        ("\\\\?\\foo", PathType::LocalDevice),
        ("//?/foo", PathType::LocalDevice),
        ("/\\?/foo", PathType::LocalDevice),
        ("\\\\?foo", PathType::UncAbsolute),
        ("//?foo", PathType::UncAbsolute),
        ("\\\\?", PathType::RootLocalDevice),
        ("//?", PathType::RootLocalDevice),
        ("CONIN$", PathType::Relative),
        ("CONOUT$", PathType::Relative),
        ("CONERR$", PathType::Relative),
        ("\\\\.\\CONIN$", PathType::LocalDevice),
        ("\\\\.\\CONOUT$", PathType::LocalDevice),
    ];
    for &(path, expected) in cases {
        assert_eq!(
            rtl_determine_dos_path_name_type(&wide(path)),
            expected,
            "path type of {path:?}"
        );
    }
}

#[test]
fn rtl_is_dos_device_name_u() {
    // (path, pos, len) in bytes, as Wine's table gives them. (0, 0) means no device name.
    let cases: &[(&str, usize, usize)] = &[
        ("\\\\.\\CON", 8, 6),
        ("\\\\.\\con", 8, 6),
        ("\\\\.\\CON2", 0, 0),
        ("\\\\.\\CONIN$", 0, 0),
        ("\\\\.\\CONOUT$", 0, 0),
        ("", 0, 0),
        ("\\\\foo\\nul", 0, 0),
        ("c:\\nul:", 6, 6),
        ("c:\\nul\\", 0, 0),
        ("c:\\nul\\foo", 0, 0),
        ("c:\\nul::", 6, 6),
        ("c:\\nul::::::", 6, 6),
        ("c:prn     ", 4, 6),
        ("c:prn.......", 4, 6),
        ("c:prn... ...", 4, 6),
        ("c:NUL  ....  ", 4, 6),
        ("c: . . .", 0, 0),
        ("c:", 0, 0),
        (" . . . :", 0, 0),
        (":", 0, 0),
        ("c:nul. . . :", 4, 6),
        ("c:nul . . :", 4, 6),
        ("c:nul0", 0, 0),
        ("c:prn:aaa", 4, 6),
        ("c:PRN:.txt", 4, 6),
        ("c:aux:.txt...", 4, 6),
        ("c:prn:.txt:", 4, 6),
        ("c:nul:aaa", 4, 6),
        ("con:", 0, 6),
        ("lpt1:", 0, 8),
        ("c:com5:", 4, 8),
        ("CoM4:", 0, 8),
        ("lpt9:", 0, 8),
        ("c:\\lpt0.txt", 0, 0),
        ("CONIN$", 0, 12),
        ("CONOUT$", 0, 14),
        ("CONERR$", 0, 0),
        ("CON", 0, 6),
        ("PIPE", 0, 0),
        ("\\??\\CONIN$", 8, 12),
        ("\\??\\CONOUT$", 8, 14),
        ("\\??\\CONERR$", 0, 0),
        ("\\??\\CON", 8, 6),
    ];
    for &(path, pos, len) in cases {
        let expected = (len != 0).then_some(DosDeviceName {
            offset: pos / 2,
            len: len / 2,
        });
        assert_eq!(rtl_is_dos_device_name(&wide(path)), expected, "{path:?}");
    }
}

#[test]
fn rtl_is_dos_device_name_u_long_path() {
    // Wine's 1000-byte offset row: 497 `a`s put `nul` at unit 500.
    let path = format!("c:{}\\nul.txt", "a".repeat(497));
    assert_eq!(
        rtl_is_dos_device_name(&wide(&path)),
        Some(DosDeviceName {
            offset: 500,
            len: 3,
        })
    );
}

#[test]
fn rtl_is_name_legal_dos_8_dot_3_table() {
    // (name, legal, spaces). `spaces` is None where Wine leaves the output unset.
    let cases: &[(&str, bool, Option<bool>)] = &[
        ("12345678", true, Some(false)),
        ("123 5678", true, Some(true)),
        ("12345678.", false, None),
        ("1234 678.", false, None),
        ("12345678.a", true, Some(false)),
        ("12345678.a ", false, None),
        ("12345678.a c", true, Some(true)),
        (" 2345678.a ", false, None),
        ("1 345678.abc", true, Some(true)),
        ("1      8.a c", true, Some(true)),
        ("1 3 5 7 .abc", false, None),
        ("12345678.  c", true, Some(true)),
        ("123456789.a", false, None),
        ("12345.abcd", false, None),
        ("12345.ab d", false, None),
        (".abc", false, None),
        ("12.abc.d", false, None),
        (".", true, Some(false)),
        ("..", true, Some(false)),
        ("...", false, None),
        (
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            false,
            None,
        ),
    ];
    for &(name, legal, spaces) in cases {
        let got = rtl_is_name_legal_dos_8_dot_3(&wide(name));
        assert_eq!(got.is_some(), legal, "legality of {name:?}");
        if let (Some(dos83), Some(expected_spaces)) = (got, spaces) {
            assert_eq!(dos83.has_spaces, expected_spaces, "spaces of {name:?}");
        }
    }
}

#[test]
fn rtl_get_full_path_name_u() {
    // (name, rname, rfile). `rfile` is None where Wine expects no file part.
    let cases: &[(&str, &str, Option<&str>)] = &[
        ("c:/test", "c:\\test", Some("test")),
        ("c:/test/", "c:\\test\\", None),
        ("c:/test     ", "c:\\test", Some("test")),
        ("c:/test.", "c:\\test", Some("test")),
        ("c:/test  ....   ..   ", "c:\\test", Some("test")),
        ("c:/test/  ....   ..   ", "c:\\test\\", None),
        ("c:/test/..", "c:\\", None),
        ("c:/test/.. ", "c:\\test\\", None),
        ("c:/TEST", "c:\\TEST", Some("TEST")),
        ("c:/test/file", "c:\\test\\file", Some("file")),
        ("c:/test./file", "c:\\test\\file", Some("file")),
        ("c:/test.. /file", "c:\\test.. \\file", Some("file")),
        ("c:/test/././file", "c:\\test\\file", Some("file")),
        ("c:/test\\.\\.\\file", "c:\\test\\file", Some("file")),
        ("c:/test/\\.\\.\\file", "c:\\test\\file", Some("file")),
        ("c:/test\\\\.\\.\\file", "c:\\test\\file", Some("file")),
        (
            "c:/test\\test1\\..\\.\\file",
            "c:\\test\\file",
            Some("file"),
        ),
        ("c:///test\\.\\.\\file//", "c:\\test\\file\\", None),
        ("c:///test\\..\\file\\..\\//", "c:\\", None),
        ("c:/test../file", "c:\\test.\\file", Some("file")),
        ("c:\\test", "c:\\test", Some("test")),
        ("c:\\test\\*.", "c:\\test\\*", Some("*")),
        ("c:\\test\\a*b.*", "c:\\test\\a*b.*", Some("a*b.*")),
        ("c:\\test\\a*b*.", "c:\\test\\a*b*", Some("a*b*")),
        ("C:\\test", "C:\\test", Some("test")),
        ("c:/", "c:\\", None),
        ("c:.", "C:\\windows", Some("windows")),
        ("c:foo", "C:\\windows\\foo", Some("foo")),
        ("c:foo/bar", "C:\\windows\\foo\\bar", Some("bar")),
        ("c:./foo", "C:\\windows\\foo", Some("foo")),
        ("\\foo", "C:\\foo", Some("foo")),
        ("foo", "C:\\windows\\foo", Some("foo")),
        (".", "C:\\windows", Some("windows")),
        ("..", "C:\\", None),
        ("...", "C:\\windows\\", None),
        ("./foo", "C:\\windows\\foo", Some("foo")),
        ("foo/..", "C:\\windows", Some("windows")),
        ("\\windows\\nul", "\\\\.\\nul", None),
        ("C:\\nonexistent\\nul", "\\\\.\\nul", None),
        ("C:\\con\\con", "\\\\.\\con", None),
        ("C:NUL.", "\\\\.\\NUL", None),
        ("C:NUL", "\\\\.\\NUL", None),
        ("AUX", "\\\\.\\AUX", None),
        ("COM1", "\\\\.\\COM1", None),
        ("?<>*\"|:", "C:\\windows\\?<>*\"|:", Some("?<>*\"|:")),
        ("\\\\foo", "\\\\foo", None),
        ("//foo", "\\\\foo", None),
        ("\\/foo", "\\\\foo", None),
        ("//", "\\\\", None),
        ("//foo/", "\\\\foo\\", None),
        ("//.", "\\\\.\\", None),
        ("//./", "\\\\.\\", None),
        ("//.//", "\\\\.\\", None),
        ("//./foo", "\\\\.\\foo", Some("foo")),
        ("//./foo/", "\\\\.\\foo\\", None),
        ("//./foo/bar", "\\\\.\\foo\\bar", Some("bar")),
        ("//./foo/.", "\\\\.\\foo", Some("foo")),
        ("//./foo/..", "\\\\.\\", None),
        ("//?/", "\\\\?\\", None),
        ("//?//", "\\\\?\\", None),
        ("//?/foo", "\\\\?\\foo", Some("foo")),
        ("//?/foo/", "\\\\?\\foo\\", None),
        ("//?/foo/bar", "\\\\?\\foo\\bar", Some("bar")),
        ("//?/foo/.", "\\\\?\\foo", Some("foo")),
        ("//?/foo/..", "\\\\?\\", None),
        ("CONIN$", "\\\\.\\CONIN$", None),
        ("CONOUT$", "\\\\.\\CONOUT$", None),
        ("\\??\\foo", "C:\\??\\foo", Some("foo")),
    ];
    let cd = cwd();
    for &(name, rname, rfile) in cases {
        let full = full_path(name, &cd);
        assert_eq!(text(full.path.as_slice()), rname, "rname of {name:?}");
        assert_eq!(
            file_part_text(&full),
            rfile.map(str::to_owned),
            "file part of {name:?}"
        );
    }
}

#[test]
fn rtl_get_full_path_name_u_empty_name() {
    let cd = cwd();
    for name in ["", "   "] {
        let result = rtl_get_full_path_name(&wide(name), MAX_PATH, &cd);
        assert_eq!(result, Err(PathError::EmptyName), "{name:?}");
        assert_eq!(
            PathError::EmptyName.status(),
            STATUS_OBJECT_NAME_INVALID,
            "status of {name:?}"
        );
    }
}

#[test]
fn rtl_get_full_path_name_u_buffer_too_small() {
    let cd = cwd();
    let name = wide("C:\\windows\\foo");
    assert_eq!(
        rtl_get_full_path_name(&name, 14, &cd),
        Err(PathError::BufferTooSmall { required: 15 })
    );
    assert_eq!(
        PathError::BufferTooSmall { required: 15 }.status(),
        STATUS_BUFFER_TOO_SMALL
    );
    assert!(rtl_get_full_path_name(&name, 15, &cd).is_ok());
}

#[test]
fn rtl_get_full_path_name_u_collapsed_length_fits() {
    // The size check runs on the collapsed path, so `c:\a` fits in 5 units.
    let full = rtl_get_full_path_name(&wide("c:/test/../a"), 5, &cwd())
        .expect("collapsed path fits in the buffer");
    assert_eq!(text(full.path.as_slice()), "c:\\a");
}

#[test]
fn rtl_get_full_path_name_u_drive_relative_env() {
    let cd = CurrentDirectory {
        dos_path: WideString::from_utf8("C:\\windows\\"),
        drive_dirs: vec![(u16::from(b'D'), WideString::from_utf8("D:\\games"))],
    };
    assert_eq!(
        text(full_path("d:foo", &cd).path.as_slice()),
        "D:\\games\\foo"
    );
    assert_eq!(text(full_path("e:foo", &cd).path.as_slice()), "e:\\foo");
    assert_eq!(nt_path("d:foo", &cd).file_part, Some(13));
}

#[test]
fn rtl_get_full_path_name_u_unc_current_directory() {
    let cd = cwd_in("\\\\server\\share\\dir\\");
    assert_eq!(
        text(full_path("\\foo", &cd).path.as_slice()),
        "\\\\server\\share\\foo"
    );
    assert_eq!(
        text(full_path("foo", &cd).path.as_slice()),
        "\\\\server\\share\\dir\\foo"
    );
}

#[test]
fn rtl_get_full_path_name_u_parent_at_root() {
    assert_eq!(
        text(full_path("c:\\..\\..", &cwd()).path.as_slice()),
        "c:\\"
    );
}

#[test]
fn rtl_get_full_path_name_u_parent_after_component() {
    // A final `..` that removes a component must end the collapsed path there.
    assert_eq!(
        text(full_path("c:\\windows\\..", &cwd()).path.as_slice()),
        "c:\\"
    );
    assert_eq!(
        text(full_path("c:\\test\\a\\..", &cwd()).path.as_slice()),
        "c:\\test"
    );
}

#[test]
fn rtl_get_full_path_name_u_short_inputs_do_not_panic() {
    // Every string of up to five units over the characters that drive the
    // collapse rules, behind prefixes that set different marks.
    let alphabet = wide("c:\\/. a");
    let blank = wide(" ");
    let cd = cwd();
    for text_prefix in ["", "c:\\", "\\\\s\\d\\"] {
        let prefix = wide(text_prefix);
        for len in 0..=5u32 {
            for code in 0..alphabet.len().pow(len) {
                let mut rest = code;
                let mut input = prefix.clone();
                for _ in 0..len {
                    input.push(alphabet[rest % alphabet.len()]);
                    rest /= alphabet.len();
                }
                match rtl_get_full_path_name(&input, MAX_PATH, &cd) {
                    Ok(full) => assert!(
                        full.file_part.is_none_or(|index| index <= full.path.len()),
                        "file part out of range for {input:?}"
                    ),
                    Err(err) => {
                        assert!(
                            input.iter().all(|c| blank.contains(c)),
                            "unexpected {err} for {input:?}"
                        );
                        assert_eq!(err, PathError::EmptyName, "for {input:?}");
                    }
                }
                match rtl_dos_path_name_to_nt_path_name(&input, &cd) {
                    Ok(nt) => assert!(
                        nt.file_part.is_none_or(|index| index <= nt.path.len()),
                        "file part out of range for {input:?}"
                    ),
                    Err(err) => {
                        assert!(
                            input.iter().all(|c| blank.contains(c)),
                            "unexpected {err} for {input:?}"
                        );
                        assert_eq!(err, PathError::EmptyName, "for {input:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn rtl_dos_path_name_to_nt_path_name_u() {
    // (dos, nt, file_offset). `file_offset` is None where Wine expects no file part.
    let cases: &[(&str, &str, Option<usize>)] = &[
        ("c:\\", "\\??\\c:\\", None),
        ("c:\\test\\*.", "\\??\\c:\\test\\*", Some(12)),
        ("c:/", "\\??\\c:\\", None),
        ("c:/foo", "\\??\\c:\\foo", Some(7)),
        ("c:/foo.", "\\??\\c:\\foo", Some(7)),
        ("c:/foo ", "\\??\\c:\\foo", Some(7)),
        ("c:/foo . .", "\\??\\c:\\foo", Some(7)),
        ("c:/foo.a", "\\??\\c:\\foo.a", Some(7)),
        ("c:/foo a", "\\??\\c:\\foo a", Some(7)),
        ("c:/foo*", "\\??\\c:\\foo*", Some(7)),
        ("c:/foo*a", "\\??\\c:\\foo*a", Some(7)),
        ("c:/foo?", "\\??\\c:\\foo?", Some(7)),
        ("c:/foo?a", "\\??\\c:\\foo?a", Some(7)),
        ("c:/foo<", "\\??\\c:\\foo<", Some(7)),
        ("c:/foo<a", "\\??\\c:\\foo<a", Some(7)),
        ("c:/foo>", "\\??\\c:\\foo>", Some(7)),
        ("c:/foo>a", "\\??\\c:\\foo>a", Some(7)),
        ("c:/foo/", "\\??\\c:\\foo\\", None),
        ("c:/foo//", "\\??\\c:\\foo\\", None),
        ("C:/foo", "\\??\\C:\\foo", Some(7)),
        ("C:/foo/bar", "\\??\\C:\\foo\\bar", Some(11)),
        ("c:.", "\\??\\C:\\windows", Some(7)),
        ("c:foo", "\\??\\C:\\windows\\foo", Some(15)),
        ("c:foo/bar", "\\??\\C:\\windows\\foo\\bar", Some(19)),
        ("c:./foo", "\\??\\C:\\windows\\foo", Some(15)),
        ("c:/./foo", "\\??\\c:\\foo", Some(7)),
        ("c:/..", "\\??\\c:\\", None),
        ("c:/foo/.", "\\??\\c:\\foo", Some(7)),
        ("c:/foo/./bar", "\\??\\c:\\foo\\bar", Some(11)),
        ("c:/foo/../bar", "\\??\\c:\\bar", Some(7)),
        ("\\foo", "\\??\\C:\\foo", Some(7)),
        ("foo", "\\??\\C:\\windows\\foo", Some(15)),
        (".", "\\??\\C:\\windows", Some(7)),
        ("./", "\\??\\C:\\windows\\", None),
        ("..", "\\??\\C:\\", None),
        ("...", "\\??\\C:\\windows\\", None),
        ("./foo", "\\??\\C:\\windows\\foo", Some(15)),
        ("foo/..", "\\??\\C:\\windows", Some(7)),
        ("\\windows\\nul", "\\??\\nul", None),
        ("C:NUL.", "\\??\\NUL", None),
        ("C:NUL", "\\??\\NUL", None),
        ("AUX", "\\??\\AUX", None),
        ("COM1", "\\??\\COM1", None),
        ("?<>*\"|:", "\\??\\C:\\windows\\?<>*\"|:", Some(15)),
        ("?:", "\\??\\?:\\", None),
        ("\\\\foo", "\\??\\UNC\\foo", None),
        ("//foo", "\\??\\UNC\\foo", None),
        ("\\/foo", "\\??\\UNC\\foo", None),
        ("//", "\\??\\UNC\\", None),
        ("//foo/", "\\??\\UNC\\foo\\", None),
        ("//.", "\\??\\", None),
        ("//./", "\\??\\", None),
        ("//.//", "\\??\\", None),
        ("//./foo", "\\??\\foo", Some(4)),
        ("//./foo/", "\\??\\foo\\", None),
        ("//./foo/bar", "\\??\\foo\\bar", Some(8)),
        ("//./foo/.", "\\??\\foo", Some(4)),
        ("//./foo/..", "\\??\\", None),
        ("//./foo. . ", "\\??\\foo", Some(4)),
        ("//?", "\\??\\", None),
        ("//?/", "\\??\\", None),
        ("//?//", "\\??\\", None),
        ("//?/foo", "\\??\\foo", Some(4)),
        ("//?/foo/", "\\??\\foo\\", None),
        ("//?/foo/bar", "\\??\\foo\\bar", Some(8)),
        ("//?/foo/.", "\\??\\foo", Some(4)),
        ("//?/foo/..", "\\??\\", None),
        ("//?/foo. . ", "\\??\\foo", Some(4)),
        ("\\\\.", "\\??\\", None),
        ("\\\\.\\", "\\??\\", None),
        ("\\\\.\\/", "\\??\\", None),
        ("\\\\.\\foo", "\\??\\foo", Some(4)),
        ("\\\\.\\foo/", "\\??\\foo\\", None),
        ("\\\\.\\foo/bar", "\\??\\foo\\bar", Some(8)),
        ("\\\\.\\foo/.", "\\??\\foo", Some(4)),
        ("\\\\.\\foo/..", "\\??\\", None),
        ("\\\\.\\foo. . ", "\\??\\foo", Some(4)),
        ("\\\\.\\CON", "\\??\\CON", Some(4)),
        ("\\\\.\\CONIN$", "\\??\\CONIN$", Some(4)),
        ("\\\\.\\CONOUT$", "\\??\\CONOUT$", Some(4)),
        ("\\\\?", "\\??\\", None),
        ("\\\\?\\", "\\??\\", None),
        ("\\\\?\\/", "\\??\\/", Some(4)),
        ("\\\\?\\foo", "\\??\\foo", Some(4)),
        ("\\\\?\\foo/", "\\??\\foo/", Some(4)),
        ("\\\\?\\foo/bar", "\\??\\foo/bar", Some(4)),
        ("\\\\?\\foo/.", "\\??\\foo/.", Some(4)),
        ("\\\\?\\foo/..", "\\??\\foo/..", Some(4)),
        ("\\\\?\\\\", "\\??\\\\", None),
        ("\\\\?\\\\\\", "\\??\\\\\\", None),
        ("\\\\?\\foo\\", "\\??\\foo\\", None),
        ("\\\\?\\foo\\bar", "\\??\\foo\\bar", Some(8)),
        ("\\\\?\\foo\\.", "\\??\\foo\\.", Some(8)),
        ("\\\\?\\foo\\..", "\\??\\foo\\..", Some(8)),
        ("\\\\?\\foo. . ", "\\??\\foo. . ", Some(4)),
        ("\\??", "\\??\\C:\\??", Some(7)),
        ("\\??\\", "\\??\\C:\\??\\", None),
        ("\\??\\/", "\\??\\/", Some(4)),
        ("\\??\\foo", "\\??\\foo", Some(4)),
        ("\\??\\foo/", "\\??\\foo/", Some(4)),
        ("\\??\\foo/bar", "\\??\\foo/bar", Some(4)),
        ("\\??\\foo/.", "\\??\\foo/.", Some(4)),
        ("\\??\\foo/..", "\\??\\foo/..", Some(4)),
        ("\\??\\\\", "\\??\\\\", None),
        ("\\??\\\\\\", "\\??\\\\\\", None),
        ("\\??\\foo\\", "\\??\\foo\\", None),
        ("\\??\\foo\\bar", "\\??\\foo\\bar", Some(8)),
        ("\\??\\foo\\.", "\\??\\foo\\.", Some(8)),
        ("\\??\\foo\\..", "\\??\\foo\\..", Some(8)),
        ("\\??\\foo. . ", "\\??\\foo. . ", Some(4)),
        ("CONIN$", "\\??\\CONIN$", None),
        ("CONOUT$", "\\??\\CONOUT$", None),
        ("cOnOuT$", "\\??\\cOnOuT$", None),
        ("CONERR$", "\\??\\C:\\windows\\CONERR$", Some(15)),
    ];
    let cd = cwd();
    for &(dos, nt, file_offset) in cases {
        let converted = nt_path(dos, &cd);
        assert_eq!(text(converted.path.as_slice()), nt, "nt path of {dos:?}");
        assert_eq!(converted.file_part, file_offset, "file part of {dos:?}");
    }
}

#[test]
fn rtl_dos_path_name_to_nt_path_name_u_error_paths() {
    let cd = cwd();
    for dos in ["", " "] {
        let result = rtl_dos_path_name_to_nt_path_name(&wide(dos), &cd);
        assert_eq!(result, Err(PathError::EmptyName), "{dos:?}");
        assert_eq!(
            PathError::EmptyName.status(),
            STATUS_OBJECT_NAME_INVALID,
            "status of {dos:?}"
        );
    }
}

#[test]
fn rtl_dos_path_name_to_nt_path_name_u_unc_current_directory() {
    let cd = cwd_in("\\\\server\\share\\dir\\");
    let relative = nt_path("foo", &cd);
    assert_eq!(
        text(relative.path.as_slice()),
        "\\??\\UNC\\server\\share\\dir\\foo"
    );
    assert_eq!(relative.file_part, Some(25));

    let unc = nt_path("\\\\server\\share\\file", &cwd());
    assert_eq!(text(unc.path.as_slice()), "\\??\\UNC\\server\\share\\file");
    assert_eq!(unc.file_part, Some(21));
}

#[test]
fn rtl_dos_path_name_to_nt_path_name_u_name_length_limit() {
    // The NT length must fit the 16-bit UNICODE_STRING length, in bytes, so
    // 32758 units (+ the 9-unit `\??\UNC\` slack) is the largest DOS path.
    let fits = format!("C:\\{}", "a".repeat(32755));
    assert!(rtl_dos_path_name_to_nt_path_name(&wide(&fits), &cwd()).is_ok());

    let too_long = format!("C:\\{}", "a".repeat(32756));
    let result = rtl_dos_path_name_to_nt_path_name(&wide(&too_long), &cwd());
    assert_eq!(result, Err(PathError::NameTooLong));
    assert_eq!(PathError::NameTooLong.status(), STATUS_OBJECT_NAME_INVALID);

    let global_fits = format!("\\\\?\\{}", "a".repeat(32762));
    assert!(rtl_dos_path_name_to_nt_path_name(&wide(&global_fits), &cwd()).is_ok());

    let global_too_long = format!("\\\\?\\{}", "a".repeat(32763));
    assert_eq!(
        rtl_dos_path_name_to_nt_path_name(&wide(&global_too_long), &cwd()),
        Err(PathError::NameTooLong)
    );
}

#[test]
fn rtl_get_current_directory_u() {
    let cd = cwd();

    assert_eq!(
        text(
            rtl_get_current_directory(&cd, 11)
                .expect("directory fits in 11 units")
                .as_slice()
        ),
        "C:\\windows"
    );
    assert_eq!(
        rtl_get_current_directory(&cd, 10),
        Err(PathError::BufferTooSmall { required: 11 })
    );

    let root = cwd_in("C:\\");
    assert_eq!(
        text(
            rtl_get_current_directory(&root, 4)
                .expect("root directory fits in 4 units")
                .as_slice()
        ),
        "C:\\"
    );
}

#[test]
fn path_errors_have_descriptive_messages() {
    let cases = [
        (PathError::EmptyName, "path name is empty"),
        (
            PathError::NameTooLong,
            "path name does not fit the 16-bit length",
        ),
        (
            PathError::BufferTooSmall { required: 8 },
            "buffer too small: 8 units required",
        ),
    ];
    for (error, expected) in cases {
        assert_eq!(
            error.to_string(),
            expected,
            "the error should explain its cause"
        );
    }
}

#[test]
fn rtl_is_name_legal_dos_8_dot_3_rejects_forbidden_characters() {
    assert_eq!(
        rtl_is_name_legal_dos_8_dot_3(&wide("bad/name")),
        None,
        "a slash should make an 8.3 name illegal"
    );
}

#[test]
fn rtl_get_full_path_name_u_rejects_path_collapsed_to_empty() {
    let current_directory = CurrentDirectory::default();
    assert_eq!(
        rtl_get_full_path_name(&wide("."), MAX_PATH, &current_directory),
        Err(PathError::EmptyName),
        "a dot path with no current-directory prefix should not resolve to an empty path"
    );
}

#[test]
fn rtl_get_full_path_name_u_relative_name_without_separator_has_no_file_part() {
    let full = rtl_get_full_path_name(&wide("foo"), MAX_PATH, &CurrentDirectory::default())
        .expect("a relative name resolves against an empty current directory");
    assert_eq!(text(full.path.as_slice()), "foo");
    assert_eq!(
        full.file_part, None,
        "a path without a separator should have no file part"
    );
}

#[test]
fn rtl_get_longest_nt_path_length_value() {
    assert_eq!(rtl_get_longest_nt_path_length(), 277);
}

#[test]
fn rtl_dos_search_path_list_order_and_separators() {
    assert_search_candidates(
        r"C:\bin;D:\tools\;E:/apps/",
        "tool",
        Some(".exe"),
        &[
            r"C:\bin\tool.exe",
            r"D:\tools\tool.exe",
            r"E:/apps/\tool.exe",
        ],
    );
    assert_search_candidates(
        r";C:\bin;;D:\tools;",
        "tool",
        None,
        &["tool", r"C:\bin\tool", "tool", r"D:\tools\tool"],
    );
    assert_search_candidates("", "tool", Some(".exe"), &[]);
    assert_search_candidates(";", "tool", Some(".exe"), &["tool.exe"]);
    assert_search_candidates(";;", "tool", None, &["tool", "tool"]);
}

#[test]
fn rtl_dos_search_path_extension_rules() {
    for name in ["tool.com", "tool.", r"dir.name\tool", r".\tool", r"..\tool"] {
        let expected = format!(r"C:\bin\{name}");
        assert_search_candidates(r"C:\bin", name, Some(".exe"), &[&expected]);
    }
    assert_search_candidates(r"C:\bin", "tool", Some("exe"), &[r"C:\bin\toolexe"]);
    assert_search_candidates(r"C:\bin", "tool", Some(""), &[r"C:\bin\tool"]);
    assert_search_candidates(r"C:\bin", "tool", None, &[r"C:\bin\tool"]);
    assert_search_candidates(
        r"C:\bin",
        r"dir\tool",
        Some(".exe"),
        &[r"C:\bin\dir\tool.exe"],
    );
}

#[test]
fn rtl_dos_search_path_preserves_literal_components_and_c_string_limits() {
    assert_search_candidates(
        "\"C:\\bin\"; C:\\tools ",
        "tool",
        Some(".exe"),
        &["\"C:\\bin\"\\tool.exe", " C:\\tools \\tool.exe"],
    );
    assert_search_candidates(
        "C:\\bin\0;D:\\tools",
        "tool\0.com",
        Some(".exe\0ignored"),
        &[r"C:\bin\tool.exe"],
    );
    assert_search_candidates("\0C:\\bin", "tool", None, &[]);
}

#[test]
fn rtl_dos_search_path_nonrelative_names_ignore_list_and_extension() {
    for name in [
        r"C:\bin\tool",
        "C:/bin/tool",
        "d:tool",
        r"\tool",
        r"\\server\share\tool",
        r"\\.\tool",
        r"\\?\C:\tool",
        r"\\.",
        r"\\?",
    ] {
        assert_search_candidates(r"E:\unused;F:\unused", name, Some(".exe"), &[name]);
        assert_search_candidates("", name, Some(".exe"), &[name]);
    }
}

#[test]
fn rtl_dos_search_path_normalizes_only_the_first_existing_candidate() {
    let mut seen = Vec::new();
    let result = rtl_dos_search_path(
        &wide(r"C:\missing;D:\apps\..\bin/;E:\later"),
        &wide("tool"),
        Some(&wide(".EXE")),
        MAX_PATH,
        &cwd(),
        |candidate| {
            let candidate_text = text(candidate);
            let exists = candidate_text != r"C:\missing\tool.EXE";
            seen.push(candidate_text);
            Ok::<bool, Infallible>(exists)
        },
    )
    .expect("the provider and normalization should succeed")
    .expect("the second candidate should exist");
    assert_eq!(
        seen,
        [r"C:\missing\tool.EXE", r"D:\apps\..\bin/\tool.EXE"],
        "lookup should see raw candidates and stop after the first existing one"
    );
    assert_eq!(
        text(result.path.as_slice()),
        r"D:\bin\tool.EXE",
        "the matching candidate should be normalized after lookup"
    );
    assert_eq!(
        result.file_part,
        Some(7),
        "the file part should follow D:\\bin\\"
    );
    assert_eq!(
        result.path_type,
        PathType::DriveAbsolute,
        "the path type should describe the joined candidate"
    );
}

#[test]
fn rtl_dos_search_path_empty_component_searches_current_directory() {
    let result = rtl_dos_search_path(
        &wide(r";D:\later"),
        &wide("tool"),
        Some(&wide(".exe")),
        MAX_PATH,
        &cwd(),
        |candidate| {
            assert_eq!(
                candidate,
                wide("tool.exe"),
                "the leading empty component should add no prefix"
            );
            Ok::<bool, Infallible>(true)
        },
    )
    .expect("the current-directory candidate should normalize")
    .expect("the first candidate should exist");
    assert_eq!(
        text(result.path.as_slice()),
        r"C:\windows\tool.exe",
        "the empty component should resolve using the explicit current directory"
    );
    assert_eq!(
        result.file_part,
        Some(11),
        "the file part should follow the current directory"
    );
}

#[test]
fn rtl_dos_search_path_drive_relative_name_uses_explicit_drive_directory() {
    let directory = CurrentDirectory {
        dos_path: WideString::from_utf8("C:\\windows\\"),
        drive_dirs: vec![(u16::from(b'D'), WideString::from_utf8(r"D:\games"))],
    };
    let result = rtl_dos_search_path(
        &wide(r"E:\unused"),
        &wide("d:tool"),
        Some(&wide(".exe")),
        MAX_PATH,
        &directory,
        |candidate| {
            assert_eq!(
                candidate,
                wide("d:tool"),
                "drive-relative lookup should ignore the list and extension"
            );
            Ok::<bool, Infallible>(true)
        },
    )
    .expect("the drive-relative candidate should normalize")
    .expect("the direct candidate should exist");
    assert_eq!(
        text(result.path.as_slice()),
        r"D:\games\tool",
        "drive-relative search should use =D:"
    );
    assert_eq!(
        result.file_part,
        Some(9),
        "the file part should follow D:\\games\\"
    );
    assert_eq!(
        result.path_type,
        PathType::DriveRelative,
        "the candidate should keep its drive-relative type"
    );
}

#[test]
fn rtl_dos_search_path_empty_search_can_match_a_directory() {
    let result = rtl_dos_search_path(&wide(r"C:\bin"), &[], None, MAX_PATH, &cwd(), |candidate| {
        assert_eq!(
            candidate,
            wide("C:\\bin\\"),
            "an empty search should still produce the directory candidate"
        );
        Ok::<bool, Infallible>(true)
    })
    .expect("the directory candidate should normalize")
    .expect("the directory should count as existing");
    assert_eq!(
        text(result.path.as_slice()),
        "C:\\bin\\",
        "a directory match should retain its trailing separator"
    );
    assert_eq!(
        result.file_part, None,
        "a trailing separator should leave no file part"
    );
}

#[test]
fn rtl_dos_search_path_capacity_uses_normalized_length_in_utf16_units() {
    for size in [0, 4, 5] {
        let result =
            rtl_dos_search_path(&wide(r"c:\long\.."), &wide("a"), None, size, &cwd(), |_| {
                Ok::<bool, Infallible>(true)
            });
        if size < 5 {
            assert_eq!(
                result,
                Err(DosSearchError::Path(PathError::BufferTooSmall {
                    required: 5
                })),
                "the four-unit normalized path needs five units with its NUL at capacity {size}"
            );
        } else {
            let found = result
                .expect("the exact capacity should fit")
                .expect("the candidate should exist");
            assert_eq!(
                text(found.path.as_slice()),
                r"c:\a",
                "capacity should be checked after collapse"
            );
        }
    }
    let astral_name = wide("😀");
    let result = rtl_dos_search_path(&wide("C:\\"), &astral_name, None, 5, &cwd(), |_| {
        Ok::<bool, Infallible>(true)
    });
    assert_eq!(
        result,
        Err(DosSearchError::Path(PathError::BufferTooSmall {
            required: 6
        })),
        "a surrogate pair should count as two UTF-16 units, not one character"
    );
}

#[test]
fn rtl_dos_search_path_buffer_error_stops_at_first_existing_candidate() {
    let mut calls = 0;
    let failure = rtl_dos_search_path(
        &wide(r"C:\first;D:\later"),
        &wide("tool"),
        Some(&wide(".exe")),
        0,
        &cwd(),
        |_| {
            calls += 1;
            Ok::<bool, Infallible>(true)
        },
    )
    .expect_err("the first existing candidate should exceed the zero capacity");
    assert_eq!(
        calls, 1,
        "a buffer error should not fall through to another candidate"
    );
    assert_eq!(
        failure,
        DosSearchError::Path(PathError::BufferTooSmall { required: 18 }),
        "the required size should include the first candidate's NUL"
    );
    assert_eq!(
        failure.to_string(),
        "DOS search path normalization failed: buffer too small: 18 units required",
        "normalization errors should have search context"
    );
    let source = std::error::Error::source(&failure)
        .expect("the normalization error should remain the source");
    assert_eq!(
        source.downcast_ref::<PathError>(),
        Some(&PathError::BufferTooSmall { required: 18 }),
        "the original typed path error should be retained"
    );
}

#[test]
fn rtl_dos_search_path_provider_error_is_preserved_and_stops_search() {
    let mut seen = Vec::new();
    let failure = rtl_dos_search_path(
        &wide(r"C:\missing;D:\denied;E:\later"),
        &wide("tool"),
        None,
        MAX_PATH,
        &cwd(),
        |candidate| {
            seen.push(text(candidate));
            if candidate == wide(r"D:\denied\tool") {
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "directory access denied",
                ))
            } else {
                Ok(false)
            }
        },
    )
    .expect_err("a provider failure should not be treated as a missing candidate");
    assert_eq!(
        seen,
        [r"C:\missing\tool", r"D:\denied\tool"],
        "lookup should stop at the failed candidate"
    );
    assert!(
        matches!(failure, DosSearchError::Lookup(_)),
        "the failure should identify the existence provider"
    );
    assert_eq!(
        failure.to_string(),
        "DOS search path lookup failed: directory access denied",
        "provider errors should have search context"
    );
    let source =
        std::error::Error::source(&failure).expect("the provider's error should remain the source");
    let io_error = source
        .downcast_ref::<std::io::Error>()
        .expect("the original I/O error type should be retained");
    assert_eq!(
        io_error.kind(),
        std::io::ErrorKind::PermissionDenied,
        "the provider's error kind should survive the search boundary"
    );
}

#[test]
fn rtl_dos_search_path_reports_invalid_candidate_from_provider() {
    for search in ["", "   "] {
        let result = rtl_dos_search_path(&wide(";"), &wide(search), None, MAX_PATH, &cwd(), |_| {
            Ok::<bool, Infallible>(true)
        });
        assert_eq!(
            result,
            Err(DosSearchError::Path(PathError::EmptyName)),
            "a provider reporting {search:?} as existing should not hide its normalization error"
        );
    }
}

#[test]
fn rtl_dos_search_path_keeps_raw_utf16_units() {
    let paths = [0xd800, u16::from(b';'), u16::from(b'D'), 0, u16::from(b'E')];
    let search = [0xdc00, 0, u16::from(b'.')];
    let extension = [u16::from(b'.'), 0xdfff, 0, u16::from(b'x')];
    let mut seen = Vec::new();
    let result = rtl_dos_search_path(&paths, &search, Some(&extension), 0, &cwd(), |candidate| {
        seen.push(candidate.to_vec());
        Ok::<bool, Infallible>(false)
    });
    assert_eq!(
        result,
        Ok(None),
        "missing raw UTF-16 candidates should produce no match"
    );
    assert_eq!(
        seen,
        [
            vec![0xd800, u16::from(b'\\'), 0xdc00, u16::from(b'.'), 0xdfff],
            vec![
                u16::from(b'D'),
                u16::from(b'\\'),
                0xdc00,
                u16::from(b'.'),
                0xdfff
            ],
        ],
        "candidate construction should neither decode surrogate units nor read after NUL"
    );
}
