//! Cabinet filtering and deletion dispatch from Wine's `files.c`.

use crate::{
    convert_file_list, file_in_list, parse_del_node_rundll32, wide_prefix, AdvpackError, BACKSLASH,
};

/// `ADN_DEL_IF_EMPTY`: delete a directory only when it is already empty.
pub const ADN_DEL_IF_EMPTY: u32 = 0x1;

const DOT: &[u16] = &[b'.' as u16];
const DOT_DOT: &[u16] = &[b'.' as u16, b'.' as u16];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CabinetFile {
    pub name: Vec<u8>,
    pub extract: bool,
}

/// The fill_file_list filtering and ExtractFilesA count check, after successful
/// cabinet enumeration. None means no filtering (Extract enumerates all files).
/// A matching node retains its original DoExtract value; only nonmatches are
/// cleared. Count includes matching nodes, not distinct names. As with
/// file_in_list, case folding is ASCII-only rather than Windows ACP/locale.
/// Errors may leave node flags changed, as in Wine. This does not decompress CABs.
pub fn select_cabinet_files(
    file_list: Option<&[u8]>,
    nodes: &mut [CabinetFile],
) -> Result<(), AdvpackError> {
    let Some(file_list) = file_list else {
        return Ok(());
    };
    let length = file_list.iter().take_while(|&&byte| byte != 0).count();
    let (converted, expected) =
        convert_file_list(&file_list[..length]).ok_or(AdvpackError::Failed)?;
    let mut found = 0u64;
    for node in nodes {
        let length = node.name.iter().take_while(|&&byte| byte != 0).count();
        if file_in_list(&node.name[..length], &converted) {
            found += 1;
        } else {
            node.extract = false;
        }
    }
    if found == u64::from(expected) {
        Ok(())
    } else {
        Err(AdvpackError::Failed)
    }
}

/// DelNodeW's validation and dispatch. The callback supplies recursive deletion; this helper
/// neither deletes host files nor interprets `flags`.
pub fn del_node_with(
    filename: Option<&[u16]>,
    flags: u32,
    delete: impl FnOnce(&[u16], u32) -> Result<(), AdvpackError>,
) -> Result<(), AdvpackError> {
    let filename = filename
        .map(wide_prefix)
        .filter(|name| !name.is_empty())
        .ok_or(AdvpackError::Failed)?;
    delete(filename, flags)
}

/// DelNodeRunDLL32W's parsing followed by DelNodeW's validation/dispatch.
pub fn del_node_rundll32_with(
    command: &[u16],
    delete: impl FnOnce(&[u16], u32) -> Result<(), AdvpackError>,
) -> Result<(), AdvpackError> {
    let parsed = parse_del_node_rundll32(command);
    del_node_with(parsed.filename.as_deref(), parsed.flags, delete)
}

/// The kind of a file-system node that `DELNODE_recurse_dirtree` distinguishes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    File,
    Directory,
}

/// The file-system operations behind `DELNODE_recurse_dirtree`. Paths are wide strings without
/// a NUL. Each method reports the Win32 call's success as a bool.
pub trait DeleteTreeFs {
    /// `GetFileAttributesW`'s kind, or `None` when the path does not exist.
    fn kind(&self, path: &[u16]) -> Option<NodeKind>;
    /// The names `FindFirstFileW`/`FindNextFileW` return for `dir\*`, including `.` and `..`.
    /// `None` when enumeration fails from the start.
    fn entries(&self, dir: &[u16]) -> Option<Vec<Vec<u16>>>;
    /// `SetFileAttributesW(path, FILE_ATTRIBUTE_NORMAL)`.
    fn clear_attributes(&mut self, path: &[u16]) -> bool;
    fn remove_file(&mut self, path: &[u16]) -> bool;
    fn remove_directory(&mut self, path: &[u16]) -> bool;
}

/// DelNodeW with `DELNODE_recurse_dirtree`, run against `fs`.
///
/// A missing path fails without mutation, as Wine's missing-attribute result takes the
/// directory branch and its enumeration fails. Only `ADN_DEL_IF_EMPTY` is interpreted; other
/// flag bits are ignored, as in Wine. The name is cut at its first NUL, as `lstrcpyW` does.
pub fn delete_node_tree<F: DeleteTreeFs>(
    fs: &mut F,
    filename: Option<&[u16]>,
    flags: u32,
) -> Result<(), AdvpackError> {
    del_node_with(filename, flags, |path, flags| {
        if delete_recursively(fs, path, flags & ADN_DEL_IF_EMPTY != 0) {
            Ok(())
        } else {
            Err(AdvpackError::Failed)
        }
    })
}

fn delete_recursively<F: DeleteTreeFs>(fs: &mut F, path: &[u16], delete_if_empty: bool) -> bool {
    match fs.kind(path) {
        None => false,
        Some(NodeKind::File) => fs.clear_attributes(path) && fs.remove_file(path),
        Some(NodeKind::Directory) => {
            (delete_if_empty || remove_children(fs, path))
                && fs.clear_attributes(path)
                && fs.remove_directory(path)
        }
    }
}

/// Deletes the children of `dir`, stopping at the first failure. A failed enumeration leaves
/// nothing to delete, so it counts as success and the directory itself is then attempted.
fn remove_children<F: DeleteTreeFs>(fs: &mut F, dir: &[u16]) -> bool {
    let Some(entries) = fs.entries(dir) else {
        return true;
    };
    let mut prefix = dir.to_vec();
    if prefix.last() != Some(&BACKSLASH) {
        prefix.push(BACKSLASH);
    }
    for name in entries {
        if name == DOT || name == DOT_DOT {
            continue;
        }
        let mut child = prefix.clone();
        child.extend_from_slice(&name);
        if !delete_recursively(fs, &child, false) {
            return false;
        }
    }
    true
}

/// The argument check of `AdvInstallFileW`. The destination file name is not checked.
pub fn check_adv_install_file_args(
    source_dir: Option<&[u16]>,
    source_file: Option<&[u16]>,
    dest_dir: Option<&[u16]>,
) -> Result<(), AdvpackError> {
    if source_dir.is_none() || source_file.is_none() || dest_dir.is_none() {
        Err(AdvpackError::InvalidArgument)
    } else {
        Ok(())
    }
}

/// The argument check of `ExtractFilesA`, which `ExtractFilesW` shares after conversion.
pub fn check_extract_files_args(
    cab_name: Option<&[u8]>,
    expand_dir: Option<&[u8]>,
) -> Result<(), AdvpackError> {
    if cab_name.is_none() || expand_dir.is_none() {
        Err(AdvpackError::InvalidArgument)
    } else {
        Ok(())
    }
}
