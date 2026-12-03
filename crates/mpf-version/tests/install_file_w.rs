//! `VerInstallFileW` behavior seeded from Wine's `dlls/version/version.c` and
//! checked against the Wine 11.22 oracle harness under `target/oracle`.

mod common;

use common::{version_block, FakeFs, FILE_ATTRIBUTE_READONLY};
use mpf_version::{
    ver_install_file_w, VerInstallFileWArgs, VerInstallFileWOutcome, VersionAnsiCodec,
    VIFF_FORCEINSTALL, VIF_BUFFTOOSMALL, VIF_CANNOTREADSRC, VIF_MISMATCH, VIF_SRCOLD, VIF_TEMPFILE,
    VIF_WRITEPROT,
};

const APP: &[u16] = &[
    b'a' as u16,
    b'p' as u16,
    b'p' as u16,
    b'-' as u16,
    0x00e9,
    b'.' as u16,
    b'd' as u16,
    b'l' as u16,
    b'l' as u16,
];
const SRC_DIR_W: &[u16] = &[
    b'C' as u16,
    b':' as u16,
    b'\\' as u16,
    b's' as u16,
    b'r' as u16,
    b'c' as u16,
];
const DEST_DIR_W: &[u16] = &[
    b'C' as u16,
    b':' as u16,
    b'\\' as u16,
    b'a' as u16,
    b'p' as u16,
    b'p' as u16,
];
const SRC_PATH: &[u8] = b"C:\\src\\app-\xe9.dll";
const DEST_PATH: &[u8] = b"C:\\app\\app-\xe9.dll";
const TEMP_PATH: &[u8] = b"C:\\app\\ver1.tmp";

struct TestCp1252;

impl VersionAnsiCodec for TestCp1252 {
    fn wide_to_ansi(&self, text: &[u16]) -> Vec<u8> {
        text.iter()
            .map(|&unit| match unit {
                0..=0x7f | 0x00a0..=0x00ff => unit as u8,
                _ => b'?',
            })
            .collect()
    }
}

fn args<'a>(
    srcfilename: Option<&'a [u16]>,
    flags: u32,
    tmpfilelen: u32,
) -> VerInstallFileWArgs<'a> {
    VerInstallFileWArgs {
        flags,
        srcfilename,
        destfilename: APP,
        srcdir: Some(SRC_DIR_W),
        destdir: Some(DEST_DIR_W),
        curdir: None,
        tmpfile: &[],
        tmpfilelen,
    }
}

fn result(xret: u32, tmpfilelen: u32) -> VerInstallFileWOutcome {
    VerInstallFileWOutcome { xret, tmpfilelen }
}

#[test]
fn null_source_filename_matches_wine_install_test() {
    let mut fs = FakeFs::default();

    assert_eq!(
        ver_install_file_w(&mut fs, &TestCp1252, args(None, 0, 260)),
        result(VIF_CANNOTREADSRC, 260)
    );
    assert!(fs.files.is_empty());
}

#[test]
fn wide_install_uses_the_active_ansi_codec_for_paths() {
    let source = version_block(2, 0, 1, 0);
    let mut fs = FakeFs::default().with_file(SRC_PATH, 0, Some(source.clone()));

    assert_eq!(
        ver_install_file_w(&mut fs, &TestCp1252, args(Some(APP), 0, 260)),
        result(0, 260)
    );
    assert_eq!(fs.block_of(DEST_PATH), Some(source.as_slice()));
    assert!(!fs.contains(TEMP_PATH));
}

#[test]
fn wide_install_removes_old_copy_in_converted_current_directory() {
    let current: Vec<u16> = "C:\\old-é".encode_utf16().collect();
    let old_path = b"C:\\old-\xe9\\app-\xe9.dll";
    let source = version_block(2, 0, 1, 0);
    let mut fs = FakeFs::default()
        .with_file(SRC_PATH, 0, Some(source.clone()))
        .with_file(old_path, 0, None);
    let request = VerInstallFileWArgs {
        curdir: Some(&current),
        ..args(Some(APP), 0, 260)
    };

    assert_eq!(
        ver_install_file_w(&mut fs, &TestCp1252, request),
        result(0, 260),
        "install should succeed"
    );
    assert!(
        !fs.contains(old_path),
        "the old copy should be removed using the converted path"
    );
    assert_eq!(
        fs.block_of(DEST_PATH),
        Some(source.as_slice()),
        "the new copy should be installed"
    );
}

#[test]
fn wide_install_reports_readonly_destination_from_wine() {
    let mut fs = FakeFs::default()
        .with_file(SRC_PATH, 0, Some(version_block(2, 0, 1, 0)))
        .with_file(DEST_PATH, FILE_ATTRIBUTE_READONLY, None);

    assert_eq!(
        ver_install_file_w(&mut fs, &TestCp1252, args(Some(APP), 0, 260)),
        result(VIF_WRITEPROT, 260)
    );
    assert!(!fs.contains(TEMP_PATH));
}

#[test]
fn wide_install_preserves_wine_tempfile_return_and_buffer_length() {
    let mut fs = FakeFs::default()
        .with_file(SRC_PATH, 0, Some(version_block(2, 0, 1, 0)))
        .with_file(DEST_PATH, 0, Some(version_block(3, 0, 1, 0)));

    assert_eq!(
        ver_install_file_w(&mut fs, &TestCp1252, args(Some(APP), 0, 260)),
        result(VIF_TEMPFILE | VIF_MISMATCH | VIF_SRCOLD, 260)
    );
    assert!(fs.contains(TEMP_PATH));
}

#[test]
fn wide_small_temp_buffer_reports_the_intermediate_ansi_capacity() {
    let mut fs = FakeFs::default()
        .with_file(SRC_PATH, 0, Some(version_block(2, 0, 1, 0)))
        .with_file(DEST_PATH, 0, Some(version_block(3, 0, 1, 0)));

    assert_eq!(
        ver_install_file_w(&mut fs, &TestCp1252, args(Some(APP), 0, 4)),
        result(VIF_MISMATCH | VIF_SRCOLD | VIF_BUFFTOOSMALL, 8)
    );
    assert!(!fs.contains(TEMP_PATH));
}

#[test]
fn wide_force_install_uses_converted_tempfile_name() {
    const TMP: &[u16] = &[
        b'v' as u16,
        b'e' as u16,
        b'r' as u16,
        b'7' as u16,
        b'.' as u16,
        b't' as u16,
        b'm' as u16,
        b'p' as u16,
    ];
    let source = version_block(2, 0, 1, 0);
    let mut fs = FakeFs::default()
        .with_file(SRC_PATH, 0, Some(version_block(9, 0, 1, 0)))
        .with_file(DEST_PATH, 0, Some(version_block(1, 0, 1, 0)))
        .with_file(b"C:\\app\\ver7.tmp", 0, Some(source.clone()));
    let request = VerInstallFileWArgs {
        tmpfile: TMP,
        flags: VIFF_FORCEINSTALL,
        ..args(Some(APP), 0, 260)
    };

    assert_eq!(
        ver_install_file_w(&mut fs, &TestCp1252, request),
        result(0, 260)
    );
    assert_eq!(fs.block_of(DEST_PATH), Some(source.as_slice()));
}
