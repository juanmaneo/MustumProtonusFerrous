//! Independent common.ver expectation; no runtime/builder imports or captured trace.
use super::{dword, pe, raw_offset, word, Result};

pub const STRINGS: [(&str, &str); 8] = [
    ("CompanyName", "Microsoft Corporation"),
    (
        "FileDescription",
        "Wine Direct3D Immediate Mode Utility Functions",
    ),
    ("FileVersion", "5.3.2180.14"),
    ("InternalName", "d3dim.dll"),
    ("LegalCopyright", "Copyright (c) 1993-2026 the Wine project authors (see the file AUTHORS for a complete list)"),
    ("OriginalFilename", "d3dim.dll"),
    ("ProductName", "Wine 11.22"),
    ("ProductVersion", "5.3.2180.14"),
];
pub const FIXED: [u32; 13] = [
    0xfeef04bd, 0x10000, 0x50003, 0x0884000e, 0x50003, 0x0884000e, 0x3f, 0, 0x40004, 2, 0, 0, 0,
];
pub const VERSION_LEN: usize = 936;
pub const VERSION_SHA256: &str = "cbfa7067dd532f4b8a100635901eefddd93417bd9b9db9322dfb954c81f4b578";
pub fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}
// WRC aligns keys/children on DWORD boundaries, but leaf lengths exclude the
// following sibling's padding. Container lengths include trailing alignment.
fn block(key: &str, kind: u16, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![0; 6];
    let length = if kind == 1 {
        value.len() / 2
    } else {
        value.len()
    };
    b[2..4].copy_from_slice(&(length as u16).to_le_bytes());
    b[4..6].copy_from_slice(&kind.to_le_bytes());
    b.extend(utf16(key));
    while !b.len().is_multiple_of(4) {
        b.push(0);
    }
    b.extend(value);
    for child in children {
        while !b.len().is_multiple_of(4) {
            b.push(0);
        }
        b.extend(child);
    }
    if !children.is_empty() {
        while !b.len().is_multiple_of(4) {
            b.push(0);
        }
    }
    let size = b.len() as u16;
    b[..2].copy_from_slice(&size.to_le_bytes());
    b
}
pub fn version(altered: bool) -> Vec<u8> {
    let strings = STRINGS
        .iter()
        .map(|(key, value)| {
            let value = if altered && *key == "FileDescription" {
                "Xine Direct3D Immediate Mode Utility Functions"
            } else {
                value
            };
            block(key, 1, &utf16(value), &[])
        })
        .collect::<Vec<_>>();
    let info = block(
        "StringFileInfo",
        0,
        &[],
        &[block("040904B0", 0, &[], &strings)],
    );
    let var = block(
        "VarFileInfo",
        0,
        &[],
        &[block("Translation", 0, &[9, 4, 0xb0, 4], &[])],
    );
    block(
        "VS_VERSION_INFO",
        0,
        &FIXED
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect::<Vec<_>>(),
        &[info, var],
    )
}
pub fn hex(b: &[u8]) -> String {
    b.iter().map(|v| format!("{v:02x}")).collect()
}
pub fn row(mode: &str, stage: &str, altered: bool) -> String {
    format!("resource mode={mode} stage={stage} types=1 names=1 leaves=1 type=16 id=1 lang=0000 len={VERSION_LEN} apis=AW-ex-enum-size-load-lock-free query=1 data={}\n", hex(&version(altered)))
}
pub fn trace(altered: bool) -> String {
    let mut out = String::new();
    for (mode, tag) in [("normal", 0), ("datafile", 1), ("image_resource", 2)] {
        let registered = u8::from(tag == 0);
        out.push_str(&format!(
            "resource-load mode={mode} stage=first tag={tag} registered={registered}\n"
        ));
        out.push_str(&row(mode, "first", altered));
        out.push_str(&format!("resource-repeat mode={mode} same={registered}\n"));
        out.push_str(&row(mode, "repeat", altered));
        out.push_str(&format!(
            "resource-free mode={mode} stage=repeat retained=1\n"
        ));
        out.push_str(&row(mode, "retained", altered));
        out.push_str(&format!("resource-free mode={mode} stage=final absent=1\n"));
        out.push_str(&format!(
            "resource-load mode={mode} stage=reload tag={tag} registered={registered}\n"
        ));
        out.push_str(&row(mode, "reload", altered));
        out.push_str(&format!(
            "resource-free mode={mode} stage=reload absent=1\n"
        ));
    }
    out.push_str("resources complete modes=3 loads=9 unloads=9 leaves=12\n");
    out
}
/// Walk every resource level; accept exactly one integer RT_VERSION/1/0 leaf.
/// Raw bytes are compared independently of how Wine maps resource handles.
pub fn offset(b: &[u8]) -> Result<usize> {
    let opt = pe(b)? + 24;
    if word(b, opt)? != 0x010b {
        return Err("version audit requires PE32".into());
    }
    let dirs = opt + 96;
    let rva = dword(b, dirs + 16)?;
    let size = dword(b, dirs + 20)? as usize;
    let root = raw_offset(b, rva)?;
    let end = root.checked_add(size).ok_or("resource size overflow")?;
    if size < 88 || end > b.len() {
        return Err("invalid resource directory extent".into());
    }
    let mut rel = 0usize;
    for (depth, id) in [16, 1, 0].into_iter().enumerate() {
        if rel.checked_add(24).is_none_or(|n| n > size) {
            return Err("resource directory outside extent".into());
        }
        let at = root + rel;
        if b.get(at..at + 12) != Some([0u8; 12].as_slice()) {
            return Err("resource directory 12-byte prefix must be zero".into());
        }
        if word(b, at + 12)? != 0 || word(b, at + 14)? != 1 || dword(b, at + 16)? != id {
            return Err("expected exactly RT_VERSION/1/0".into());
        }
        let child = dword(b, at + 20)?;
        if (child & 0x80000000 != 0) != (depth < 2) {
            return Err("wrong resource tree depth".into());
        }
        rel = (child & 0x7fffffff) as usize;
    }
    if rel.checked_add(16).is_none_or(|n| n > size) {
        return Err("resource leaf outside extent".into());
    }
    let at = root + rel;
    if dword(b, at + 4)? != VERSION_LEN as u32 || dword(b, at + 8)? != 0 || dword(b, at + 12)? != 0
    {
        return Err("version resource size/codepage/reserved".into());
    }
    let payload_rva = dword(b, at)?;
    let payload_rel = payload_rva
        .checked_sub(rva)
        .ok_or("version before resource directory")? as usize;
    if payload_rel
        .checked_add(VERSION_LEN)
        .is_none_or(|n| n > size)
    {
        return Err("version outside resource extent".into());
    }
    let payload = raw_offset(b, payload_rva)?;
    if b.get(payload..payload + VERSION_LEN).is_none() {
        return Err("short version resource".into());
    }
    Ok(payload)
}
pub fn audit(b: &[u8]) -> Result<()> {
    let at = offset(b)?;
    if b[at..at + VERSION_LEN] != version(false) {
        return Err("version bytes differ from pinned common.ver expectation".into());
    }
    Ok(())
}
pub fn altered(b: &[u8]) -> Result<Vec<u8>> {
    audit(b)?;
    let at = offset(b)?;
    let mut out = b.to_vec();
    out[at..at + VERSION_LEN].copy_from_slice(&version(true));
    Ok(out)
}

#[cfg(test)]
include!("resources_tests.rs");
