//! Public integration test for Wine-compatible `FileNamesInformation` records.

use mpf_ntdll::directory::{Case, DirCache, DirectoryError};
use mpf_ntdll::ntstatus::{STATUS_BUFFER_OVERFLOW, STATUS_INFO_LENGTH_MISMATCH, STATUS_SUCCESS};

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().collect()
}

#[test]
fn file_names_information_buffer_status_and_record_layout() {
    let mask = wide("longfilename.tmp");
    let mut cache = DirCache::new(Case::Insensitive);
    let mut short_output = [0xa5; 15];

    let error = cache
        .query_names_into(&[], Some(&mask), &mut short_output, true, true)
        .expect_err("a buffer below the class minimum should fail");
    assert_eq!(error, DirectoryError::InfoLengthMismatch);
    assert_eq!(error.status(), STATUS_INFO_LENGTH_MISMATCH);
    assert_eq!(
        short_output, [0xa5; 15],
        "failed queries leave output untouched"
    );

    let mut truncated_output = [0x55; 16];
    let source = [mask.clone()];
    let truncated = cache
        .query_names_into(&source, Some(&mask), &mut truncated_output, true, true)
        .expect("the minimum buffer should return a truncated first record");
    assert_eq!(truncated.status(), STATUS_BUFFER_OVERFLOW);
    assert_eq!(truncated.information, 16);
    assert_eq!(truncated.entries.len(), 1);
    assert_eq!(
        truncated_output,
        [
            0, 0, 0, 0, // final record: NextEntryOffset
            0, 0, 0, 0, // FileIndex
            32, 0, 0, 0, // full UTF-16 FileNameLength
            b'l', 0, b'o', 0, // name bytes that fit
        ],
        "the first record keeps its full name length while copying only the fitting prefix"
    );

    let mut cache = DirCache::new(Case::Insensitive);
    let mut output = [0xa5; 32];
    let query = cache
        .query_names_into(&[], None, &mut output, false, true)
        .expect("the two dot entries should fit");

    assert_eq!(query.status(), STATUS_SUCCESS);
    assert_eq!(query.information, 32);
    assert_eq!(
        &output[..14],
        &[
            16, 0, 0, 0, // first NextEntryOffset points to the aligned second record
            0, 0, 0, 0, // first FileIndex
            2, 0, 0, 0, // first FileNameLength
            b'.', 0,
        ]
    );
    assert_eq!(
        &output[14..16],
        &[0xa5; 2],
        "alignment padding is not overwritten"
    );
    assert_eq!(
        &output[16..],
        &[
            0, 0, 0, 0, // final NextEntryOffset
            0, 0, 0, 0, // second FileIndex
            4, 0, 0, 0, // second FileNameLength
            b'.', 0, b'.', 0,
        ]
    );
}
