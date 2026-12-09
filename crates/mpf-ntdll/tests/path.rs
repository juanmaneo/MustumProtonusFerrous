//! Integration tests for `mpf_ntdll::path`.
//!
//! The table tests are ported from Wine's `dlls/ntdll/tests/path.c`. Each Wine
//! test function maps to one test here, and the extra tests cover rules that
//! the Wine table does not reach. Wine's `alt_rname`, `alt_nt`, and `alt_rfile`
//! columns are Windows-version variants, so only the primary value is asserted.
//! Rows that Wine marks as `fails` are asserted with the strict value.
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
    rtl_determine_dos_path_name_type, rtl_dos_path_name_to_nt_path_name, rtl_get_current_directory,
    rtl_get_full_path_name, rtl_get_longest_nt_path_length, rtl_is_dos_device_name,
    rtl_is_name_legal_dos_8_dot_3, CurrentDirectory, DosDeviceName, FullPath, NtPath, PathError,
    PathType,
};
use mpf_ntdll::unicode::WideString;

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
