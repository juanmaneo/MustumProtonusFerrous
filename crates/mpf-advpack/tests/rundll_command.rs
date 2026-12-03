use mpf_advpack::parse_del_node_rundll32;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

#[test]
fn del_node_rundll32_parses_filename_and_decimal_prefix_flags() {
    let parsed = parse_del_node_rundll32(&wide(r#""C:\temp\file.txt", 17tail"#));

    assert_eq!(parsed.filename, Some(wide(r"C:\temp\file.txt")));
    assert_eq!(
        parsed.flags, 17,
        "numeric prefix should be converted to flags"
    );
}

#[test]
fn del_node_rundll32_defaults_missing_flags_to_zero() {
    let parsed = parse_del_node_rundll32(&wide("file.txt"));

    assert_eq!(parsed.filename, Some(wide("file.txt")));
    assert_eq!(parsed.flags, 0, "missing flags should default to zero");
}

#[test]
fn del_node_rundll32_returns_empty_filename_as_none() {
    let parsed = parse_del_node_rundll32(&wide(",4"));

    assert_eq!(
        parsed.filename, None,
        "empty filename should be represented as absent"
    );
    assert_eq!(parsed.flags, 4);
}

#[test]
fn del_node_rundll32_uses_wcstol_decimal_prefix_rules() {
    let parsed = parse_del_node_rundll32(&wide("file.txt, \t-2tail"));

    assert_eq!(parsed.filename, Some(wide("file.txt")));
    assert_eq!(
        parsed.flags,
        (-2i32) as u32,
        "negative flags should preserve DWORD casting"
    );
}

#[test]
fn del_node_rundll32_malformed_flags_convert_to_zero() {
    let parsed = parse_del_node_rundll32(&wide("file.txt,flags"));

    assert_eq!(
        parsed.flags, 0,
        "flags without a decimal prefix should convert to zero"
    );
}

#[test]
fn del_node_rundll32_accepts_explicit_plus_sign_in_flags() {
    let parsed = parse_del_node_rundll32(&wide("file.txt,+17"));

    assert_eq!(parsed.flags, 17);
}

#[test]
fn del_node_rundll32_accepts_a_nul_terminated_command_line() {
    let parsed = parse_del_node_rundll32(&wide("\"C:\\temp\\file.txt\",5\0"));

    assert_eq!(parsed.filename, Some(wide(r"C:\temp\file.txt")));
    assert_eq!(parsed.flags, 5);
}
