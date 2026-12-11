//! Safe PIDL byte-layout helpers from Wine's `dlls/shell32/pidl.c`.
//!
//! A PIDL is a sequence of little-endian `SHITEMID.cb` entries followed by
//! a two-byte zero terminator. Wine's pointer-based exports assume valid
//! memory; these slice-based equivalents return `None` for truncated or
//! malformed input rather than reading outside the supplied slice.
//! [`il_save_to_stream`] and [`il_load_from_stream`] provide the bounded,
//! length-prefixed PIDL stream format with typed validation and I/O errors.
//! [`sh_get_data_from_id_list_a`] extracts cached ANSI `FINDDATA` from a PIDL's first item.
//! [`sh_get_path_from_id_list_a`] composes bounded paths from drive-rooted ANSI filesystem PIDLs.
//! [`il_get_file_attributes`] reads its cached attributes and Wine's `RHSAC` letters.

mod pidl_attributes;
mod pidl_data;
mod pidl_path;
mod pidl_stream;

pub use pidl_attributes::{il_get_file_attributes, PidlFileAttributes};
pub use pidl_data::{sh_get_data_from_id_list_a, PidlDataError, PidlFindDataA};
pub use pidl_path::{
    sh_get_path_from_id_list_a, PidlPathError, SH_GET_PATH_FROM_ID_LIST_A_MAX_PATH,
};
pub use pidl_stream::{il_load_from_stream, il_save_to_stream, PidlStreamError};

/// Clones a complete terminated PIDL; malformed or truncated input returns `None`.
pub fn il_clone(pidl: &[u8]) -> Option<Vec<u8>> {
    let size = il_get_size(pidl)?;
    Some(pidl[..size].to_vec())
}

/// Clones the first item and replaces its successor with a terminator.
pub fn il_clone_first(pidl: &[u8]) -> Option<Vec<u8>> {
    let item_size = read_item_size(pidl, 0)?;
    if item_size == 0 {
        return pidl.get(..2).map(<[u8]>::to_vec);
    }
    if item_size < 2 {
        return None;
    }
    let end = item_size + 2;
    let mut clone = pidl.get(..end)?.to_vec();
    clone[item_size..end].fill(0);
    Some(clone)
}

/// Concatenates two PIDLs, with `None` representing a null input pointer.
pub fn il_combine(first: Option<&[u8]>, second: Option<&[u8]>) -> Option<Vec<u8>> {
    match (first, second) {
        (None, None) => None,
        (Some(pidl), None) | (None, Some(pidl)) => il_clone(pidl),
        (Some(first), Some(second)) => {
            let first_size = il_get_size(first)?;
            let second_size = il_get_size(second)?;
            let mut combined = Vec::with_capacity(first_size - 2 + second_size);
            combined.extend_from_slice(&first[..first_size - 2]);
            combined.extend_from_slice(&second[..second_size]);
            Some(combined)
        }
    }
}

/// Adds one `SHITEMID` to a PIDL, prepending it when `append` is false.
///
/// `item` contains exactly the bytes described by its `cb` field; the returned
/// PIDL is newly allocated and terminated. Neither input is modified.
pub fn il_append_id(pidl: &[u8], item: &[u8], append: bool) -> Option<Vec<u8>> {
    let item_size = read_item_size(item, 0)?;
    if item_size < 2 || item.len() != item_size {
        return None;
    }
    let mut item_pidl = item.to_vec();
    item_pidl.extend_from_slice(&[0, 0]);

    if append {
        il_combine(Some(pidl), Some(&item_pidl))
    } else {
        il_combine(Some(&item_pidl), Some(pidl))
    }
}

/// Returns the byte size of a terminated PIDL, including its zero terminator.
pub fn il_get_size(pidl: &[u8]) -> Option<usize> {
    let mut offset = 0usize;
    loop {
        let item_size = read_item_size(pidl, offset)?;
        if item_size == 0 {
            return offset.checked_add(2);
        }
        if item_size < 2 {
            return None;
        }
        offset += item_size;
    }
}

/// Returns the next item's offset; `None` means malformed input or a terminator.
pub fn il_get_next(pidl: &[u8], offset: usize) -> Option<usize> {
    let item_size = read_item_size(pidl, offset)?;
    if item_size == 0 || item_size < 2 {
        return None;
    }
    let next = offset + item_size;
    read_item_size(pidl, next)?;
    Some(next)
}

/// Returns the byte offset of the final non-terminator item.
///
/// For an empty (desktop) PIDL, the terminator at byte zero is the last ID,
/// matching Wine's `ILFindLastID` behavior.
pub fn il_find_last_id(pidl: &[u8]) -> Option<usize> {
    let mut offset = 0usize;
    let mut last = 0usize;
    loop {
        let item_size = read_item_size(pidl, offset)?;
        if item_size == 0 {
            return Some(last);
        }
        if item_size < 2 {
            return None;
        }
        last = offset;
        offset += item_size;
    }
}

/// Removes the final item by writing a zero length at its header.
///
/// Returns `false` for an empty PIDL, matching `ILRemoveLastID` on the desktop.
pub fn il_remove_last_id(pidl: &mut [u8]) -> bool {
    match il_find_last_id(pidl) {
        Some(offset) if read_item_size(pidl, offset) != Some(0) => {
            pidl[offset..offset + 2].fill(0);
            true
        }
        Some(_) | None => false,
    }
}

/// Compares two PIDLs by item names, case-insensitively.
///
/// Supports ANSI filesystem PIDL item types used by Wine's `ILIsEqual` path;
/// malformed lists or item types without a supported simple name return `None`.
pub fn il_is_equal(first: &[u8], second: &[u8]) -> Option<bool> {
    let first_items = named_items(first)?;
    let second_items = named_items(second)?;

    Some(
        first_items.len() == second_items.len()
            && first_items
                .iter()
                .zip(&second_items)
                .all(|((first_name, _), (second_name, _))| {
                    first_name.eq_ignore_ascii_case(second_name)
                }),
    )
}

/// Tests whether `parent` is a prefix of `child` by case-insensitive item name.
///
/// When `immediate` is true, `child` must contain exactly one additional item.
pub fn il_is_parent(parent: &[u8], child: &[u8], immediate: bool) -> Option<bool> {
    let parent_items = named_items(parent)?;
    let child_items = named_items(child)?;

    if parent_items.len() > child_items.len()
        || !parent_items
            .iter()
            .zip(&child_items)
            .all(|((parent_name, _), (child_name, _))| parent_name.eq_ignore_ascii_case(child_name))
    {
        return Some(false);
    }

    Some(!immediate || child_items.len() == parent_items.len() + 1)
}

/// Returns the byte offset in `child` of the first item after a matching prefix.
///
/// An empty `parent` matches from offset zero; equal lists return the terminator offset.
pub fn il_find_child(parent: &[u8], child: &[u8]) -> Option<usize> {
    let parent_items = named_items(parent)?;
    let child_items = named_items(child)?;

    if parent_items.len() > child_items.len()
        || !parent_items
            .iter()
            .zip(&child_items)
            .all(|((parent_name, _), (child_name, _))| parent_name.eq_ignore_ascii_case(child_name))
    {
        return None;
    }

    if parent_items.len() == child_items.len() {
        il_get_size(child)?.checked_sub(2)
    } else {
        Some(child_items[parent_items.len()].1)
    }
}

fn named_items(pidl: &[u8]) -> Option<Vec<(&[u8], usize)>> {
    let size = il_get_size(pidl)?;
    let mut items = Vec::new();
    let mut offset = 0;

    while offset < size - 2 {
        let item_size = read_item_size(pidl, offset)?;
        let end = offset.checked_add(item_size)?;
        let item = pidl.get(offset..end)?;
        items.push((item_name(item)?, offset));
        offset = end;
    }

    Some(items)
}

fn item_name(item: &[u8]) -> Option<&[u8]> {
    // PT_FOLDER1, PT_FOLDER, PT_VALUE, and PT_IESPECIAL2 use FileStruct names.
    if !matches!(item.get(2)?, 0x30 | 0x31 | 0x32 | 0xb1) {
        return None;
    }

    item.get(14..)?.split(|byte| *byte == 0).next()
}

fn read_item_size(pidl: &[u8], offset: usize) -> Option<usize> {
    let bytes = pidl.get(offset..)?.get(..2)?;
    Some(usize::from(u16::from_le_bytes([bytes[0], bytes[1]])))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIDL: &[u8] = &[3, 0, 0xaa, 4, 0, 0xbb, 0xcc, 0, 0];

    #[test]
    fn clone_copies_entire_list_and_first_item() {
        assert_eq!(il_clone(PIDL), Some(PIDL.to_vec()));
        assert_eq!(il_clone_first(PIDL), Some(vec![3, 0, 0xaa, 0, 0]));
        assert_eq!(il_clone_first(&[0, 0]), Some(vec![0, 0]));
        assert_eq!(il_clone_first(&[0]), None);
        assert_eq!(il_clone(&[0, 0]), Some(vec![0, 0]));
    }

    #[test]
    fn clone_rejects_truncated_and_malformed_lists() {
        assert_eq!(il_clone(&[3, 0, 0xaa]), None);
        assert_eq!(il_clone_first(&[3, 0, 0xaa]), None);
        assert_eq!(il_clone_first(&[4, 0, 0xaa]), None);
        assert_eq!(il_clone_first(&[]), None);
        assert_eq!(il_clone_first(&[1]), None);
        assert_eq!(il_clone_first(&[1, 0, 0, 0]), None);
    }

    #[test]
    fn combine_handles_nulls_and_concatenates_lists() {
        let first = &[3, 0, 0xaa, 0, 0];
        let second = &[4, 0, 0xbb, 0xcc, 0, 0];
        assert_eq!(il_combine(None, None), None);
        assert_eq!(il_combine(Some(first), None), Some(first.to_vec()));
        assert_eq!(il_combine(None, Some(second)), Some(second.to_vec()));
        assert_eq!(il_combine(Some(first), Some(second)), Some(PIDL.to_vec()));
    }

    #[test]
    fn combine_rejects_malformed_lists() {
        assert_eq!(il_combine(Some(&[3, 0, 0xaa]), Some(&[0, 0])), None);
        assert_eq!(il_combine(Some(&[0, 0]), Some(&[1, 0, 0, 0])), None);
    }

    #[test]
    fn append_id_appends_or_prepends_one_item() {
        let base = &[3, 0, 0xaa, 0, 0];
        let item = &[4, 0, 0xbb, 0xcc];

        assert_eq!(
            il_append_id(base, item, true),
            Some(vec![3, 0, 0xaa, 4, 0, 0xbb, 0xcc, 0, 0])
        );
        assert_eq!(
            il_append_id(base, item, false),
            Some(vec![4, 0, 0xbb, 0xcc, 3, 0, 0xaa, 0, 0])
        );
        assert_eq!(
            il_append_id(&[0, 0], item, true),
            Some(vec![4, 0, 0xbb, 0xcc, 0, 0])
        );
        assert_eq!(il_append_id(base, &[0, 0], false), None);
    }

    #[test]
    fn append_id_rejects_malformed_or_multiple_items() {
        assert_eq!(il_append_id(&[0, 0], &[4, 0, 0xaa], true), None);
        assert_eq!(il_append_id(&[0, 0], &[0, 0], true), None);
        assert_eq!(il_append_id(&[0, 0], &[4], true), None);
        assert_eq!(il_append_id(&[0, 0], PIDL, true), None);
        assert_eq!(il_append_id(&[1, 0, 0, 0], &[2, 0, 0xaa, 0, 0], true), None);
    }

    #[test]
    fn size_includes_terminator() {
        assert_eq!(il_get_size(PIDL), Some(9));
        assert_eq!(il_get_size(&[0, 0]), Some(2));
    }

    #[test]
    fn next_advances_by_little_endian_item_size() {
        assert_eq!(il_get_next(PIDL, 0), Some(3));
        assert_eq!(il_get_next(PIDL, 3), Some(7));
        assert_eq!(il_get_next(PIDL, 7), None);
    }

    #[test]
    fn last_id_returns_final_item_or_empty_terminator() {
        assert_eq!(il_find_last_id(PIDL), Some(3));
        assert_eq!(il_find_last_id(&[0, 0]), Some(0));
    }

    #[test]
    fn remove_last_id_shortens_and_preserves_terminator() {
        let mut pidl = PIDL.to_vec();
        assert!(il_remove_last_id(&mut pidl));
        assert_eq!(pidl, [3, 0, 0xaa, 0, 0, 0xbb, 0xcc, 0, 0]);
        assert_eq!(il_get_size(&pidl), Some(5));
        assert!(il_remove_last_id(&mut pidl));
        assert_eq!(pidl, [0, 0, 0xaa, 0, 0, 0xbb, 0xcc, 0, 0]);
        assert!(!il_remove_last_id(&mut pidl));
    }

    #[test]
    fn remove_last_id_rejects_malformed_input() {
        assert!(!il_remove_last_id(&mut []));
        assert!(!il_remove_last_id(&mut [1, 0, 0, 0]));
    }

    #[test]
    fn truncated_headers_and_items_are_rejected() {
        assert_eq!(il_get_size(&[]), None);
        assert_eq!(il_get_size(&[1]), None);
        assert_eq!(il_get_size(&[3, 0, 0xaa]), None);
        assert_eq!(il_get_next(&[0], 0), None);
        assert_eq!(il_get_next(&[1, 0], 0), None);
        assert_eq!(il_get_next(&[3, 0, 0xaa], 0), None);
        assert_eq!(il_find_last_id(&[3, 0, 0xaa]), None);
    }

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
    fn equal_compares_names_case_insensitively() {
        let first = pidl(&[file_item("Docs"), file_item("a.txt")]);
        let second = pidl(&[file_item("DOCS"), file_item("A.TXT")]);
        assert_eq!(il_is_equal(&first, &second), Some(true));
        assert_eq!(
            il_is_equal(&first, &pidl(&[file_item("Docs")])),
            Some(false)
        );
        assert_eq!(il_is_equal(&[0, 0], &[0, 0]), Some(true));
        assert_eq!(il_is_equal(&[0, 0], &first), Some(false));
    }

    #[test]
    fn equal_rejects_malformed_and_unnamed_items() {
        let guid = vec![4, 0, 0x1f, 0];
        assert_eq!(
            il_is_equal(&pidl(std::slice::from_ref(&guid)), &pidl(&[guid])),
            None
        );
        assert_eq!(il_is_equal(&[3, 0, 0xaa], &[0, 0]), None);
    }

    #[test]
    fn parent_checks_prefix_and_immediacy() {
        let parent = pidl(&[file_item("a")]);
        let child = pidl(&[file_item("a"), file_item("b")]);
        let grandchild = pidl(&[file_item("a"), file_item("b"), file_item("c")]);
        let other = pidl(&[file_item("x"), file_item("b")]);

        assert_eq!(il_is_parent(&parent, &child, true), Some(true));
        assert_eq!(il_is_parent(&parent, &grandchild, true), Some(false));
        assert_eq!(il_is_parent(&parent, &grandchild, false), Some(true));
        assert_eq!(il_is_parent(&parent, &parent, true), Some(false));
        assert_eq!(il_is_parent(&parent, &parent, false), Some(true));
        assert_eq!(il_is_parent(&child, &parent, false), Some(false));
        assert_eq!(il_is_parent(&other, &child, false), Some(false));
        assert_eq!(il_is_parent(&[0, 0], &parent, true), Some(true));
        assert_eq!(il_is_parent(&[0, 0], &child, true), Some(false));
        assert_eq!(il_is_parent(&[0, 0], &[0, 0], false), Some(true));
        assert_eq!(il_is_parent(&[3, 0, 0xaa], &child, true), None);
    }

    #[test]
    fn find_child_returns_offset_of_remaining_items() {
        let base = pidl(&[file_item("a")]);
        let child = pidl(&[file_item("a"), file_item("b")]);

        assert_eq!(il_find_child(&base, &child), Some(file_item("a").len()));
        assert_eq!(il_find_child(&child, &child), Some(child.len() - 2));
        assert_eq!(il_find_child(&[0, 0], &child), Some(0));
        assert_eq!(il_find_child(&child, &base), None);
        assert_eq!(il_find_child(&base, &pidl(&[file_item("x")])), None);
        assert_eq!(il_find_child(&[3, 0, 0xaa], &child), None);
    }

    #[test]
    fn malformed_lengths_and_offsets_are_rejected() {
        assert_eq!(il_get_size(&[1, 0, 0, 0]), None);
        assert_eq!(il_find_last_id(&[1, 0, 0, 0]), None);
        assert_eq!(il_get_next(PIDL, usize::MAX), None);
        assert_eq!(il_get_next(PIDL, 9), None);
    }
}
