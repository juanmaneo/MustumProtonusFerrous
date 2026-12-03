use mpf_shlwapi::path_find_next_component;

fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[test]
fn matches_wine_backslash_rules() {
    for (input, expected) in [
        ("", None),
        ("plain", Some(5)),
        ("\\component", Some(1)),
        ("first\\second", Some(6)),
        ("first\\\\second", Some(7)),
        ("first/second", Some(12)),
        ("first\\", Some(6)),
        ("first\\\\", Some(7)),
        ("C:\\dir\\file", Some(3)),
        ("\\\\server\\share", Some(2)),
    ] {
        assert_eq!(
            path_find_next_component(&w(input)),
            expected,
            "{input:?} should follow Wine PathFindNextComponentW"
        );
    }
}

#[test]
fn empty_slice_has_no_next_component() {
    assert_eq!(path_find_next_component(&[]), None, "empty slice is NULL");
}

#[test]
fn stops_at_embedded_nul() {
    assert_eq!(
        path_find_next_component(&[b'a'.into(), 0, b'\\'.into()]),
        Some(1),
        "text after NUL must be ignored"
    );
}
