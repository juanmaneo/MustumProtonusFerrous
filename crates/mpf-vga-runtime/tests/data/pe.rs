use super::{Result, Target};

pub const STRINGS: [(&str, &str); 8] = [
    ("CompanyName", "Microsoft Corporation"),
    ("FileDescription", "Wine vga"),
    ("FileVersion", "6.1.7600.16385"),
    ("InternalName", "vga.dll"),
    (
        "LegalCopyright",
        "Copyright (c) 1993-2026 the Wine project authors (see the file AUTHORS for a complete list)",
    ),
    ("OriginalFilename", "vga.dll"),
    ("ProductName", "Wine 11.22"),
    ("ProductVersion", "6.1.7600.16385"),
];
pub const FIXED: [u32; 13] = [
    0xfeef04bd, 0x10000, 0x60001, 0x1db04001, 0x60001, 0x1db04001, 0x3f, 0, 0x40004, 2, 0, 0, 0,
];
pub fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}
pub fn block(key: &str, kind: u16, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![0; 6];
    b[2..4].copy_from_slice(
        &((if kind == 1 {
            value.len() / 2
        } else {
            value.len()
        }) as u16)
            .to_le_bytes(),
    );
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
    let len = b.len() as u16;
    b[..2].copy_from_slice(&len.to_le_bytes());
    b
}
// Independent full common.ver expectation, not a blob extracted from either image.
pub fn expected_version() -> Vec<u8> {
    let strings = STRINGS
        .iter()
        .map(|(key, value)| block(key, 1, &utf16(value), &[]))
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
pub fn bytes(b: &[u8], o: usize, n: usize) -> Result<&[u8]> {
    b.get(o..o.checked_add(n).ok_or("offset overflow")?)
        .ok_or_else(|| format!("truncated at {o:#x}+{n:#x}"))
}
pub fn word(b: &[u8], o: usize) -> Result<u16> {
    Ok(u16::from_le_bytes(bytes(b, o, 2)?.try_into().unwrap()))
}
pub fn dword(b: &[u8], o: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(bytes(b, o, 4)?.try_into().unwrap()))
}
fn require(ok: bool, why: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(why.into())
    }
}
#[derive(Debug)]
pub struct Audit {
    pub resource_offset: usize,
    pub version_offset: usize,
    pub directory_offset: usize,
}
pub fn marker(b: &[u8], builtin: bool) -> Result<()> {
    let needle = b"Wine builtin DLL";
    let present = b.windows(needle.len()).any(|w| w == needle);
    require(present == builtin, "builtin marker identity mismatch")
}
pub fn audit(b: &[u8], target: Target) -> Result<Audit> {
    require(bytes(b, 0, 2)? == b"MZ", "missing MZ")?;
    let p = dword(b, 0x3c)? as usize;
    require((64..=1024 * 1024).contains(&p), "invalid PE offset")?;
    require(bytes(b, p, 4)? == b"PE\0\0", "missing PE")?;
    let (machine, magic) = target.headers();
    require(word(b, p + 4)? == machine, "wrong machine")?;
    let flags = word(b, p + 22)?;
    require(
        flags & 0x2000 == 0 && flags & 2 != 0,
        "must be executable image with DLL bit CLEAR",
    )?;
    let sections = word(b, p + 6)? as usize;
    require((1..=16).contains(&sections), "invalid section count")?;
    let opt_size = word(b, p + 20)? as usize;
    let opt = bytes(b, p + 24, opt_size)?;
    require(word(opt, 0)? == magic, "wrong optional magic")?;
    require(
        dword(opt, 4)? == 0 && dword(opt, 8)? != 0 && dword(opt, 12)? == 0,
        "not initialized data-only (SizeOfCode/data/bss)",
    )?;
    require(
        dword(opt, 16)? == 0 && dword(opt, 20)? == 0,
        "entrypoint or code base",
    )?;
    if target == Target::X86 {
        require(dword(opt, 24)? == 0, "unexpected BaseOfData")?;
    }
    require(
        word(opt, 40)? == 1 && word(opt, 42)? == 0,
        "wrong OS version (expected source 1.0)",
    )?;
    require(word(opt, 68)? == 1, "not native subsystem")?;
    let dirs = if target == Target::X64 { 112 } else { 96 };
    require(
        dword(opt, dirs - 4)? == 16,
        "must have exactly 16 directories",
    )?;
    bytes(opt, dirs, 16 * 8)?;
    for i in 0..16 {
        if i != 2 {
            require(
                dword(opt, dirs + i * 8)? == 0 && dword(opt, dirs + i * 8 + 4)? == 0,
                &format!(
                    "unexpected data directory {i}: exports/imports/TLS/exceptions/forwarders forbidden"
                ),
            )?;
        }
    }
    let rva = dword(opt, dirs + 16)?;
    let size = dword(opt, dirs + 20)? as usize;
    require(rva != 0 && size >= 88, "missing resources")?;
    let table = p + 24 + opt_size;
    let headers = dword(opt, 60)? as usize;
    require(
        headers >= table + sections * 40 && headers <= b.len(),
        "invalid SizeOfHeaders",
    )?;
    let section_align = dword(opt, 32)?;
    let file_align = dword(opt, 36)?;
    let image_size = dword(opt, 56)? as u64;
    require(
        file_align.is_power_of_two()
            && (512..=65536).contains(&file_align)
            && section_align.is_power_of_two()
            && section_align >= file_align,
        "invalid file/section alignment",
    )?;
    require(
        headers.is_multiple_of(file_align as usize)
            && image_size != 0
            && image_size.is_multiple_of(section_align as u64),
        "invalid header/image size alignment",
    )?;
    let mut ranges = Vec::new();
    let mut resource_offset = None;
    for i in 0..sections {
        let s = bytes(b, table + i * 40, 40)?;
        let flags = dword(s, 36)?;
        require(
            flags & (0x20 | 0x20000000 | 0x80) == 0,
            "code/executable/uninitialized section",
        )?;
        let va = dword(s, 12)? as u64;
        let raw_size = dword(s, 16)? as usize;
        let raw = dword(s, 20)? as usize;
        let virtual_size = dword(s, 8)? as u64;
        require(raw_size > 0 && raw >= headers, "unbacked section")?;
        require(
            raw.is_multiple_of(file_align as usize)
                && raw_size.is_multiple_of(file_align as usize)
                && va >= headers as u64
                && va.is_multiple_of(section_align as u64)
                && va + virtual_size.max(raw_size as u64) <= image_size,
            "section alignment/image bounds",
        )?;
        bytes(b, raw, raw_size)?;
        for &(a, z, v, n) in &ranges {
            require(raw + raw_size <= a || raw >= z, "overlapping raw sections")?;
            require(
                va + virtual_size.max(raw_size as u64) <= v || va >= n,
                "overlapping virtual sections",
            )?;
        }
        ranges.push((
            raw,
            raw + raw_size,
            va,
            va + virtual_size.max(raw_size as u64),
        ));
        if (rva as u64) >= va && rva as u64 + size as u64 <= va + raw_size as u64 {
            require(resource_offset.is_none(), "ambiguous resource RVA")?;
            require(&s[..8] == b".rsrc\0\0\0", "resource outside .rsrc")?;
            resource_offset = Some(raw + (rva as u64 - va) as usize);
        }
    }
    let resource_offset = resource_offset.ok_or("unbacked resource directory")?;
    let r = bytes(b, resource_offset, size)?;
    fn entry(r: &[u8], dir: usize, id: u32, subdir: bool) -> Result<usize> {
        require(
            dword(r, dir)? == 0 && word(r, dir + 8)? == 0 && word(r, dir + 10)? == 0,
            "resource directory metadata",
        )?;
        require(
            word(r, dir + 12)? == 0 && word(r, dir + 14)? == 1,
            "resource inventory must be exactly one type/name/language",
        )?;
        require(
            dword(r, dir + 16)? == id,
            "wrong resource type/name/language",
        )?;
        let v = dword(r, dir + 20)?;
        require((v & 0x80000000 != 0) == subdir, "resource tree entry kind")?;
        let offset = (v & 0x7fffffff) as usize;
        require(offset >= dir + 24, "cyclic or overlapping resource tree")?;
        bytes(r, offset, 16)?;
        Ok(offset)
    }
    let t = entry(r, 0, 16, true)?;
    let n = entry(r, t, 1, true)?;
    let leaf = entry(r, n, 0, false)?;
    let data_rva = dword(r, leaf)?;
    let len = dword(r, leaf + 4)? as usize;
    require(
        dword(r, leaf + 8)? == 0 && dword(r, leaf + 12)? == 0,
        "resource codepage/reserved",
    )?;
    let delta = data_rva
        .checked_sub(rva)
        .ok_or("resource data before resource directory")? as usize;
    require(delta >= leaf + 16, "resource data overlaps tree")?;
    let version = bytes(r, delta, len)?;
    require(
        len == 868 && version == expected_version(),
        "full expected 868-byte version mismatch",
    )?;
    Ok(Audit {
        resource_offset,
        version_offset: resource_offset + delta,
        directory_offset: p + 24 + dirs,
    })
}
