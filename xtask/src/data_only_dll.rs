//! Builds Wine 11.22's data-only (`-Wb,--data-only`) resource PE modules from the
//! source-owned inputs of their runtime crates. Each crate produces its `.res`
//! file in Rust (mirroring `tools/wrc` and `winebuild`); lld-link links it and
//! this module validates the whole image before applying Wine's header flags.
//! There is no code.

use std::cmp::Ordering;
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
/// IMAGE_FILE_LINE_NUMS_STRIPPED | IMAGE_FILE_LOCAL_SYMS_STRIPPED: set by
/// Wine's binutils link of a `--data-only` module, never by lld.
const STRIPPED: u16 = 0x000c;

/// A resource type or name: PE directories list names before IDs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResName {
    Name(String),
    Id(u16),
}

impl Ord for ResName {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Name(a), Self::Name(b)) => a.encode_utf16().cmp(b.encode_utf16()),
            (Self::Id(a), Self::Id(b)) => a.cmp(b),
            (Self::Name(_), Self::Id(_)) => Ordering::Less,
            (Self::Id(_), Self::Name(_)) => Ordering::Greater,
        }
    }
}

impl PartialOrd for ResName {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resource {
    pub kind: ResName,
    pub name: ResName,
    pub language: u16,
    pub data: Vec<u8>,
}

/// One data-only module: its name, runtime crate and source-owned inputs.
pub struct Spec {
    /// Stem used for the runtime artifact directory and staging files.
    pub name: &'static str,
    /// A single filename, including the extension (not necessarily `.dll`).
    pub output_filename: &'static str,
    pub krate: &'static str,
    pub inputs: &'static [&'static str],
    /// Expected leaves in PE order.
    pub resources: fn() -> Result<Vec<Resource>>,
    pub res_file: fn() -> Result<Vec<u8>>,
}

pub fn parse_options(args: &[&str], spec: &Spec) -> Result<BuildOptions> {
    let options = parse_runtime_options(args, &spec.output_filename.replace('.', "-"))?;
    validate_options(options, spec)?;
    Ok(options)
}

fn validate_options(options: BuildOptions, spec: &Spec) -> Result<()> {
    if spec.name.is_empty()
        || !spec
            .name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
    {
        return Err(format!("unsafe data-only module stem: {:?}", spec.name));
    }
    // Check both path separators and Windows drive/stream syntax even on Unix.
    if !spec
        .output_filename
        .bytes()
        .next()
        .is_some_and(|c| c.is_ascii_alphanumeric())
        || !spec
            .output_filename
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
    {
        return Err(format!(
            "unsafe data-only output filename: {:?}",
            spec.output_filename
        ));
    }
    if options.build_std {
        return Err(format!(
            "{} has no Rust DLL code; --build-std is not applicable",
            spec.output_filename.replace('.', "-")
        ));
    }
    Ok(())
}

fn output_path(root: &Path, target: Target, spec: &Spec) -> PathBuf {
    Runtime { name: spec.name }
        .artifacts(root, target)
        .join(spec.output_filename)
}

pub fn build_with_options(root: &Path, options: BuildOptions, spec: &Spec) -> Result<PathBuf> {
    validate_options(options, spec)?;
    let name = spec.name;
    let root = root
        .canonicalize()
        .map_err(|error| format!("cannot resolve {}: {error}", root.display()))?;
    for directory in [root.join("crates"), root.join(spec.krate)] {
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
    for file in spec.inputs {
        check_file(&root.join(spec.krate).join(file), false)?;
    }
    let expected = (spec.resources)()?;
    let res = (spec.res_file)()?;
    ensure_directory(&root.join("target"))?;
    ensure_directory(&root.join(format!("target/{name}-runtime")))?;
    let artifacts = Runtime { name }.artifacts(&root, options.target);
    if options.target == Target::I686 {
        ensure_directory(&artifacts)?;
    }
    let output = output_path(&root, options.target, spec);
    check_file(&output, true)?;
    let stage = BuildDir::new_named(&artifacts, name)?;
    prepare_stage(&stage.path)?;
    write_new(&stage.path.join(format!("{name}.res")), &res)?;
    let mut link = link_command(
        &root,
        options.target,
        &stage.path,
        name,
        &format!("{name}.res"),
    );
    let step = format!("link {name} data-only resource DLL");
    println!("== {step}");
    run_step(&step, &mut link)?;
    let linked = stage.path.join("linked.dll");
    check_file(&linked, false)?;
    let mut image =
        fs::read(&linked).map_err(|error| format!("cannot read {}: {error}", linked.display()))?;
    normalize_image(&mut image, options.target, &expected)?;
    let pending = stage.path.join(spec.output_filename);
    write_new(&pending, &image)?;
    check_file(&output, true)?;
    fs::rename(&pending, &output)
        .map_err(|error| format!("cannot install {}: {error}", output.display()))?;
    Ok(output)
}

/// lld-link of one input in `stage` (a `.res` or a COFF object) into
/// `linked.dll`, with Wine's data-only header versions.
pub(crate) fn link_command(
    root: &Path,
    target: Target,
    stage: &Path,
    name: &str,
    input: &str,
) -> Command {
    let mut link = bounded(root, stage, "lld-link");
    link.args([
        "/dll",
        "/noentry",
        "/nodefaultlib",
        "/lldignoreenv",
        "/timestamp:0",
        "/manifest:no",
        "/subsystem:console,6.0",
        "/osversion:1.0",
    ]);
    match target {
        Target::X86_64 => {
            link.arg("/machine:x64");
        }
        Target::I686 => {
            link.args(["/machine:x86", "/safeseh:no"]);
        }
    }
    link.arg(option_path("/out:", &stage.join("linked.dll")))
        .arg(option_path("/implib:", &stage.join(format!("{name}.lib"))))
        .arg(stage.join(input));
    link
}

pub(crate) fn image_error(what: &str) -> String {
    format!("unexpected data-only image: {what}")
}

pub(crate) struct Layout {
    pub(crate) opt: usize,
    /// Section table offset.
    pub(crate) table: usize,
    pub(crate) sections: Vec<(u32, u32, u32, u32)>, // rva, virtual size, raw offset, characteristics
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
    Ok(Layout {
        opt,
        table,
        sections,
    })
}

fn validate_geometry(bytes: &[u8], l: &Layout) -> Result<()> {
    let field = |offset| u32_at(bytes, l.opt + offset).ok_or_else(|| image_error("image geometry"));
    let section_align = field(32)?;
    let file_align = field(36)?;
    if !section_align.is_power_of_two()
        || !file_align.is_power_of_two()
        || section_align < file_align
        || if section_align < 0x1000 {
            section_align != file_align
        } else {
            !(0x200..=0x10000).contains(&file_align)
        }
    {
        return Err(image_error("image alignment"));
    }
    let image_size = field(56)?;
    let headers_size = field(60)?;
    let table_end = l.table + 40 * l.sections.len();
    if image_size == 0
        || image_size % section_align != 0
        || headers_size == 0
        || headers_size % file_align != 0
        || (headers_size as usize) < table_end
        || headers_size as usize > bytes.len()
    {
        return Err(image_error("header geometry"));
    }
    let mut mapped_end = headers_size
        .checked_next_multiple_of(section_align)
        .filter(|&end| end <= image_size)
        .ok_or_else(|| image_error("header image extent"))?;
    for (i, &(rva, vsize, raw, _)) in l.sections.iter().enumerate() {
        let raw_size =
            u32_at(bytes, l.table + 40 * i + 16).ok_or_else(|| image_error("section header"))?;
        let end = rva
            .checked_add(vsize.max(raw_size))
            .and_then(|end| end.checked_next_multiple_of(section_align))
            .ok_or_else(|| image_error("section image extent"))?;
        if rva % section_align != 0 || rva < mapped_end || end > image_size {
            return Err(image_error("section image geometry"));
        }
        mapped_end = end;
        if raw_size != 0 {
            let raw_end = raw
                .checked_add(raw_size)
                .ok_or_else(|| image_error("section file extent"))?;
            if raw < headers_size
                || raw % file_align != 0
                || raw_size % file_align != 0
                || raw_end as usize > bytes.len()
                || (section_align < 0x1000 && raw != rva)
            {
                return Err(image_error("section file geometry"));
            }
        }
    }
    Ok(())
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

/// Entries of one resource directory, in stored order, as (name, offset).
fn directory(rsrc: &[u8], offset: u32) -> Result<Vec<(ResName, u32)>> {
    let o = offset as usize;
    let named = u16_at(rsrc, o + 12).ok_or_else(|| image_error("resource directory"))? as usize;
    let ids = u16_at(rsrc, o + 14).ok_or_else(|| image_error("resource directory"))? as usize;
    let entries = (0..named + ids)
        .map(|i| {
            let e = o + 16 + 8 * i;
            let id = u32_at(rsrc, e).ok_or_else(|| image_error("resource entry"))?;
            let target = u32_at(rsrc, e + 4).ok_or_else(|| image_error("resource entry"))?;
            let name = if i < named {
                if id & 0x8000_0000 == 0 {
                    return Err(image_error("named entry without string"));
                }
                let at = (id & 0x7fff_ffff) as usize;
                let len = u16_at(rsrc, at).ok_or_else(|| image_error("entry name"))? as usize;
                let units = (0..len)
                    .map(|k| u16_at(rsrc, at + 2 + 2 * k).ok_or_else(|| image_error("entry name")))
                    .collect::<Result<Vec<u16>>>()?;
                ResName::Name(String::from_utf16(&units).map_err(|_| image_error("entry name"))?)
            } else {
                ResName::Id(u16::try_from(id).map_err(|_| image_error("entry id"))?)
            };
            Ok((name, target))
        })
        .collect::<Result<Vec<_>>>()?;
    if entries.windows(2).any(|w| w[0].0 >= w[1].0) {
        return Err(image_error("resource directory order"));
    }
    Ok(entries)
}

/// Every leaf of the three-level tree in stored order. Subdirectory flags must
/// be set on the first two levels and clear on leaves.
fn tree(bytes: &[u8], l: &Layout, rsrc: &[u8]) -> Result<Vec<Resource>> {
    let mut out = Vec::new();
    for (kind, names) in directory(rsrc, 0)? {
        if names & 0x8000_0000 == 0 {
            return Err(image_error("type subdirectory flag"));
        }
        for (name, languages) in directory(rsrc, names & 0x7fff_ffff)? {
            if languages & 0x8000_0000 == 0 {
                return Err(image_error("name subdirectory flag"));
            }
            for (language, leaf) in directory(rsrc, languages & 0x7fff_ffff)? {
                let ResName::Id(language) = language else {
                    return Err(image_error("named language"));
                };
                if leaf & 0x8000_0000 != 0 {
                    return Err(image_error("leaf subdirectory flag"));
                }
                let at = leaf as usize;
                let rva = u32_at(rsrc, at).ok_or_else(|| image_error("leaf"))?;
                let size = u32_at(rsrc, at + 4).ok_or_else(|| image_error("leaf"))?;
                out.push(Resource {
                    kind: kind.clone(),
                    name: name.clone(),
                    language,
                    data: rva_slice(bytes, l, rva, size)?.to_vec(),
                });
            }
        }
    }
    Ok(out)
}

/// Header contract of Wine's installed data-only images: flags, versions,
/// subsystem, valid image/file geometry, no entry point, no executable or
/// writable section. Returns the layout and the data directory offset.
pub(crate) fn validate_header(
    bytes: &[u8],
    target: Target,
    linked: bool,
) -> Result<(Layout, usize)> {
    let l = layout(bytes, target)?;
    validate_geometry(bytes, &l)?;
    let opt = l.opt;
    let (flags, dll_flags, dirs) = match target {
        Target::X86_64 => (0x202e, 0x0160, opt + 112),
        Target::I686 => (0x210e, 0x0140, opt + 96),
    };
    let flags = if linked { flags & !STRIPPED } else { flags };
    if u16_at(bytes, opt - 2) != Some(flags)
        || u32_at(bytes, opt + 16) != Some(0)
        || u16_at(bytes, opt + 40) != Some(1)
        || u16_at(bytes, opt + 42) != Some(0)
        || u16_at(bytes, opt + 44) != Some(0)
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
    Ok((l, dirs))
}

/// The linked image has no checksum; the normalized one has Wine's.
pub(crate) fn validate_checksum(bytes: &[u8], opt: usize, linked: bool) -> Result<()> {
    let checksum = if linked {
        0
    } else {
        pe_checksum(bytes, opt + 64)
    };
    if u32_at(bytes, opt + 64) != Some(checksum) {
        return Err(image_error("checksum"));
    }
    Ok(())
}

/// Sets binutils' stripped flags and the PE checksum of a validated image.
pub(crate) fn apply_wine_flags(bytes: &mut [u8], opt: usize) -> Result<()> {
    let flags = u16_at(bytes, opt - 2).ok_or_else(|| image_error("flags"))? | STRIPPED;
    bytes[opt - 2..opt].copy_from_slice(&flags.to_le_bytes());
    let checksum = pe_checksum(bytes, opt + 64);
    bytes[opt + 64..opt + 68].copy_from_slice(&checksum.to_le_bytes());
    Ok(())
}

/// Header contract (Wine's installed images) plus the complete resource tree:
/// exactly the expected leaves, in PE order, with the expected bytes.
fn validate_image(
    bytes: &[u8],
    target: Target,
    expected: &[Resource],
    linked: bool,
) -> Result<usize> {
    let (l, dirs) = validate_header(bytes, target, linked)?;
    let opt = l.opt;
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
    let leaves = tree(bytes, &l, rsrc)?;
    if leaves.len() != expected.len() {
        return Err(image_error("leaf count"));
    }
    for (got, want) in leaves.iter().zip(expected) {
        if (&got.kind, &got.name, got.language) != (&want.kind, &want.name, want.language) {
            return Err(image_error("leaf order"));
        }
        if got.data != want.data {
            return Err(image_error("resource bytes"));
        }
    }
    validate_checksum(bytes, opt, linked)?;
    Ok(opt)
}

fn normalize_image(bytes: &mut [u8], target: Target, expected: &[Resource]) -> Result<()> {
    let opt = validate_image(bytes, target, expected, true)?;
    apply_wine_flags(bytes, opt)?;
    validate_image(bytes, target, expected, false)?;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn shdoclc() -> Vec<Resource> {
        (crate::shdoclc_dll::SPEC.resources)().unwrap()
    }

    #[test]
    fn options_accept_two_targets_and_reject_build_std() {
        let spec = &crate::shdoclc_dll::SPEC;
        assert_eq!(parse_options(&[], spec).unwrap().target, Target::X86_64);
        assert_eq!(
            parse_options(&["--target", "i686-pc-windows-gnu"], spec)
                .unwrap()
                .target,
            Target::I686
        );
        assert!(parse_options(&["--build-std"], spec).is_err());
        assert!(parse_options(&["--target", "aarch64-pc-windows-gnu"], spec).is_err());
    }

    #[test]
    fn explicit_output_filename_keeps_the_runtime_stem_and_target_lanes() {
        let spec = Spec {
            name: "stdole32",
            output_filename: "stdole32.tlb",
            ..crate::shdoclc_dll::SPEC
        };
        assert_eq!(
            output_path(Path::new("/r"), Target::X86_64, &spec),
            Path::new("/r/target/stdole32-runtime/stdole32.tlb")
        );
        assert_eq!(
            output_path(Path::new("/r"), Target::I686, &spec),
            Path::new("/r/target/stdole32-runtime/i686/stdole32.tlb")
        );
        for spec in [&crate::shdoclc_dll::SPEC, &crate::tzres_dll::SPEC] {
            assert_eq!(
                output_path(Path::new("/r"), Target::X86_64, spec),
                Path::new("/r")
                    .join(format!("target/{}-runtime", spec.name))
                    .join(format!("{}.dll", spec.name))
            );
        }
    }

    #[test]
    fn unsafe_output_filenames_and_stems_fail_before_filesystem_access() {
        for filename in [
            "",
            ".",
            "..",
            "../outside.tlb",
            "sub/file.tlb",
            "sub\\file.tlb",
            "/absolute.tlb",
            "\\absolute.tlb",
            "C:drive.tlb",
            "C:\\drive.tlb",
            "file.tlb:stream",
            "file\0.tlb",
            "file\n.tlb",
        ] {
            let spec = Spec {
                output_filename: filename,
                ..crate::shdoclc_dll::SPEC
            };
            assert!(parse_options(&[], &spec).unwrap_err().contains("unsafe"));
            let error =
                build_with_options(Path::new("/nonexistent"), BuildOptions::default(), &spec)
                    .unwrap_err();
            assert!(
                error.contains("unsafe data-only output filename"),
                "{filename:?}: {error}"
            );
        }
        for name in ["", "..", "../escape", "sub/name", "sub\\name", "C:drive"] {
            let spec = Spec {
                name,
                ..crate::shdoclc_dll::SPEC
            };
            assert!(parse_options(&[], &spec)
                .unwrap_err()
                .contains("unsafe data-only module stem"));
        }
    }

    #[test]
    fn link_is_no_entry_console_6_os_1_without_image_version() {
        let root = Path::new("/r");
        for (target, extra) in [
            (Target::X86_64, vec!["/machine:x64"]),
            (Target::I686, vec!["/machine:x86", "/safeseh:no"]),
        ] {
            let c = link_command(
                root,
                target,
                Path::new("/r/target/s"),
                "shdoclc",
                "shdoclc.res",
            );
            let args: Vec<String> = c
                .get_args()
                .map(|a| a.to_string_lossy().into_owned())
                .collect();
            for want in [
                "lld-link",
                "/noentry",
                "/subsystem:console,6.0",
                "/osversion:1.0",
            ]
            .into_iter()
            .chain(extra)
            {
                assert!(args.iter().any(|a| a == want), "{want}");
            }
            assert!(!args.iter().any(|a| a.starts_with("/version")));
            assert!(args.iter().any(|a| a == "/out:/r/target/s/linked.dll"));
            assert!(args.last().unwrap().ends_with("shdoclc.res"));
            assert!(!args.iter().any(|a| a.contains("kernel32")));
        }
    }

    /// A minimal image with a generic tree, built independently of lld.
    fn image(target: Target, leaves: &[Resource], linked: bool) -> Vec<u8> {
        let (machine, magic, opt_size, dirs, flags, dll) = match target {
            Target::X86_64 => (0x8664u16, 0x20bu16, 240usize, 112usize, 0x202eu16, 0x160u16),
            Target::I686 => (0x14c, 0x10b, 224, 96, 0x210e, 0x140),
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
        w16(&mut b, 0x56, if linked { flags & !STRIPPED } else { flags });
        let opt = 0x58;
        w16(&mut b, opt, magic);
        w32(&mut b, opt + 32, 0x1000);
        w32(&mut b, opt + 36, 0x200);
        w32(&mut b, opt + 60, 0x200);
        w16(&mut b, opt + 40, 1);
        w16(&mut b, opt + 48, 6);
        w16(&mut b, opt + 68, 3);
        w16(&mut b, opt + 70, dll);
        w32(&mut b, opt + dirs - 4, 16);
        // Group leaves (already in PE order) by type, then name.
        type Names<'a> = Vec<(ResName, Vec<&'a Resource>)>;
        let mut groups: Vec<(ResName, Names)> = Vec::new();
        for r in leaves {
            if groups.last().is_none_or(|g| g.0 != r.kind) {
                groups.push((r.kind.clone(), Vec::new()));
            }
            let names = &mut groups.last_mut().unwrap().1;
            if names.last().is_none_or(|n| n.0 != r.name) {
                names.push((r.name.clone(), Vec::new()));
            }
            names.last_mut().unwrap().1.push(r);
        }
        let mut r: Vec<u8> = Vec::new();
        let rw32 =
            |r: &mut Vec<u8>, o: usize, v: u32| r[o..o + 4].copy_from_slice(&v.to_le_bytes());
        let dir = |r: &mut Vec<u8>, named: usize, ids: usize| -> usize {
            let at = r.len();
            r.resize(at + 16 + 8 * (named + ids), 0);
            r[at + 12..at + 14].copy_from_slice(&(named as u16).to_le_bytes());
            r[at + 14..at + 16].copy_from_slice(&(ids as u16).to_le_bytes());
            at
        };
        let named = groups
            .iter()
            .filter(|g| matches!(g.0, ResName::Name(_)))
            .count();
        let root = dir(&mut r, named, groups.len() - named);
        let mut fixups = Vec::new(); // (leaf entry offset, data)
        let mut strings = Vec::new(); // (entry offset, name)
        for (t, (kind, names)) in groups.iter().enumerate() {
            let named = names
                .iter()
                .filter(|n| matches!(n.0, ResName::Name(_)))
                .count();
            let at = dir(&mut r, named, names.len() - named);
            match kind {
                ResName::Id(id) => rw32(&mut r, root + 16 + 8 * t, u32::from(*id)),
                ResName::Name(s) => strings.push((root + 16 + 8 * t, s.clone())),
            }
            rw32(&mut r, root + 20 + 8 * t, 0x8000_0000 | at as u32);
            for (n, (name, langs)) in names.iter().enumerate() {
                let lat = dir(&mut r, 0, langs.len());
                match name {
                    ResName::Id(id) => rw32(&mut r, at + 16 + 8 * n, u32::from(*id)),
                    ResName::Name(s) => strings.push((at + 16 + 8 * n, s.clone())),
                }
                rw32(&mut r, at + 20 + 8 * n, 0x8000_0000 | lat as u32);
                for (k, leaf) in langs.iter().enumerate() {
                    rw32(&mut r, lat + 16 + 8 * k, u32::from(leaf.language));
                    fixups.push((lat + 20 + 8 * k, leaf.data.clone()));
                }
            }
        }
        for (entry, s) in strings {
            let at = r.len();
            let units: Vec<u16> = s.encode_utf16().collect();
            r.extend((units.len() as u16).to_le_bytes());
            units.iter().for_each(|u| r.extend(u.to_le_bytes()));
            r.resize(r.len().next_multiple_of(4), 0);
            rw32(&mut r, entry, 0x8000_0000 | at as u32);
        }
        let mut entries = Vec::new();
        for (entry, data) in &fixups {
            let at = r.len();
            r.resize(at + 16, 0);
            rw32(&mut r, *entry, at as u32);
            entries.push((at, data));
        }
        for (at, data) in entries {
            let d = r.len();
            rw32(&mut r, at, 0x1000 + d as u32);
            rw32(&mut r, at + 4, data.len() as u32);
            r.extend_from_slice(data);
            r.resize(r.len().next_multiple_of(4), 0);
        }
        let size = r.len() as u32;
        let raw_size = r.len().next_multiple_of(0x200);
        w32(
            &mut b,
            opt + 56,
            (0x1000 + raw_size).next_multiple_of(0x1000) as u32,
        );
        w32(&mut b, opt + dirs + 16, 0x1000);
        w32(&mut b, opt + dirs + 20, size);
        let s = opt + opt_size;
        b[s..s + 6].copy_from_slice(b".rsrc\0");
        w32(&mut b, s + 8, size);
        w32(&mut b, s + 12, 0x1000);
        w32(&mut b, s + 16, raw_size as u32);
        w32(&mut b, s + 20, 0x200);
        w32(&mut b, s + 36, 0x4000_0040);
        b.extend_from_slice(&r);
        b.resize(0x200 + raw_size, 0);
        b
    }

    /// Exercise every key and payload, not just the first (typelib) leaf.
    pub(crate) fn assert_resource_tree_parity(target: Target, leaves: &[Resource]) {
        let mut bytes = image(target, leaves, true);
        assert!(validate_image(&bytes, target, leaves, true).is_ok());
        normalize_image(&mut bytes, target, leaves).unwrap();
        let (layout, dirs) = validate_header(&bytes, target, false).unwrap();
        let rsrc = rva_slice(
            &bytes,
            &layout,
            u32_at(&bytes, dirs + 16).unwrap(),
            u32_at(&bytes, dirs + 20).unwrap(),
        )
        .unwrap();
        assert_eq!(tree(&bytes, &layout, rsrc).unwrap(), leaves);
        for i in 0..leaves.len() {
            for field in 0..4 {
                let mut changed = leaves.to_vec();
                match field {
                    0 => changed[i].kind = ResName::Name("ALTERED_TYPE".into()),
                    1 => changed[i].name = ResName::Name("ALTERED_NAME".into()),
                    2 => changed[i].language ^= 1,
                    _ => changed[i].data.push(0xff),
                }
                assert!(
                    validate_image(&image(target, &changed, true), target, leaves, true).is_err(),
                    "{target:?} leaf={i} field={field}"
                );
            }
            let mut missing = leaves.to_vec();
            missing.remove(i);
            assert!(validate_image(&image(target, &missing, true), target, leaves, true).is_err());
        }
        let mut extra = leaves.to_vec();
        extra.push(Resource {
            kind: ResName::Id(u16::MAX),
            name: ResName::Id(1),
            language: 0,
            data: vec![0xff],
        });
        assert!(validate_image(&image(target, &extra, true), target, leaves, true).is_err());
    }

    fn named_types() -> Vec<Resource> {
        vec![
            Resource {
                kind: ResName::Name("TYPELIB".into()),
                name: ResName::Id(1),
                language: 0,
                data: b"SLTG fixture".to_vec(),
            },
            Resource {
                kind: ResName::Name("WINE_REGISTRY".into()),
                name: ResName::Name("DLLS/STDOLE32.TLB/X86_64-WINDOWS/STD_OLE_V1_T.RES".into()),
                language: 0,
                data: b"HKCR fixture".to_vec(),
            },
            Resource {
                kind: ResName::Id(16),
                name: ResName::Id(1),
                language: 0,
                data: b"VERSIONINFO fixture".to_vec(),
            },
        ]
    }

    #[test]
    fn named_types_precede_ids_and_all_three_leaves_are_strict() {
        let leaves = named_types();
        for target in [Target::X86_64, Target::I686] {
            assert_resource_tree_parity(target, &leaves);
            let bytes = image(target, &leaves, true);
            assert_eq!(u16_at(&bytes, 0x200 + 12), Some(2));
            assert_eq!(u16_at(&bytes, 0x200 + 14), Some(1));
            // Even a caller supplying the same noncanonical order cannot
            // authorize an unsorted or duplicate directory.
            let mut changed = leaves.clone();
            changed.swap(0, 1);
            assert!(
                validate_image(&image(target, &changed, true), target, &changed, true).is_err()
            );
            changed.swap(0, 2);
            assert!(
                validate_image(&image(target, &changed, true), target, &changed, true).is_err()
            );
            changed = leaves.clone();
            changed.insert(0, leaves[0].clone());
            assert!(
                validate_image(&image(target, &changed, true), target, &changed, true).is_err()
            );
        }
    }

    #[test]
    fn utf16_named_types_and_names_round_trip_but_changed_or_invalid_keys_fail() {
        let mut leaves = named_types();
        // UTF-16 orders this supplementary character before the BMP private-use
        // character, unlike Rust's default string ordering.
        leaves[0].kind = ResName::Name("\u{10000}".into());
        leaves[1].kind = ResName::Name("\u{e000}".into());
        leaves[1].name = ResName::Name("类型/名😀".into());
        for target in [Target::X86_64, Target::I686] {
            assert_resource_tree_parity(target, &leaves);
            let good = image(target, &leaves, true);
            let type_name = 0x200 + (u32_at(&good, 0x210).unwrap() & 0x7fff_ffff) as usize;
            let names = 0x200 + (u32_at(&good, 0x21c).unwrap() & 0x7fff_ffff) as usize;
            let resource_name = 0x200 + (u32_at(&good, names + 16).unwrap() & 0x7fff_ffff) as usize;
            for (offset, unit) in [
                (type_name + 4, 0xdc01u16),  // different valid surrogate pair
                (type_name + 4, 0x0041),     // unpaired high surrogate
                (resource_name + 2, 0x7c7c), // another valid non-ASCII key
                (resource_name + 2, 0xdc00), // unpaired low surrogate
            ] {
                let mut bad = good.clone();
                bad[offset..offset + 2].copy_from_slice(&unit.to_le_bytes());
                assert!(
                    validate_image(&bad, target, &leaves, true).is_err(),
                    "{target:?} offset={offset:#x} unit={unit:#x}"
                );
            }
        }
    }

    #[test]
    fn named_types_do_not_relax_directory_flags_or_ordinal_languages() {
        let leaves = named_types();
        for target in [Target::X86_64, Target::I686] {
            let good = image(target, &leaves, true);
            let names = 0x200 + (u32_at(&good, 0x214).unwrap() & 0x7fff_ffff) as usize;
            let languages = 0x200 + (u32_at(&good, names + 20).unwrap() & 0x7fff_ffff) as usize;
            for (offset, value) in [
                (0x214, u32_at(&good, 0x214).unwrap() & 0x7fff_ffff),
                (names + 20, u32_at(&good, names + 20).unwrap() & 0x7fff_ffff),
                (
                    languages + 20,
                    u32_at(&good, languages + 20).unwrap() | 0x8000_0000,
                ),
                (languages + 16, u32_at(&good, 0x210).unwrap()),
            ] {
                let mut bad = good.clone();
                if offset == languages + 16 {
                    bad[languages + 12..languages + 14].copy_from_slice(&1u16.to_le_bytes());
                    bad[languages + 14..languages + 16].copy_from_slice(&0u16.to_le_bytes());
                }
                bad[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
                assert!(validate_image(&bad, target, &leaves, true).is_err());
            }
        }
    }

    #[test]
    fn invalid_image_and_file_geometry_fails_closed_on_both_targets() {
        let leaves = shdoclc();
        for target in [Target::X86_64, Target::I686] {
            for linked in [true, false] {
                let good = image(target, &leaves, linked);
                let (l, _) = validate_header(&good, target, linked).unwrap();
                let opt = l.opt;
                let s = l.table;
                let image_size = u32_at(&good, opt + 56).unwrap();
                let raw_size = u32_at(&good, s + 16).unwrap();
                for (offset, value) in [
                    (opt + 32, 0),
                    (opt + 32, 0x1800),
                    (opt + 32, 0x100),
                    (opt + 36, 0),
                    (opt + 36, 0x300),
                    (opt + 36, 0x100),
                    (opt + 36, 0x20000),
                    (opt + 56, 0),
                    (opt + 56, image_size - 1),
                    (opt + 56, image_size - 0x1000),
                    (opt + 60, 0),
                    (opt + 60, 0x100),
                    (opt + 60, 0x400),
                    (
                        opt + 60,
                        (good.len() as u32).next_multiple_of(0x200) + 0x200,
                    ),
                    (s + 8, u32::MAX),
                    (s + 12, 0),
                    (s + 12, 0x1001),
                    (s + 12, 0x2000),
                    (s + 12, 0xffff_f000),
                    (s + 16, raw_size - 1),
                    (s + 16, raw_size + 0x200),
                    (s + 16, 0xffff_fe00),
                    (s + 20, 0),
                    (s + 20, 0x201),
                    (s + 20, 0xffff_fe00),
                ] {
                    let mut bad = good.clone();
                    bad[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
                    assert!(
                        validate_header(&bad, target, linked).is_err(),
                        "{target:?} linked={linked} offset={offset:#x} value={value:#x}"
                    );
                }
                assert!(validate_header(&good[..good.len() - 1], target, linked).is_err());
            }
        }
    }

    #[test]
    fn normalization_sets_wine_flags_and_checksum_and_validates_every_leaf() {
        let leaves = shdoclc();
        assert_eq!(leaves.len(), 118);
        for target in [Target::X86_64, Target::I686] {
            let mut b = image(target, &leaves, true);
            normalize_image(&mut b, target, &leaves).unwrap();
            let opt = 0x58;
            assert_eq!(u16_at(&b, opt - 2).unwrap() & STRIPPED, STRIPPED);
            assert_ne!(u32_at(&b, opt + 64), Some(0));
            assert!(
                normalize_image(&mut b, target, &leaves).is_err(),
                "only linked images"
            );
            let other = match target {
                Target::X86_64 => Target::I686,
                Target::I686 => Target::X86_64,
            };
            let mut wrong = image(target, &leaves, true);
            assert!(normalize_image(&mut wrong, other, &leaves).is_err());
        }
    }

    #[test]
    fn corrupt_headers_trees_names_and_bytes_fail_closed() {
        let leaves = shdoclc();
        let target = Target::X86_64;
        let good = image(target, &leaves, true);
        assert!(validate_image(&good, target, &leaves, true).is_ok());
        let opt = 0x58;
        for (offset, value) in [
            (opt + 16, 0x1000u32),
            (opt + 40, 4),
            (opt + 44, 1),
            (opt + 68, 2),
            (opt + 112, 0x2000),
            (opt + 112 + 8, 0x2000),
            (opt + 240 + 36, 0x6000_0020),
        ] {
            let mut bad = good.clone();
            bad[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            assert!(
                validate_image(&bad, target, &leaves, true).is_err(),
                "{offset:x}"
            );
        }
        let mut bad = good.clone();
        let last = 0x200 + u32_at(&bad, opt + 240 + 8).unwrap() as usize - 8;
        bad[last] ^= 1;
        assert!(validate_image(&bad, target, &leaves, true).is_err());
        let fewer = &leaves[1..];
        assert!(validate_image(&image(target, fewer, true), target, &leaves, true).is_err());
        let mut renamed = leaves.clone();
        let html = renamed
            .iter_mut()
            .find(|r| r.kind == ResName::Id(23))
            .unwrap();
        html.name = ResName::Name("ERROR.HTX".into());
        assert!(validate_image(&image(target, &renamed, true), target, &leaves, true).is_err());
        let mut relang = leaves.clone();
        relang[0].language = 0x0002;
        assert!(validate_image(&image(target, &relang, true), target, &leaves, true).is_err());
        for cut in [0x30, 0x100, good.len() - 4] {
            assert!(validate_image(&good[..cut], target, &leaves, true).is_err());
        }
    }
}
