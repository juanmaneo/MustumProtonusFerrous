use mpf_shell32::{sh_get_path_from_id_list_a, PidlPathError, SH_GET_PATH_FROM_ID_LIST_A_MAX_PATH};

fn drive_item(kind: u8, letter: u8) -> Vec<u8> {
    let mut bytes = vec![25, 0, kind, letter, b':', b'\\', 0];
    bytes.resize(25, 0);
    bytes
}

fn file_item(kind: u8, name: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0, 0, kind, 0];
    bytes.extend_from_slice(&[0; 10]);
    bytes.extend_from_slice(name);
    bytes.push(0);
    let size = u16::try_from(bytes.len()).expect("fixture should fit in a WORD");
    bytes[..2].copy_from_slice(&size.to_le_bytes());
    bytes
}

fn pidl(items: &[Vec<u8>]) -> Vec<u8> {
    let mut out = items.concat();
    out.extend_from_slice(&[0, 0]);
    out
}

#[test]
fn public_api_composes_drive_root_and_ansi_filesystem_items() {
    let input = pidl(&[
        drive_item(0x23, b'C'),
        file_item(0x31, b"Users"),
        file_item(0x30, b"n\xe9o"),
        file_item(0x32, b"readme.txt"),
    ]);

    assert_eq!(
        sh_get_path_from_id_list_a(&input),
        Ok(b"C:\\Users\\n\xe9o\\readme.txt\0".to_vec()),
        "ANSI component bytes must be preserved without code-page conversion"
    );
}

#[test]
fn public_api_supports_all_wine_drive_item_types_and_drive_roots() {
    for kind in [0x23, 0x25, 0x29, 0x2f] {
        assert_eq!(
            sh_get_path_from_id_list_a(&pidl(&[drive_item(kind, b'D')])),
            Ok(vec![b'D', b':', b'\\', 0]),
            "drive item type {kind:#04x} should preserve the root"
        );
    }
}

#[test]
fn max_path_is_260_bytes_including_the_nul_terminator() {
    assert_eq!(SH_GET_PATH_FROM_ID_LIST_A_MAX_PATH, 260);
    let exact = pidl(&[drive_item(0x23, b'C'), file_item(0x32, &[b'x'; 256])]);
    let path = sh_get_path_from_id_list_a(&exact).expect("259 path bytes plus NUL fit");
    assert_eq!(path.len(), 260);
    assert_eq!(&path[..3], b"C:\\");
    assert_eq!(&path[3..259], &[b'x'; 256]);
    assert_eq!(path[259], 0);

    let too_long = pidl(&[drive_item(0x23, b'C'), file_item(0x32, &[b'x'; 257])]);
    assert_eq!(
        sh_get_path_from_id_list_a(&too_long),
        Err(PidlPathError::PathTooLong),
        "260 path bytes plus the NUL must be rejected"
    );
}

#[test]
fn public_api_rejects_nonfilesystem_and_malformed_pidls() {
    assert_eq!(
        sh_get_path_from_id_list_a(&[0, 0]),
        Err(PidlPathError::DesktopPidl),
        "desktop path depends on shell state and is outside this subset"
    );
    assert_eq!(
        sh_get_path_from_id_list_a(&pidl(&[file_item(0x31, b"relative")])),
        Err(PidlPathError::ExpectedDrive { item_type: 0x31 })
    );
    assert_eq!(
        sh_get_path_from_id_list_a(&pidl(&[drive_item(0x23, b'C'), file_item(0x61, b"x"),])),
        Err(PidlPathError::UnsupportedItemType { item_type: 0x61 })
    );
    assert_eq!(
        sh_get_path_from_id_list_a(&[]),
        Err(PidlPathError::InvalidPidl)
    );
    assert_eq!(
        sh_get_path_from_id_list_a(&[3, 0, 0x23]),
        Err(PidlPathError::InvalidPidl)
    );
}

#[test]
fn public_api_validates_drive_and_filename_layouts() {
    let mut short_drive = vec![24, 0, 0x23];
    short_drive.resize(24, 0);
    short_drive.extend_from_slice(&[0, 0]);
    assert_eq!(
        sh_get_path_from_id_list_a(&short_drive),
        Err(PidlPathError::TruncatedDrive { size: 24 })
    );

    let mut no_nul = vec![15, 0, 0x31];
    no_nul.resize(15, b'x');
    no_nul[2] = 0x31;
    assert_eq!(
        sh_get_path_from_id_list_a(&pidl(&[drive_item(0x23, b'C'), no_nul])),
        Err(PidlPathError::UnterminatedFileName)
    );

    let mut wrong_separator = drive_item(0x23, b'C');
    wrong_separator[5] = b'/';
    let mut missing_terminator = drive_item(0x23, b'C');
    missing_terminator[6] = b'x';
    for invalid_drive in [drive_item(0x23, b'1'), wrong_separator, missing_terminator] {
        assert_eq!(
            sh_get_path_from_id_list_a(&pidl(&[invalid_drive])),
            Err(PidlPathError::InvalidDrive)
        );
    }
}

#[test]
fn public_api_rejects_path_separators_and_dot_components() {
    for name in [b"".as_slice(), b".", b"..", b"a/b", b"a\\b", b"a:b"] {
        assert_eq!(
            sh_get_path_from_id_list_a(&pidl(&[drive_item(0x23, b'C'), file_item(0x31, name),])),
            Err(PidlPathError::InvalidPathComponent),
            "unsafe path component {name:?} must be rejected"
        );
    }
}

#[test]
fn bytes_after_the_terminated_pidl_are_ignored() {
    let mut input = pidl(&[drive_item(0x23, b'C'), file_item(0x32, b"x")]);
    input.extend_from_slice(b"ignored trailing data");
    assert_eq!(sh_get_path_from_id_list_a(&input), Ok(b"C:\\x\0".to_vec()));
}
