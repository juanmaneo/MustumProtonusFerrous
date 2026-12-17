//! Independent checked PE/resource reader; deliberately not a typelib writer.
use super::{model, Result, Target};
use std::fmt::Write;
pub const PADDING: [usize; 6] = [0xbb3, 0xbb4, 0xc93, 0xc94, 0xeb3, 0xeb4];
pub fn bytes(b: &[u8], o: usize, n: usize) -> Result<&[u8]> {
    b.get(o..o.checked_add(n).ok_or("offset overflow")?)
        .ok_or_else(|| format!("truncated {o:#x}+{n:#x}"))
}
pub fn word(b: &[u8], o: usize) -> Result<u16> {
    Ok(u16::from_le_bytes(bytes(b, o, 2)?.try_into().unwrap()))
}
pub fn dword(b: &[u8], o: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(bytes(b, o, 4)?.try_into().unwrap()))
}
fn require(v: bool, why: &str) -> Result<()> {
    if v {
        Ok(())
    } else {
        Err(why.into())
    }
}
pub fn marker(b: &[u8], builtin: bool) -> Result<()> {
    require(
        b.windows(16).any(|s| s == b"Wine builtin DLL") == builtin,
        "Wine builtin marker mismatch",
    )
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leaf {
    pub kind: String,
    pub name: String,
    pub lang: u16,
    pub offset: usize,
    pub data: Vec<u8>,
}
#[derive(Debug)]
pub struct Audit {
    pub leaves: Vec<Leaf>,
    pub directories: usize,
}
impl Audit {
    pub fn leaf(&self, kind: &str) -> Result<&Leaf> {
        self.leaves
            .iter()
            .find(|l| l.kind == kind)
            .ok_or_else(|| format!("missing leaf {kind}"))
    }
}
fn key(r: &[u8], v: u32) -> Result<String> {
    if v & 0x80000000 == 0 {
        require(v <= 65535, "resource ID range")?;
        return Ok(format!("#{v}"));
    }
    let o = (v & 0x7fffffff) as usize;
    let n = word(r, o)? as usize;
    require((1..=128).contains(&n), "resource string length")?;
    let s = bytes(r, o + 2, n * 2)?
        .as_chunks::<2>()
        .0
        .iter()
        .map(|v| u16::from_le_bytes(*v))
        .collect::<Vec<_>>();
    require(
        s.iter().all(|v| (32..=126).contains(v)),
        "resource name must be ASCII",
    )?;
    String::from_utf16(&s).map_err(|e| e.to_string())
}
fn tree(
    r: &[u8],
    dir: usize,
    depth: usize,
    path: &mut Vec<String>,
    leaves: &mut Vec<Leaf>,
    origin: (usize, u32),
    visited: &mut Vec<usize>,
) -> Result<()> {
    let (base, rva) = origin;
    require(
        depth < 3 && !visited.contains(&dir),
        "cyclic/deep resource tree",
    )?;
    visited.push(dir);
    require(
        dword(r, dir)? == 0 && word(r, dir + 8)? == 0 && word(r, dir + 10)? == 0,
        "resource directory metadata",
    )?;
    let named = word(r, dir + 12)? as usize;
    let ids = word(r, dir + 14)? as usize;
    require(
        named + ids > 0 && named + ids <= 3,
        "resource directory count",
    )?;
    let mut keys = Vec::new();
    for i in 0..named + ids {
        let at = dir + 16 + i * 8;
        let raw_key = dword(r, at)?;
        require(
            (raw_key & 0x80000000 != 0) == (i < named),
            "resource named/ID order",
        )?;
        let k = key(r, raw_key)?;
        require(!keys.contains(&k), "duplicate resource key")?;
        keys.push(k.clone());
        let v = dword(r, at + 4)?;
        let o = (v & 0x7fffffff) as usize;
        require(
            o >= dir + 16 + (named + ids) * 8,
            "resource overlap/back edge",
        )?;
        path.push(k);
        if depth < 2 {
            require(v & 0x80000000 != 0, "missing resource subdirectory")?;
            tree(r, o, depth + 1, path, leaves, origin, visited)?;
        } else {
            require(
                v & 0x80000000 == 0 && raw_key == 0,
                "resource language/leaf kind",
            )?;
            require(
                dword(r, o + 8)? == 0 && dword(r, o + 12)? == 0,
                "resource codepage/reserved",
            )?;
            let start = dword(r, o)?
                .checked_sub(rva)
                .ok_or("resource RVA before section")? as usize;
            let n = dword(r, o + 4)? as usize;
            require(start >= o + 16, "resource payload overlaps tree")?;
            leaves.push(Leaf {
                kind: path[0].clone(),
                name: path[1].clone(),
                lang: 0,
                offset: base + start,
                data: bytes(r, start, n)?.to_vec(),
            });
        }
        path.pop();
    }
    Ok(())
}
pub fn audit(b: &[u8], target: Target) -> Result<Audit> {
    require(bytes(b, 0, 2)? == b"MZ", "MZ")?;
    let p = dword(b, 0x3c)? as usize;
    require((64..=1048576).contains(&p), "PE offset")?;
    require(bytes(b, p, 4)? == b"PE\0\0", "PE signature")?;
    require(
        word(b, p + 4)? == target.headers().0 && word(b, p + 22)? & 0x2002 == 0x2002,
        "machine/DLL/executable flags",
    )?;
    let count = word(b, p + 6)? as usize;
    require((1..=16).contains(&count), "section count")?;
    let n = word(b, p + 20)? as usize;
    let opt = bytes(b, p + 24, n)?;
    require(word(opt, 0)? == target.headers().1, "optional magic")?;
    require(
        dword(opt, 4)? == 0
            && dword(opt, 8)? != 0
            && dword(opt, 12)? == 0
            && dword(opt, 16)? == 0
            && dword(opt, 20)? == 0,
        "entry/code/bss/data",
    )?;
    require(
        word(opt, 40)? == 1
            && word(opt, 42)? == 0
            && word(opt, 44)? == 0
            && word(opt, 46)? == 0
            && word(opt, 48)? == 6
            && word(opt, 50)? == 0
            && word(opt, 68)? == 3,
        "OS/image/subsystem versions",
    )?;
    let dirs = if target == Target::X64 { 112 } else { 96 };
    require(dword(opt, dirs - 4)? == 16, "directory count")?;
    for i in 0..16 {
        if i != 2 {
            require(
                dword(opt, dirs + i * 8)? == 0 && dword(opt, dirs + i * 8 + 4)? == 0,
                "non-resource directory",
            )?;
        }
    }
    let rva = dword(opt, dirs + 16)?;
    let size = dword(opt, dirs + 20)? as usize;
    require(rva != 0 && size >= 5306, "resource directory size")?;
    let align = dword(opt, 32)?;
    let file_align = dword(opt, 36)?;
    require(
        align.is_power_of_two()
            && file_align.is_power_of_two()
            && (512..=65536).contains(&file_align)
            && align >= file_align,
        "PE alignments",
    )?;
    let headers = dword(opt, 60)? as usize;
    let image_size = dword(opt, 56)? as usize;
    require(
        headers >= p + 24 + n + count * 40
            && headers <= b.len()
            && headers.is_multiple_of(file_align as usize)
            && image_size.is_multiple_of(align as usize),
        "image/header bounds",
    )?;
    let mut ranges = Vec::new();
    let mut resource = None;
    for i in 0..count {
        let s = bytes(b, p + 24 + n + i * 40, 40)?;
        let va = dword(s, 12)? as usize;
        let raw = dword(s, 20)? as usize;
        let len = dword(s, 16)? as usize;
        let vs = dword(s, 8)? as usize;
        require(
            dword(s, 36)? & (0x20 | 0x80 | 0x20000000) == 0,
            "executable/code/bss section",
        )?;
        require(
            raw >= headers
                && raw.is_multiple_of(file_align as usize)
                && len.is_multiple_of(file_align as usize)
                && va.is_multiple_of(align as usize)
                && va + vs.max(len) <= image_size,
            "section bounds/alignment",
        )?;
        bytes(b, raw, len)?;
        for &(a, z, v, e) in &ranges {
            require(
                (raw + len <= a || raw >= z) && (va + vs.max(len) <= v || va >= e),
                "overlapping sections",
            )?;
        }
        ranges.push((raw, raw + len, va, va + vs.max(len)));
        if rva as usize >= va && rva as usize + size <= va + len {
            require(
                resource.is_none() && &s[..8] == b".rsrc\0\0\0",
                "resource section ambiguity",
            )?;
            resource = Some(raw + rva as usize - va);
        }
    }
    let base = resource.ok_or("unbacked resources")?;
    let r = bytes(b, base, size)?;
    let mut leaves = Vec::new();
    tree(
        r,
        0,
        0,
        &mut Vec::new(),
        &mut leaves,
        (base, rva),
        &mut Vec::new(),
    )?;
    require(leaves.len() == 3, "three resource leaves required")?;
    let audit = Audit {
        leaves,
        directories: p + 24 + dirs,
    };
    let tl = audit.leaf("TYPELIB")?;
    require(
        tl.name == "#1" && tl.data.len() == 4078 && tl.lang == 0,
        "TYPELIB leaf identity",
    )?;
    sltg(&tl.data)?;
    let reg = audit.leaf("WINE_REGISTRY")?;
    require(
        reg.name
            == format!(
                "DLLS/STDOLE32.TLB/{}-WINDOWS/STD_OLE_V1_T.RES",
                if target == Target::X64 {
                    "X86_64"
                } else {
                    "I386"
                }
            )
            && reg.data == model::registry(),
        "registration name/payload",
    )?;
    let ver = audit.leaf("#16")?;
    require(
        ver.name == "#1" && ver.data == model::version(),
        "full version payload",
    )?;
    Ok(audit)
}
pub fn sltg(b: &[u8]) -> Result<()> {
    require(
        b.len() == 4078 && bytes(b, 0, 4)? == b"SLTG" && word(b, 4)? == 8,
        "SLTG Win32 container",
    )?;
    // Header block table plus seven data blocks, from write_sltg/write_header.
    for (i, len) in [207, 181, 277, 285, 471, 365, 2044].into_iter().enumerate() {
        require(dword(b, 36 + i * 8)? == len, "SLTG block lengths")?;
        require(
            word(b, 42 + i * 8)? == if i == 6 { 0 } else { i as u16 + 2 },
            "SLTG block chain",
        )?;
    }
    // init_library writes SYS_WIN32 and raw LCID 0x409. The API normalizes this to 0.
    // Exact library field offsets are checked below after the variable-length strings.
    let lib = 1966;
    require(
        word(b, lib)? == 0x51cc && word(b, lib + 30)? == 1 && word(b, lib + 32)? == 0x409,
        "SLTG library magic/SYS_WIN32/raw LCID",
    )?;
    // Each exceptional name consumes a 32-byte-aligned name-table slot. The NUL
    // before and final cleared byte after the gap are not canonicalized.
    for (gap, name) in [(0xbb3, "GUID"), (0xc93, "bstrSource"), (0xeb3, "wFlags")] {
        let start = gap - name.len() - 1;
        require(
            bytes(b, start, name.len())? == name.as_bytes()
                && b[gap - 1] == 0
                && b[gap + 2] == 0
                && bytes(b, start - 8, 8)? == [0xff; 8],
            "SLTG padding provenance",
        )?;
    }
    Ok(())
}
pub fn canonical(b: &[u8]) -> Result<Vec<u8>> {
    sltg(b)?;
    let mut out = b.to_vec();
    for i in PADDING {
        out[i] = 0;
    }
    Ok(out)
}
pub fn resources(a: &Audit, context: &str) -> Result<String> {
    let mut s = String::new();
    for leaf in &a.leaves {
        let data = if leaf.kind == "TYPELIB" {
            canonical(&leaf.data)?
        } else {
            leaf.data.clone()
        };
        write!(
            s,
            "leaf context={context} type={} name={} lang={:04x} size={} bytes=",
            leaf.kind,
            leaf.name,
            leaf.lang,
            data.len()
        )
        .unwrap();
        for v in data {
            write!(s, "{v:02x}").unwrap();
        }
        s.push('\n');
    }
    writeln!(s, "resources context={context} types=3 names=3 leaves=3").unwrap();
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    // A structural fixture, not serialized library contents or a captured baseline.
    fn structure() -> Vec<u8> {
        let mut b = vec![0; 4078];
        b[..4].copy_from_slice(b"SLTG");
        b[4..6].copy_from_slice(&8u16.to_le_bytes());
        for (i, len) in [207u32, 181, 277, 285, 471, 365, 2044]
            .into_iter()
            .enumerate()
        {
            b[36 + i * 8..40 + i * 8].copy_from_slice(&len.to_le_bytes());
            b[42 + i * 8..44 + i * 8]
                .copy_from_slice(&(if i == 6 { 0u16 } else { i as u16 + 2 }).to_le_bytes());
        }
        for (o, v) in [(1966, 0x51ccu16), (1996, 1), (1998, 0x409)] {
            b[o..o + 2].copy_from_slice(&v.to_le_bytes());
        }
        for (gap, name) in [(0xbb3, "GUID"), (0xc93, "bstrSource"), (0xeb3, "wFlags")] {
            let start = gap - name.len() - 1;
            b[start - 8..start].fill(0xff);
            b[start..start + name.len()].copy_from_slice(name.as_bytes());
        }
        b
    }
    #[test]
    fn canonicalization_preserves_every_byte_except_the_six_proven_gaps() {
        let b = structure();
        sltg(&b).unwrap();
        let expected = canonical(&b).unwrap();
        for offset in 0..b.len() {
            let mut changed = b.clone();
            changed[offset] ^= 0x5a;
            match canonical(&changed) {
                Ok(actual) if PADDING.contains(&offset) => assert_eq!(actual, expected),
                Ok(actual) => assert_ne!(actual, expected, "unexpected discarded byte {offset:#x}"),
                Err(_) => assert!(!PADDING.contains(&offset)),
            }
        }
        for gap in [0xbb3, 0xc93, 0xeb3] {
            for offset in [gap - 1, gap + 2] {
                let mut changed = b.clone();
                changed[offset] = 1;
                assert!(canonical(&changed).is_err());
            }
        }
    }
    #[test]
    fn resource_reader_checks_names_bounds_counts_and_cycles() {
        let mut r = vec![0; 132];
        // One named type -> numeric name 1 -> neutral language -> three bytes.
        r[12..14].copy_from_slice(&1u16.to_le_bytes());
        r[16..20].copy_from_slice(&0x80000060u32.to_le_bytes());
        r[20..24].copy_from_slice(&0x80000018u32.to_le_bytes());
        r[38..40].copy_from_slice(&1u16.to_le_bytes());
        r[40..44].copy_from_slice(&1u32.to_le_bytes());
        r[44..48].copy_from_slice(&0x80000030u32.to_le_bytes());
        r[62..64].copy_from_slice(&1u16.to_le_bytes());
        r[68..72].copy_from_slice(&72u32.to_le_bytes());
        r[72..76].copy_from_slice(&0x1080u32.to_le_bytes());
        r[76..80].copy_from_slice(&3u32.to_le_bytes());
        r[96..98].copy_from_slice(&7u16.to_le_bytes());
        for (i, ch) in "TYPELIB".encode_utf16().enumerate() {
            r[98 + i * 2..100 + i * 2].copy_from_slice(&ch.to_le_bytes());
        }
        r[128..131].copy_from_slice(b"abc");
        let parse = |r: &[u8]| {
            let mut leaves = Vec::new();
            tree(
                r,
                0,
                0,
                &mut Vec::new(),
                &mut leaves,
                (512, 0x1000),
                &mut Vec::new(),
            )
            .map(|_| leaves)
        };
        let leaves = parse(&r).unwrap();
        assert_eq!(leaves.len(), 1);
        assert_eq!(leaves[0].kind, "TYPELIB");
        assert_eq!(leaves[0].name, "#1");
        assert_eq!(leaves[0].offset, 640);
        assert_eq!(leaves[0].data, b"abc");
        for (offset, value) in [(12, 0), (20, 0), (62, 0), (76, 255), (98, 0), (104, 255)] {
            let mut changed = r.clone();
            changed[offset] = value;
            assert!(parse(&changed).is_err(), "accepted {offset}");
        }
        assert!(parse(&r[..100]).is_err());
    }
}
