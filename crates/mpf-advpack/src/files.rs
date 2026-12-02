//! Cabinet filtering and deletion dispatch from Wine's `files.c`.

use crate::{convert_file_list, file_in_list, parse_del_node_rundll32, wide_prefix, AdvpackError};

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

/// DelNodeW's validation and dispatch. The callback supplies recursive deletion;
/// this helper neither deletes host files nor invents behavior for ignored flags.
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
