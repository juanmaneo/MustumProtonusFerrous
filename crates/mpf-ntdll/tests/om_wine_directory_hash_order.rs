use mpf_ntdll::ntstatus::{STATUS_INVALID_HANDLE, STATUS_OBJECT_TYPE_MISMATCH, STATUS_SUCCESS};
use mpf_ntdll::om::{
    CreateOutcome, DirectoryQueryMode, DirectoryQueryScan, DirectoryQueryStatus, EntryKind,
    Namespace, ObjectAttributes, ObjectName,
};

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn object_name(units: &[u16]) -> ObjectName<'_> {
    let length = units
        .len()
        .checked_mul(std::mem::size_of::<u16>())
        .and_then(|length| u16::try_from(length).ok())
        .expect("integration-test object name length fits in UNICODE_STRING");
    ObjectName {
        length,
        buffer: units,
    }
}

fn create_named(
    namespace: &mut Namespace,
    path: &str,
    kind: EntryKind,
) -> Result<CreateOutcome, mpf_ntdll::om::ObjectError> {
    let path_units = utf16(path);
    let attributes = ObjectAttributes::new(Some(object_name(&path_units)), None, 0);
    namespace.create(Some(&attributes), kind)
}

#[test]
fn wine_directory_query_uses_hash_bucket_order_and_reports_invalid_directories() {
    let mut namespace = Namespace::new();
    let directory_path = utf16(r"\Bucketed");
    assert_eq!(
        create_named(&mut namespace, r"\Bucketed", EntryKind::Directory),
        Ok(CreateOutcome::Created(directory_path.clone()))
    );

    for name in ["alpha", "beta", "gamma", "delta", "epsilon"] {
        let path = format!(r"\Bucketed\{name}");
        let expected_path = utf16(&path);
        assert_eq!(
            create_named(&mut namespace, &path, EntryKind::Object(1)),
            Ok(CreateOutcome::Created(expected_path)),
            "creating {name} should succeed"
        );
    }

    let all_entries = namespace
        .query_directory(
            &directory_path,
            usize::MAX,
            DirectoryQueryScan::Restart,
            DirectoryQueryMode::AllEntries,
            4096,
        )
        .expect("enumerating the created directory should succeed");
    assert_eq!(all_entries.status, DirectoryQueryStatus::Success);
    assert_eq!(all_entries.status.status(), STATUS_SUCCESS);
    assert_eq!(all_entries.context, 5);
    assert_eq!(
        all_entries
            .entries
            .iter()
            .map(|entry| entry.name.clone())
            .collect::<Vec<_>>(),
        ["delta", "epsilon", "gamma", "alpha", "beta"]
            .map(utf16)
            .to_vec(),
        "Wine enumerates buckets ascending, newest first within a bucket"
    );

    let first_entry = namespace
        .query_directory(
            &directory_path,
            usize::MAX,
            DirectoryQueryScan::Restart,
            DirectoryQueryMode::SingleEntry,
            4096,
        )
        .expect("a restarted single-entry query should succeed");
    assert_eq!(first_entry.status, DirectoryQueryStatus::Success);
    assert_eq!(first_entry.context, 1);
    assert_eq!(first_entry.entries[0].name, utf16("delta"));

    let remaining_entries = namespace
        .query_directory(
            &directory_path,
            first_entry.context,
            DirectoryQueryScan::Continue,
            DirectoryQueryMode::AllEntries,
            4096,
        )
        .expect("continuing from the first result should succeed");
    assert_eq!(remaining_entries.status, DirectoryQueryStatus::Success);
    assert_eq!(remaining_entries.context, 5);
    assert_eq!(
        remaining_entries
            .entries
            .iter()
            .map(|entry| entry.name.clone())
            .collect::<Vec<_>>(),
        ["epsilon", "gamma", "alpha", "beta"].map(utf16).to_vec()
    );

    let missing_directory = utf16(r"\Missing");
    let missing_error = namespace
        .query_directory(
            &missing_directory,
            0,
            DirectoryQueryScan::Restart,
            DirectoryQueryMode::AllEntries,
            4096,
        )
        .expect_err("a missing directory path must fail");
    assert_eq!(missing_error.status(), STATUS_INVALID_HANDLE);

    assert_eq!(
        create_named(&mut namespace, r"\Bucketed\object", EntryKind::Object(2)),
        Ok(CreateOutcome::Created(utf16(r"\Bucketed\object")))
    );
    let non_directory_path = utf16(r"\Bucketed\object");
    let non_directory_error = namespace
        .query_directory(
            &non_directory_path,
            0,
            DirectoryQueryScan::Restart,
            DirectoryQueryMode::AllEntries,
            4096,
        )
        .expect_err("a non-directory object cannot be enumerated");
    assert_eq!(non_directory_error.status(), STATUS_OBJECT_TYPE_MISMATCH);
}
