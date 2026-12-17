//! Builds Wine 11.22's no-entry `mferror.dll` from the source-owned message
//! table in `crates/mpf-mferror-runtime`. The `.res` file is produced in Rust
//! (mirroring `tools/wmc/write.c`) and linked by lld-link; there is no code.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::version_dll::{parse_runtime_options, run_step, Runtime};
pub use crate::version_dll::{BuildOptions, Target};
use crate::vga_dll::{
    bounded, check_file, ensure_directory, option_path, pe_checksum, prepare_stage, u16_at, u32_at,
    write_new, BuildDir,
};

type Result<T> = std::result::Result<T, String>;
const RUNTIME: Runtime = Runtime { name: "mferror" };
const CRATE: &str = "crates/mpf-mferror-runtime";
/// IMAGE_FILE_LINE_NUMS_STRIPPED: set by Wine's binutils link, never by lld.
const LINE_NUMS_STRIPPED: u16 = 0x0004;

pub fn parse_options(args: &[&str]) -> Result<BuildOptions> {
    let options = parse_runtime_options(args, "mferror-dll")?;
    validate_options(options)?;
    Ok(options)
}

fn validate_options(options: BuildOptions) -> Result<()> {
    if options.build_std {
        return Err("mferror-dll has no Rust DLL code; --build-std is not applicable".into());
    }
    Ok(())
}

pub fn build_with_options(root: &Path, options: BuildOptions) -> Result<PathBuf> {
    validate_options(options)?;
    let root = root
        .canonicalize()
        .map_err(|error| format!("cannot resolve {}: {error}", root.display()))?;
    for directory in [root.join("crates"), root.join(CRATE)] {
        if !fs::symlink_metadata(&directory)
            .map_err(|error| format!("cannot inspect {}: {error}", directory.display()))?
            .file_type()
            .is_dir()
        {
            return Err(format!(
                "not a real input directory: {}",
                directory.display()
            ));
        }
    }
    for file in ["mferror.mc", "translations.tsv"] {
        check_file(&root.join(CRATE).join(file), false)?;
    }
    let expected = mpf_mferror_runtime::resources()?;
    let res = mpf_mferror_runtime::res_file()?;
    ensure_directory(&root.join("target"))?;
    ensure_directory(&root.join("target/mferror-runtime"))?;
    let artifacts = RUNTIME.artifacts(&root, options.target);
    if options.target == Target::I686 {
        ensure_directory(&artifacts)?;
    }
    let dll = artifacts.join("mferror.dll");
    check_file(&dll, true)?;
    let stage = BuildDir::new_named(&artifacts, "mferror")?;
    prepare_stage(&stage.path)?;
    write_new(&stage.path.join("mferror.res"), &res)?;
    let mut link = link_command(&root, options.target, &stage.path);
    println!("== link mferror no-entry message-table DLL");
    run_step("link mferror no-entry message-table DLL", &mut link)?;
    let linked = stage.path.join("linked.dll");
    check_file(&linked, false)?;
    let mut image =
        fs::read(&linked).map_err(|error| format!("cannot read {}: {error}", linked.display()))?;
    normalize_image(&mut image, options.target, &expected)?;
    let pending = stage.path.join("mferror.dll");
    write_new(&pending, &image)?;
    check_file(&dll, true)?;
    fs::rename(&pending, &dll)
        .map_err(|error| format!("cannot install {}: {error}", dll.display()))?;
    Ok(dll)
}

fn link_command(root: &Path, target: Target, stage: &Path) -> Command {
    let mut link = bounded(root, stage, "lld-link");
    link.args([
        "/dll",
        "/noentry",
        "/nodefaultlib",
        "/lldignoreenv",
        "/timestamp:0",
        "/manifest:no",
        "/subsystem:console,6.0",
        "/osversion:4.0",
    ]);
    match target {
        Target::X86_64 => {
            link.arg("/machine:x64");
        }
        // binutils gives i386 images version 1.0; x64 keeps 0.0.
        Target::I686 => {
            link.args(["/machine:x86", "/safeseh:no", "/version:1.0"]);
        }
    }
    link.arg(option_path("/out:", &stage.join("linked.dll")))
        .arg(option_path("/implib:", &stage.join("mferror.lib")))
        .arg(stage.join("mferror.res"));
    link
}

fn image_error(what: &str) -> String {
    format!("unexpected mferror image: {what}")
}

struct Layout {
    opt: usize,
    sections: Vec<(u32, u32, u32, u32)>, // rva, virtual size, raw offset, characteristics
}

fn layout(bytes: &[u8], target: Target) -> Result<Layout> {
    let pe = u32_at(bytes, 60).ok_or_else(|| image_error("e_lfanew"))? as usize;
    let (machine, magic, opt_size) = match target {
        Target::X86_64 => (0x8664, 0x20b, 240),
        Target::I686 => (0x14c, 0x10b, 224),
    };
    if bytes.get(..2) != Some(b"MZ")
        || bytes.get(pe..pe + 4) != Some(b"PE\0\0")
        || u16_at(bytes, pe + 4) != Some(machine)
        || u16_at(bytes, pe + 20) != Some(opt_size)
        || u16_at(bytes, pe + 24) != Some(magic)
    {
        return Err(image_error("PE header"));
    }
    let opt = pe + 24;
    let count = u16_at(bytes, pe + 6).ok_or_else(|| image_error("sections"))? as usize;
    let table = opt + opt_size as usize;
    let mut sections = Vec::new();
    for i in 0..count {
        let s = table + 40 * i;
        let field = |o| u32_at(bytes, s + o).ok_or_else(|| image_error("section header"));
        sections.push((field(12)?, field(8)?, field(20)?, field(36)?));
    }
    Ok(Layout { opt, sections })
}

fn rva_slice<'a>(bytes: &'a [u8], l: &Layout, rva: u32, size: u32) -> Result<&'a [u8]> {
    for &(start, vsize, raw, _) in &l.sections {
        if rva >= start && rva - start < vsize && size <= vsize - (rva - start) {
            let at = (raw + rva - start) as usize;
            return bytes
                .get(at..at + size as usize)
                .ok_or_else(|| image_error("truncated section"));
        }
    }
    Err(image_error("RVA outside sections"))
}

/// Header contract (Wine's installed images) plus the complete resource tree:
/// one RT_MESSAGETABLE named 1, exactly the expected languages and bytes.
fn validate_image(
    bytes: &[u8],
    target: Target,
    expected: &[(u16, Vec<u8>)],
    linked: bool,
) -> Result<usize> {
    let l = layout(bytes, target)?;
    let opt = l.opt;
    let (flags, dll_flags, image_version, dirs) = match target {
        Target::X86_64 => (0x2026, 0x0160, 0, opt + 112),
        Target::I686 => (0x2106, 0x0140, 1, opt + 96),
    };
    let flags = if linked {
        flags & !LINE_NUMS_STRIPPED
    } else {
        flags
    };
    if u16_at(bytes, opt - 2) != Some(flags)
        || u32_at(bytes, opt + 16) != Some(0)
        || u16_at(bytes, opt + 40) != Some(4)
        || u16_at(bytes, opt + 42) != Some(0)
        || u16_at(bytes, opt + 44) != Some(image_version)
        || u16_at(bytes, opt + 46) != Some(0)
        || u16_at(bytes, opt + 48) != Some(6)
        || u16_at(bytes, opt + 50) != Some(0)
        || u16_at(bytes, opt + 68) != Some(3)
        || u16_at(bytes, opt + 70) != Some(dll_flags)
        || u32_at(bytes, dirs - 4) != Some(16)
    {
        return Err(image_error("optional header"));
    }
    for &(_, _, _, characteristics) in &l.sections {
        if characteristics & 0xa000_0000 != 0 {
            return Err(image_error("executable or writable section"));
        }
    }
    let dir = |i: usize| -> Result<(u32, u32)> {
        Ok((
            u32_at(bytes, dirs + 8 * i).ok_or_else(|| image_error("directory"))?,
            u32_at(bytes, dirs + 8 * i + 4).ok_or_else(|| image_error("directory"))?,
        ))
    };
    for i in [0, 1, 3, 5, 9, 10, 12, 13, 14] {
        if dir(i)? != (0, 0) {
            return Err(image_error("unexpected data directory"));
        }
    }
    let (rva, size) = dir(2)?;
    let rsrc = rva_slice(bytes, &l, rva, size)?;
    let entries = |offset: u32| -> Result<Vec<(u32, u32)>> {
        let o = offset as usize;
        let named = u16_at(rsrc, o + 12).ok_or_else(|| image_error("resource directory"))?;
        let ids = u16_at(rsrc, o + 14).ok_or_else(|| image_error("resource directory"))?;
        if named != 0 {
            return Err(image_error("named resource entry"));
        }
        (0..ids as usize)
            .map(|i| {
                let e = o + 16 + 8 * i;
                Ok((
                    u32_at(rsrc, e).ok_or_else(|| image_error("resource entry"))?,
                    u32_at(rsrc, e + 4).ok_or_else(|| image_error("resource entry"))?,
                ))
            })
            .collect()
    };
    let types = entries(0)?;
    let [(11, names)] = types[..] else {
        return Err(image_error("resource types"));
    };
    let names = entries(names & 0x7fff_ffff)?;
    let [(1, languages)] = names[..] else {
        return Err(image_error("resource names"));
    };
    if types[0].1 & 0x8000_0000 == 0 || names[0].1 & 0x8000_0000 == 0 {
        return Err(image_error("resource subdirectory flags"));
    }
    let languages = entries(languages & 0x7fff_ffff)?;
    let mut wanted: Vec<&(u16, Vec<u8>)> = expected.iter().collect();
    wanted.sort_by_key(|e| e.0);
    if languages.len() != wanted.len() {
        return Err(image_error("language count"));
    }
    for ((language, leaf), (expected_language, data)) in languages.iter().zip(wanted) {
        if *language != u32::from(*expected_language) || leaf & 0x8000_0000 != 0 {
            return Err(image_error("language order"));
        }
        let at = *leaf as usize;
        let data_rva = u32_at(rsrc, at).ok_or_else(|| image_error("leaf"))?;
        let data_size = u32_at(rsrc, at + 4).ok_or_else(|| image_error("leaf"))?;
        if data_size as usize != data.len()
            || rva_slice(bytes, &l, data_rva, data_size)? != data.as_slice()
        {
            return Err(image_error("message table bytes"));
        }
    }
    let checksum = if linked {
        0
    } else {
        pe_checksum(bytes, opt + 64)
    };
    if u32_at(bytes, opt + 64) != Some(checksum) {
        return Err(image_error("checksum"));
    }
    Ok(opt)
}

fn normalize_image(bytes: &mut [u8], target: Target, expected: &[(u16, Vec<u8>)]) -> Result<()> {
    let opt = validate_image(bytes, target, expected, true)?;
    let flags = u16_at(bytes, opt - 2).ok_or_else(|| image_error("flags"))? | LINE_NUMS_STRIPPED;
    bytes[opt - 2..opt].copy_from_slice(&flags.to_le_bytes());
    let checksum = pe_checksum(bytes, opt + 64);
    bytes[opt + 64..opt + 68].copy_from_slice(&checksum.to_le_bytes());
    validate_image(bytes, target, expected, false)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_accept_two_targets_and_reject_build_std() {
        assert_eq!(parse_options(&[]).unwrap().target, Target::X86_64);
        assert_eq!(
            parse_options(&["--target", "i686-pc-windows-gnu"])
                .unwrap()
                .target,
            Target::I686
        );
        assert!(parse_options(&["--build-std"]).is_err());
        assert!(parse_options(&["--target", "aarch64-pc-windows-gnu"]).is_err());
    }

    #[test]
    fn link_is_no_entry_console_6_os_4_and_x86_image_version_1() {
        let root = Path::new("/r");
        for (target, extra) in [
            (Target::X86_64, vec!["/machine:x64"]),
            (
                Target::I686,
                vec!["/machine:x86", "/safeseh:no", "/version:1.0"],
            ),
        ] {
            let c = link_command(root, target, Path::new("/r/target/s"));
            let args: Vec<String> = c
                .get_args()
                .map(|a| a.to_string_lossy().into_owned())
                .collect();
            for want in [
                "lld-link",
                "/noentry",
                "/subsystem:console,6.0",
                "/osversion:4.0",
            ]
            .into_iter()
            .chain(extra)
            {
                assert!(args.iter().any(|a| a == want), "{want}");
            }
            assert!(args.iter().any(|a| a == "/out:/r/target/s/linked.dll"));
            assert!(args.last().unwrap().ends_with("mferror.res"));
            assert!(!args.iter().any(|a| a.contains("kernel32")));
        }
    }

    /// A minimal image with the expected tree, built independently of lld.
    fn image(target: Target, tables: &[(u16, Vec<u8>)], linked: bool) -> Vec<u8> {
        let (machine, magic, opt_size, dirs, flags, dll, version) = match target {
            Target::X86_64 => (
                0x8664u16, 0x20bu16, 240usize, 112usize, 0x2026u16, 0x160u16, 0u16,
            ),
            Target::I686 => (0x14c, 0x10b, 224, 96, 0x2106, 0x140, 1),
        };
        let mut b = vec![0u8; 0x200];
        let w16 = |b: &mut Vec<u8>, o: usize, v: u16| b[o..o + 2].copy_from_slice(&v.to_le_bytes());
        let w32 = |b: &mut Vec<u8>, o: usize, v: u32| b[o..o + 4].copy_from_slice(&v.to_le_bytes());
        b[..2].copy_from_slice(b"MZ");
        w32(&mut b, 60, 0x40);
        b[0x40..0x44].copy_from_slice(b"PE\0\0");
        w16(&mut b, 0x44, machine);
        w16(&mut b, 0x46, 1);
        w16(&mut b, 0x54, opt_size as u16);
        w16(
            &mut b,
            0x56,
            if linked {
                flags & !LINE_NUMS_STRIPPED
            } else {
                flags
            },
        );
        let opt = 0x58;
        w16(&mut b, opt, magic);
        w16(&mut b, opt + 40, 4);
        w16(&mut b, opt + 44, version);
        w16(&mut b, opt + 48, 6);
        w16(&mut b, opt + 68, 3);
        w16(&mut b, opt + 70, dll);
        w32(&mut b, opt + dirs - 4, 16);
        // Resource tree at file offset/RVA 0x1000.
        let mut sorted = tables.to_vec();
        sorted.sort_by_key(|t| t.0);
        let mut r = vec![0u8; 16 + 8 + 16 + 8 + 16 + 8 * sorted.len()];
        let rw16 =
            |r: &mut Vec<u8>, o: usize, v: u16| r[o..o + 2].copy_from_slice(&v.to_le_bytes());
        let rw32 =
            |r: &mut Vec<u8>, o: usize, v: u32| r[o..o + 4].copy_from_slice(&v.to_le_bytes());
        rw16(&mut r, 14, 1);
        rw32(&mut r, 16, 11);
        rw32(&mut r, 20, 0x8000_0018);
        rw16(&mut r, 24 + 14, 1);
        rw32(&mut r, 40, 1);
        rw32(&mut r, 44, 0x8000_0030);
        rw16(&mut r, 48 + 14, sorted.len() as u16);
        let leaves = r.len();
        r.resize(leaves + 16 * sorted.len(), 0);
        let mut data_at = r.len();
        for (i, (lang, data)) in sorted.iter().enumerate() {
            rw32(&mut r, 64 + 8 * i, u32::from(*lang));
            rw32(&mut r, 64 + 8 * i + 4, (leaves + 16 * i) as u32);
            rw32(&mut r, leaves + 16 * i, 0x1000 + data_at as u32);
            rw32(&mut r, leaves + 16 * i + 4, data.len() as u32);
            r.extend_from_slice(data);
            data_at = r.len();
        }
        let size = r.len() as u32;
        w32(&mut b, opt + dirs + 16, 0x1000);
        w32(&mut b, opt + dirs + 20, size);
        let s = opt + opt_size;
        b[s..s + 6].copy_from_slice(b".rsrc\0");
        w32(&mut b, s + 8, size);
        w32(&mut b, s + 12, 0x1000);
        w32(&mut b, s + 16, size);
        w32(&mut b, s + 20, 0x200);
        w32(&mut b, s + 36, 0x4000_0040);
        b.extend_from_slice(&r);
        b
    }

    #[test]
    fn normalization_sets_wine_flags_and_checksum_and_validates_every_leaf() {
        let tables = mpf_mferror_runtime::resources().unwrap();
        for target in [Target::X86_64, Target::I686] {
            let mut b = image(target, &tables, true);
            normalize_image(&mut b, target, &tables).unwrap();
            let opt = 0x58;
            assert_eq!(
                u16_at(&b, opt - 2).unwrap() & LINE_NUMS_STRIPPED,
                LINE_NUMS_STRIPPED
            );
            assert_ne!(u32_at(&b, opt + 64), Some(0));
            assert!(
                normalize_image(&mut b, target, &tables).is_err(),
                "only linked images"
            );
            let mut other = image(target, &tables, true);
            assert!(normalize_image(&mut other, target.other(), &tables).is_err());
        }
    }

    trait Other {
        fn other(self) -> Self;
    }
    impl Other for Target {
        fn other(self) -> Self {
            match self {
                Target::X86_64 => Target::I686,
                Target::I686 => Target::X86_64,
            }
        }
    }

    #[test]
    fn corrupt_headers_trees_and_bytes_fail_closed() {
        let tables = mpf_mferror_runtime::resources().unwrap();
        let target = Target::X86_64;
        let good = image(target, &tables, true);
        assert!(validate_image(&good, target, &tables, true).is_ok());
        let opt = 0x58;
        // Header fields, directories, section flags and a translated byte.
        for (offset, value) in [
            (opt + 16, 0x1000u32),
            (opt + 40, 5),
            (opt + 44, 1),
            (opt + 68, 2),
            (opt + 112, 0x2000),
            (opt + 112 + 8, 0x2000),
            (opt + 240 + 36, 0x6000_0020),
        ] {
            let mut bad = good.clone();
            bad[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            assert!(
                validate_image(&bad, target, &tables, true).is_err(),
                "{offset:x}"
            );
        }
        let mut bad = good.clone();
        let last = bad.len() - 8;
        bad[last] ^= 1;
        assert!(validate_image(&bad, target, &tables, true).is_err());
        let fewer = &tables[1..];
        assert!(validate_image(&image(target, fewer, true), target, &tables, true).is_err());
        let mut swapped = tables.clone();
        swapped[0].0 = 0x0002;
        assert!(validate_image(&image(target, &swapped, true), target, &tables, true).is_err());
        for cut in [0x30, 0x100, good.len() - 4] {
            assert!(validate_image(&good[..cut], target, &tables, true).is_err());
        }
    }
}
