//! Wine 11.22 `dlls/ntdll/unix/file.c`: `get_dir_data_entry` rechecks a cached
//! path before emitting it; missing entries are consumed without output.

use mpf_ntdll::directory::{Case, DirCache, DirInfoClass, DirQuery, DirectoryError};
use mpf_ntdll::ntstatus::{NtStatus, STATUS_NO_MORE_FILES, STATUS_SUCCESS};

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().collect()
}

fn summarize(
    result: Result<DirQuery, DirectoryError>,
) -> Result<(NtStatus, Vec<Vec<u16>>), DirectoryError> {
    result.map(|query| {
        (
            query.status(),
            query.entries.into_iter().map(|entry| entry.name).collect(),
        )
    })
}

#[test]
fn directory_query_skips_cached_names_removed_since_previous_call() {
    let initial_source = [wide("a.txt"), wide("b.txt")];
    let mut cache = DirCache::new(Case::Insensitive);

    for (index, expected) in [".", ".."].into_iter().enumerate() {
        let query = cache.query(
            &initial_source,
            None,
            DirInfoClass::Names,
            64,
            true,
            index == 0,
        );
        assert_eq!(
            summarize(query),
            Ok((STATUS_SUCCESS, vec![wide(expected)])),
            "the dot entries precede cached file names"
        );
    }

    let current_source = [wide("b.txt")];
    assert_eq!(
        summarize(cache.query(&current_source, None, DirInfoClass::Names, 64, false, false,)),
        Ok((STATUS_SUCCESS, vec![wide("b.txt")])),
        "the removed a.txt cache slot should be consumed, then b.txt returned"
    );

    let mut exhausted_cache = DirCache::new(Case::Insensitive);
    for (index, expected) in [".", ".."].into_iter().enumerate() {
        let result = exhausted_cache.query(
            &initial_source,
            None,
            DirInfoClass::Names,
            64,
            true,
            index == 0,
        );
        assert_eq!(
            summarize(result),
            Ok((STATUS_SUCCESS, vec![wide(expected)])),
            "the dot entries precede cached file names"
        );
    }
    let no_current_names: [Vec<u16>; 0] = [];
    let exhausted = exhausted_cache.query(
        &no_current_names,
        None,
        DirInfoClass::Names,
        64,
        false,
        false,
    );
    assert_eq!(exhausted, Err(DirectoryError::NoMoreFiles));
    assert_eq!(
        exhausted.as_ref().err().map(|error| error.status()),
        Some(STATUS_NO_MORE_FILES)
    );
}
