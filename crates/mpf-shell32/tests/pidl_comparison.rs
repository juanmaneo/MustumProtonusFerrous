use mpf_shell32::{il_find_child, il_is_equal, il_is_parent};

fn file_item(name: &str) -> Vec<u8> {
    let mut item = vec![0, 0, 0x31];
    item.extend_from_slice(&[0; 11]);
    item.extend_from_slice(name.as_bytes());
    item.push(0);
    let size = item.len() as u16;
    item[..2].copy_from_slice(&size.to_le_bytes());
    item
}

fn pidl(items: &[Vec<u8>]) -> Vec<u8> {
    let mut out = items.concat();
    out.extend_from_slice(&[0, 0]);
    out
}

#[test]
fn public_comparison_apis_match_filesystem_item_names() {
    let parent = pidl(&[file_item("Docs")]);
    let child = pidl(&[file_item("docs"), file_item("Readme.txt")]);
    let same_child = pidl(&[file_item("DOCS"), file_item("README.TXT")]);

    assert_eq!(il_is_equal(&child, &same_child), Some(true));
    assert_eq!(il_is_equal(&parent, &child), Some(false));
    assert_eq!(il_is_parent(&parent, &child, true), Some(true));
    assert_eq!(il_is_parent(&parent, &child, false), Some(true));
    assert_eq!(
        il_find_child(&parent, &child),
        Some(file_item("docs").len())
    );
}

#[test]
fn public_comparison_apis_handle_roots_and_invalid_names() {
    let child = pidl(&[file_item("file.txt")]);
    let unsupported = pidl(&[vec![4, 0, 0x1f, 0]]);

    assert_eq!(il_is_parent(&[0, 0], &child, true), Some(true));
    assert_eq!(il_find_child(&[0, 0], &child), Some(0));
    assert_eq!(il_is_equal(&unsupported, &unsupported), None);
    assert_eq!(il_is_parent(&[3, 0, 0xaa], &child, false), None);
}
