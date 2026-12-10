use mpf_shell32::{il_get_file_attributes, PidlDataError};

const READONLY: u16 = 0x0001;
const HIDDEN: u16 = 0x0002;
const SYSTEM: u16 = 0x0004;
const DIRECTORY: u16 = 0x0010;
const ARCHIVE: u16 = 0x0020;
const COMPRESSED: u16 = 0x0800;

/// Builds a terminated PIDL whose first item is a 14-byte header-plus-attributes
/// `FileStruct` prefix, with no names, followed by the two-byte terminator.
fn item(kind: u8, attributes: u16) -> Vec<u8> {
    let mut bytes = vec![14, 0, kind, 0];
    bytes.extend_from_slice(&0x1234_5678_u32.to_le_bytes());
    bytes.extend_from_slice(&[0; 4]);
    bytes.extend_from_slice(&attributes.to_le_bytes());
    bytes.extend_from_slice(&[0, 0]);
    bytes
}

#[test]
fn folder_reports_flag_letters_in_wine_order() {
    let all = READONLY | HIDDEN | SYSTEM | ARCHIVE | COMPRESSED;
    let result = il_get_file_attributes(&item(0x31, all)).expect("PT_FOLDER should extract");
    assert_eq!(
        result.attributes,
        u32::from(all),
        "attributes must be the cached WORD"
    );
    assert_eq!(
        result.flags, "RHSAC",
        "letters must be R, H, S, A, C in that order"
    );
}

#[test]
fn value_reports_only_set_flags() {
    let result =
        il_get_file_attributes(&item(0x32, ARCHIVE | COMPRESSED)).expect("PT_VALUE should extract");
    assert_eq!(result.flags, "AC", "unset flags must be omitted");
}

#[test]
fn unlisted_attribute_bits_are_kept_but_have_no_letter() {
    let result = il_get_file_attributes(&item(0x31, DIRECTORY)).expect("PT_FOLDER should extract");
    assert_eq!(
        result.attributes,
        u32::from(DIRECTORY),
        "all bits must be returned"
    );
    assert_eq!(result.flags, "", "FILE_ATTRIBUTE_DIRECTORY has no letter");
}

#[test]
fn other_item_types_report_zero_attributes() {
    for kind in [0x30, 0x34, 0x41, 0x61, 0x1f, 0xb1] {
        let result = il_get_file_attributes(&item(kind, 0xffff)).expect("item should be accepted");
        assert_eq!(
            result.attributes, 0,
            "type {kind:#04x} must not supply attributes"
        );
        assert_eq!(result.flags, "", "type {kind:#04x} must have empty flags");
    }
}

#[test]
fn desktop_pidl_reports_zero_attributes() {
    let result = il_get_file_attributes(&[0, 0]).expect("desktop is not an error in Wine");
    assert_eq!(result.attributes, 0, "desktop must have no attributes");
    assert_eq!(result.flags, "", "desktop must have empty flags");
}

#[test]
fn only_the_first_item_is_interpreted() {
    let mut pidl = item(0x31, READONLY);
    pidl.truncate(14);
    pidl.extend_from_slice(&item(0x31, HIDDEN));
    let result = il_get_file_attributes(&pidl).expect("two-item PIDL should extract");
    assert_eq!(result.flags, "R", "second item must be ignored");
}

#[test]
fn short_unsupported_item_is_accepted() {
    let result = il_get_file_attributes(&[3, 0, 0x30, 0, 0])
        .expect("only the type byte is needed for other types");
    assert_eq!(result.attributes, 0, "type 0x30 must have no attributes");
}

#[test]
fn truncated_file_items_are_rejected() {
    assert_eq!(
        il_get_file_attributes(&[2, 0, 0, 0]),
        Err(PidlDataError::TruncatedFileItem { size: 2 }),
        "an item without a type byte must be truncated"
    );
    assert_eq!(
        il_get_file_attributes(&[5, 0, 0x31, 0, 0, 0, 0]),
        Err(PidlDataError::TruncatedFileItem { size: 5 }),
        "a PT_FOLDER item without the attribute WORD must be truncated"
    );
}

#[test]
fn malformed_pidls_are_rejected() {
    for pidl in [&[][..], &[0], &[3, 0, 0x31], &[1, 0, 0, 0]] {
        assert_eq!(
            il_get_file_attributes(pidl),
            Err(PidlDataError::InvalidPidl),
            "{pidl:?} must be an invalid PIDL"
        );
    }
}
