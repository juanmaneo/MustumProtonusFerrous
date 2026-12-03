use mpf_advpack::*;
use std::collections::{BTreeMap, BTreeSet};

const ADN: u32 = ADN_DEL_IF_EMPTY;

fn w(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn key(path: &[u16]) -> String {
    let text = String::from_utf16_lossy(path);
    text.strip_suffix('\\').unwrap_or(&text).to_string()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct MemFs {
    nodes: BTreeMap<String, NodeKind>,
    unsearchable: BTreeSet<String>,
    attribute_locked: BTreeSet<String>,
    undeletable: BTreeSet<String>,
}

impl MemFs {
    fn with_file(mut self, path: &str) -> Self {
        self.nodes.insert(path.to_string(), NodeKind::File);
        self
    }

    fn with_dir(mut self, path: &str) -> Self {
        self.nodes.insert(path.to_string(), NodeKind::Directory);
        self
    }

    fn unsearchable(mut self, path: &str) -> Self {
        self.unsearchable.insert(path.to_string());
        self
    }

    fn locked(mut self, path: &str) -> Self {
        self.attribute_locked.insert(path.to_string());
        self
    }

    fn undeletable(mut self, path: &str) -> Self {
        self.undeletable.insert(path.to_string());
        self
    }

    fn exists(&self, path: &str) -> bool {
        self.nodes.contains_key(path)
    }

    fn children(&self, dir: &str) -> Vec<String> {
        let prefix = format!("{dir}\\");
        self.nodes
            .keys()
            .filter_map(|path| path.strip_prefix(&prefix))
            .filter(|rest| !rest.is_empty() && !rest.contains('\\'))
            .map(str::to_string)
            .collect()
    }
}

impl DeleteTreeFs for MemFs {
    fn kind(&self, path: &[u16]) -> Option<NodeKind> {
        self.nodes.get(&key(path)).copied()
    }

    fn entries(&self, dir: &[u16]) -> Option<Vec<Vec<u16>>> {
        let dir = key(dir);
        if self.nodes.get(&dir) != Some(&NodeKind::Directory) || self.unsearchable.contains(&dir) {
            return None;
        }
        let mut names = vec![w("."), w("..")];
        names.extend(self.children(&dir).iter().map(|name| w(name)));
        Some(names)
    }

    fn clear_attributes(&mut self, path: &[u16]) -> bool {
        let path = key(path);
        self.nodes.contains_key(&path) && !self.attribute_locked.contains(&path)
    }

    fn remove_file(&mut self, path: &[u16]) -> bool {
        let path = key(path);
        if self.nodes.get(&path) != Some(&NodeKind::File) || self.undeletable.contains(&path) {
            return false;
        }
        self.nodes.remove(&path);
        true
    }

    fn remove_directory(&mut self, path: &[u16]) -> bool {
        let path = key(path);
        if self.nodes.get(&path) != Some(&NodeKind::Directory)
            || self.undeletable.contains(&path)
            || !self.children(&path).is_empty()
        {
            return false;
        }
        self.nodes.remove(&path);
        true
    }
}

fn delete(fs: &mut MemFs, path: &str, flags: u32) -> Result<(), AdvpackError> {
    let name = w(path);
    delete_node_tree(fs, Some(name.as_slice()), flags)
}

#[test]
fn delnode_rejects_null_and_empty_names_without_touching_the_tree() {
    let before = MemFs::default().with_file("C:\\keep.txt");
    for name in [None, Some(w(""))] {
        let mut fs = before.clone();
        assert_eq!(
            delete_node_tree(&mut fs, name.as_deref(), 0),
            Err(AdvpackError::Failed)
        );
        assert_eq!(fs, before);
    }
}

#[test]
fn delnode_deletes_a_single_file_with_flags_zero() {
    let mut fs = MemFs::default().with_file("C:\\DelNodeTestFile1");
    assert_eq!(delete(&mut fs, "C:\\DelNodeTestFile1", 0), Ok(()));
    assert!(!fs.exists("C:\\DelNodeTestFile1"));
}

#[test]
fn delnode_deletes_an_empty_directory_with_and_without_adn() {
    let mut fs = MemFs::default().with_dir("C:\\DelNodeTestDir");
    assert_eq!(delete(&mut fs, "C:\\DelNodeTestDir", 0), Ok(()));
    assert!(!fs.exists("C:\\DelNodeTestDir"));

    let mut fs = MemFs::default().with_dir("C:\\DelNodeTestDir");
    assert_eq!(delete(&mut fs, "C:\\DelNodeTestDir", ADN), Ok(()));
    assert!(!fs.exists("C:\\DelNodeTestDir"));
}

#[test]
fn delnode_adn_refuses_a_directory_with_one_file_until_flags_zero() {
    let mut fs = MemFs::default()
        .with_dir("C:\\DelNodeTestDir")
        .with_file("C:\\DelNodeTestDir\\DelNodeTestFile1");
    assert_eq!(
        delete(&mut fs, "C:\\DelNodeTestDir", ADN),
        Err(AdvpackError::Failed)
    );
    assert!(fs.exists("C:\\DelNodeTestDir"));
    assert!(fs.exists("C:\\DelNodeTestDir\\DelNodeTestFile1"));

    assert_eq!(delete(&mut fs, "C:\\DelNodeTestDir", 0), Ok(()));
    assert!(!fs.exists("C:\\DelNodeTestDir"));
}

#[test]
fn delnode_deletes_a_directory_containing_several_files() {
    let mut fs = MemFs::default()
        .with_dir("C:\\DelNodeTestDir")
        .with_file("C:\\DelNodeTestDir\\DelNodeTestFile1")
        .with_file("C:\\DelNodeTestDir\\DelNodeTestFile2")
        .with_file("C:\\DelNodeTestDir\\DelNodeTestFile3");
    assert_eq!(delete(&mut fs, "C:\\DelNodeTestDir", 0), Ok(()));
    assert_eq!(fs, MemFs::default());
}

#[test]
fn missing_path_fails_without_mutating_anything() {
    let before = MemFs::default().with_file("C:\\other.txt");
    for flags in [0, ADN] {
        let mut fs = before.clone();
        assert_eq!(
            delete(&mut fs, "C:\\missing", flags),
            Err(AdvpackError::Failed)
        );
        assert_eq!(fs, before);
    }
}

#[test]
fn adn_only_applies_to_directories_so_files_are_always_deleted() {
    let mut fs = MemFs::default().with_file("C:\\a.txt");
    assert_eq!(delete(&mut fs, "C:\\a.txt", ADN), Ok(()));
    assert!(!fs.exists("C:\\a.txt"));
}

#[test]
fn adn_on_an_empty_directory_still_needs_its_attributes_cleared() {
    let mut fs = MemFs::default().with_dir("C:\\empty").locked("C:\\empty");
    assert_eq!(delete(&mut fs, "C:\\empty", ADN), Err(AdvpackError::Failed));
    assert!(fs.exists("C:\\empty"));
}

#[test]
fn directory_attribute_failure_after_children_is_reported_but_children_stay_deleted() {
    let mut fs = MemFs::default()
        .with_dir("C:\\dir")
        .with_file("C:\\dir\\a.txt")
        .locked("C:\\dir");
    assert_eq!(delete(&mut fs, "C:\\dir", 0), Err(AdvpackError::Failed));
    assert!(!fs.exists("C:\\dir\\a.txt"));
    assert!(fs.exists("C:\\dir"));
}

#[test]
fn first_child_failure_stops_later_siblings_and_keeps_the_directory() {
    let mut fs = MemFs::default()
        .with_dir("C:\\dir")
        .with_file("C:\\dir\\a.txt")
        .with_file("C:\\dir\\b.txt")
        .locked("C:\\dir\\a.txt");
    assert_eq!(delete(&mut fs, "C:\\dir", 0), Err(AdvpackError::Failed));
    assert!(fs.exists("C:\\dir\\a.txt"));
    assert!(fs.exists("C:\\dir\\b.txt"));
    assert!(fs.exists("C:\\dir"));
}

#[test]
fn undeletable_file_keeps_its_directory() {
    let mut fs = MemFs::default()
        .with_dir("C:\\dir")
        .with_file("C:\\dir\\a.txt")
        .undeletable("C:\\dir\\a.txt");
    assert_eq!(delete(&mut fs, "C:\\dir", 0), Err(AdvpackError::Failed));
    assert!(fs.exists("C:\\dir\\a.txt"));
    assert!(fs.exists("C:\\dir"));
}

#[test]
fn undeletable_directory_fails_after_its_children_are_removed() {
    let mut fs = MemFs::default()
        .with_dir("C:\\dir")
        .with_file("C:\\dir\\a.txt")
        .undeletable("C:\\dir");
    assert_eq!(delete(&mut fs, "C:\\dir", 0), Err(AdvpackError::Failed));
    assert!(!fs.exists("C:\\dir\\a.txt"));
    assert!(fs.exists("C:\\dir"));
}

#[test]
fn nested_directories_are_removed_recursively() {
    let mut fs = MemFs::default()
        .with_dir("C:\\a")
        .with_dir("C:\\a\\b")
        .with_file("C:\\a\\b\\c.txt")
        .with_dir("C:\\a\\d")
        .with_file("C:\\a\\e.txt");
    assert_eq!(delete(&mut fs, "C:\\a", 0), Ok(()));
    assert_eq!(fs, MemFs::default());
}

#[test]
fn unsearchable_empty_directory_is_still_removed() {
    let mut fs = MemFs::default().with_dir("C:\\dir").unsearchable("C:\\dir");
    assert_eq!(delete(&mut fs, "C:\\dir", 0), Ok(()));
    assert!(!fs.exists("C:\\dir"));
}

#[test]
fn unsearchable_directory_with_children_fails_and_is_kept() {
    let mut fs = MemFs::default()
        .with_dir("C:\\dir")
        .with_file("C:\\dir\\a.txt")
        .unsearchable("C:\\dir");
    assert_eq!(delete(&mut fs, "C:\\dir", 0), Err(AdvpackError::Failed));
    assert!(fs.exists("C:\\dir\\a.txt"));
    assert!(fs.exists("C:\\dir"));
}

#[test]
fn trailing_backslash_on_the_root_does_not_double_the_separator() {
    let mut fs = MemFs::default()
        .with_dir("C:\\work")
        .with_file("C:\\work\\a.txt");
    assert_eq!(delete(&mut fs, "C:\\work\\", 0), Ok(()));
    assert_eq!(fs, MemFs::default());
}

#[test]
fn only_the_adn_bit_changes_directory_handling() {
    let mut fs = MemFs::default()
        .with_dir("C:\\dir")
        .with_file("C:\\dir\\a.txt");
    assert_eq!(delete(&mut fs, "C:\\dir", 0x2), Ok(()));
    assert_eq!(fs, MemFs::default());

    let mut fs = MemFs::default()
        .with_dir("C:\\dir")
        .with_file("C:\\dir\\a.txt");
    assert_eq!(
        delete(&mut fs, "C:\\dir", ADN | 0x2),
        Err(AdvpackError::Failed)
    );
    assert!(fs.exists("C:\\dir\\a.txt"));
}

#[test]
fn name_is_truncated_at_its_first_nul_like_lstrcpyw() {
    let mut fs = MemFs::default().with_file("C:\\a.txt");
    let name = w("C:\\a.txt\0ignored");
    assert_eq!(delete_node_tree(&mut fs, Some(name.as_slice()), 0), Ok(()));
    assert_eq!(fs, MemFs::default());
}
