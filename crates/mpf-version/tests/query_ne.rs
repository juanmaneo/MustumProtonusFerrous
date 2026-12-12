use mpf_version::{query_ne_block, query_value_w_ne, NeValueW, VersionQueryAnsiCodec};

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

fn node(key: &str, value: &[u8], children: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0; 2];
    bytes.extend(u16::try_from(value.len()).unwrap().to_le_bytes());
    bytes.extend(key.bytes().chain([0]));
    bytes.resize(bytes.len().next_multiple_of(4), 0);
    bytes.extend(value);
    bytes.resize(bytes.len().next_multiple_of(4), 0);
    bytes.extend(children);
    let len = u16::try_from(bytes.len()).expect("test node fits in a WORD");
    bytes[..2].copy_from_slice(&len.to_le_bytes());
    bytes
}

fn query(block: &[u8], path: &str) -> Option<(usize, u16)> {
    query_ne_block(block, path.as_bytes()).map(|value| (value.offset, value.len))
}

fn query_w(block: &[u8], path: &str) -> Option<NeValueW> {
    query_value_w_ne(block, &path.encode_utf16().collect::<Vec<_>>(), &TestCp1252)
}

fn sample() -> Vec<u8> {
    let name = node("Name", b"AB\0", &[]);
    let group = node("Group", &[], &name);
    node("VS_VERSION_INFO", &[], &group)
}

#[test]
fn root_and_nested_queries_follow_the_narrow_layout() {
    let root = sample();
    assert_eq!(query(&root, ""), Some((20, 0)));
    assert_eq!(query(&root, "\\"), Some((20, 0)));
    assert_eq!(query(&root, "group\\NAME"), Some((44, 3)));
    assert_eq!(query(&root, "\\\\Group\\\\name\\"), Some((44, 3)));
}

#[test]
fn empty_leaf_returns_the_aligned_value_offset() {
    let leaf = node("Root", &[], &[]);
    assert_eq!(
        query(&leaf, ""),
        Some((12, 0)),
        "empty NE values should point to the aligned value position"
    );
}

#[test]
fn missing_partial_and_longer_keys_do_not_match() {
    let root = sample();
    assert_eq!(query(&root, "Group\\Nam"), None);
    assert_eq!(query(&root, "Group\\Names"), None);
    assert_eq!(query(&root, "Other"), None);
}

#[test]
fn path_stops_at_the_first_nul() {
    let root = sample();
    assert_eq!(query(&root, "Group\0\\Missing"), query(&root, "Group"));
}

#[test]
fn malformed_nodes_fail_the_query() {
    let root = sample();
    assert_eq!(query(&root[..3], ""), None);
    let mut long = root.clone();
    long[0] = 0xff;
    assert_eq!(query(&long, ""), None);
    let mut short = root.clone();
    short[0] = 3;
    assert_eq!(query(&short, ""), None);
    let mut unterminated = node("Root", &[], &[]);
    unterminated[4..].fill(b'x');
    assert_eq!(query(&unterminated, ""), None);
}

#[test]
fn maximum_declared_child_length_cannot_cross_parent() {
    let child = [0xff, 0xff, 0, 0, b'X', 0];
    let root = node("Root", &[], &child);
    assert_eq!(
        query(&root, "X"),
        None,
        "a maximum-length child must not extend beyond its parent"
    );
}

#[test]
fn malformed_child_headers_and_keys_are_rejected() {
    let children: &[(&[u8], &str)] = &[
        (&[4, 0, 0], "truncated header"),
        (&[0, 0, 0, 0], "zero node length"),
        (&[5, 0, 0, 0, b'X'], "unterminated key"),
    ];
    for &(child, reason) in children {
        let root = node("Root", &[], child);
        assert_eq!(query(&root, "X"), None, "{reason}");
    }
}

#[test]
fn malformed_child_value_cannot_use_bytes_from_its_sibling() {
    let mut children = node("Child", b"AB", &[]);
    children[2..4].copy_from_slice(&8_u16.to_le_bytes());
    children.extend(node("Sibling", b"CD", &[]));
    let root = node("Root", &[], &children);
    assert_eq!(query(&root, "Child"), None, "value crosses the node end");
    assert_eq!(query(&root, "Sibling"), Some((40, 2)));
}

#[test]
fn truncated_value_and_child_outside_parent_are_rejected() {
    let mut leaf = node("Root", b"abcd", &[]);
    leaf[2] = 9;
    assert_eq!(query(&leaf, ""), None);
    let mut parent = node("Root", &[], &node("Child", &[], &[]));
    parent[0] -= 1;
    assert_eq!(query(&parent, "Child"), None);
}

#[test]
fn wide_query_converts_values_to_wide_including_the_terminator() {
    let root = sample();
    assert_eq!(
        query_w(&root, "Group\\Name"),
        Some(NeValueW::Wide(vec![65, 66, 0]))
    );
    assert_eq!(
        query_w(&root, "group\\NAME"),
        Some(NeValueW::Wide(vec![65, 66, 0]))
    );
}

#[test]
fn wide_query_leaves_the_root_and_translation_paths_as_raw_bytes() {
    let root = sample();
    assert_eq!(query_w(&root, ""), Some(NeValueW::Raw(Vec::new())));
    assert_eq!(query_w(&root, "\\"), Some(NeValueW::Raw(Vec::new())));

    let translation = node("Translation", b"\x09\x04\xb0\x04", &[]);
    let var = node("VarFileInfo", &[], &translation);
    let root = node("VS_VERSION_INFO", &[], &var);
    assert_eq!(
        query_w(&root, "\\VarFileInfo\\Translation"),
        Some(NeValueW::Raw(vec![0x09, 0x04, 0xb0, 0x04]))
    );
    assert_eq!(
        query_w(&root, "\\varfileinfo\\TRANSLATION"),
        Some(NeValueW::Raw(vec![0x09, 0x04, 0xb0, 0x04]))
    );
}

#[test]
fn wide_query_converts_a_double_backslash_root_like_wine() {
    let root = node("Root", b"AB\0", &node("Child", &[], &[]));
    assert_eq!(query_w(&root, "\\"), Some(NeValueW::Raw(vec![65, 66, 0])));
    assert_eq!(
        query_w(&root, "\\\\"),
        Some(NeValueW::Wide(vec![65, 66, 0])),
        "only the exact root path is left unconverted"
    );
}

#[test]
fn wide_query_reports_missing_keys_and_unterminated_values() {
    let root = sample();
    assert_eq!(query_w(&root, "Group\\Missing"), None);

    let unterminated = node("Name", b"ABCD", &[]);
    let root = node("Root", &[], &unterminated);
    assert_eq!(query_w(&root, "Name"), None);
}

#[test]
fn wide_query_converts_high_bytes_through_the_code_page() {
    let leaf = node("Name", &[0xe9, 0], &[]);
    let root = node("Root", &[], &leaf);
    assert_eq!(query_w(&root, "Name"), Some(NeValueW::Wide(vec![0xe9, 0])));
}
