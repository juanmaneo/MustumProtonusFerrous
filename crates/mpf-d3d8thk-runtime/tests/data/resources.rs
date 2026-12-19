//! Independent common.ver expectation; no runtime/builder imports or captured trace.
use super::{dword, pe, raw_offset, word, Result};

pub const STRINGS: [(&str, &str); 8] = [
    ("CompanyName", "Microsoft Corporation"),
    ("FileDescription", "Wine d3d8thk"),
    ("FileVersion", "5.3.2600.5512"),
    ("InternalName", "d3d8thk.dll"),
    ("LegalCopyright", "Copyright (c) 1993-2026 the Wine project authors (see the file AUTHORS for a complete list)"),
    ("OriginalFilename", "d3d8thk.dll"),
    ("ProductName", "Wine 11.22"),
    ("ProductVersion", "5.3.2600.5512"),
];
pub const FIXED: [u32; 13] = [
    0xfeef04bd, 0x10000, 0x50003, 0xa281588, 0x50003, 0xa281588, 0x3f, 0, 0x40004, 2, 0, 0, 0,
];
pub const VERSION_LEN: usize = 884;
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
                "Xine d3d8thk"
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
    let dirs = opt + if word(b, opt)? == 0x20b { 112 } else { 96 };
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
mod tests {
    use super::*;
    fn fixture(x64: bool) -> Vec<u8> {
        let mut b = vec![0; 2560];
        b[..2].copy_from_slice(b"MZ");
        b[60..64].copy_from_slice(&64u32.to_le_bytes());
        b[64..68].copy_from_slice(b"PE\0\0");
        b[70..72].copy_from_slice(&1u16.to_le_bytes());
        let optional: u16 = if x64 { 240 } else { 224 };
        b[84..86].copy_from_slice(&optional.to_le_bytes());
        b[88..90].copy_from_slice(&(if x64 { 0x20bu16 } else { 0x10b }).to_le_bytes());
        let dirs = 88 + if x64 { 112 } else { 96 };
        b[dirs + 16..dirs + 20].copy_from_slice(&4096u32.to_le_bytes());
        b[dirs + 20..dirs + 24].copy_from_slice(&972u32.to_le_bytes());
        let section = 88 + usize::from(optional);
        for (field, value) in [(12, 4096u32), (16, 2048), (20, 512)] {
            b[section + field..section + field + 4].copy_from_slice(&value.to_le_bytes());
        }
        for (depth, id) in [16u32, 1, 0].into_iter().enumerate() {
            let at = 512 + depth * 24;
            b[at + 14..at + 16].copy_from_slice(&1u16.to_le_bytes());
            b[at + 16..at + 20].copy_from_slice(&id.to_le_bytes());
            let child = ((depth + 1) * 24) as u32 | if depth < 2 { 0x80000000 } else { 0 };
            b[at + 20..at + 24].copy_from_slice(&child.to_le_bytes());
        }
        b[584..588].copy_from_slice(&4184u32.to_le_bytes());
        b[588..592].copy_from_slice(&(VERSION_LEN as u32).to_le_bytes());
        b[600..600 + VERSION_LEN].copy_from_slice(&version(false));
        b
    }
    #[test]
    fn static_audit_rejects_tree_metadata_payload_and_padding_changes() {
        for x64 in [false, true] {
            let b = fixture(x64);
            assert_eq!(offset(&b).unwrap(), 600);
            audit(&b).unwrap();
            let changed = altered(&b).unwrap();
            assert!(audit(&changed).is_err());
            assert_eq!(&changed[600..600 + VERSION_LEN], version(true));
            // Extra/named/misidentified leaves, wrong depth/extent/size/codepage,
            // semantic fields, strings and otherwise invisible padding all fail.
            for at in [
                524, 526, 528, 535, 552, 576, 583, 588, 592, 596, 600, 640, 638, 692, 728, 900,
                1406, 1407, 1483,
            ] {
                let mut bad = b.clone();
                bad[at] ^= 1;
                assert!(audit(&bad).is_err(), "x64={x64} offset={at}");
            }
            for at in 600..600 + VERSION_LEN {
                let mut bad = b.clone();
                bad[at] ^= 1;
                assert!(audit(&bad).is_err(), "x64={x64} payload offset={at}");
            }
            for length in [0, 64, 512, 599, 1483] {
                assert!(audit(&b[..length]).is_err());
            }
        }
    }
    #[test]
    fn full_version_is_source_constructed_with_one_meaningful_mutation() {
        let b = version(false);
        assert_eq!(b.len(), VERSION_LEN);
        assert_eq!(word(&b, 0).unwrap(), VERSION_LEN as u16);
        assert_eq!(word(&b, 2).unwrap(), 52);
        assert_eq!(word(&b, 92).unwrap(), 724);
        assert_eq!(word(&b, 128).unwrap(), 688);
        assert_eq!(word(&b, 816).unwrap(), 68);
        assert_eq!(word(&b, 848).unwrap(), 36);
        // WRC excludes each leaf's following sibling padding from its length.
        // These two inter-leaf gaps and every other byte remain significant.
        assert_eq!(&b[294..296], &[0, 0]);
        assert_eq!(&b[750..752], &[0, 0]);
        assert_eq!(
            &b[40..92],
            &FIXED
                .into_iter()
                .flat_map(u32::to_le_bytes)
                .collect::<Vec<_>>()
        );
        for (key, value) in STRINGS {
            for needle in [utf16(key), utf16(value)] {
                assert!(b.windows(needle.len()).any(|w| w == needle));
            }
        }
        let changed = version(true);
        let differences = b
            .iter()
            .zip(&changed)
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        assert_eq!(differences.len(), 1);
        assert_eq!(b[differences[0]], b'W');
        assert_eq!(changed[differences[0]], b'X');
        assert_ne!(trace(false), trace(true));
        assert_eq!(trace(false).lines().count(), 31);
        assert_eq!(
            trace(false)
                .lines()
                .filter(|l| l.starts_with("resource mode="))
                .count(),
            12
        );
        for short in [&[][..], &b[..64]] {
            assert!(offset(short).is_err());
        }
    }
}
