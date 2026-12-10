use mpf_ntdll::string::{wsplitpath_s, StringError};

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}

#[test]
fn splits_drive_directory_and_last_extension() {
    let input = wide("C:\\dir/sub.name/file.tar.gz");
    let mut drive = [99; 3];
    let mut dir = [99; 15];
    let mut name = [99; 9];
    let mut ext = [99; 4];
    assert_eq!(
        wsplitpath_s(
            Some(&input),
            Some(&mut drive),
            Some(&mut dir),
            Some(&mut name),
            Some(&mut ext)
        ),
        Ok(()),
        "a path that fits every buffer should split without error"
    );
    assert_eq!(
        &drive,
        wide("C:").as_slice(),
        "the drive should be the leading colon pair"
    );
    assert_eq!(
        &dir,
        wide("\\dir/sub.name/").as_slice(),
        "the directory should end after the last separator"
    );
    assert_eq!(
        &name,
        wide("file.tar").as_slice(),
        "the name should end before the last dot"
    );
    assert_eq!(
        &ext,
        wide(".gz").as_slice(),
        "the extension should start at the last dot"
    );
}

#[test]
fn handles_empty_parts_embedded_nul_and_optional_outputs() {
    let input = wide(".profile\0ignored.txt");
    let mut drive = [9; 1];
    let mut dir = [9; 1];
    let mut name = [9; 1];
    let mut ext = [9; 9];
    assert_eq!(
        wsplitpath_s(
            Some(&input),
            Some(&mut drive),
            Some(&mut dir),
            Some(&mut name),
            Some(&mut ext)
        ),
        Ok(()),
        "input should end at its first NUL and split without error"
    );
    assert_eq!(drive, [0], "an absent drive should be an empty string");
    assert_eq!(dir, [0], "an absent directory should be an empty string");
    assert_eq!(name, [0], "a leading dot should leave the name empty");
    assert_eq!(
        &ext,
        wide(".profile").as_slice(),
        "a leading dot should start the extension"
    );
    assert_eq!(
        wsplitpath_s(Some(&wide("a/b/")), None, None, None, None),
        Ok(()),
        "absent outputs should be skipped"
    );
}

#[test]
fn invalid_arguments_leave_outputs_unchanged() {
    let mut drive = [42; 3];
    assert_eq!(
        wsplitpath_s(None, Some(&mut drive), None, None, None),
        Err(StringError::InvalidParameter),
        "a missing input should be rejected"
    );
    assert_eq!(drive, [42; 3], "a rejected missing input should not write");

    let mut empty: [u16; 0] = [];
    assert_eq!(
        wsplitpath_s(
            Some(&wide("C:x")),
            Some(&mut drive),
            Some(&mut empty),
            None,
            None
        ),
        Err(StringError::InvalidParameter),
        "an empty directory buffer should be rejected"
    );
    assert_eq!(
        drive, [42; 3],
        "a rejected empty buffer should leave other outputs unchanged"
    );
}

#[test]
fn insufficient_capacity_clears_every_requested_output() {
    let mut drive = [7; 3];
    let mut dir = [7; 6];
    let mut name = [7; 4];
    let mut ext = [7; 5];
    assert_eq!(
        wsplitpath_s(
            Some(&wide("C:\\dir\\file.txt")),
            Some(&mut drive),
            Some(&mut dir),
            Some(&mut name),
            Some(&mut ext)
        ),
        Err(StringError::Range),
        "a name that does not fit its buffer should report a range error"
    );
    assert_eq!(
        (drive[0], dir[0], name[0], ext[0]),
        (0, 0, 0, 0),
        "every requested output should be cleared after a range error"
    );
}

#[test]
fn drive_capacity_must_hold_the_colon_and_nul() {
    let input = wide("C:\\x");
    let mut drive = [7; 2];
    let mut dir = [7; 4];
    assert_eq!(
        wsplitpath_s(Some(&input), Some(&mut drive), Some(&mut dir), None, None),
        Err(StringError::Range),
        "a two-unit drive buffer cannot hold `C:` and its NUL"
    );
    assert_eq!(
        (drive[0], dir[0]),
        (0, 0),
        "every requested output should be cleared after a drive range error"
    );
}

#[test]
fn extension_capacity_must_hold_the_dot_and_nul() {
    let input = wide("a.txt");
    let mut ext = [7; 4];
    assert_eq!(
        wsplitpath_s(Some(&input), None, None, None, Some(&mut ext)),
        Err(StringError::Range),
        "a four-unit extension buffer cannot hold `.txt` and its NUL"
    );
    assert_eq!(
        ext[0], 0,
        "the extension should be cleared after a range error"
    );
}
