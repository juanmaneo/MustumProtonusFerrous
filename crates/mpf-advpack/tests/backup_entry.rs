use mpf_advpack::{backup_entry_operations, BackupEntryOperation};

#[test]
fn backup_entry_null_or_empty_list_is_a_successful_noop() {
    assert_eq!(
        backup_entry_operations(None, 1),
        Some(Vec::new()),
        "a null file list should produce no backup writes"
    );
    assert_eq!(
        backup_entry_operations(Some(&[]), 1),
        Some(Vec::new()),
        "an empty file list should produce no backup writes"
    );
}

#[test]
fn backup_entry_add_flag_assigns_wine_metadata_to_each_file() {
    let files = [Some("one"), Some("two")];

    assert_eq!(
        backup_entry_operations(Some(&files), 1),
        Some(vec![
            ("one", BackupEntryOperation::Add("-1,0,0,0,0,0,-1")),
            ("two", BackupEntryOperation::Add("-1,0,0,0,0,0,-1")),
        ]),
        "the add flag should write Wine's fixed backup metadata per filename"
    );
}

#[test]
fn backup_entry_delete_flag_removes_each_file_entry() {
    let files = [Some("one"), Some("two")];

    assert_eq!(
        backup_entry_operations(Some(&files), 2),
        Some(vec![
            ("one", BackupEntryOperation::Delete),
            ("two", BackupEntryOperation::Delete),
        ]),
        "the delete flag should remove one backup entry per filename"
    );
}

#[test]
fn backup_entry_add_takes_precedence_when_both_flags_are_set() {
    let files = [Some("one")];

    assert_eq!(
        backup_entry_operations(Some(&files), 3),
        Some(vec![("one", BackupEntryOperation::Add("-1,0,0,0,0,0,-1"),)]),
        "Wine checks the add flag before the delete flag"
    );
}

#[test]
fn backup_entry_without_add_flag_deletes_ini_values() {
    let files = [Some("one"), Some("two")];

    assert_eq!(
        backup_entry_operations(Some(&files), 0),
        Some(vec![
            ("one", BackupEntryOperation::Delete),
            ("two", BackupEntryOperation::Delete),
        ]),
        "Wine passes NULL to WritePrivateProfileStringW when the add bit is absent"
    );
}

#[test]
fn backup_entry_stops_at_first_empty_filename() {
    let files = [Some("one"), None, Some("ignored")];

    assert_eq!(
        backup_entry_operations(Some(&files), 1),
        Some(vec![("one", BackupEntryOperation::Add("-1,0,0,0,0,0,-1"),)]),
        "the double-NUL list should stop at its first empty filename"
    );
}
