use std::convert::TryInto;

type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Copy, Debug)]
pub enum Arch {
    X64,
    X86,
}
impl Arch {
    pub fn headers(self) -> (u16, u16) {
        match self {
            Self::X64 => (0x8664, 0x20b),
            Self::X86 => (0x14c, 0x10b),
        }
    }
}

fn slice(b: &[u8], o: usize, n: usize) -> Result<&[u8]> {
    b.get(o..o.checked_add(n).ok_or("offset overflow")?)
        .ok_or_else(|| format!("truncated at {o:#x} length {n:#x}"))
}
fn u16le(b: &[u8], o: usize) -> Result<u16> {
    Ok(u16::from_le_bytes(slice(b, o, 2)?.try_into().unwrap()))
}
fn u32le(b: &[u8], o: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(slice(b, o, 4)?.try_into().unwrap()))
}
fn require(ok: bool, message: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(message.into())
    }
}

struct Image<'a> {
    bytes: &'a [u8],
    sections: Vec<(u32, u32, u32)>,
    headers: u32,
}
impl<'a> Image<'a> {
    fn rva(&self, rva: u32, len: usize) -> Result<&'a [u8]> {
        if rva < self.headers {
            require(
                (rva as u64 + len as u64) <= self.headers as u64,
                "header range overflow",
            )?;
            return slice(self.bytes, rva as usize, len);
        }
        for &(va, size, raw) in &self.sections {
            if let Some(delta) = rva.checked_sub(va) {
                if (delta as u64 + len as u64) <= size as u64 {
                    return slice(
                        self.bytes,
                        (raw as usize)
                            .checked_add(delta as usize)
                            .ok_or("raw overflow")?,
                        len,
                    );
                }
            }
        }
        Err(format!("unbacked RVA {rva:#x} length {len:#x}"))
    }
    fn word(&self, rva: u32) -> Result<u16> {
        u16le(self.rva(rva, 2)?, 0)
    }
    fn dword(&self, rva: u32) -> Result<u32> {
        u32le(self.rva(rva, 4)?, 0)
    }
    fn string(&self, rva: u32, max: usize) -> Result<String> {
        let mut bytes = Vec::new();
        for i in 0..max {
            let p = rva.checked_add(i as u32).ok_or("string RVA overflow")?;
            let c = self.rva(p, 1)?[0];
            if c == 0 {
                return String::from_utf8(bytes).map_err(|e| e.to_string());
            }
            bytes.push(c);
        }
        Err("unterminated PE string".into())
    }
}
fn add(a: u32, b: u32) -> Result<u32> {
    a.checked_add(b).ok_or_else(|| "RVA overflow".into())
}

#[derive(Debug)]
struct VersionBlock<'a> {
    key: String,
    kind: u16,
    value: &'a [u8],
    children_start: usize,
    end: usize,
}
fn align4(n: usize) -> Result<usize> {
    n.checked_add(3)
        .map(|v| v & !3)
        .ok_or_else(|| "version alignment overflow".into())
}
fn version_block(v: &[u8], start: usize, limit: usize) -> Result<VersionBlock<'_>> {
    let length = u16le(v, start)? as usize;
    let end = start.checked_add(length).ok_or("version block overflow")?;
    require(length >= 6 && end <= limit, "version block outside parent")?;
    let value_len = u16le(v, start + 2)? as usize;
    let kind = u16le(v, start + 4)?;
    require(kind <= 1, "invalid version value type")?;
    let mut pos = start + 6;
    let mut key = Vec::new();
    loop {
        require(pos + 2 <= end, "unterminated version key")?;
        let ch = u16le(v, pos)?;
        pos += 2;
        if ch == 0 {
            break;
        }
        key.push(ch);
    }
    let key = String::from_utf16(&key).map_err(|e| e.to_string())?;
    let value_start = align4(pos)?;
    let bytes = if kind == 1 {
        value_len.checked_mul(2).ok_or("version text overflow")?
    } else {
        value_len
    };
    let value_end = value_start
        .checked_add(bytes)
        .ok_or("version value overflow")?;
    require(value_end <= end, "version value outside block")?;
    let children_start = align4(value_end)?.min(end);
    Ok(VersionBlock {
        key,
        kind,
        value: slice(v, value_start, bytes)?,
        children_start,
        end,
    })
}
fn version_children<'a>(v: &'a [u8], start: usize, end: usize) -> Result<Vec<VersionBlock<'a>>> {
    let mut blocks = Vec::new();
    let mut pos = start;
    while pos < end {
        if end - pos < 6 {
            require(
                v[pos..end].iter().all(|&b| b == 0),
                "invalid version padding",
            )?;
            break;
        }
        let child = version_block(v, pos, end)?;
        pos = align4(child.end)?.min(end);
        blocks.push(child);
    }
    Ok(blocks)
}
fn version_child<'a>(
    v: &'a [u8],
    parent: &VersionBlock<'_>,
    name: &str,
) -> Result<VersionBlock<'a>> {
    let mut matches = version_children(v, parent.children_start, parent.end)?
        .into_iter()
        .filter(|b| b.key == name);
    let found = matches
        .next()
        .ok_or_else(|| format!("missing version block {name}"))?;
    require(matches.next().is_none(), "duplicate version block")?;
    Ok(found)
}

// Require the RT_VERSION/1/language tree, not just an incidental signature in the file.
fn version_resource(image: &Image<'_>, base: u32, size: u32) -> Result<()> {
    fn entry(
        image: &Image<'_>,
        base: u32,
        size: u32,
        dir: u32,
        wanted: Option<u32>,
        subdir: bool,
    ) -> Result<u32> {
        require(
            dir <= size && size - dir >= 16,
            "resource directory outside resource range",
        )?;
        let count = image.word(add(base, add(dir, 12)?)?)? as u32
            + image.word(add(base, add(dir, 14)?)?)? as u32;
        require(
            count <= (size - dir - 16) / 8,
            "resource entries outside resource range",
        )?;
        let mut found = None;
        for i in 0..count {
            let off = add(dir, add(16, i * 8)?)?;
            let name = image.dword(add(base, off)?)?;
            let value = image.dword(add(base, add(off, 4)?)?)?;
            if wanted.map_or(name & 0x8000_0000 == 0, |id| name == id) {
                require(found.is_none(), "duplicate resource entry")?;
                require(
                    (value & 0x8000_0000 != 0) == subdir,
                    "resource entry has wrong kind",
                )?;
                found = Some(value & 0x7fff_ffff);
            }
        }
        found.ok_or_else(|| "missing resource entry".into())
    }
    let t = entry(image, base, size, 0, Some(16), true)?;
    let id = entry(image, base, size, t, Some(1), true)?;
    require(
        id <= size && size - id >= 16,
        "language directory outside resource range",
    )?;
    require(
        image.word(add(base, add(id, 12)?)?)? == 0 && image.word(add(base, add(id, 14)?)?)? == 1,
        "version resource must have exactly one neutral language",
    )?;
    let data = entry(image, base, size, id, Some(0), false)
        .map_err(|error| format!("version resource requires neutral language: {error}"))?;
    require(
        data <= size && size - data >= 16,
        "resource data entry outside directory",
    )?;
    let rva = image.dword(add(base, data)?)?;
    let len = image.dword(add(base, add(data, 4)?)?)? as usize;
    let v = image.rva(rva, len)?;
    require(
        v.len() >= 92 && u16le(v, 0)? as usize == v.len(),
        "invalid VS_VERSION_INFO length",
    )?;
    require(
        u16le(v, 2)? == 52 && u16le(v, 4)? == 0,
        "invalid version fixed value",
    )?;
    let utf16 = |s: &str| -> Vec<u8> {
        s.encode_utf16()
            .chain(std::iter::once(0))
            .flat_map(u16::to_le_bytes)
            .collect()
    };
    require(
        v.get(6..38) == Some(utf16("VS_VERSION_INFO").as_slice()),
        "missing VS_VERSION_INFO key",
    )?;
    // The fixed value is DWORD-aligned after the UTF-16 key.
    require(
        u32le(v, 40)? == 0xfeef04bd && u32le(v, 44)? == 0x00010000,
        "invalid VS_FIXEDFILEINFO",
    )?;
    require(
        u32le(v, 48)? == 0x00050003 && u32le(v, 52)? == 0x0a280884,
        "wrong file version (expected 5.3.2600.2180)",
    )?;
    require(
        u32le(v, 56)? == 0x00050003 && u32le(v, 60)? == 0x0a280884,
        "wrong product version (expected 5.3.2600.2180)",
    )?;
    require(u32le(v, 76)? == 2, "version resource is not VFT_DLL")?;
    let root = version_block(v, 0, v.len())?;
    require(
        root.key == "VS_VERSION_INFO" && root.children_start == 92,
        "invalid version root",
    )?;
    let info = version_child(v, &root, "StringFileInfo")?;
    require(info.value.is_empty(), "StringFileInfo has a value")?;
    let table = version_child(v, &info, "040904B0")?;
    require(table.value.is_empty(), "StringTable has a value")?;
    for (key, expected) in [
        ("FileDescription", "Wine DpnAddr dll"),
        ("FileVersion", "5.3.2600.2180"),
        ("ProductVersion", "5.3.2600.2180"),
    ] {
        let item = version_child(v, &table, key)?;
        require(
            item.kind == 1 && item.value == utf16(expected),
            &format!("wrong version string {key}"),
        )?;
        require(
            item.children_start == item.end,
            "version string has children",
        )?;
    }
    Ok(())
}

pub fn audit(bytes: &[u8], arch: Arch) -> Result<()> {
    require(slice(bytes, 0, 2)? == b"MZ", "missing MZ")?;
    let p = u32le(bytes, 0x3c)? as usize;
    require(slice(bytes, p, 4)? == b"PE\0\0", "missing PE signature")?;
    let coff = slice(bytes, p.checked_add(4).ok_or("COFF overflow")?, 20)?;
    let (machine, magic) = arch.headers();
    require(
        u16le(coff, 0)? == machine && u16le(coff, 18)? & 0x2000 != 0,
        "wrong machine or not DLL",
    )?;
    let n = u16le(coff, 2)? as usize;
    let opt_size = u16le(coff, 16)? as usize;
    let opt_start = p.checked_add(24).ok_or("optional header overflow")?;
    let opt = slice(bytes, opt_start, opt_size)?;
    require(u16le(opt, 0)? == magic, "wrong optional header magic")?;
    require(u32le(opt, 4)? == 0, "DLL has code in SizeOfCode")?;
    require(u32le(opt, 16)? == 0, "DLL has an entrypoint")?;
    let (num_off, dir_off) = if magic == 0x20b { (108, 112) } else { (92, 96) };
    require(u32le(opt, num_off)? >= 14, "missing PE data directories")?;
    let dir = |i: usize| -> Result<(u32, u32)> {
        Ok((
            u32le(opt, dir_off + i * 8)?,
            u32le(opt, dir_off + i * 8 + 4)?,
        ))
    };
    require(
        dir(1)? == (0, 0) && dir(13)? == (0, 0),
        "DLL has import or delay import directory",
    )?;
    let (exp, exp_size) = dir(0)?;
    let exp_end = add(exp, exp_size)?;
    require(exp != 0 && exp_size >= 40, "missing export directory")?;
    let (resource, resource_size) = dir(2)?;
    require(
        resource != 0 && resource_size >= 16,
        "missing resource directory",
    )?;
    let table = opt_start.checked_add(opt_size).ok_or("section overflow")?;
    let mut sections = Vec::new();
    for i in 0..n {
        let s = slice(
            bytes,
            table
                .checked_add(i.checked_mul(40).ok_or("section overflow")?)
                .ok_or("section overflow")?,
            40,
        )?;
        // IMAGE_SCN_CNT_CODE and IMAGE_SCN_MEM_EXECUTE are independent flags.
        let flags = u32le(s, 36)?;
        require(
            flags & (0x0000_0020 | 0x2000_0000) == 0,
            "DLL has an executable or code section",
        )?;
        sections.push((u32le(s, 12)?, u32le(s, 16)?, u32le(s, 20)?));
    }
    let image = Image {
        bytes,
        sections,
        headers: u32le(opt, 60)?,
    };
    let d = image.rva(exp, 40)?;
    require(
        image
            .string(u32le(d, 12)?, 256)?
            .eq_ignore_ascii_case("dpnaddr.dll"),
        "wrong export module",
    )?;
    require(
        u32le(d, 16)? == 1 && u32le(d, 20)? == 1 && u32le(d, 24)? == 1,
        "wrong ordinal base/function/name counts",
    )?;
    let funcs = u32le(d, 28)?;
    let names = u32le(d, 32)?;
    let ords = u32le(d, 36)?;
    require(image.word(ords)? == 0, "name does not map to ordinal 1")?;
    require(
        image.string(image.dword(names)?, 256)? == "DirectPlay8AddressCreate",
        "wrong export name",
    )?;
    let f = image.dword(funcs)?;
    require(f >= exp && f < exp_end, "export is not a PE forwarder")?;
    require(
        image.string(f, (exp_end - f) as usize)? == "dpnet.DirectPlay8Create",
        "wrong forwarder target",
    )?;
    version_resource(&image, resource, resource_size)
}
