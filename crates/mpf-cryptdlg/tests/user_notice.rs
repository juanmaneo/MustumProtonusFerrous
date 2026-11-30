use mpf_cryptdlg::user_notice::{format_user_notice, NoticeReference};

#[test]
fn single_line_user_notice_uses_resource_labels_and_separator() {
    let result = format_user_notice(None, Some("Read carefully"), false, Some(29));

    assert_eq!(result.text.as_deref(), Some("Notice Text=Read carefully, "));
    assert!(result.success, "an exactly sized buffer should succeed");
    assert_eq!(result.chars_needed, 29);
}

#[test]
fn multiline_reference_numbers_are_sequential_and_indented() {
    let reference = NoticeReference {
        organization: "Acme".to_owned(),
        notice_number_count: 2,
    };
    let expected = concat!(
        "               Notice Reference:\r\n",
        "                    Organization=Acme\r\n",
        "                    Notice Number=1\r\n",
        "                    Notice Number=2\r\n",
        "               Notice Text=Terms apply\r\n",
    );
    let result = format_user_notice(Some(&reference), Some("Terms apply"), true, None);

    assert_eq!(result.text, None);
    assert!(result.success, "a size query should succeed");
    assert_eq!(result.chars_needed, expected.encode_utf16().count() + 1);
}

#[test]
fn single_line_reference_uses_heading_and_organization_sections() {
    let reference = NoticeReference {
        organization: "Acme".to_owned(),
        notice_number_count: 1,
    };
    let result = format_user_notice(Some(&reference), None, false, None);

    assert!(result.success, "a reference size query should succeed");
    assert_eq!(result.text, None);
    assert_eq!(result.chars_needed, 55);
}

#[test]
fn empty_notice_has_only_the_terminator_capacity() {
    let result = format_user_notice(None, None, false, None);

    assert_eq!(result.chars_needed, 1);
    assert!(result.success, "an empty notice size query should succeed");
    assert_eq!(result.text, None);
}

#[test]
fn short_capacity_copies_only_the_complete_label_prefix() {
    let result = format_user_notice(None, Some("abc"), false, Some(13));

    assert_eq!(result.text.as_deref(), Some("Notice Text="));
    assert!(
        !result.success,
        "a short buffer should report insufficient capacity"
    );
    assert_eq!(result.chars_needed, 18);
}
