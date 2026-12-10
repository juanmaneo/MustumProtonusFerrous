//! Integration tests for `mpf_ntdll::atom`.
//!
//! Tests named `test_nt_atom_*` port one case from Wine's
//! `dlls/ntdll/tests/atom.c`. Tests named `ours_*` check behaviour of
//! `dlls/ntdll/atom.c` that the Wine test does not reach.
//!
//! # Skipped Wine cases
//!
//! - The `RtlCreateAtomTable` signature check (`*(DWORD *)table == 'Atom'`,
//!   line 109). It reads the C table layout, which the owned table does not
//!   have.
//! - `RtlCreateAtomTable` with a non-NULL `ret_table` (`atom.c` line 260). The
//!   owned table has no out-parameter.
//! - `RtlAtomTestThread` and its `CreateThread` path (lines 53-88 and 135-137).
//!   The owned table cannot be shared between threads. The thread's checks are
//!   repeated on the calling thread in the `test_nt_atom_*` tests.
//! - `test_Global` (lines 460-502). It uses the process-wide table through
//!   `NtAddAtom`, `NtQueryInformationAtom` and `NtDeleteAtom`.
//! - `GetDesktopWindow()` in `START_TEST` (line 508). It only prepares the
//!   Win32 global table.
//!
//! # Deviations from Wine
//!
//! - `(PWSTR)49152` (line 285) expects `STATUS_ACCESS_VIOLATION`, which Wine
//!   marks `todo_wine`. The C code returns `STATUS_INVALID_PARAMETER`, and the
//!   port follows the C code.

use mpf_ntdll::atom::{
    rtl_destroy_atom_table, rtl_empty_atom_table, AtomError, AtomInfo, AtomName, AtomTable,
    AtomTableEmptyMode, RtlAtom, MAXINTATOM,
};
use mpf_ntdll::ntstatus::{
    STATUS_BUFFER_TOO_SMALL, STATUS_INVALID_HANDLE, STATUS_INVALID_PARAMETER, STATUS_NO_MEMORY,
    STATUS_OBJECT_NAME_INVALID, STATUS_OBJECT_NAME_NOT_FOUND, STATUS_SUCCESS, STATUS_WAS_LOCKED,
};

const TEST_ATOM_1: &str = "Hello World";
const TEST_ATOM_1_CAP: &str = "HELLO WORLD";
const TEST_ATOM_1_LOW: &str = "hello world";
const TEST_ATOM_2: &str = "Hello World2";
const TEST_ATOM_3: &str = "Hello World3";

/// The UTF-16 units of `text`, without a NUL.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// Adds `name` to a new table and checks the result. A success is deleted
/// again, so each call starts from an empty table.
fn check_add(name: AtomName<'_>, expected: Result<RtlAtom, AtomError>) {
    let mut table = AtomTable::new(37);
    let result = table.add(name);
    assert_eq!(result, expected);
    if let Ok(atom) = result {
        assert_eq!(table.delete(atom), Ok(()));
    }
}

/// Queries `atom` with a 64-unit buffer and returns its counts and name.
fn query_full(table: &AtomTable, atom: RtlAtom) -> (AtomInfo, String) {
    let mut buf = [0_u16; 64];
    let info = table
        .query(atom, Some(&mut buf[..]))
        .expect("atom is in use");
    let units = &buf[..info.name_len / 2];
    (
        info,
        String::from_utf16(units).expect("name is valid UTF-16"),
    )
}

#[test]
fn test_nt_atom_create_table_size_zero_is_usable() {
    // Size 0 is replaced by the default bucket count, as `RtlCreateAtomTable`
    // does.
    let mut table = AtomTable::new(0);
    let atom = table
        .add(AtomName::Str(&wide(TEST_ATOM_1)))
        .expect("table with the default bucket count accepts a name");
    assert_eq!(table.delete(atom), Ok(()));
}

#[test]
fn test_nt_atom_destroy_null_table_returns_invalid_parameter() {
    assert_eq!(
        rtl_destroy_atom_table(None),
        STATUS_INVALID_PARAMETER,
        "destroying a null table should return STATUS_INVALID_PARAMETER",
    );
}

#[test]
fn test_nt_atom_destroy_empty_table_succeeds() {
    assert_eq!(
        rtl_destroy_atom_table(Some(AtomTable::new(0))),
        STATUS_SUCCESS,
        "destroying a valid empty table should return STATUS_SUCCESS",
    );
}

#[test]
fn test_nt_atom_destroy_populated_table_drops_pinned_and_unpinned_atoms() {
    let mut table = AtomTable::new(37);
    let pinned_atom = table
        .add(AtomName::Str(&wide(TEST_ATOM_1)))
        .expect("add pinned atom before destroying the table");
    table.pin(pinned_atom);
    let unpinned_atom = table
        .add(AtomName::Str(&wide(TEST_ATOM_2)))
        .expect("add unpinned atom before destroying the table");

    assert_ne!(
        pinned_atom, unpinned_atom,
        "fixture atoms should be distinct"
    );
    assert_eq!(
        rtl_destroy_atom_table(Some(table)),
        STATUS_SUCCESS,
        "destroying a table with pinned and unpinned atoms should succeed",
    );
}

#[test]
fn test_nt_atom_add_lookup_case_insensitive() {
    let mut table = AtomTable::new(37);
    let atom1 = table
        .add(AtomName::Str(&wide(TEST_ATOM_1)))
        .expect("add first name");
    assert_eq!(
        table.lookup(AtomName::Str(&wide(TEST_ATOM_1_CAP))),
        Ok(atom1)
    );
    assert_eq!(
        table.lookup(AtomName::Str(&wide(TEST_ATOM_1_LOW))),
        Ok(atom1)
    );
}

#[test]
fn test_nt_atom_add_empty_name_invalid() {
    let mut table = AtomTable::new(37);
    assert_eq!(
        table.add(AtomName::Str(&[0])),
        Err(AtomError::ObjectNameInvalid)
    );
    assert_eq!(
        table.add(AtomName::Str(&[])),
        Err(AtomError::ObjectNameInvalid)
    );
}

#[test]
fn test_nt_atom_lookup_existing_name() {
    let mut table = AtomTable::new(37);
    let atom1 = table
        .add(AtomName::Str(&wide(TEST_ATOM_1)))
        .expect("add first name");
    assert_eq!(table.lookup(AtomName::Str(&wide(TEST_ATOM_1))), Ok(atom1));
}

#[test]
fn test_nt_atom_pinned_query_reports_counts_and_name() {
    let mut table = AtomTable::new(37);
    table
        .add(AtomName::Str(&wide(TEST_ATOM_1)))
        .expect("add first name");
    let atom2 = table
        .add(AtomName::Str(&wide(TEST_ATOM_2)))
        .expect("add second name");
    table.pin(atom2);

    let mut buf = [0_u16; 64];
    let info = table
        .query(atom2, Some(&mut buf[..]))
        .expect("query pinned atom");
    assert_eq!(
        info,
        AtomInfo {
            ref_count: 1,
            pin_count: 1,
            name_len: 24,
        }
    );
    assert_eq!(&buf[..12], wide(TEST_ATOM_2).as_slice());
    assert_eq!(buf[12], 0);
}

#[test]
fn test_nt_atom_empty_null_table_returns_invalid_parameter() {
    assert_eq!(
        rtl_empty_atom_table(None, AtomTableEmptyMode::KeepPinned),
        STATUS_INVALID_PARAMETER,
        "emptying a null table should return STATUS_INVALID_PARAMETER",
    );
}

#[test]
fn test_nt_atom_empty_empty_table_succeeds() {
    let mut table = AtomTable::new(0);
    assert_eq!(
        rtl_empty_atom_table(Some(&mut table), AtomTableEmptyMode::KeepPinned),
        STATUS_SUCCESS,
        "emptying a valid empty table should return STATUS_SUCCESS",
    );
}

#[test]
fn test_nt_atom_empty_keeps_pinned_atom() {
    let mut table = AtomTable::new(37);
    table
        .add(AtomName::Str(&wide(TEST_ATOM_1)))
        .expect("add first name");
    let atom2 = table
        .add(AtomName::Str(&wide(TEST_ATOM_2)))
        .expect("add second name");
    table.pin(atom2);

    assert_eq!(
        rtl_empty_atom_table(Some(&mut table), AtomTableEmptyMode::KeepPinned),
        STATUS_SUCCESS,
        "emptying a table while keeping pinned atoms should succeed",
    );

    let (info, name) = query_full(&table, atom2);
    assert_eq!(
        info,
        AtomInfo {
            ref_count: 1,
            pin_count: 1,
            name_len: 24,
        }
    );
    assert_eq!(name, TEST_ATOM_2);
    assert_eq!(table.lookup(AtomName::Str(&wide(TEST_ATOM_2))), Ok(atom2));
    assert_eq!(
        table.lookup(AtomName::Str(&wide(TEST_ATOM_1))),
        Err(AtomError::ObjectNameNotFound)
    );
}

#[test]
fn test_nt_atom_query_truncates_to_small_buffer() {
    let mut table = AtomTable::new(37);
    let atom2 = table
        .add(AtomName::Str(&wide(TEST_ATOM_2)))
        .expect("add second name");

    let mut buf = [0x1337_u16; 5];
    let info = table
        .query(atom2, Some(&mut buf[..4]))
        .expect("query into a 4-unit buffer");
    assert_eq!(info.name_len, 6);
    assert_eq!(&buf[..3], wide("Hel").as_slice());
    assert_eq!(buf[3], 0);
    assert_eq!(buf[4], 0x1337);
}

#[test]
fn test_nt_atom_query_truncates_by_one_unit() {
    let mut table = AtomTable::new(37);
    let atom2 = table
        .add(AtomName::Str(&wide(TEST_ATOM_2)))
        .expect("add second name");

    let mut buf = [u16::from(b'.'); 13];
    let info = table
        .query(atom2, Some(&mut buf[..12]))
        .expect("query into a 12-unit buffer");
    assert_eq!(info.name_len, 22);
    assert_eq!(&buf[..11], wide(TEST_ATOM_1).as_slice());
    assert_eq!(buf[11], 0);
    assert_eq!(buf[12], u16::from(b'.'));
}

#[test]
fn test_nt_atom_query_zero_length_buffer_too_small() {
    let mut table = AtomTable::new(37);
    let atom1 = table
        .add(AtomName::Str(&wide(TEST_ATOM_1)))
        .expect("add first name");
    assert_eq!(
        table.query(atom1, Some(&mut [])),
        Err(AtomError::BufferTooSmall {
            required_len: 22,
            ref_count: 1,
            pin_count: 0,
        })
    );
    assert_eq!(
        AtomError::BufferTooSmall {
            required_len: 22,
            ref_count: 1,
            pin_count: 0,
        }
        .status(),
        STATUS_BUFFER_TOO_SMALL
    );
}

#[test]
fn test_nt_atom_delete_unpinned_name() {
    let mut table = AtomTable::new(37);
    assert_eq!(
        table.lookup(AtomName::Str(&wide(TEST_ATOM_1))),
        Err(AtomError::ObjectNameNotFound)
    );
    let atom1 = table
        .add(AtomName::Str(&wide(TEST_ATOM_1)))
        .expect("add first name");
    assert_eq!(table.lookup(AtomName::Str(&wide(TEST_ATOM_1))), Ok(atom1));
    assert_eq!(table.delete(atom1), Ok(()));
    assert_eq!(
        table.lookup(AtomName::Str(&wide(TEST_ATOM_1))),
        Err(AtomError::ObjectNameNotFound)
    );
}

#[test]
fn test_nt_atom_lookup_empty_table_not_found() {
    let table = AtomTable::new(37);
    assert_eq!(
        table.lookup(AtomName::Str(&wide(TEST_ATOM_1))),
        Err(AtomError::ObjectNameNotFound)
    );
}

#[test]
fn test_nt_atom_pinned_delete_was_locked() {
    let mut table = AtomTable::new(37);
    let atom1 = table
        .add(AtomName::Str(&wide(TEST_ATOM_1)))
        .expect("add first name");
    assert_eq!(
        table.add(AtomName::Str(&wide(TEST_ATOM_1))),
        Ok(atom1),
        "adding the same name should increment its reference count"
    );
    table.pin(atom1);
    assert_eq!(
        table.query(atom1, Some(&mut [])),
        Err(AtomError::BufferTooSmall {
            required_len: 22,
            ref_count: 2,
            pin_count: 1,
        })
    );
    assert_eq!(table.lookup(AtomName::Str(&wide(TEST_ATOM_1))), Ok(atom1));

    let err = table
        .delete(atom1)
        .expect_err("pinned atom cannot be deleted");
    assert_eq!(err, AtomError::WasLocked);
    assert_eq!(err.status(), STATUS_WAS_LOCKED);
    assert_eq!(table.lookup(AtomName::Str(&wide(TEST_ATOM_1))), Ok(atom1));
}

#[test]
fn test_nt_atom_empty_delete_pinned_removes_pinned() {
    let mut table = AtomTable::new(37);
    let atom2 = table
        .add(AtomName::Str(&wide(TEST_ATOM_2)))
        .expect("add second name");
    table.pin(atom2);
    table
        .add(AtomName::Str(&wide(TEST_ATOM_3)))
        .expect("add third name");

    assert_eq!(
        rtl_empty_atom_table(Some(&mut table), AtomTableEmptyMode::DeletePinned),
        STATUS_SUCCESS,
        "emptying a table and deleting pinned atoms should succeed",
    );

    assert_eq!(
        table.lookup(AtomName::Str(&wide(TEST_ATOM_2))),
        Err(AtomError::ObjectNameNotFound)
    );
    assert_eq!(
        table.lookup(AtomName::Str(&wide(TEST_ATOM_3))),
        Err(AtomError::ObjectNameNotFound)
    );
}

#[test]
fn test_nt_atom_integer_range_add_lookup_pin() {
    let mut table = AtomTable::new(37);
    for value in 1..MAXINTATOM {
        assert_eq!(table.add(AtomName::Integer(value)), Ok(value));
        assert_eq!(table.lookup(AtomName::Integer(value)), Ok(value));
        table.pin(value);
    }
}

#[test]
fn test_nt_atom_integer_range_above_bfff_rejected() {
    let mut table = AtomTable::new(37);
    for value in MAXINTATOM..=u16::MAX {
        assert_eq!(
            table.add(AtomName::Integer(value)),
            Err(AtomError::InvalidParameter)
        );
    }
}

#[test]
fn test_nt_atom_integer_zero_rejected() {
    let mut table = AtomTable::new(37);
    assert_eq!(
        table.add(AtomName::Integer(0)),
        Err(AtomError::InvalidParameter)
    );
}

#[test]
fn test_nt_atom_integer_query_reports_hash_name() {
    let mut table = AtomTable::new(37);
    assert_eq!(table.lookup(AtomName::Integer(123)), Ok(123));
    assert_eq!(table.add(AtomName::Str(&wide("#132"))), Ok(132));
    assert_eq!(table.add(AtomName::Str(&wide("#234z"))), Ok(MAXINTATOM));
    assert_eq!(table.add(AtomName::Integer(123)), Ok(123));
    assert_eq!(table.add(AtomName::Integer(123)), Ok(123));

    let (info, name) = query_full(&table, 123);
    assert_eq!(
        info,
        AtomInfo {
            ref_count: 1,
            pin_count: 1,
            name_len: 8,
        }
    );
    assert_eq!(name, "#123");

    table.pin(123);
    table.pin(123);
    let counts = table
        .query(123, None)
        .expect("integer atom is always in use");
    assert_eq!((counts.ref_count, counts.pin_count), (1, 1));
}

#[test]
fn test_nt_atom_integer_query_range_and_bounds() {
    let table = AtomTable::new(37);
    assert_eq!(table.query(0, None), Err(AtomError::InvalidParameter));

    let one = table.query(1, None).expect("atom 1 is an integer atom");
    assert_eq!((one.ref_count, one.pin_count), (1, 1));

    let top = table
        .query(0xBFFF, None)
        .expect("atom 0xBFFF is an integer atom");
    assert_eq!((top.ref_count, top.pin_count), (1, 1));

    assert_eq!(table.query(MAXINTATOM, None), Err(AtomError::InvalidHandle));
}

#[test]
fn test_nt_atom_integral_zero_and_empty() {
    check_add(AtomName::Integer(0), Err(AtomError::InvalidParameter));
    check_add(AtomName::Str(&wide("#")), Ok(MAXINTATOM));
    check_add(AtomName::Str(&wide("0")), Ok(MAXINTATOM));
    check_add(AtomName::Str(&wide("#0")), Err(AtomError::InvalidParameter));
    check_add(
        AtomName::Str(&wide("#0000")),
        Err(AtomError::InvalidParameter),
    );
    check_add(AtomName::Str(&wide("0x0")), Ok(MAXINTATOM));
}

#[test]
fn test_nt_atom_integral_one() {
    check_add(AtomName::Integer(1), Ok(1));
    check_add(AtomName::Str(&wide("1")), Ok(MAXINTATOM));
    check_add(AtomName::Str(&wide("#1")), Ok(1));
    check_add(AtomName::Str(&wide("0x1")), Ok(MAXINTATOM));
    check_add(AtomName::Str(&wide("#01")), Ok(1));
    check_add(AtomName::Str(&wide("#00001")), Ok(1));
    check_add(
        AtomName::Str(&wide(&format!("#{}1", "0".repeat(279)))),
        Ok(1),
    );
}

#[test]
fn test_nt_atom_integral_numbers() {
    check_add(AtomName::Integer(123), Ok(123));
    check_add(AtomName::Str(&wide("123")), Ok(MAXINTATOM));
    check_add(AtomName::Str(&wide("#123")), Ok(123));
    check_add(AtomName::Str(&wide("#0123")), Ok(123));
    check_add(AtomName::Str(&wide("#0000123")), Ok(123));
    check_add(AtomName::Str(&wide("#7b")), Ok(MAXINTATOM));
    check_add(AtomName::Str(&wide("#0x7b")), Ok(MAXINTATOM));
    check_add(AtomName::Str(&wide("# 123")), Ok(MAXINTATOM));
    check_add(AtomName::Str(&wide("#+123")), Ok(MAXINTATOM));
    check_add(AtomName::Integer(49151), Ok(49151));
    check_add(AtomName::Str(&wide("#49151")), Ok(49151));
    check_add(AtomName::Str(&wide("#0xbfff")), Ok(MAXINTATOM));
}

#[test]
fn test_nt_atom_integral_upper_bound() {
    // Wine's test expects `STATUS_ACCESS_VIOLATION` for `(PWSTR)49152` and marks
    // it `todo_wine`. The C code returns `STATUS_INVALID_PARAMETER`.
    check_add(AtomName::Integer(49152), Err(AtomError::InvalidParameter));
    check_add(
        AtomName::Str(&wide("#49152")),
        Err(AtomError::InvalidParameter),
    );
    check_add(AtomName::Str(&wide("#c000")), Ok(MAXINTATOM));
    check_add(AtomName::Str(&wide("#0xc000")), Ok(MAXINTATOM));
}

#[test]
fn test_nt_atom_integral_long_names() {
    check_add(AtomName::Str(&wide(&"0".repeat(255))), Ok(MAXINTATOM));
    check_add(
        AtomName::Str(&wide(&"0".repeat(256))),
        Err(AtomError::InvalidParameter),
    );
}

#[test]
fn test_nt_atom_ref_count_three_adds_pin_thrice() {
    let mut table = AtomTable::new(37);
    let atom = table
        .add(AtomName::Str(&wide(TEST_ATOM_1)))
        .expect("add first name");
    assert_eq!(table.add(AtomName::Str(&wide(TEST_ATOM_1))), Ok(atom));
    assert_eq!(table.add(AtomName::Str(&wide(TEST_ATOM_1))), Ok(atom));

    let before = table.query(atom, None).expect("atom is in use");
    assert_eq!((before.ref_count, before.pin_count), (3, 0));

    table.pin(atom);
    table.pin(atom);
    table.pin(atom);

    let after = table.query(atom, None).expect("atom is in use");
    assert_eq!((after.ref_count, after.pin_count), (3, 1));
}

#[test]
fn ours_lookup_propagates_invalid_name_errors() {
    let table = AtomTable::new(37);
    assert_eq!(
        table.lookup(AtomName::Str(&[])),
        Err(AtomError::ObjectNameInvalid),
        "an empty string lookup should be rejected before searching the table"
    );
    assert_eq!(
        table.lookup(AtomName::Integer(0)),
        Err(AtomError::InvalidParameter),
        "integer atom zero should be rejected during name classification"
    );
    let overlong_name = wide(&"x".repeat(256));
    assert_eq!(
        table.lookup(AtomName::Str(&overlong_name)),
        Err(AtomError::InvalidParameter),
        "a string lookup longer than 255 UTF-16 units should be rejected"
    );
}

#[test]
fn ours_delete_from_shared_bucket_keeps_the_other_name() {
    let mut table = AtomTable::new(4);
    // With four buckets, the one-unit names `a` and `e` share a bucket.
    let atom_a = table.add(AtomName::Str(&wide("a"))).expect("add a");
    let atom_e = table.add(AtomName::Str(&wide("e"))).expect("add e");

    assert_eq!(
        table.lookup(AtomName::Str(&wide("a"))),
        Ok(atom_a),
        "a lookup should find the older entry in the shared bucket"
    );
    assert_eq!(table.delete(atom_e), Ok(()), "deleting e should succeed");
    assert_eq!(
        table.lookup(AtomName::Str(&wide("a"))),
        Ok(atom_a),
        "removing e should preserve the other entry in its bucket"
    );
    assert_eq!(
        table.lookup(AtomName::Str(&wide("e"))),
        Err(AtomError::ObjectNameNotFound),
        "the deleted name should no longer be found in the shared bucket"
    );
}

#[test]
fn ours_delete_decrements_refcount_before_release() {
    let mut table = AtomTable::new(37);
    let atom = table
        .add(AtomName::Str(&wide(TEST_ATOM_1)))
        .expect("add first name");
    assert_eq!(table.add(AtomName::Str(&wide(TEST_ATOM_1))), Ok(atom));

    let counts = table.query(atom, None).expect("atom is in use");
    assert_eq!(counts.ref_count, 2);

    assert_eq!(table.delete(atom), Ok(()));
    let counts = table.query(atom, None).expect("one reference is left");
    assert_eq!(counts.ref_count, 1);
    assert_eq!(table.lookup(AtomName::Str(&wide(TEST_ATOM_1))), Ok(atom));

    assert_eq!(table.delete(atom), Ok(()));
    assert_eq!(
        table.lookup(AtomName::Str(&wide(TEST_ATOM_1))),
        Err(AtomError::ObjectNameNotFound)
    );
}

#[test]
fn ours_delete_zero_and_unused_handles() {
    let mut table = AtomTable::new(37);
    assert_eq!(table.delete(0), Err(AtomError::InvalidHandle));
    assert_eq!(table.delete(MAXINTATOM), Err(AtomError::InvalidHandle));
    assert_eq!(table.delete(1), Ok(()));
}

#[test]
fn ours_fold_special_cases() {
    // The fold keeps a case mapping only when it maps back to the input. This
    // matches `remove_linguistic_mappings` in Wine's `tools/make_unicode`. The
    // cases below come from that rule, not from Wine's test file.
    let mut table = AtomTable::new(37);

    // U+0131 upper-cases to `I`, but `I` lower-cases to `i`, not U+0131.
    table.add(AtomName::Str(&wide("ı"))).expect("add dotless i");
    assert_eq!(
        table.lookup(AtomName::Str(&wide("I"))),
        Err(AtomError::ObjectNameNotFound)
    );

    // U+1E9E is its own upper case, so it stays distinct from U+00DF.
    table.add(AtomName::Str(&wide("ß"))).expect("add sharp s");
    assert_eq!(
        table.lookup(AtomName::Str(&wide("ẞ"))),
        Err(AtomError::ObjectNameNotFound)
    );

    // U+017F upper-cases to `S`, but `S` lower-cases to `s`, not U+017F.
    table.add(AtomName::Str(&wide("ſ"))).expect("add long s");
    assert_eq!(
        table.lookup(AtomName::Str(&wide("S"))),
        Err(AtomError::ObjectNameNotFound)
    );

    // The title-case U+1F80 folds to U+1F88, as Wine's table does.
    let title = table
        .add(AtomName::Str(&wide("\u{1F80}")))
        .expect("add greek title-case letter");
    assert_eq!(table.lookup(AtomName::Str(&wide("\u{1F88}"))), Ok(title));

    // A plain accented letter folds as usual.
    let e_acute = table
        .add(AtomName::Str(&wide("é")))
        .expect("add e with acute");
    assert_eq!(table.lookup(AtomName::Str(&wide("É"))), Ok(e_acute));
}

#[test]
fn ours_handle_reuse_order_after_empty() {
    // In a 4-bucket table a single unit `u` goes to bucket `fold(u) % 4`:
    // `a` to 1, `b` to 2, `c` to 3 and `d` to 0. `empty` frees in bucket order,
    // and the free list is LIFO, so the next atoms are reused in reverse order.
    let mut table = AtomTable::new(4);
    for (name, atom) in [("a", 0xC000), ("b", 0xC001), ("c", 0xC002), ("d", 0xC003)] {
        assert_eq!(table.add(AtomName::Str(&wide(name))), Ok(atom));
    }

    table.empty(false);

    for (name, atom) in [("a", 0xC002), ("b", 0xC001), ("c", 0xC000), ("d", 0xC003)] {
        assert_eq!(table.add(AtomName::Str(&wide(name))), Ok(atom));
    }
}

#[test]
fn ours_empty_delete_pinned_handle_order() {
    // `e` shares bucket 1 with `a` and is newer, so it is listed first there.
    // Bucket 0 is freed first, then bucket 1 (`e`, `a`), then 2 and 3.
    let mut table = AtomTable::new(4);
    for (name, atom) in [
        ("a", 0xC000),
        ("b", 0xC001),
        ("c", 0xC002),
        ("d", 0xC003),
        ("e", 0xC004),
    ] {
        assert_eq!(table.add(AtomName::Str(&wide(name))), Ok(atom));
    }
    let e = table
        .lookup(AtomName::Str(&wide("e")))
        .expect("e was added");
    table.pin(e);

    table.empty(true);

    for (name, atom) in [
        ("a", 0xC002),
        ("b", 0xC001),
        ("c", 0xC000),
        ("d", 0xC004),
        ("e", 0xC003),
    ] {
        assert_eq!(table.add(AtomName::Str(&wide(name))), Ok(atom));
    }
}

#[test]
fn ours_table_capacity_no_memory() {
    let mut table = AtomTable::new(512);
    for index in 0..0x4000_u16 {
        let name = wide(&format!("n{index}"));
        assert_eq!(table.add(AtomName::Str(&name)), Ok(MAXINTATOM + index));
    }

    let full = table.add(AtomName::Str(&wide("overflow")));
    assert_eq!(full, Err(AtomError::NoMemory));
    assert_eq!(AtomError::NoMemory.status(), STATUS_NO_MEMORY);

    // An existing name still gains a reference when the table is full.
    assert_eq!(table.add(AtomName::Str(&wide("n0"))), Ok(MAXINTATOM));

    assert_eq!(table.delete(0xFFFF), Ok(()));
    assert_eq!(table.add(AtomName::Str(&wide("overflow"))), Ok(0xFFFF));
}

#[test]
fn ours_query_integer_name_truncated() {
    let table = AtomTable::new(37);
    let mut buf = [0_u16; 3];
    let info = table
        .query(123, Some(&mut buf[..]))
        .expect("integer atom is always in use");
    assert_eq!(
        info,
        AtomInfo {
            ref_count: 1,
            pin_count: 1,
            name_len: 4,
        }
    );
    assert_eq!(buf, [u16::from(b'#'), u16::from(b'1'), 0]);
}

#[test]
fn ours_str_reads_to_first_nul() {
    let mut table = AtomTable::new(37);
    let atom = table
        .add(AtomName::Str(&[0x41, 0, 0x42]))
        .expect("name before the NUL is valid");
    assert_eq!(table.lookup(AtomName::Str(&[0x41])), Ok(atom));
    assert_eq!(
        table.lookup(AtomName::Str(&[0x41, 0x42])),
        Err(AtomError::ObjectNameNotFound)
    );
}

#[test]
fn ours_query_no_buffer_reports_counts_only() {
    let mut table = AtomTable::new(37);
    let atom = table
        .add(AtomName::Str(&wide(TEST_ATOM_1)))
        .expect("add first name");
    assert_eq!(table.add(AtomName::Str(&wide(TEST_ATOM_1))), Ok(atom));

    let info = table.query(atom, None).expect("atom is in use");
    assert_eq!(
        info,
        AtomInfo {
            ref_count: 2,
            pin_count: 0,
            name_len: 0,
        }
    );
}

#[test]
fn ours_pin_unknown_atom_is_noop() {
    let mut table = AtomTable::new(37);
    table.pin(MAXINTATOM);
    table.pin(1);

    let atom = table
        .add(AtomName::Str(&wide(TEST_ATOM_1)))
        .expect("add first name");
    assert_eq!(atom, MAXINTATOM);
    let info = table.query(atom, None).expect("atom is in use");
    assert_eq!(info.pin_count, 0);
    assert_eq!(table.delete(atom), Ok(()));
}

#[test]
fn ours_error_status_values() {
    assert_eq!(
        AtomError::InvalidParameter.status(),
        STATUS_INVALID_PARAMETER
    );
    assert_eq!(
        AtomError::ObjectNameInvalid.status(),
        STATUS_OBJECT_NAME_INVALID
    );
    assert_eq!(
        AtomError::ObjectNameNotFound.status(),
        STATUS_OBJECT_NAME_NOT_FOUND
    );
    assert_eq!(AtomError::InvalidHandle.status(), STATUS_INVALID_HANDLE);
    assert_eq!(AtomError::WasLocked.status(), STATUS_WAS_LOCKED);
    assert_eq!(AtomError::NoMemory.status(), STATUS_NO_MEMORY);
    assert_eq!(
        AtomError::BufferTooSmall {
            required_len: 22,
            ref_count: 1,
            pin_count: 0,
        }
        .status(),
        STATUS_BUFFER_TOO_SMALL
    );

    let errors: [Box<dyn std::error::Error>; 7] = [
        Box::new(AtomError::InvalidParameter),
        Box::new(AtomError::ObjectNameInvalid),
        Box::new(AtomError::ObjectNameNotFound),
        Box::new(AtomError::InvalidHandle),
        Box::new(AtomError::WasLocked),
        Box::new(AtomError::NoMemory),
        Box::new(AtomError::BufferTooSmall {
            required_len: 22,
            ref_count: 1,
            pin_count: 0,
        }),
    ];
    for error in errors {
        assert!(!error.to_string().is_empty());
    }
}

#[test]
fn ours_fold_preserves_unpaired_surrogates() {
    let mut table = AtomTable::new(37);
    let unpaired = [0xd800];
    let surrogate_atom = table
        .add(AtomName::Str(&unpaired))
        .expect("an unpaired UTF-16 surrogate remains a valid atom name");
    assert_eq!(
        table.lookup(AtomName::Str(&unpaired)),
        Ok(surrogate_atom),
        "the same unpaired surrogate resolves to its atom"
    );
}

#[test]
fn ours_fold_handles_all_special_titlecase_mappings() {
    let mut table = AtomTable::new(37);
    for (lower, upper) in [
        ('\u{1fb3}', '\u{1fbc}'),
        ('\u{1fc3}', '\u{1fcc}'),
        ('\u{1ff3}', '\u{1ffc}'),
    ] {
        let atom = table
            .add(AtomName::Str(&wide(&lower.to_string())))
            .expect("a title-case Greek name is added");
        assert_eq!(
            table.lookup(AtomName::Str(&wide(&upper.to_string()))),
            Ok(atom),
            "title-case {lower} folds to {upper}"
        );
    }
}
