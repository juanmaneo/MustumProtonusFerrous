//! Integration tests for `mpf_ntdll::directory`.
//!
//! Tests named `test_nt_directory_*` port one case from Wine's
//! `dlls/ntdll/tests/directory.c`. Tests named `ours_*` check behaviour of the
//! port that no Wine case reaches.
//!
//! Wine's cases run against real directories. This port feeds the names to
//! [`DirCache`] directly, so the file-system setup in the Wine test becomes a
//! fixed list of names (`TEST_FILES`).
//!
//! # Skipped Wine cases
//!
//! - `set_up_*` and `tear_down_*` (`directory.c` lines 94-158, 877-903 and
//!   972-1010). They create and remove real temporary files.
//! - `test_flags_NtQueryDirectoryFile` (lines 185-268). It opens real handles
//!   and duplicates them. The `read_directory` helper stands in for the
//!   handle. The tally checks at lines 259-266 are reproduced by
//!   `test_nt_directory_no_mask_lists_all_names`.
//! - The file attribute checks in `tally_test_file` (lines 170-180). They read
//!   real file attributes.
//! - Short-name and file-position checks (lines 625-645 and 707-875). They need
//!   the 8.3 names and the file positions of a real file system.
//! - `test_directory_sort` on a real system directory (the `sysdir` open at
//!   lines 290-300). Its order check is ported with a fixed name list.
//! - `test_NtQueryDirectoryFile_classes` (lines 348-468) runs one real syscall
//!   per class. Supported directory classes are checked through the model. The
//!   class-29 status-block alternatives and first-ULONG sentinel check from the
//!   shared loop (lines 397-412), along with its exact status/size row (454-457),
//!   are ported in `ours_directory_file_object_id_length_status`. Classes 32 and
//!   33 are covered only for their size-first invalid-class results.
//! - `test_redirection` (lines 1228-1362), `test_info_classes` (lines
//!   1394-1711), `init_reparse_custom` and `NtSetEaFile`. They need real
//!   reparse points, redirection and extended attributes.
//!
//! # Deviations from Wine
//!
//! - Line 1106 is guarded in C by `!winetest_platform_is_wine`, so Wine skips
//!   it. The row is kept in `test_nt_directory_mask_change_sequence`, and the
//!   row's comment says so.
//! - The 8.3 mask at line 686 is replaced by `longfilename.tmp`, because the
//!   test names are fixed and have no 8.3 short names.
//! - The size-first invalid-class statuses for classes 29, 32 and 33 are
//!   ported. Class 29 also checks the shared output behavior, limited to the
//!   first ULONG that Wine asserts.

use mpf_ntdll::directory::{
    Case, DirCache, DirEntry, DirInfoClass, DirQuery, DirectoryError, IoStatusBlockOutput,
};
use mpf_ntdll::ntstatus::{
    NtStatus, STATUS_BUFFER_OVERFLOW, STATUS_INFO_LENGTH_MISMATCH, STATUS_INVALID_INFO_CLASS,
    STATUS_INVALID_PARAMETER, STATUS_NO_MORE_FILES, STATUS_NO_SUCH_FILE, STATUS_SUCCESS,
};

/// The names of the Wine test directory, in the order the port indexes them.
/// Index 9 is `.` and index 10 is `..`. Both are listed by the model itself.
const TEST_FILES: [&str; 18] = [
    "longfilename.tmp",
    "n.tmp",
    "h.tmp",
    "s.tmp",
    "d.tmp",
    "\u{e9}a.tmp",
    "\u{c9}b.tmp",
    "ea.tmp",
    "ea",
    ".",
    "..",
    "ea.tmp.tmp",
    ".a",
    ".a.a",
    "a.",
    "..a",
    ".aa",
    "a..",
];

/// The listing order of `TEST_FILES`, as the sort test expects it.
const SORTED_NAMES: [&str; 18] = [
    ".",
    "..",
    "..a",
    ".a",
    ".a.a",
    ".aa",
    "a.",
    "a..",
    "d.tmp",
    "ea",
    "ea.tmp",
    "ea.tmp.tmp",
    "h.tmp",
    "longfilename.tmp",
    "n.tmp",
    "s.tmp",
    "\u{e9}a.tmp",
    "\u{c9}b.tmp",
];

/// `(single_entry, restart_scan)` pairs, which the Wine test runs in turn.
const COMBOS: [(bool, bool); 4] = [(false, true), (false, false), (true, true), (true, false)];

/// Indices of `TEST_FILES` that Wine uses as a per-file mask. The dot names are
/// left out, because `.` and `..` are listed as well.
const PER_FILE_INDICES: [usize; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 11, 14, 17];

/// `(raw class, class, fixed size, minimum buffer)` for the supported classes.
const CLASSES: [(u32, DirInfoClass, usize, usize); 8] = [
    (1, DirInfoClass::Directory, 64, 72),
    (2, DirInfoClass::Full, 68, 72),
    (3, DirInfoClass::Both, 94, 96),
    (12, DirInfoClass::Names, 12, 16),
    (37, DirInfoClass::IdBoth, 104, 112),
    (38, DirInfoClass::IdFull, 80, 88),
    (50, DirInfoClass::IdGlobalTx, 92, 96),
    (63, DirInfoClass::IdExtdBoth, 114, 120),
];

/// Expected tallies for `mask` in `test_nt_directory_mask_matrix`, one row per
/// mask, in `TEST_FILES` order. A row of zeros means `NoSuchFile`.
const MASK_MATRIX: &[(&str, [usize; 18])] = &[
    ("*.", [0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 1, 0, 0, 1]),
    (
        "*. ",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        "* .",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        " *.",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        "*.*",
        [1, 1, 1, 1, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1],
    ),
    (
        "* *",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        "*.**",
        [1, 1, 1, 1, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1],
    ),
    ("*", [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]),
    ("**", [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]),
    ("?", [0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0]),
    ("?.", [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]),
    (
        "?..",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
    ),
    ("??", [0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 1, 0, 0, 0]),
    (
        "??.",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
    ),
    (
        "??.???",
        [0, 0, 0, 0, 0, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    ("<", [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 0, 1, 0, 1, 1, 1, 1]),
    (
        "*<a",
        [0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 1, 0, 1, 1, 0],
    ),
    ("<.", [0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 1, 0, 0, 1]),
    (
        "<..",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
    ),
    (
        "<.\"",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 1, 0, 0, 1],
    ),
    (".<", [0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 1, 0, 0, 0, 1, 0]),
    (
        "..<",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0],
    ),
    (
        "..*",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0],
    ),
    (
        "*..*",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1],
    ),
    (
        "*..",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
    ),
    (
        "..?",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0],
    ),
    (
        "..\"",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    ("\"", [0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0]),
    (
        "\"\"",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        "\"\"\"",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        "a.<",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 1],
    ),
    (
        "ea.tmp.tmp<",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0],
    ),
    (
        "<tmp",
        [1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0],
    ),
    (
        "<.tmp",
        [1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0],
    ),
    (
        "<name.tmp",
        [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        "<nam<tmp",
        [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        "<name.<",
        [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        "<name<",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        "<\"",
        [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 0, 1, 0, 1, 1, 1, 1],
    ),
    (
        "*\"",
        [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
    ),
    (
        "*\"tmp\"tmp\"",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0],
    ),
    (
        "n\"tmp",
        [0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        "ea\"",
        [0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        "\"a",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0],
    ),
    (
        "\"\"a",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0],
    ),
    (
        "e\"a",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        "*\"tmp",
        [1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0],
    ),
    (
        "<.<",
        [1, 1, 1, 1, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1],
    ),
    (
        "<\"<",
        [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
    ),
    (
        "<\"<\"",
        [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
    ),
    (
        "<\"<.",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
    ),
    (
        "<.<\"",
        [1, 1, 1, 1, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1],
    ),
    ("<<", [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]),
    ("<a", [0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 1, 0, 1, 0, 0]),
    ("*a", [0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 1, 0, 1, 1, 0]),
    (
        "<aa",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0],
    ),
    (
        "<.a",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 1, 0, 0],
    ),
    (
        "<..a",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0],
    ),
    (
        "<.<.<",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 1, 0, 1],
    ),
    (
        ".<.<",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 0],
    ),
    (
        "<<.<",
        [1, 1, 1, 1, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1],
    ),
    (
        "<.<<",
        [1, 1, 1, 1, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1],
    ),
    (
        "<<<",
        [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
    ),
    (
        "< ..",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        "< .",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        "<\"\"",
        [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 0, 1, 0, 1, 1, 1, 1],
    ),
    (">", [0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0]),
    (">.", [0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 1, 0, 0, 0]),
    (
        ">..",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
    ),
    (">>", [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 0, 0, 0, 1, 0, 0, 0]),
    (
        ">>.",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 1, 0, 0, 0],
    ),
    (
        ">>>",
        [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 0, 0, 0, 1, 0, 0, 0],
    ),
    (
        ">>.>>>",
        [0, 1, 1, 1, 1, 1, 1, 1, 0, 1, 1, 0, 1, 0, 1, 0, 1, 1],
    ),
    (
        ">.>",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 1, 0, 1, 0, 0, 1],
    ),
    (
        ">>.tmp",
        [0, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        ">>tmp",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
    (
        ">>>tmp",
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ),
];

/// One `NtQueryDirectoryFile` call in the mask-change sequence.
struct Step {
    /// The C line of the call in `directory.c`.
    line: u32,
    /// Index of the cache: 0 is h1, 1 is h2, 2 is h3 and 3 is h4.
    handle: usize,
    restart: bool,
    mask: Option<&'static str>,
    status: NtStatus,
    /// The first name to check, when the call returns one.
    first: Option<&'static str>,
}

const fn step(
    line: u32,
    handle: usize,
    restart: bool,
    mask: Option<&'static str>,
    status: NtStatus,
    first: Option<&'static str>,
) -> Step {
    Step {
        line,
        handle,
        restart,
        mask,
        status,
        first,
    }
}

/// The mask-change sequence of `test_NtQueryDirectoryFile_change_mask`. The
/// `""` masks are `Some("")`, and `NULL` is `None`.
const MASK_STEPS: [Step; 34] = [
    step(
        1105,
        0,
        true,
        Some("a-file.h"),
        STATUS_SUCCESS,
        Some("a-file.h"),
    ),
    // Wine skips this step on a real Wine platform (see the module doc).
    step(
        1106,
        0,
        true,
        Some("not-a-file.h"),
        STATUS_NO_MORE_FILES,
        None,
    ),
    step(
        1119,
        1,
        true,
        Some("not-a-file.h"),
        STATUS_NO_SUCH_FILE,
        None,
    ),
    step(1121, 1, false, Some("a-file.h"), STATUS_NO_MORE_FILES, None),
    step(
        1123,
        0,
        true,
        Some("a-file.h"),
        STATUS_SUCCESS,
        Some("a-file.h"),
    ),
    step(
        1128,
        0,
        true,
        Some("a-file.h"),
        STATUS_SUCCESS,
        Some("a-file.h"),
    ),
    step(
        1129,
        0,
        true,
        Some("another-file.h"),
        STATUS_SUCCESS,
        Some("another-file.h"),
    ),
    step(
        1130,
        0,
        true,
        Some("not-a-file.h"),
        STATUS_NO_MORE_FILES,
        None,
    ),
    step(
        1132,
        0,
        true,
        Some("a-file.h"),
        STATUS_SUCCESS,
        Some("a-file.h"),
    ),
    step(
        1133,
        0,
        false,
        Some("not-a-file.h"),
        STATUS_NO_MORE_FILES,
        None,
    ),
    step(
        1135,
        0,
        true,
        Some("a-file.h"),
        STATUS_SUCCESS,
        Some("a-file.h"),
    ),
    step(
        1136,
        0,
        false,
        Some("another-file.h"),
        STATUS_NO_MORE_FILES,
        None,
    ),
    step(1139, 0, true, Some("*.h"), STATUS_SUCCESS, None),
    step(1140, 0, false, Some("not-a-file.h"), STATUS_SUCCESS, None),
    step(
        1141,
        0,
        true,
        Some("not-a-file.h"),
        STATUS_NO_MORE_FILES,
        None,
    ),
    step(
        1145,
        0,
        true,
        Some("not-a-file.h"),
        STATUS_NO_MORE_FILES,
        None,
    ),
    step(1146, 0, true, None, STATUS_NO_MORE_FILES, None),
    step(1147, 0, false, None, STATUS_NO_MORE_FILES, None),
    step(1148, 0, true, None, STATUS_NO_MORE_FILES, None),
    step(1152, 0, true, Some("*.h"), STATUS_SUCCESS, None),
    step(1153, 0, true, None, STATUS_SUCCESS, None),
    step(1154, 0, false, None, STATUS_SUCCESS, None),
    step(1155, 0, true, None, STATUS_SUCCESS, None),
    step(
        1159,
        0,
        true,
        Some("not-a-file.h"),
        STATUS_NO_MORE_FILES,
        None,
    ),
    step(1160, 0, true, Some(""), STATUS_NO_MORE_FILES, None),
    step(1161, 0, false, Some(""), STATUS_NO_MORE_FILES, None),
    step(1165, 0, true, Some("*.h"), STATUS_SUCCESS, None),
    step(1166, 0, true, Some(""), STATUS_SUCCESS, None),
    step(1167, 0, false, Some(""), STATUS_SUCCESS, None),
    step(1174, 2, true, None, STATUS_SUCCESS, None),
    step(1175, 2, false, None, STATUS_SUCCESS, None),
    step(1176, 2, true, None, STATUS_SUCCESS, None),
    step(1184, 3, true, Some(""), STATUS_SUCCESS, None),
    step(1185, 3, false, Some(""), STATUS_SUCCESS, None),
];

/// The UTF-16 units of `text`, without a NUL.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// The 16 names of `TEST_FILES` that are not dot names. The query adds `.` and
/// `..` itself.
fn source_16() -> Vec<Vec<u16>> {
    TEST_FILES
        .iter()
        .filter(|name| **name != "." && **name != "..")
        .map(|name| wide(name))
        .collect()
}

/// The NTSTATUS of a query result, whether it succeeded or failed.
fn status_of(result: &Result<DirQuery, DirectoryError>) -> NtStatus {
    match result {
        Ok(query) => query.status(),
        Err(error) => error.status(),
    }
}

/// The names of the entries of `query`, in order.
fn entry_names(query: &DirQuery) -> Vec<Vec<u16>> {
    query
        .entries
        .iter()
        .map(|entry| entry.name.clone())
        .collect()
}

/// Reads a whole directory the way the Wine test does. It issues the first
/// query with `mask` and `restart`, then continues with a dummy mask until the
/// listing is exhausted. The continuation does not restart.
fn read_directory(
    cache: &mut DirCache,
    source: &[Vec<u16>],
    mask: Option<&[u16]>,
    class: DirInfoClass,
    buffer_len: usize,
    single_entry: bool,
    restart: bool,
) -> Result<Vec<Vec<u16>>, DirectoryError> {
    let first = cache.query(source, mask, class, buffer_len, single_entry, restart)?;
    let dummy = wide("dummy");
    let mut names = entry_names(&first);
    loop {
        match cache.query(source, Some(&dummy), class, buffer_len, single_entry, false) {
            Ok(page) => names.extend(entry_names(&page)),
            Err(DirectoryError::NoMoreFiles) => return Ok(names),
            Err(error) => return Err(error),
        }
    }
}

/// Counts how often each `TEST_FILES` name appears in `names`.
fn tally(names: &[Vec<u16>]) -> [usize; 18] {
    let mut counts = [0; 18];
    for name in names {
        let index = TEST_FILES
            .iter()
            .position(|file| wide(file) == *name)
            .expect("every listed name should be one of the test files");
        counts[index] += 1;
    }
    counts
}

#[test]
fn test_nt_directory_sort_order() {
    let mut cache = DirCache::new(Case::Insensitive);
    let names = read_directory(
        &mut cache,
        &source_16(),
        None,
        DirInfoClass::Both,
        8192,
        false,
        true,
    )
    .expect("an unmasked query should list the directory");
    let expected: Vec<Vec<u16>> = SORTED_NAMES.iter().map(|name| wide(name)).collect();
    assert_eq!(names, expected, "the listing should be in sorted order");
}

#[test]
fn test_nt_directory_no_mask_lists_all_names() {
    for (single, restart) in COMBOS {
        let mut cache = DirCache::new(Case::Insensitive);
        let names = read_directory(
            &mut cache,
            &source_16(),
            None,
            DirInfoClass::Both,
            8192,
            single,
            restart,
        )
        .expect("an unmasked query should list the directory");
        assert_eq!(
            tally(&names),
            [1; 18],
            "single={single} restart={restart}: every name should be listed once"
        );
    }
}

#[test]
fn test_nt_directory_per_file_mask() {
    for index in PER_FILE_INDICES {
        let mask = wide(TEST_FILES[index]);
        for (single, restart) in COMBOS {
            let mut cache = DirCache::new(Case::Insensitive);
            let names = read_directory(
                &mut cache,
                &source_16(),
                Some(&mask),
                DirInfoClass::Both,
                8192,
                single,
                restart,
            )
            .expect("a mask that names a file should list that file");
            assert_eq!(
                names,
                vec![mask.clone()],
                "mask {:?} single={single} restart={restart}: only that file should be listed",
                TEST_FILES[index]
            );
        }
    }
}

#[test]
fn test_nt_directory_mask_matrix() {
    for &(pattern, expected) in MASK_MATRIX {
        let mut cache = DirCache::new(Case::Insensitive);
        let mask = wide(pattern);
        let result = read_directory(
            &mut cache,
            &source_16(),
            Some(&mask),
            DirInfoClass::Both,
            606,
            false,
            true,
        );
        if expected.iter().all(|&count| count == 0) {
            assert_eq!(
                result,
                Err(DirectoryError::NoSuchFile),
                "mask {pattern:?} should match no file"
            );
        } else {
            let names = result.expect("a mask that matches should list files");
            assert_eq!(tally(&names), expected, "mask {pattern:?}");
        }
    }
}

#[test]
fn test_nt_directory_case_insensitive_mask() {
    let mut cache = DirCache::new(Case::Insensitive);
    let names = read_directory(
        &mut cache,
        &[wide("TesT")],
        Some(&wide("test")),
        DirInfoClass::Both,
        606,
        true,
        false,
    )
    .expect("a case-insensitive mask should match the name");
    assert_eq!(names, vec![wide("TesT")], "the name should keep its case");
}

/// `FileObjectIdInformation` from `include/winternl.h`.
const FILE_OBJECT_ID_CLASS: u32 = 29;
/// `sizeof(FILE_OBJECTID_INFORMATION)` from `include/winternl.h`.
const FILE_OBJECT_ID_INFORMATION_SIZE: usize =
    std::mem::size_of::<i64>() + 4 * std::mem::size_of::<[u8; 16]>();
/// Raw `FILE_INFORMATION_CLASS` value for `FileQuotaInformation`.
const FILE_QUOTA_CLASS: u32 = 32;
/// `sizeof(FILE_QUOTA_INFORMATION)` from Wine's `include/winternl.h` on x86 and x64.
const FILE_QUOTA_INFORMATION_SIZE: usize = 56;
/// Raw `FILE_INFORMATION_CLASS` value for `FileReparsePointInformation`.
const FILE_REPARSE_POINT_CLASS: u32 = 33;
/// `sizeof(FILE_REPARSE_POINT_INFORMATION)` from Wine's `include/winternl.h` on x86 and x64.
const FILE_REPARSE_POINT_INFORMATION_SIZE: usize = 16;

#[test]
fn ours_directory_file_object_id_length_status() {
    let mut cache = DirCache::new(Case::Insensitive);

    for buffer_len in [
        0_usize,
        FILE_OBJECT_ID_INFORMATION_SIZE - 1,
        FILE_OBJECT_ID_INFORMATION_SIZE + 1,
    ] {
        let result = cache.query_raw(&[], None, FILE_OBJECT_ID_CLASS, buffer_len, false, true);
        assert_eq!(
            result,
            Err(DirectoryError::InfoLengthMismatch),
            "a {buffer_len}-byte class-29 buffer should fail its exact-size check"
        );
        assert_eq!(
            result
                .expect_err("a non-exact class-29 length should fail")
                .status(),
            STATUS_INFO_LENGTH_MISMATCH,
            "Wine returns STATUS_INFO_LENGTH_MISMATCH before rejecting class 29"
        );
    }

    let mut output_buffer = [0x55; FILE_OBJECT_ID_INFORMATION_SIZE];
    let query_status = cache
        .query_raw_file_object_id(&mut output_buffer)
        .expect_err("class 29 is not a supported directory output");
    assert_eq!(
        query_status.status, STATUS_INVALID_INFO_CLASS,
        "Wine returns STATUS_INVALID_INFO_CLASS at the exact structure size"
    );
    assert_eq!(
        query_status.bytes_written, 0,
        "the class-29 rejection should not write directory data"
    );
    assert!(
        matches!(
            query_status.io_status_block,
            IoStatusBlockOutput::Unchanged | IoStatusBlockOutput::Updated { .. }
        ),
        "the output should be one of Wine's permitted status-block results"
    );
    if let IoStatusBlockOutput::Updated {
        status: io_status,
        information,
    } = query_status.io_status_block
    {
        assert_eq!(
            io_status, query_status.status,
            "Wine permits the status block to copy the returned status"
        );
        assert_eq!(
            information, 0,
            "Wine permits return information to be zero when the status block is updated"
        );
    }
    assert_eq!(
        &output_buffer[..std::mem::size_of::<u32>()],
        &[0x55; std::mem::size_of::<u32>()],
        "Wine leaves data[0] at its sentinel for the class-29 rejection"
    );
}

#[test]
fn ours_directory_file_quota_length_status() {
    let mut cache = DirCache::new(Case::Insensitive);

    for buffer_len in [
        0_usize,
        FILE_QUOTA_INFORMATION_SIZE - 1,
        FILE_QUOTA_INFORMATION_SIZE + 1,
    ] {
        let result = cache.query_raw(&[], None, FILE_QUOTA_CLASS, buffer_len, false, true);
        assert_eq!(
            result,
            Err(DirectoryError::InfoLengthMismatch),
            "a {buffer_len}-byte class-32 buffer should fail its exact-size check"
        );
        assert_eq!(
            result
                .expect_err("a non-exact class-32 length should fail")
                .status(),
            STATUS_INFO_LENGTH_MISMATCH,
            "Wine returns STATUS_INFO_LENGTH_MISMATCH before rejecting class 32"
        );
    }

    let result = cache.query_raw(
        &[],
        None,
        FILE_QUOTA_CLASS,
        FILE_QUOTA_INFORMATION_SIZE,
        false,
        true,
    );
    assert_eq!(
        result,
        Err(DirectoryError::InvalidInfoClass),
        "an exact-size class-32 query should be rejected as non-directory information"
    );
    assert_eq!(
        result
            .expect_err("class 32 is not a supported directory output")
            .status(),
        STATUS_INVALID_INFO_CLASS,
        "Wine returns STATUS_INVALID_INFO_CLASS at the exact structure size"
    );
}

#[test]
fn ours_directory_file_reparse_point_length_status() {
    let mut cache = DirCache::new(Case::Insensitive);

    for buffer_len in [
        0_usize,
        FILE_REPARSE_POINT_INFORMATION_SIZE - 1,
        FILE_REPARSE_POINT_INFORMATION_SIZE + 1,
    ] {
        let result = cache.query_raw(&[], None, FILE_REPARSE_POINT_CLASS, buffer_len, false, true);
        assert_eq!(
            result,
            Err(DirectoryError::InfoLengthMismatch),
            "a {buffer_len}-byte class-33 buffer should fail its exact-size check"
        );
        assert_eq!(
            result
                .expect_err("a non-exact class-33 length should fail")
                .status(),
            STATUS_INFO_LENGTH_MISMATCH,
            "Wine returns STATUS_INFO_LENGTH_MISMATCH before rejecting class 33"
        );
    }

    let result = cache.query_raw(
        &[],
        None,
        FILE_REPARSE_POINT_CLASS,
        FILE_REPARSE_POINT_INFORMATION_SIZE,
        false,
        true,
    );
    assert_eq!(
        result,
        Err(DirectoryError::InvalidInfoClass),
        "an exact-size class-33 query should be rejected as non-directory information"
    );
    assert_eq!(
        result
            .expect_err("class 33 is not a supported directory output")
            .status(),
        STATUS_INVALID_INFO_CLASS,
        "Wine returns STATUS_INVALID_INFO_CLASS at the exact structure size"
    );
}

#[test]
fn ours_directory_query_raw_rejects_unknown_classes() {
    let mut cache = DirCache::new(Case::Insensitive);
    assert_eq!(
        cache.query_raw(&[], None, 0, 0, false, true),
        Err(DirectoryError::InvalidInfoClass),
        "unknown raw information classes should remain invalid"
    );
}

#[test]
fn ours_directory_query_raw_delegates_supported_classes() {
    let mut cache = DirCache::new(Case::Insensitive);
    assert_eq!(
        cache.query_raw(&[], None, 1, 0, false, true),
        Err(DirectoryError::InfoLengthMismatch),
        "a supported raw class should use the existing minimum-length check"
    );
}

#[test]
fn test_nt_directory_class_mapping() {
    for raw in 0..84 {
        // Classes 29, 32 and 33 have raw length checks tested separately.
        if [29, 32, 33].contains(&raw) {
            continue;
        }
        match CLASSES.iter().find(|entry| entry.0 == raw) {
            Some(&(_, class, _, _)) => assert_eq!(
                DirInfoClass::from_raw(raw),
                Ok(class),
                "raw class {raw} should map to a directory class"
            ),
            None => assert_eq!(
                DirInfoClass::from_raw(raw),
                Err(DirectoryError::InvalidInfoClass),
                "raw class {raw} should be rejected"
            ),
        }
    }
}

#[test]
fn test_nt_directory_class_sizes() {
    for (raw, class, fixed, min) in CLASSES {
        assert_eq!(DirInfoClass::from_raw(raw), Ok(class));
        assert_eq!(
            class.fixed_size(),
            fixed,
            "{class:?}: the fixed part should end at the name"
        );
        assert_eq!(
            class.min_buffer_len(),
            min,
            "{class:?}: one unit of name should fit in the minimum buffer"
        );
    }
}

#[test]
fn test_nt_directory_class_length_mismatch() {
    for (_, class, _, min) in CLASSES {
        for buffer_len in 0..min {
            let mut cache = DirCache::new(Case::Sensitive);
            assert_eq!(
                cache.query(&source_16(), None, class, buffer_len, false, true),
                Err(DirectoryError::InfoLengthMismatch),
                "{class:?} with buffer {buffer_len} should be rejected"
            );
        }
    }
}

#[test]
fn test_nt_directory_class_min_buffer_truncates() {
    for (_, class, _, min) in CLASSES {
        let mut cache = DirCache::new(Case::Insensitive);
        let mask = wide("longfilename.tmp");
        let query = cache
            .query(&source_16(), Some(&mask), class, min, true, true)
            .expect("a buffer of the class minimum should hold one truncated entry");
        assert_eq!(
            query.status(),
            STATUS_BUFFER_OVERFLOW,
            "{class:?}: a name longer than the room should overflow"
        );
        assert_eq!(
            query.information, min,
            "{class:?}: the whole buffer is used"
        );
        assert_eq!(
            query.entries.len(),
            1,
            "{class:?}: one entry should be returned"
        );
        let entry = query
            .entries
            .first()
            .expect("the truncated entry should be present");
        assert_eq!(
            entry.placement.offset, 0,
            "{class:?}: the entry starts at 0"
        );
    }
}

#[test]
fn test_nt_directory_long_name_info() {
    let mut cache = DirCache::new(Case::Insensitive);
    let mask = wide("longfilename.tmp");
    let query = cache
        .query(
            &source_16(),
            Some(&mask),
            DirInfoClass::Both,
            606,
            true,
            false,
        )
        .expect("the long name should be listed");
    assert_eq!(query.status(), STATUS_SUCCESS, "the name should fit");
    assert_eq!(query.information, 126, "the header and the 16-unit name");
    assert_eq!(entry_names(&query), vec![wide("longfilename.tmp")]);
}

#[test]
fn test_nt_directory_overflow_shape() {
    let mut cache = DirCache::new(Case::Insensitive);
    let mask = wide("longfilename.tmp");
    let query = cache
        .query(
            &source_16(),
            Some(&mask),
            DirInfoClass::Both,
            96,
            true,
            true,
        )
        .expect("a 96-byte buffer should hold a truncated entry");
    assert_eq!(query.status(), STATUS_BUFFER_OVERFLOW);
    assert_eq!(query.information, 96, "the whole buffer is used");
    let entry = query
        .entries
        .first()
        .expect("the truncated entry should be present");
    assert_eq!(entry.placement.offset, 0);
    assert_eq!(
        entry.placement.name_bytes, 2,
        "only one unit of the 16-unit name fits"
    );
}

#[test]
fn test_nt_directory_mask_change_sequence() {
    let source = vec![wide("a-file.h"), wide("another-file.h")];
    let mut caches: [DirCache; 4] = std::array::from_fn(|_| DirCache::new(Case::Insensitive));
    for step in MASK_STEPS {
        let mask = step.mask.map(wide);
        let result = caches[step.handle].query(
            &source,
            mask.as_deref(),
            DirInfoClass::Directory,
            584,
            true,
            step.restart,
        );
        assert_eq!(
            status_of(&result),
            step.status,
            "C line {}: wrong status",
            step.line
        );
        if let Some(first) = step.first {
            let query = result.expect("the call should return a name");
            let entry: &DirEntry = query
                .entries
                .first()
                .expect("the call should return one entry");
            assert_eq!(
                entry.name,
                wide(first),
                "C line {}: wrong first name",
                step.line
            );
        }
    }
}

#[test]
fn ours_latin1_fold_only_insensitive() {
    let source = vec![wide("\u{c9}A.TMP")];
    let mask = wide("\u{e9}a.tmp");
    let mut insensitive = DirCache::new(Case::Insensitive);
    let names = read_directory(
        &mut insensitive,
        &source,
        Some(&mask),
        DirInfoClass::Both,
        606,
        false,
        true,
    )
    .expect("the insensitive mask should match the name");
    assert_eq!(names, vec![wide("\u{c9}A.TMP")]);

    let mut sensitive = DirCache::new(Case::Sensitive);
    assert_eq!(
        sensitive.query(&source, Some(&mask), DirInfoClass::Both, 606, false, true),
        Err(DirectoryError::NoSuchFile),
        "the sensitive mask should not match"
    );
}

/// A name that is not a legal 8.3 name is also listed by its short name. The
/// short name has a `~` after its first four characters, so `*~*` lists
/// `longfilename.tmp` but not `n.tmp`, which is a legal 8.3 name.
#[test]
fn ours_short_name_listed_by_tilde_mask() {
    let source = vec![wide("longfilename.tmp"), wide("n.tmp")];
    let mut cache = DirCache::new(Case::Insensitive);
    let names = read_directory(
        &mut cache,
        &source,
        Some(&wide("*~*")),
        DirInfoClass::Both,
        606,
        false,
        true,
    )
    .expect("the short name should match the mask");
    assert_eq!(names, vec![wide("longfilename.tmp")]);
}

#[test]
fn ours_extensionless_long_name_is_listed_by_its_short_name() {
    let source_names = vec![wide("longfilename"), wide("short")];
    let mut cache = DirCache::new(Case::Insensitive);
    let names = read_directory(
        &mut cache,
        &source_names,
        Some(&wide("*~*")),
        DirInfoClass::Both,
        606,
        false,
        true,
    )
    .expect("the generated short name should match the tilde mask");
    assert_eq!(
        names,
        vec![wide("longfilename")],
        "the long extensionless name should match while the legal short name does not"
    );
}

#[test]
fn ours_all_dot_name_is_listed_by_its_generated_short_name() {
    let source_names = vec![wide("..."), wide("normal")];
    let mut cache = DirCache::new(Case::Insensitive);
    let names = read_directory(
        &mut cache,
        &source_names,
        Some(&wide("*~*")),
        DirInfoClass::Both,
        606,
        false,
        true,
    )
    .expect("the all-dot name should match its generated short name");
    assert_eq!(
        names,
        vec![wide("...")],
        "an all-dot long name should still be discoverable by its short name"
    );
}

/// The short names are `LONG~TIZ.TMP` for `longfilename.tmp` and `EATM~4FH.TMP`
/// for `ea.tmp.tmp`: four characters from before the last dot, `~`, a hash,
/// then the first three characters of the extension. They were computed from
/// `hash_short_file_name` outside this port.
#[test]
fn ours_short_name_exact_form() {
    let source = vec![wide("longfilename.tmp"), wide("ea.tmp.tmp")];
    for (short, long) in [
        ("LONG~TIZ.TMP", "longfilename.tmp"),
        ("EATM~4FH.TMP", "ea.tmp.tmp"),
    ] {
        let mut loop_cache = DirCache::new(Case::Sensitive);
        let names = read_directory(
            &mut loop_cache,
            &source,
            Some(&wide(short)),
            DirInfoClass::Both,
            606,
            false,
            true,
        )
        .expect("the exact short name should match its long name");
        assert_eq!(names, vec![wide(long)], "mask {short:?}");
    }

    let mut miss_cache = DirCache::new(Case::Sensitive);
    assert_eq!(
        miss_cache.query(
            &source,
            Some(&wide("LONG~TIZ.TMX")),
            DirInfoClass::Both,
            606,
            false,
            true,
        ),
        Err(DirectoryError::NoSuchFile),
        "a near miss of the short name should not match"
    );
}

/// The short name is upper-cased before the mask is tried, so a case-sensitive
/// mask matches it only in upper case.
#[test]
fn ours_short_name_is_upper_cased_for_sensitive_masks() {
    let source = vec![wide("longfilename.tmp")];
    let mut lower_cache = DirCache::new(Case::Sensitive);
    assert_eq!(
        lower_cache.query(
            &source,
            Some(&wide("*~*.tmp")),
            DirInfoClass::Both,
            606,
            false,
            true,
        ),
        Err(DirectoryError::NoSuchFile),
        "a lower-case extension should not match the upper-cased short name"
    );

    let mut upper_cache = DirCache::new(Case::Sensitive);
    let names = read_directory(
        &mut upper_cache,
        &source,
        Some(&wide("*~*.TMP")),
        DirInfoClass::Both,
        606,
        false,
        true,
    )
    .expect("an upper-case extension should match the short name");
    assert_eq!(names, vec![wide("longfilename.tmp")]);
}

#[test]
fn ours_sharp_s_keeps_unit() {
    let source = vec![wide("\u{df}")];
    let mask = wide("SS");
    let mut cache = DirCache::new(Case::Insensitive);
    assert_eq!(
        cache.query(&source, Some(&mask), DirInfoClass::Both, 606, false, true),
        Err(DirectoryError::NoSuchFile),
        "sharp s folds to one unit, so it does not match SS"
    );
}

#[test]
fn ours_unpaired_surrogate_compares_exactly() {
    let source = vec![vec![0xD800]];
    let mut matching = DirCache::new(Case::Insensitive);
    let names = read_directory(
        &mut matching,
        &source,
        Some(&[0xD800]),
        DirInfoClass::Both,
        606,
        false,
        true,
    )
    .expect("the same surrogate unit should match");
    assert_eq!(names, vec![vec![0xD800]]);

    let mut other = DirCache::new(Case::Insensitive);
    assert_eq!(
        other.query(
            &source,
            Some(&[0xD801]),
            DirInfoClass::Both,
            606,
            false,
            true
        ),
        Err(DirectoryError::NoSuchFile),
        "a different surrogate unit should not match"
    );
}

#[test]
fn ours_empty_mask_is_no_filter() {
    let mut cache = DirCache::new(Case::Insensitive);
    let names = read_directory(
        &mut cache,
        &source_16(),
        Some(&[]),
        DirInfoClass::Both,
        8192,
        false,
        true,
    )
    .expect("an empty mask should list the directory");
    assert_eq!(tally(&names), [1; 18]);
}

#[test]
fn ours_dotdot_matches_as_dot() {
    let mut cache = DirCache::new(Case::Insensitive);
    let names = read_directory(
        &mut cache,
        &source_16(),
        Some(&wide(".")),
        DirInfoClass::Both,
        8192,
        false,
        true,
    )
    .expect("the dot mask should list the dot names");
    assert_eq!(names, vec![wide("."), wide("..")]);
}

#[test]
fn ours_tie_break_is_case_sensitive() {
    let source = vec![wide("a"), wide("A")];
    let mut cache = DirCache::new(Case::Insensitive);
    let names = read_directory(
        &mut cache,
        &source,
        None,
        DirInfoClass::Both,
        8192,
        false,
        true,
    )
    .expect("an unmasked query should list the directory");
    assert_eq!(
        names,
        vec![wide("."), wide(".."), wide("A"), wide("a")],
        "names that differ only in case should sort by code unit"
    );
}

#[test]
fn ours_empty_source_lists_dots() {
    let mut cache = DirCache::new(Case::Insensitive);
    let names = read_directory(&mut cache, &[], None, DirInfoClass::Both, 8192, false, true)
        .expect("the dot names should always be listed");
    assert_eq!(names, vec![wide("."), wide("..")]);
}

#[test]
fn ours_single_entry_resumes_and_restart_rewinds() {
    let source = vec![wide("a")];
    let mut cache = DirCache::new(Case::Insensitive);
    let first = cache
        .query(&source, None, DirInfoClass::Both, 8192, true, true)
        .expect("the first entry should be listed");
    assert_eq!(entry_names(&first), vec![wide(".")]);
    let second = cache
        .query(&source, None, DirInfoClass::Both, 8192, true, false)
        .expect("the second entry should resume the listing");
    assert_eq!(entry_names(&second), vec![wide("..")]);
    let rewound = cache
        .query(&source, None, DirInfoClass::Both, 8192, true, true)
        .expect("a restart should list the first entry again");
    assert_eq!(entry_names(&rewound), vec![wide(".")]);
}

#[test]
fn ours_cached_listing_ignores_mask_without_restart() {
    let source = vec![wide("a"), wide("b")];
    let mut cache = DirCache::new(Case::Insensitive);
    let first = cache
        .query(
            &source,
            Some(&wide("a")),
            DirInfoClass::Both,
            606,
            true,
            true,
        )
        .expect("the mask should list a");
    assert_eq!(entry_names(&first), vec![wide("a")]);
    assert_eq!(
        cache.query(
            &source,
            Some(&wide("b")),
            DirInfoClass::Both,
            606,
            true,
            false
        ),
        Err(DirectoryError::NoMoreFiles),
        "without a restart the cached listing keeps its mask"
    );
}

#[test]
fn ours_restart_rebuild_empty_is_no_more_files() {
    let source = vec![wide("a")];
    let mut cache = DirCache::new(Case::Insensitive);
    cache
        .query(
            &source,
            Some(&wide("a")),
            DirInfoClass::Both,
            606,
            true,
            true,
        )
        .expect("the mask should list a");
    assert_eq!(
        cache.query(
            &source,
            Some(&wide("b")),
            DirInfoClass::Both,
            606,
            true,
            true
        ),
        Err(DirectoryError::NoMoreFiles),
        "a rebuild on a handle that is not fresh should report no more files"
    );
}

#[test]
fn ours_fresh_no_match_is_no_such_file() {
    let source = vec![wide("a")];
    let mut cache = DirCache::new(Case::Insensitive);
    assert_eq!(
        cache.query(
            &source,
            Some(&wide("b")),
            DirInfoClass::Both,
            606,
            true,
            true
        ),
        Err(DirectoryError::NoSuchFile),
        "a fresh handle with no match should report no such file"
    );
}

#[test]
fn ours_buffer_too_large_boundary() {
    let source = source_16();
    let mut too_big = DirCache::new(Case::Insensitive);
    assert_eq!(
        too_big.query(&source, None, DirInfoClass::Both, usize::MAX, false, true),
        Err(DirectoryError::BufferTooLarge),
        "usize::MAX should be refused"
    );

    let mut just_over = DirCache::new(Case::Insensitive);
    let over = isize::MAX.cast_unsigned() + 1;
    assert_eq!(
        just_over.query(&source, None, DirInfoClass::Both, over, false, true),
        Err(DirectoryError::BufferTooLarge),
        "a length one above isize::MAX should be refused"
    );

    let mut at_limit = DirCache::new(Case::Insensitive);
    let query = at_limit
        .query(
            &source,
            None,
            DirInfoClass::Directory,
            isize::MAX.cast_unsigned(),
            false,
            true,
        )
        .expect("isize::MAX is the largest accepted buffer");
    assert_eq!(
        query.entries.len(),
        18,
        "every name should fit in one query"
    );
    assert_eq!(query.status(), STATUS_SUCCESS);
}

#[test]
fn ours_from_raw_rejects_unlisted() {
    for raw in [0, 4, 84] {
        assert_eq!(
            DirInfoClass::from_raw(raw),
            Err(DirectoryError::InvalidInfoClass),
            "raw class {raw} is not a directory class"
        );
    }
}

#[test]
fn ours_directory_error_status_and_text() {
    let cases = [
        (
            DirectoryError::InvalidInfoClass,
            STATUS_INVALID_INFO_CLASS,
            "invalid directory information class",
        ),
        (
            DirectoryError::InfoLengthMismatch,
            STATUS_INFO_LENGTH_MISMATCH,
            "buffer length does not match the information class",
        ),
        (
            DirectoryError::NoSuchFile,
            STATUS_NO_SUCH_FILE,
            "no file matches the mask",
        ),
        (
            DirectoryError::NoMoreFiles,
            STATUS_NO_MORE_FILES,
            "no more files",
        ),
        (
            DirectoryError::BufferTooLarge,
            STATUS_INVALID_PARAMETER,
            "buffer is larger than an allocation can be",
        ),
    ];
    for (error, status, text) in cases {
        assert_eq!(error.status(), status, "{error:?}: wrong status");
        assert_eq!(error.to_string(), text, "{error:?}: wrong text");
    }
}

#[test]
fn ours_query_status_success_and_overflow() {
    let plain = DirQuery {
        entries: Vec::new(),
        information: 0,
        truncated: false,
    };
    assert_eq!(plain.status(), STATUS_SUCCESS);
    let cut = DirQuery {
        entries: Vec::new(),
        information: 0,
        truncated: true,
    };
    assert_eq!(cut.status(), STATUS_BUFFER_OVERFLOW);
}

#[test]
fn ours_names_class_dot_then_dotdot() {
    let mut cache = DirCache::new(Case::Insensitive);
    let first = cache
        .query(&[], None, DirInfoClass::Names, 16, false, true)
        .expect("a 16-byte buffer should hold the first dot name");
    assert_eq!(entry_names(&first), vec![wide(".")]);
    assert_eq!(first.information, 14, "12 bytes of header and 2 of name");
    let second = cache
        .query(&[], None, DirInfoClass::Names, 16, false, false)
        .expect("the second dot name should follow");
    assert_eq!(entry_names(&second), vec![wide("..")]);
    assert_eq!(second.information, 16, "the second name is 4 bytes");

    let mut wider = DirCache::new(Case::Insensitive);
    let only_dot = wider
        .query(&[], None, DirInfoClass::Names, 30, false, true)
        .expect("a 30-byte buffer should hold the first dot name");
    assert_eq!(
        entry_names(&only_dot),
        vec![wide(".")],
        "the second dot name does not fit in 30 bytes"
    );
    let then_dotdot = wider
        .query(&[], None, DirInfoClass::Names, 30, false, false)
        .expect("the second dot name should be listed next");
    assert_eq!(entry_names(&then_dotdot), vec![wide("..")]);
}

#[test]
fn ours_truncated_entry_is_consumed() {
    let mut cache = DirCache::new(Case::Insensitive);
    let mask = wide("longfilename.tmp");
    let first = cache
        .query(
            &source_16(),
            Some(&mask),
            DirInfoClass::Names,
            16,
            false,
            true,
        )
        .expect("the truncated name should be returned");
    assert_eq!(first.status(), STATUS_BUFFER_OVERFLOW);
    assert_eq!(first.entries.len(), 1, "only one entry is returned");
    assert_eq!(
        cache.query(
            &source_16(),
            Some(&mask),
            DirInfoClass::Names,
            16,
            false,
            false
        ),
        Err(DirectoryError::NoMoreFiles),
        "a truncated entry is consumed and not returned again"
    );
}
