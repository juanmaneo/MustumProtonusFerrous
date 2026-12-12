use mpf_version::{query_value_a, query_value_w, VersionQueryAnsiCodec};

fn node(key: &str, value_length: u16, kind: u16, payload: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0; 2];
    bytes.extend(value_length.to_le_bytes());
    bytes.extend(kind.to_le_bytes());
    bytes.extend(key.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    bytes.resize(bytes.len().next_multiple_of(4), 0);
    bytes.extend(payload);
    let len = u16::try_from(bytes.len()).expect("test node fits in a WORD");
    bytes[..2].copy_from_slice(&len.to_le_bytes());
    bytes
}

fn query(block: &[u8], path: &str) -> Option<(usize, u16, bool)> {
    query_value_w(block, &path.encode_utf16().collect::<Vec<_>>())
        .map(|value| (value.offset, value.len, value.is_text))
}

#[test]
fn root_query_returns_the_root_value_for_every_empty_path_spelling() {
    let root = node("VS_VERSION_INFO", 0, 0, &[]);
    for path in ["", "\\", "\\\\"] {
        assert_eq!(
            query(&root, path),
            Some((36, 0, false)),
            "path {path:?} should name the root and return its key terminator",
        );
    }
}

#[test]
fn nested_keys_match_case_insensitively_and_report_text_values() {
    let name = node("Name", 2, 1, &[65, 0, 0, 0]);
    let group = node("Group", 0, 1, &name);
    let root = node("VS_VERSION_INFO", 0, 0, &group);
    assert_eq!(query(&root, "group\\NAME"), Some((76, 2, true)));
    assert_eq!(query(&root, "\\\\GROUP\\\\name\\"), Some((76, 2, true)));
}

#[test]
fn non_ascii_key_matching_preserves_case_while_ascii_is_folded() {
    let children = ["a", "é", "β", "я", "i", "ı", "σ", "ς", "ſ"]
        .into_iter()
        .map(|key| node(key, 0, 0, &[]))
        .collect::<Vec<_>>()
        .concat();
    let root = node("Root", 0, 0, &children);

    assert!(
        query(&root, "A").is_some(),
        "ASCII keys match case-insensitively"
    );
    for key in ["É", "Β", "Я", "İ", "Σ"] {
        assert_eq!(query(&root, key), None, "key {key:?} should preserve case");
    }
    for key in ["é", "β", "я", "i", "ı", "σ", "ς", "ſ"] {
        assert!(
            query(&root, key).is_some(),
            "exact key {key:?} should match"
        );
    }

    let dotless = node("Root", 0, 0, &node("ı", 0, 0, &[]));
    assert_eq!(query(&dotless, "I"), None);
    let kelvin = node("Root", 0, 0, &node("K", 0, 0, &[]));
    assert_eq!(query(&kelvin, "K"), None);
    assert!(query(&kelvin, "K").is_some());
}

#[test]
fn query_path_stops_at_the_first_nul() {
    let root = node("Root", 0, 0, &node("Child", 1, 0, &[42]));
    assert_eq!(query(&root, "Child\0\\Missing"), Some((36, 1, false)));
    assert_eq!(query(&root, "\0Missing"), query(&root, ""));
}

#[test]
fn missing_and_partial_keys_do_not_match() {
    let group = node("Group", 0, 1, &node("Name", 2, 1, &[65, 0, 0, 0]));
    let root = node("VS_VERSION_INFO", 0, 0, &group);
    assert_eq!(query(&root, "Group\\Nam"), None);
    assert_eq!(query(&root, "Group\\Names"), None);
    assert_eq!(query(&root, "Other"), None);
}

#[test]
fn empty_leaf_points_at_the_key_terminator() {
    let empty = node("Empty", 0, 1, &[]);
    assert_eq!(query(&empty, ""), Some((16, 0, true)));
}

#[test]
fn binary_value_reports_its_length_in_bytes_and_is_not_text() {
    let root = node("Root", 3, 0, &[1, 2, 3]);
    assert_eq!(query(&root, ""), Some((16, 3, false)));
}

#[test]
fn truncated_header_or_key_fails_the_query() {
    let root = node("Root", 0, 0, &[]);
    assert_eq!(query(&root[..5], ""), None);
    let mut short = root.clone();
    short[0] = 14;
    assert_eq!(query(&short, ""), None);
}

#[test]
fn incomplete_header_words_are_rejected() {
    for block in [&[][..], &[6][..], &[6, 0][..], &[6, 0, 0][..]] {
        assert_eq!(
            query(block, ""),
            None,
            "incomplete headers must be rejected"
        );
    }
}

#[test]
fn unterminated_parent_key_cannot_be_traversed() {
    let mut root = node("Root", 0, 0, &[]);
    root[6..].fill(b'X');
    assert_eq!(
        query(&root, "Child"),
        None,
        "a parent key must terminate within its node"
    );
}

#[test]
fn unterminated_child_key_cannot_be_matched() {
    let child = [8, 0, 0, 0, 0, 0, b'X', 0];
    let root = node("Root", 0, 0, &child);
    assert_eq!(
        query(&root, "X"),
        None,
        "a child key must terminate within its node"
    );
}

#[test]
fn child_outside_parent_is_rejected() {
    let mut root = node("Root", 0, 0, &node("Child", 1, 0, &[42]));
    root[0] -= 1;
    assert_eq!(
        query(&root, "Child"),
        None,
        "a child must fit within its parent"
    );
}

#[test]
fn truncated_value_is_rejected() {
    let root = node("Root", 2, 0, &[42]);
    assert_eq!(
        query(&root, ""),
        None,
        "the declared value must fit within its node"
    );
}

#[test]
fn node_longer_than_its_block_fails_the_query() {
    let mut root = node("Root", 0, 0, &[]);
    root[0] = 0xff;
    assert_eq!(query(&root, ""), None);
}

#[test]
fn node_shorter_than_its_header_fails_the_query() {
    let mut root = node("Root", 0, 0, &[]);
    root[0] = 5;
    assert_eq!(query(&root, ""), None);
}

struct TestCp1252;

impl VersionQueryAnsiCodec for TestCp1252 {
    fn ansi_to_wide(&self, text: &[u8]) -> Option<Vec<u16>> {
        Some(text.iter().map(|&byte| u16::from(byte)).collect())
    }

    fn wide_to_ansi(&self, text: &[u16]) -> Option<Vec<u8>> {
        Some(
            text.iter()
                .map(|&unit| match unit {
                    0..=0x7f | 0x00a0..=0x00ff => unit as u8,
                    _ => b'?',
                })
                .collect(),
        )
    }
}

#[test]
fn ansi_query_converts_pe_text_to_the_active_code_page() {
    let text = node("Name", 5, 1, &[b'C', 0, b'a', 0, b'f', 0, 0xe9, 0, 0, 0]);
    let root = node("Root", 0, 0, &node("Group", 0, 1, &text));

    assert_eq!(
        query_value_a(&root, b"Group\\Name", &TestCp1252),
        Some(mpf_version::VersionValueA {
            bytes: vec![b'C', b'a', b'f', 0xe9, 0],
            len: 5,
            is_text: true,
        })
    );
}

#[test]
fn ansi_query_preserves_binary_pe_values_and_stops_path_at_nul() {
    let binary = node("Blob", 3, 0, &[1, 2, 3]);

    assert_eq!(
        query_value_a(&binary, b"\0Ignored", &TestCp1252),
        Some(mpf_version::VersionValueA {
            bytes: vec![1, 2, 3],
            len: 3,
            is_text: false,
        })
    );
}

#[test]
fn ansi_query_returns_raw_ne_values_without_code_page_conversion() {
    fn ne_node(key: &str, value: &[u8]) -> Vec<u8> {
        let mut bytes = vec![0; 2];
        bytes.extend(u16::try_from(value.len()).unwrap().to_le_bytes());
        bytes.extend(key.bytes().chain([0]));
        bytes.resize(bytes.len().next_multiple_of(4), 0);
        bytes.extend(value);
        let len = u16::try_from(bytes.len()).unwrap();
        bytes[..2].copy_from_slice(&len.to_le_bytes());
        bytes
    }

    let ne = ne_node("Root", &[0xe9, 0]);

    assert_eq!(
        query_value_a(&ne, b"", &TestCp1252),
        Some(mpf_version::VersionValueA {
            bytes: vec![0xe9, 0],
            len: 2,
            is_text: false,
        })
    );
}
