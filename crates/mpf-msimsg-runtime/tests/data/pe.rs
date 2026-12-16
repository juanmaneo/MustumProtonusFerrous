use super::{Result, Target};

// Independent source expectation: wrc -u encodes the two explicit NUL words too.
pub const MESSAGE: &str = "You must simulate a Windows reboot to complete the installation of [2]. Click Yes to do this now or No if you want to restart later.";
pub fn payload() -> Vec<u8> {
    MESSAGE
        .encode_utf16()
        .chain([0, 0])
        .flat_map(u16::to_le_bytes)
        .collect()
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
    pub payload_offset: usize,
    pub language_offset: usize,
    pub directory_offset: usize,
}
pub fn marker(b: &[u8], builtin: bool) -> Result<()> {
    require(
        b.windows(16).any(|w| w == b"Wine builtin DLL") == builtin,
        "builtin marker identity mismatch",
    )
}
pub fn audit(b: &[u8], target: Target) -> Result<Audit> {
    require(bytes(b, 0, 2)? == b"MZ", "missing MZ")?;
    let p = dword(b, 0x3c)? as usize;
    require((64..=1024 * 1024).contains(&p), "invalid PE offset")?;
    require(bytes(b, p, 4)? == b"PE\0\0", "missing PE")?;
    let (machine, magic) = target.headers();
    require(word(b, p + 4)? == machine, "wrong machine")?;
    require(
        word(b, p + 22)? & 0x2002 == 0x2002,
        "executable image and DLL bit required",
    )?;
    let sections = word(b, p + 6)? as usize;
    require((1..=16).contains(&sections), "invalid section count")?;
    let opt_size = word(b, p + 20)? as usize;
    let opt = bytes(b, p + 24, opt_size)?;
    require(word(opt, 0)? == magic, "wrong optional magic")?;
    require(
        dword(opt, 4)? == 0 && dword(opt, 8)? != 0 && dword(opt, 12)? == 0,
        "not initialized data-only",
    )?;
    require(
        dword(opt, 16)? == 0 && dword(opt, 20)? == 0,
        "entrypoint or code base",
    )?;
    // Unlike VGA, ordinary DLL linkers may set BaseOfData on PE32.
    require(
        word(opt, 40)? == 4 && word(opt, 42)? == 0,
        "OS version must be 4.0",
    )?;
    require(
        word(opt, 48)? == 6 && word(opt, 50)? == 0 && word(opt, 68)? == 3,
        "subsystem must be CUI 3 version 6.0",
    )?;
    let dirs = if target == Target::X64 { 112 } else { 96 };
    require(dword(opt, dirs - 4)? == 16, "must have 16 directories")?;
    bytes(opt, dirs, 128)?;
    for i in 0..16 {
        // Installed Wine has an empty import descriptor and toolchain metadata.
        if ![1, 2, 6, 10].contains(&i) {
            require(
                dword(opt, dirs + i * 8)? == 0 && dword(opt, dirs + i * 8 + 4)? == 0,
                &format!("forbidden directory {i}: exports/exception/TLS/import bindings"),
            )?;
        }
    }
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
        "invalid alignment",
    )?;
    require(
        headers.is_multiple_of(file_align as usize)
            && image_size != 0
            && image_size.is_multiple_of(section_align as u64),
        "invalid image/header alignment",
    )?;
    let mut ranges = Vec::new();
    for i in 0..sections {
        let s = bytes(b, table + i * 40, 40)?;
        require(
            dword(s, 36)? & (0x20 | 0x20000000 | 0x80) == 0,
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
            "section alignment/bounds",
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
    }
    let map = |rva: u32, size: usize| -> Result<usize> {
        require(rva != 0 && size != 0, "empty directory mapping")?;
        for &(raw, end, va, _) in &ranges {
            if rva as u64 >= va && rva as u64 + size as u64 <= va + (end - raw) as u64 {
                return Ok(raw + (rva as u64 - va) as usize);
            }
        }
        Err("unbacked directory RVA".into())
    };
    for i in [1, 6, 10] {
        let rva = dword(opt, dirs + i * 8)?;
        let size = dword(opt, dirs + i * 8 + 4)? as usize;
        if rva == 0 && size == 0 {
            continue;
        }
        let offset = map(rva, size)?;
        if i == 1 {
            require(
                size >= 20 && bytes(b, offset, size)?.iter().all(|v| *v == 0),
                "imported DLL/invalid empty import directory",
            )?;
        }
    }
    let rva = dword(opt, dirs + 16)?;
    let size = dword(opt, dirs + 20)? as usize;
    let resource_offset = map(rva, size)?;
    let r = bytes(b, resource_offset, size)?;
    fn entry(r: &[u8], dir: usize, id: u32, subdir: bool) -> Result<usize> {
        require(
            dword(r, dir)? == 0 && word(r, dir + 8)? == 0 && word(r, dir + 10)? == 0,
            "resource metadata",
        )?;
        require(
            word(r, dir + 12)? == 0 && word(r, dir + 14)? == 1,
            "inventory must be exactly one type/name/language",
        )?;
        require(
            dword(r, dir + 16)? == id,
            "wrong resource type/name/language",
        )?;
        let v = dword(r, dir + 20)?;
        require((v & 0x80000000 != 0) == subdir, "resource tree entry kind")?;
        let offset = (v & 0x7fffffff) as usize;
        require(offset >= dir + 24, "cyclic/overlapping resource tree")?;
        bytes(r, offset, 16)?;
        Ok(offset)
    }
    let t = entry(r, 0, 10, true)?;
    let n = entry(r, t, 1703, true)?;
    let leaf = entry(r, n, 0x0409, false)?;
    let data_rva = dword(r, leaf)?;
    let len = dword(r, leaf + 4)? as usize;
    require(
        dword(r, leaf + 8)? == 0 && dword(r, leaf + 12)? == 0,
        "resource codepage/reserved",
    )?;
    let delta = data_rva
        .checked_sub(rva)
        .ok_or("resource data before tree")? as usize;
    require(delta >= leaf + 16, "payload overlaps tree")?;
    require(
        len == 268 && bytes(r, delta, len)? == payload(),
        "full UTF16LE 268-byte payload including TWO NUL words required",
    )?;
    Ok(Audit {
        resource_offset,
        payload_offset: resource_offset + delta,
        language_offset: resource_offset + n + 16,
        directory_offset: p + 24 + dirs,
    })
}
