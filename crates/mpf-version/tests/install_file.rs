//! `VerInstallFileA` decisions from `dlls/version/version.c`, run against the
//! in-memory file system in `common`. Seeds come from
//! `dlls/version/tests/install.c` (`test_install_file`).

mod common;

use common::{
    version_block, FakeFs, ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_SHARING_VIOLATION,
    FILE_ATTRIBUTE_READONLY,
};
use mpf_version::{
    ver_install_file_a, VerInstallFileArgs, VerInstallFileOutcome, VIFF_DONTDELETEOLD,
    VIFF_FORCEINSTALL, VIF_ACCESSVIOLATION, VIF_BUFFTOOSMALL, VIF_CANNOTCREATE, VIF_CANNOTDELETE,
    VIF_CANNOTDELETECUR, VIF_CANNOTREADSRC, VIF_CANNOTRENAME, VIF_DIFFTYPE, VIF_MISMATCH,
    VIF_OUTOFMEMORY, VIF_OUTOFSPACE, VIF_SHARINGVIOLATION, VIF_SRCOLD, VIF_TEMPFILE, VIF_WRITEPROT,
};

const SRC_DIR: &[u8] = br"C:\src";
const DEST_DIR: &[u8] = br"C:\app";
const UPPER_DEST_DIR: &[u8] = br"C:\APP";
const OLD_DIR: &[u8] = br"C:\old";
const APP: &[u8] = b"app.dll";
const OUT: &[u8] = b"out.dll";
const SRC_PATH: &[u8] = br"C:\src\app.dll";
const DEST_PATH: &[u8] = br"C:\app\app.dll";
const OLD_PATH: &[u8] = br"C:\old\app.dll";
const TEMP_PATH: &[u8] = br"C:\app\ver1.tmp";
const TEMP_TAIL: &[u8] = br"\ver1.tmp";
const VER7_PATH: &[u8] = br"C:\app\ver7.tmp";
const VER7_TAIL: &[u8] = b"ver7.tmp";

const NOFILE: &[u8] = b"nofile.txt";
const NOFILE2: &[u8] = b"nofile2.txt";
const MISSING_SRC_DIR: &[u8] = br"D:\oes\not\exist";
const MISSING_DEST_DIR: &[u8] = br"D:\oes\not\exist\either";
const CUR_DIR: &[u8] = br"C:\";

const TMPFILELEN: u32 = 10;

fn request<'a>(
    flags: u32,
    tmpfile: &'a [u8],
    tmpfilelen: u32,
    curdir: Option<&'a [u8]>,
) -> VerInstallFileArgs<'a> {
    VerInstallFileArgs {
        flags,
        srcfilename: Some(APP),
        destfilename: APP,
        srcdir: Some(SRC_DIR),
        destdir: Some(DEST_DIR),
        curdir,
        tmpfile,
        tmpfilelen,
    }
}

fn outcome(xret: u32, temp_name: Option<&[u8]>, tmpfilelen: u32) -> VerInstallFileOutcome {
    VerInstallFileOutcome {
        xret,
        temp_name: temp_name.map(<[u8]>::to_vec),
        tmpfilelen,
    }
}

fn fs_with_source(source: Option<Vec<u8>>) -> FakeFs {
    FakeFs::default().with_file(SRC_PATH, 0, source)
}

#[test]
fn install_seeds_from_wine_return_cannot_read_source() {
    // test_install_file (install.c) calls 1, 3, 4, 5, and 6. Call 2 passes a NULL
    // destfilename, which the signature cannot express. It returns at the same srcdir
    // check as call 3, so it adds no new path.
    let cases = [
        seed_args(None, None, None, None),
        seed_args(None, Some(NOFILE), None, None),
        seed_args(Some(MISSING_SRC_DIR), Some(NOFILE), None, None),
        seed_args(
            Some(MISSING_SRC_DIR),
            Some(NOFILE),
            Some(MISSING_DEST_DIR),
            None,
        ),
        seed_args(
            Some(MISSING_SRC_DIR),
            Some(NOFILE),
            Some(MISSING_DEST_DIR),
            Some(CUR_DIR),
        ),
    ];
    for args in cases {
        let mut fs = FakeFs::default();
        assert_eq!(
            ver_install_file_a(&mut fs, args),
            outcome(VIF_CANNOTREADSRC, None, 260)
        );
        assert_eq!(fs.temp_names, 0);
        assert_eq!(fs.copies, 0);
    }
}

fn seed_args<'a>(
    srcdir: Option<&'a [u8]>,
    srcfilename: Option<&'a [u8]>,
    destdir: Option<&'a [u8]>,
    curdir: Option<&'a [u8]>,
) -> VerInstallFileArgs<'a> {
    VerInstallFileArgs {
        flags: 0,
        srcfilename,
        destfilename: NOFILE2,
        srcdir,
        destdir,
        curdir,
        tmpfile: b"",
        tmpfilelen: 260,
    }
}

#[test]
fn readonly_destination_is_write_protected() {
    let mut fs = fs_with_source(Some(version_block(2, 0, 1, 0))).with_file(
        DEST_PATH,
        FILE_ATTRIBUTE_READONLY,
        Some(version_block(1, 0, 1, 0)),
    );

    assert_eq!(
        ver_install_file_a(&mut fs, request(0, b"", TMPFILELEN, None)),
        outcome(VIF_WRITEPROT, None, TMPFILELEN)
    );
    assert_eq!(fs.temp_names, 0);
    assert_eq!(fs.copies, 0);
    assert!(fs.contains(DEST_PATH));
    assert!(fs.delete_attempts.is_empty());
}

#[test]
fn fresh_install_moves_temp_file_over_destination() {
    let src = version_block(2, 0, 1, 0);
    let mut fs = fs_with_source(Some(src.clone()));

    assert_eq!(
        ver_install_file_a(&mut fs, request(0, b"", TMPFILELEN, None)),
        outcome(0, None, TMPFILELEN)
    );
    assert_eq!(fs.block_of(DEST_PATH), Some(src.as_slice()));
    assert!(!fs.contains(TEMP_PATH));
    assert_eq!(fs.temp_names, 1);
    assert_eq!(fs.copies, 1);
    assert!(fs.delete_attempts.is_empty());
}

#[test]
fn newer_destination_keeps_temp_file_and_reports_source_old() {
    let old_dest = version_block(3, 0, 1, 0);
    let mut fs = fs_with_source(Some(version_block(2, 0, 1, 0))).with_file(
        DEST_PATH,
        0,
        Some(old_dest.clone()),
    );

    assert_eq!(
        ver_install_file_a(&mut fs, request(0, b"", TMPFILELEN, None)),
        outcome(
            VIF_TEMPFILE | VIF_MISMATCH | VIF_SRCOLD,
            Some(TEMP_TAIL),
            TMPFILELEN
        )
    );
    assert!(fs.contains(TEMP_PATH));
    assert_eq!(fs.block_of(DEST_PATH), Some(old_dest.as_slice()));
    assert!(fs.delete_attempts.is_empty());
}

#[test]
fn temp_name_buffer_smaller_than_tail_is_deleted() {
    let mut fs = fs_with_source(Some(version_block(2, 0, 1, 0))).with_file(
        DEST_PATH,
        0,
        Some(version_block(3, 0, 1, 0)),
    );

    assert_eq!(
        ver_install_file_a(&mut fs, request(0, b"", 8, None)),
        outcome(VIF_MISMATCH | VIF_SRCOLD | VIF_BUFFTOOSMALL, None, 8)
    );
    assert!(!fs.contains(TEMP_PATH));
    assert_eq!(fs.delete_attempts, vec![TEMP_PATH.to_vec()]);
}

#[test]
fn temp_name_buffer_equal_to_tail_length_is_accepted() {
    // The reference compares `tmpfilelen < strlen(tail)`, so a buffer of exactly
    // the tail length (9 for `\ver1.tmp`) is accepted; see `temp_file_outcome`.
    let mut fs = fs_with_source(Some(version_block(2, 0, 1, 0))).with_file(
        DEST_PATH,
        0,
        Some(version_block(3, 0, 1, 0)),
    );

    assert_eq!(
        ver_install_file_a(&mut fs, request(0, b"", 9, None)),
        outcome(
            VIF_TEMPFILE | VIF_MISMATCH | VIF_SRCOLD,
            Some(TEMP_TAIL),
            TMPFILELEN
        )
    );
    assert!(fs.contains(TEMP_PATH));
}

#[test]
fn different_type_or_subtype_reports_difftype() {
    let destinations = [version_block(2, 0, 2, 0), version_block(2, 0, 1, 3)];
    for dest in destinations {
        let mut fs =
            fs_with_source(Some(version_block(2, 0, 1, 0))).with_file(DEST_PATH, 0, Some(dest));

        assert_eq!(
            ver_install_file_a(&mut fs, request(0, b"", TMPFILELEN, None)),
            outcome(
                VIF_TEMPFILE | VIF_MISMATCH | VIF_DIFFTYPE,
                Some(TEMP_TAIL),
                TMPFILELEN
            )
        );
        assert!(fs.contains(TEMP_PATH));
    }
}

#[test]
fn older_or_unversioned_destination_is_replaced() {
    let src = version_block(2, 0, 1, 0);
    let destinations = [
        Some(version_block(1, 0, 1, 0)),
        Some(version_block(2, 0, 1, 0)),
        None,
    ];
    for dest in destinations {
        let mut fs = fs_with_source(Some(src.clone())).with_file(DEST_PATH, 0, dest);

        assert_eq!(
            ver_install_file_a(&mut fs, request(0, b"", TMPFILELEN, None)),
            outcome(0, None, TMPFILELEN)
        );
        assert_eq!(fs.block_of(DEST_PATH), Some(src.as_slice()));
        assert!(!fs.contains(TEMP_PATH));
    }
}

#[test]
fn source_without_version_info_is_treated_as_old() {
    let mut fs = fs_with_source(None).with_file(DEST_PATH, 0, Some(version_block(1, 0, 1, 0)));

    assert_eq!(
        ver_install_file_a(&mut fs, request(0, b"", TMPFILELEN, None)),
        outcome(
            VIF_TEMPFILE | VIF_MISMATCH | VIF_SRCOLD,
            Some(TEMP_TAIL),
            TMPFILELEN
        )
    );
    assert!(fs.contains(TEMP_PATH));
    assert!(fs.contains(DEST_PATH));
}

#[test]
fn force_install_skips_version_checks() {
    let src = version_block(2, 0, 1, 0);
    let mut fs =
        fs_with_source(Some(src.clone())).with_file(DEST_PATH, 0, Some(version_block(3, 0, 2, 3)));

    assert_eq!(
        ver_install_file_a(&mut fs, request(VIFF_FORCEINSTALL, b"", TMPFILELEN, None)),
        outcome(0, None, TMPFILELEN)
    );
    assert_eq!(fs.block_of(DEST_PATH), Some(src.as_slice()));
    assert!(fs.version_capacities.is_empty());
}

#[test]
fn force_install_reuses_named_temp_file() {
    let src = version_block(2, 0, 1, 0);
    let mut fs = fs_with_source(Some(version_block(9, 0, 1, 0)))
        .with_file(DEST_PATH, 0, Some(version_block(1, 0, 1, 0)))
        .with_file(VER7_PATH, 0, Some(src.clone()));

    assert_eq!(
        ver_install_file_a(
            &mut fs,
            request(VIFF_FORCEINSTALL, VER7_TAIL, TMPFILELEN, None)
        ),
        outcome(0, None, TMPFILELEN)
    );
    assert_eq!(fs.temp_names, 0);
    assert_eq!(fs.copies, 0);
    assert_eq!(fs.block_of(DEST_PATH), Some(src.as_slice()));
    assert!(!fs.contains(VER7_PATH));
    assert_eq!(fs.delete_attempts, vec![DEST_PATH.to_vec()]);
}

#[test]
fn force_install_copies_when_named_temp_is_missing_or_unnamed() {
    for tmpfile in [b"".as_slice(), VER7_TAIL] {
        let src = version_block(2, 0, 1, 0);
        let mut fs = fs_with_source(Some(src.clone()));

        assert_eq!(
            ver_install_file_a(
                &mut fs,
                request(VIFF_FORCEINSTALL, tmpfile, TMPFILELEN, None)
            ),
            outcome(0, None, TMPFILELEN)
        );
        assert_eq!(fs.temp_names, 1);
        assert_eq!(fs.copies, 1);
        assert_eq!(fs.block_of(DEST_PATH), Some(src.as_slice()));
    }
}

#[test]
fn lz_copy_errors_map_to_vif_and_keep_temp_file() {
    let table = [
        (-1, VIF_CANNOTREADSRC),
        (-2, VIF_OUTOFSPACE),
        (-3, VIF_CANNOTREADSRC),
        (-4, VIF_OUTOFSPACE),
        (-5, VIF_OUTOFMEMORY),
        (-6, VIF_OUTOFMEMORY),
        (-7, VIF_CANNOTREADSRC),
        (-8, VIF_CANNOTREADSRC),
    ];
    for (lz_result, expected) in table {
        let mut fs = fs_with_source(Some(version_block(2, 0, 1, 0)));
        fs.lz_result = lz_result;

        assert_eq!(
            ver_install_file_a(&mut fs, request(0, b"", TMPFILELEN, None)),
            outcome(expected, None, TMPFILELEN)
        );
        assert!(fs.contains(TEMP_PATH));
        assert!(!fs.contains(DEST_PATH));
        assert_eq!(fs.copies, 1);
        assert!(fs.delete_attempts.is_empty());
    }
}

#[test]
fn lz_copy_unknown_error_is_ignored() {
    let src = version_block(2, 0, 1, 0);
    let mut fs = fs_with_source(Some(src.clone()));
    fs.lz_result = -9;

    assert_eq!(
        ver_install_file_a(&mut fs, request(0, b"", TMPFILELEN, None)),
        outcome(0, None, TMPFILELEN)
    );
    assert_eq!(fs.block_of(DEST_PATH), Some(src.as_slice()));
}

#[test]
fn create_failure_reports_cannot_create() {
    let mut fs = fs_with_source(Some(version_block(2, 0, 1, 0)));
    fs.fail_create = true;

    assert_eq!(
        ver_install_file_a(&mut fs, request(0, b"", TMPFILELEN, None)),
        outcome(VIF_CANNOTCREATE, None, TMPFILELEN)
    );
    assert_eq!(fs.copies, 0);
    assert!(!fs.contains(DEST_PATH));
}

#[test]
fn destination_delete_errors_stop_install_and_remove_temp_file() {
    let table = [
        (ERROR_ACCESS_DENIED, VIF_ACCESSVIOLATION | VIF_CANNOTDELETE),
        (
            ERROR_SHARING_VIOLATION,
            VIF_SHARINGVIOLATION | VIF_CANNOTDELETE,
        ),
        (ERROR_FILE_NOT_FOUND, VIF_CANNOTDELETE),
    ];
    for (error, expected) in table {
        let old_dest = version_block(1, 0, 1, 0);
        let mut fs = fs_with_source(Some(version_block(2, 0, 1, 0))).with_file(
            DEST_PATH,
            0,
            Some(old_dest.clone()),
        );
        fs.delete_errors.insert(DEST_PATH.to_vec(), error);

        assert_eq!(
            ver_install_file_a(&mut fs, request(0, b"", TMPFILELEN, None)),
            outcome(expected, None, TMPFILELEN)
        );
        assert_eq!(fs.block_of(DEST_PATH), Some(old_dest.as_slice()));
        assert!(!fs.contains(TEMP_PATH));
        assert_eq!(
            fs.delete_attempts,
            vec![DEST_PATH.to_vec(), TEMP_PATH.to_vec()]
        );
    }
}

#[test]
fn stale_copy_in_curdir_is_deleted_before_move() {
    let src = version_block(2, 0, 1, 0);
    let mut fs = fs_with_source(Some(src.clone()))
        .with_file(DEST_PATH, 0, Some(version_block(1, 0, 1, 0)))
        .with_file(OLD_PATH, 0, Some(version_block(1, 0, 1, 0)));

    assert_eq!(
        ver_install_file_a(&mut fs, request(0, b"", TMPFILELEN, Some(OLD_DIR))),
        outcome(0, None, TMPFILELEN)
    );
    assert!(!fs.contains(OLD_PATH));
    assert_eq!(fs.block_of(DEST_PATH), Some(src.as_slice()));
    assert_eq!(
        fs.delete_attempts,
        vec![DEST_PATH.to_vec(), OLD_PATH.to_vec()]
    );
}

#[test]
fn dont_delete_old_keeps_stale_copy_in_curdir() {
    let mut fs = fs_with_source(Some(version_block(2, 0, 1, 0)))
        .with_file(DEST_PATH, 0, Some(version_block(1, 0, 1, 0)))
        .with_file(OLD_PATH, 0, Some(version_block(1, 0, 1, 0)));

    assert_eq!(
        ver_install_file_a(
            &mut fs,
            request(VIFF_DONTDELETEOLD, b"", TMPFILELEN, Some(OLD_DIR))
        ),
        outcome(0, None, TMPFILELEN)
    );
    assert!(fs.contains(OLD_PATH));
    assert_eq!(fs.delete_attempts, vec![DEST_PATH.to_vec()]);
}

#[test]
fn curdir_equal_to_destination_dir_adds_no_delete() {
    // Once the destination is removed, `curdir\destfilename` is the same file, so
    // the lstrcmpiA skip cannot change the observable result. This pins the
    // delete sequence for a case-insensitive match.
    for curdir in [DEST_DIR, UPPER_DEST_DIR] {
        let mut fs = fs_with_source(Some(version_block(2, 0, 1, 0))).with_file(
            DEST_PATH,
            0,
            Some(version_block(1, 0, 1, 0)),
        );

        assert_eq!(
            ver_install_file_a(&mut fs, request(0, b"", TMPFILELEN, Some(curdir))),
            outcome(0, None, TMPFILELEN)
        );
        assert_eq!(fs.delete_attempts, vec![DEST_PATH.to_vec()]);
    }
}

#[test]
fn empty_or_missing_curdir_is_ignored() {
    let empty: &[u8] = b"";
    for curdir in [None, Some(empty)] {
        let mut fs = fs_with_source(Some(version_block(2, 0, 1, 0)))
            .with_file(DEST_PATH, 0, Some(version_block(1, 0, 1, 0)))
            .with_file(br"\app.dll", 0, Some(version_block(1, 0, 1, 0)));

        assert_eq!(
            ver_install_file_a(&mut fs, request(0, b"", TMPFILELEN, curdir)),
            outcome(0, None, TMPFILELEN)
        );
        assert!(fs.contains(br"\app.dll"));
        assert_eq!(fs.delete_attempts, vec![DEST_PATH.to_vec()]);
    }
}

#[test]
fn curdir_delete_error_is_reported_and_install_completes() {
    let src = version_block(2, 0, 1, 0);
    let mut fs = fs_with_source(Some(src.clone()))
        .with_file(DEST_PATH, 0, Some(version_block(1, 0, 1, 0)))
        .with_file(OLD_PATH, 0, Some(version_block(1, 0, 1, 0)));
    fs.delete_errors
        .insert(OLD_PATH.to_vec(), ERROR_ACCESS_DENIED);

    assert_eq!(
        ver_install_file_a(&mut fs, request(0, b"", TMPFILELEN, Some(OLD_DIR))),
        outcome(VIF_ACCESSVIOLATION | VIF_CANNOTDELETECUR, None, TMPFILELEN)
    );
    assert!(fs.contains(OLD_PATH));
    assert_eq!(fs.block_of(DEST_PATH), Some(src.as_slice()));
    assert!(!fs.contains(TEMP_PATH));
}

#[test]
fn move_error_reports_cannot_rename_and_removes_temp_file() {
    let table = [
        (ERROR_ACCESS_DENIED, VIF_ACCESSVIOLATION | VIF_CANNOTRENAME),
        (
            ERROR_SHARING_VIOLATION,
            VIF_SHARINGVIOLATION | VIF_CANNOTRENAME,
        ),
        (ERROR_FILE_NOT_FOUND, VIF_CANNOTRENAME),
    ];
    for (error, expected) in table {
        let mut fs = fs_with_source(Some(version_block(2, 0, 1, 0)));
        fs.move_error = Some(error);

        assert_eq!(
            ver_install_file_a(&mut fs, request(0, b"", TMPFILELEN, None)),
            outcome(expected, None, TMPFILELEN)
        );
        assert!(!fs.contains(TEMP_PATH));
        assert!(!fs.contains(DEST_PATH));
        assert_eq!(fs.delete_attempts, vec![TEMP_PATH.to_vec()]);
    }
}

#[test]
fn empty_or_missing_destdir_falls_back_to_source_dir() {
    let empty: &[u8] = b"";
    let src = version_block(2, 0, 1, 0);
    for destdir in [None, Some(empty)] {
        let mut fs = fs_with_source(Some(src.clone()));
        let args = VerInstallFileArgs {
            destfilename: OUT,
            destdir,
            ..request(0, b"", TMPFILELEN, None)
        };

        assert_eq!(
            ver_install_file_a(&mut fs, args),
            outcome(0, None, TMPFILELEN)
        );
        assert_eq!(fs.block_of(br"C:\src\out.dll"), Some(src.as_slice()));
        assert!(!fs.contains(br"C:\src\ver1.tmp"));
    }
}
