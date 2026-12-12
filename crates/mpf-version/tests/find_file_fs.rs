//! `VerFindFileA` over the host filesystem. A directory named like the file is
//! not a file: Wine opens candidates with `CreateFileA`, which refuses
//! directories without backup semantics.

use std::fs;
use std::path::Path;

use mpf_version::{ver_find_file_a_fs, StdFs, VFFF_ISSHAREDFILE, VFF_CURNEDEST};

#[test]
fn directory_named_like_file_is_not_found_in_app_dir() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("find-file-dir-in-app");
    // Stale tree from a previous run; absence is the normal case.
    let _ = fs::remove_dir_all(&root);
    let app = root.join("app");
    let windir = root.join("windows");
    let sysdir = root.join("system32");
    for dir in [&app, &windir, &sysdir] {
        fs::create_dir_all(dir).expect("create directory");
    }
    fs::create_dir(app.join("oracle.dll")).expect("create directory named like the file");

    let app_bytes = app.to_string_lossy().into_owned().into_bytes();
    let win_bytes = windir.to_string_lossy().into_owned().into_bytes();
    let sys_bytes = sysdir.to_string_lossy().into_owned().into_bytes();
    let result = ver_find_file_a_fs(
        &mut StdFs,
        0,
        Some(b"oracle.dll"),
        &win_bytes,
        &sys_bytes,
        Some(&app_bytes),
        None,
        &mut 0,
        None,
        &mut 0,
    );

    assert!(
        result.current_dir.is_empty(),
        "a directory must not be selected as the current directory, got {:?}",
        String::from_utf8_lossy(&result.current_dir)
    );
    assert_eq!(
        result.flags, VFF_CURNEDEST,
        "file is not in the app dir, so the destination is the current-dest case"
    );
}

#[test]
fn directory_named_like_file_is_not_found_in_system_dir() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("find-file-dir-in-sys");
    let _ = fs::remove_dir_all(&root);
    let app = root.join("app");
    let windir = root.join("windows");
    let sysdir = root.join("system32");
    for dir in [&app, &windir, &sysdir] {
        fs::create_dir_all(dir).expect("create directory");
    }
    fs::create_dir(sysdir.join("oracle.dll")).expect("create directory named like the file");

    let app_bytes = app.to_string_lossy().into_owned().into_bytes();
    let win_bytes = windir.to_string_lossy().into_owned().into_bytes();
    let sys_bytes = sysdir.to_string_lossy().into_owned().into_bytes();
    let result = ver_find_file_a_fs(
        &mut StdFs,
        VFFF_ISSHAREDFILE,
        Some(b"oracle.dll"),
        &win_bytes,
        &sys_bytes,
        Some(&app_bytes),
        None,
        &mut 0,
        None,
        &mut 0,
    );

    assert!(
        result.current_dir.is_empty(),
        "a directory in the system dir must not be selected, got {:?}",
        String::from_utf8_lossy(&result.current_dir)
    );
    assert_eq!(
        result.flags, VFF_CURNEDEST,
        "the file is not in the system dir, so the shared-file case reports current-dest"
    );
}
