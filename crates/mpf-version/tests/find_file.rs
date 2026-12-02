//! `VerFindFileA/W` directory and status choices from `dlls/kernelbase/version.c`.
//! The C code runs the file lookups itself. These tests pass the lookup results as
//! facts, and expect the outcome the C branches produce for them. The default input
//! is a file that exists in the chosen directory and opens exclusively.

use mpf_version::{
    ver_find_file_a, ver_find_file_w, VerFindFileInput, VerFindFileOutcome, VFFF_ISSHAREDFILE,
    VFF_CURNEDEST, VFF_FILEINUSE,
};

const WINDOWS: &[u8] = b"C:\\Windows";
const SYSTEM: &[u8] = b"C:\\Windows\\system32";
const APP: &[u8] = b"C:\\app";

fn input(flags: u32) -> VerFindFileInput<'static> {
    VerFindFileInput {
        flags,
        filename_present: true,
        app_dir: Some(APP),
        windows_dir: WINDOWS,
        system_dir: SYSTEM,
        file_in_app_dir: false,
        file_in_windows_dir: false,
        file_in_system_dir: false,
        file_on_search_path: false,
        current_file_exists: true,
        current_file_exclusive_open_succeeds: true,
    }
}

fn not_found(input: VerFindFileInput<'static>) -> VerFindFileInput<'static> {
    VerFindFileInput {
        current_file_exists: false,
        current_file_exclusive_open_succeeds: false,
        ..input
    }
}

fn outcome<'a>(
    current_dir: &'a [u8],
    destination_dir: &'a [u8],
    flags: u32,
) -> VerFindFileOutcome<'a> {
    VerFindFileOutcome {
        current_dir,
        destination_dir,
        flags,
    }
}

/// `test_find_file` (dlls/version/tests/install.c) runs `VerFindFileA(VFFF_ISSHAREDFILE,
/// filename, NULL, appdir, ...)`: the shared-file branch.
#[test]
fn shared_file_branch_searches_system_then_app_dir() {
    let in_system = VerFindFileInput {
        file_in_system_dir: true,
        ..input(VFFF_ISSHAREDFILE)
    };
    assert_eq!(ver_find_file_a(in_system), outcome(SYSTEM, SYSTEM, 0));
    assert_eq!(ver_find_file_w(in_system), outcome(SYSTEM, SYSTEM, 0));

    let in_app = VerFindFileInput {
        file_in_app_dir: true,
        ..input(VFFF_ISSHAREDFILE)
    };
    assert_eq!(ver_find_file_a(in_app), outcome(APP, SYSTEM, VFF_CURNEDEST));
    assert_eq!(ver_find_file_w(in_app), outcome(APP, SYSTEM, VFF_CURNEDEST));

    let in_system_and_app = VerFindFileInput {
        file_in_system_dir: true,
        file_in_app_dir: true,
        ..input(VFFF_ISSHAREDFILE)
    };
    assert_eq!(
        ver_find_file_a(in_system_and_app),
        outcome(SYSTEM, SYSTEM, 0)
    );
}

#[test]
fn shared_file_branch_ignores_app_dir_when_absent() {
    let in_app_without_app_dir = VerFindFileInput {
        app_dir: None,
        file_in_app_dir: true,
        ..input(VFFF_ISSHAREDFILE)
    };
    assert_eq!(
        ver_find_file_a(in_app_without_app_dir),
        outcome(b"", SYSTEM, VFF_CURNEDEST)
    );
    assert_eq!(
        ver_find_file_w(in_app_without_app_dir),
        outcome(b"", SYSTEM, 0)
    );
}

#[test]
fn shared_file_branch_without_filename_reports_no_lookup() {
    let no_filename = VerFindFileInput {
        filename_present: false,
        file_in_system_dir: true,
        current_file_exists: true,
        current_file_exclusive_open_succeeds: false,
        ..input(VFFF_ISSHAREDFILE)
    };
    assert_eq!(ver_find_file_a(no_filename), outcome(b"", SYSTEM, 0));
    assert_eq!(ver_find_file_w(no_filename), outcome(b"", SYSTEM, 0));
}

/// The non-shared branch, with an app directory.
#[test]
fn non_shared_branch_searches_app_then_windows_then_system() {
    let in_app = VerFindFileInput {
        file_in_app_dir: true,
        ..input(0)
    };
    assert_eq!(ver_find_file_a(in_app), outcome(APP, APP, 0));
    assert_eq!(ver_find_file_w(in_app), outcome(APP, APP, 0));

    let in_windows = VerFindFileInput {
        file_in_windows_dir: true,
        ..input(0)
    };
    assert_eq!(
        ver_find_file_a(in_windows),
        outcome(WINDOWS, APP, VFF_CURNEDEST)
    );
    assert_eq!(
        ver_find_file_w(in_windows),
        outcome(WINDOWS, APP, VFF_CURNEDEST)
    );

    let in_system = VerFindFileInput {
        file_in_system_dir: true,
        ..input(0)
    };
    assert_eq!(
        ver_find_file_a(in_system),
        outcome(SYSTEM, APP, VFF_CURNEDEST)
    );
    assert_eq!(
        ver_find_file_w(in_system),
        outcome(SYSTEM, APP, VFF_CURNEDEST)
    );

    let in_windows_and_system = VerFindFileInput {
        file_in_windows_dir: true,
        file_in_system_dir: true,
        ..input(0)
    };
    assert_eq!(
        ver_find_file_w(in_windows_and_system),
        outcome(WINDOWS, APP, VFF_CURNEDEST)
    );
}

#[test]
fn non_shared_branch_with_file_nowhere_keeps_empty_current_dir() {
    let nowhere = not_found(input(0));

    assert_eq!(ver_find_file_a(nowhere), outcome(b"", APP, VFF_CURNEDEST));
    assert_eq!(ver_find_file_w(nowhere), outcome(b"", APP, VFF_FILEINUSE));
}

/// `VerFindFileA` with an absent or empty `app_dir` checks `SearchPathA` for
/// `VFF_CURNEDEST`. `VerFindFileW` has no such check.
#[test]
fn non_shared_branch_without_app_dir_uses_search_path_for_curnedest() {
    let on_search_path = not_found(VerFindFileInput {
        app_dir: None,
        file_on_search_path: true,
        ..input(0)
    });
    assert_eq!(
        ver_find_file_a(on_search_path),
        outcome(b"", b"", VFF_CURNEDEST)
    );
    assert_eq!(
        ver_find_file_w(on_search_path),
        outcome(b"", b"", VFF_FILEINUSE)
    );

    let empty_app_dir_on_search_path = VerFindFileInput {
        app_dir: Some(b""),
        file_on_search_path: true,
        ..input(0)
    };
    assert_eq!(
        ver_find_file_a(empty_app_dir_on_search_path),
        outcome(b"", b"", VFF_CURNEDEST)
    );

    let empty_app_dir_in_cwd = VerFindFileInput {
        app_dir: Some(b""),
        file_in_app_dir: true,
        ..input(0)
    };
    assert_eq!(ver_find_file_a(empty_app_dir_in_cwd), outcome(b"", b"", 0));
    assert_eq!(ver_find_file_w(empty_app_dir_in_cwd), outcome(b"", b"", 0));

    let no_app_dir_in_windows = VerFindFileInput {
        app_dir: None,
        file_in_windows_dir: true,
        ..input(0)
    };
    assert_eq!(
        ver_find_file_a(no_app_dir_in_windows),
        outcome(WINDOWS, b"", 0)
    );
    assert_eq!(
        ver_find_file_w(no_app_dir_in_windows),
        outcome(WINDOWS, b"", VFF_CURNEDEST)
    );
}

#[test]
fn search_path_result_is_ignored_when_app_dir_is_set() {
    let app_has_file = VerFindFileInput {
        file_in_app_dir: true,
        file_on_search_path: true,
        ..input(0)
    };
    assert_eq!(ver_find_file_a(app_has_file), outcome(APP, APP, 0));
}

#[test]
fn file_in_use_requires_filename_and_existing_locked_file_for_a() {
    let locked_in_app = VerFindFileInput {
        file_in_app_dir: true,
        current_file_exclusive_open_succeeds: false,
        ..input(0)
    };
    assert_eq!(
        ver_find_file_a(locked_in_app),
        outcome(APP, APP, VFF_FILEINUSE)
    );
    assert_eq!(
        ver_find_file_w(locked_in_app),
        outcome(APP, APP, VFF_FILEINUSE)
    );

    let unlocked = VerFindFileInput {
        current_file_exclusive_open_succeeds: true,
        ..locked_in_app
    };
    assert_eq!(ver_find_file_a(unlocked), outcome(APP, APP, 0));
    assert_eq!(ver_find_file_w(unlocked), outcome(APP, APP, 0));

    let no_filename = VerFindFileInput {
        filename_present: false,
        ..locked_in_app
    };
    assert_eq!(ver_find_file_a(no_filename), outcome(b"", APP, 0));
    assert_eq!(ver_find_file_w(no_filename), outcome(b"", APP, 0));
}

/// `VerFindFileW` sets `VFF_FILEINUSE` when `file_existsW(curdir, filename, TRUE)` is
/// false. A missing file also makes that false, so a missing file is reported as in
/// use. `VerFindFileA` sets the flag only for a file that exists and is locked.
#[test]
fn wide_file_in_use_also_covers_missing_file_while_ansi_does_not() {
    let missing = not_found(input(0));
    assert_eq!(ver_find_file_a(missing), outcome(b"", APP, VFF_CURNEDEST));
    assert_eq!(ver_find_file_w(missing), outcome(b"", APP, VFF_FILEINUSE));

    let missing_shared = not_found(input(VFFF_ISSHAREDFILE));
    assert_eq!(
        ver_find_file_a(missing_shared),
        outcome(b"", SYSTEM, VFF_CURNEDEST)
    );
    assert_eq!(
        ver_find_file_w(missing_shared),
        outcome(b"", SYSTEM, VFF_FILEINUSE)
    );

    let missing_without_filename = VerFindFileInput {
        filename_present: false,
        ..missing
    };
    assert_eq!(
        ver_find_file_w(missing_without_filename),
        outcome(b"", APP, 0)
    );
}

#[test]
fn shared_locked_file_in_system_dir_is_in_use_for_both_exports() {
    let locked_shared = VerFindFileInput {
        file_in_system_dir: true,
        current_file_exclusive_open_succeeds: false,
        ..input(VFFF_ISSHAREDFILE)
    };
    assert_eq!(
        ver_find_file_a(locked_shared),
        outcome(SYSTEM, SYSTEM, VFF_FILEINUSE)
    );
    assert_eq!(
        ver_find_file_w(locked_shared),
        outcome(SYSTEM, SYSTEM, VFF_FILEINUSE)
    );
}
