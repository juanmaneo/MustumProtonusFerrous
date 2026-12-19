//! Native i386 data-only forwarder for Wine's `twain_32.dll`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::data_only_dll::{self, BuildOptions, Target};
use crate::version_dll::{parse_runtime_options, run_step, Runtime};
use crate::vga_dll::{check_file, ensure_directory, prepare_stage, write_new, BuildDir};

type Result<T> = std::result::Result<T, String>;
const RUNTIME: Runtime = Runtime { name: "twain_32" };
const SOURCE_FILES: [(&str, &[u8]); 2] = [
    (
        "Makefile.in",
        include_bytes!("../../crates/mpf-twain_32-runtime/tests/data/Makefile.in"),
    ),
    (
        "twain_32.spec",
        include_bytes!("../../crates/mpf-twain_32-runtime/tests/data/twain_32.spec"),
    ),
];

pub fn parse_options(args: &[&str]) -> Result<BuildOptions> {
    if args.contains(&"--build-std") {
        return Err("twain_32-dll has no Rust DLL code; --build-std is not applicable".into());
    }
    let mut options = parse_runtime_options(args, "twain_32-dll")?;
    if !args.contains(&"--target") {
        options.target = Target::I686;
    } else if options.target != Target::I686 {
        return Err("twain_32-dll supports only i686-pc-windows-gnu".into());
    }
    Ok(options)
}

pub fn build_with_options(root: &Path, options: BuildOptions) -> Result<PathBuf> {
    if options.target != Target::I686 || options.build_std {
        return Err("twain_32-dll supports only i686 and has no Rust DLL code".into());
    }
    let root = root
        .canonicalize()
        .map_err(|error| format!("cannot resolve {}: {error}", root.display()))?;
    check_sources(&root)?;

    let runtime = root.join("crates/mpf-twain_32-runtime");
    for name in ["Cargo.toml", "src/lib.rs", "twain_32.def", "empty.s"] {
        check_file(&runtime.join(name), false)?;
    }
    ensure_directory(&root.join("target"))?;
    ensure_directory(&root.join("target/twain_32-runtime"))?;
    let artifacts = RUNTIME.artifacts(&root, Target::I686);
    ensure_directory(&artifacts)?;
    let output = artifacts.join("twain_32.dll");
    check_file(&output, true)?;

    let stage = BuildDir::new_named(&artifacts, "twain_32")?;
    prepare_stage(&stage.path)?;
    let object = stage.path.join("empty.obj");
    let mut assemble = bounded(&root, &stage.path, "i686-w64-mingw32-as");
    assemble.arg("-o").arg(&object).arg(runtime.join("empty.s"));
    println!("== assemble empty i386 link input");
    run_step("assemble empty i386 link input", &mut assemble)?;
    check_file(&object, false)?;

    let linked = stage.path.join("twain_32.dll");
    let mut link = bounded(&root, &stage.path, "lld-link");
    link.args([
        "/dll",
        "/noentry",
        "/nodefaultlib",
        "/lldignoreenv",
        "/timestamp:0",
        "/manifest:no",
        "/subsystem:console,6.0",
        "/osversion:1.0",
        "/machine:x86",
        "/safeseh:no",
        "/filealign:4096",
        "/base:0x10000000",
        "/noimplib",
    ])
    .arg(format!("/out:{}", linked.display()))
    .arg(format!("/def:{}", runtime.join("twain_32.def").display()))
    .arg(&object);
    println!("== link twain_32.dll data-only forwarder");
    run_step("link twain_32.dll data-only forwarder", &mut link)?;

    let mut image = read_image(&linked)?;
    normalize_image(&mut image)?;
    let pending = stage.path.join("validated-twain_32.dll");
    write_new(&pending, &image)?;
    check_file(&output, true)?;
    fs::rename(&pending, &output)
        .map_err(|error| format!("cannot install {}: {error}", output.display()))?;
    Ok(output)
}

fn bounded(root: &Path, stage: &Path, program: &str) -> Command {
    crate::vga_dll::bounded(root, stage, program)
}

fn check_sources(root: &Path) -> Result<()> {
    let directory = root.join("target/wine/dlls/twain_32");
    if directory.canonicalize().ok().as_deref() != Some(directory.as_path()) {
        return Err("pinned twain_32 source directory must remain under target/wine".into());
    }
    let mut names = fs::read_dir(&directory)
        .map_err(|error| format!("cannot list {}: {error}", directory.display()))?
        .map(|entry| {
            entry
                .map_err(|error| error.to_string())?
                .file_name()
                .into_string()
                .map_err(|_| "non-UTF8 Wine source filename".to_owned())
        })
        .collect::<Result<Vec<_>>>()?;
    names.sort();
    if names != ["Makefile.in", "twain_32.spec"] {
        return Err(format!(
            "unexpected twain_32 Wine source inventory: {names:?}"
        ));
    }
    for (name, expected) in SOURCE_FILES {
        let path = directory.join(name);
        check_file(&path, false)?;
        if fs::read(&path).map_err(|error| error.to_string())? != expected {
            return Err(format!(
                "{} differs from its pinned Wine source",
                path.display()
            ));
        }
    }
    let version = fs::read_to_string(root.join("target/wine/VERSION"))
        .map_err(|error| format!("cannot read pinned Wine version: {error}"))?;
    if !version.contains("11.22") {
        return Err(format!(
            "expected Wine 11.22 source snapshot, got {version:?}"
        ));
    }
    Ok(())
}

fn read_image(path: &Path) -> Result<Vec<u8>> {
    check_file(path, false)?;
    let metadata = fs::metadata(path).map_err(|error| error.to_string())?;
    if metadata.len() > 1024 * 1024 {
        return Err(format!(
            "unexpectedly large twain_32 image: {}",
            path.display()
        ));
    }
    fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))
}

fn normalize_image(image: &mut [u8]) -> Result<()> {
    let (layout, directories) = data_only_dll::validate_header(image, Target::I686, true)?;
    data_only_dll::validate_checksum(image, layout.opt, true)?;
    validate_forwarder(image, directories)?;
    data_only_dll::apply_wine_flags(image, layout.opt)?;
    let (normalized, directories) = data_only_dll::validate_header(image, Target::I686, false)?;
    data_only_dll::validate_checksum(image, normalized.opt, false)?;
    validate_forwarder(image, directories)
}

#[derive(Clone, Copy)]
struct Section {
    rva: u32,
    raw_size: u32,
    raw: u32,
}

fn validate_forwarder(image: &[u8], directories: usize) -> Result<()> {
    let pe = u32_at(image, 0x3c).ok_or_else(invalid_image)? as usize;
    let coff = pe.checked_add(4).ok_or_else(invalid_image)?;
    let section_count = u16_at(image, coff + 2).ok_or_else(invalid_image)? as usize;
    let optional_size = u16_at(image, coff + 16).ok_or_else(invalid_image)? as usize;
    let optional = coff.checked_add(20).ok_or_else(invalid_image)?;
    if u16_at(image, optional) != Some(0x10b) || directories != optional + 96 {
        return Err(invalid_image());
    }
    let export_rva = u32_at(image, directories).ok_or_else(invalid_image)?;
    let export_size = u32_at(image, directories + 4).ok_or_else(invalid_image)?;
    if export_rva == 0 || export_size < 40 {
        return Err(invalid_image());
    }
    for index in [1usize, 2] {
        if u32_at(image, directories + index * 8) != Some(0)
            || u32_at(image, directories + index * 8 + 4) != Some(0)
        {
            return Err(invalid_image());
        }
    }
    let section_table = optional
        .checked_add(optional_size)
        .ok_or_else(invalid_image)?;
    let mut sections = Vec::with_capacity(section_count);
    for index in 0..section_count {
        let section = section_table
            .checked_add(index.checked_mul(40).ok_or_else(invalid_image)?)
            .ok_or_else(invalid_image)?;
        sections.push(Section {
            rva: u32_at(image, section + 12).ok_or_else(invalid_image)?,
            raw_size: u32_at(image, section + 16).ok_or_else(invalid_image)?,
            raw: u32_at(image, section + 20).ok_or_else(invalid_image)?,
        });
    }
    let directory = rva_slice(image, &sections, export_rva, 40)?;
    if u32_at(directory, 16) != Some(1)
        || u32_at(directory, 20) != Some(1)
        || u32_at(directory, 24) != Some(1)
    {
        return Err(invalid_image());
    }
    let functions = u32_at(directory, 28).ok_or_else(invalid_image)?;
    let names = u32_at(directory, 32).ok_or_else(invalid_image)?;
    let ordinals = u32_at(directory, 36).ok_or_else(invalid_image)?;
    let function_rva =
        u32_at(rva_slice(image, &sections, functions, 4)?, 0).ok_or_else(invalid_image)?;
    let name_rva = u32_at(rva_slice(image, &sections, names, 4)?, 0).ok_or_else(invalid_image)?;
    let ordinal = u16_at(rva_slice(image, &sections, ordinals, 2)?, 0).ok_or_else(invalid_image)?;
    if ordinal != 0
        || c_string(image, &sections, name_rva, 64)? != b"DSM_Entry"
        || function_rva < export_rva
        || function_rva
            >= export_rva
                .checked_add(export_size)
                .ok_or_else(invalid_image)?
        || c_string(image, &sections, function_rva, 64)? != b"twaindsm.DSM_Entry"
    {
        return Err(invalid_image());
    }
    Ok(())
}

fn rva_slice<'a>(image: &'a [u8], sections: &[Section], rva: u32, size: usize) -> Result<&'a [u8]> {
    let size = u32::try_from(size).map_err(|_| invalid_image())?;
    for section in sections {
        let Some(end) = rva.checked_add(size) else {
            return Err(invalid_image());
        };
        if rva >= section.rva && end <= section.rva.saturating_add(section.raw_size) {
            let offset = section
                .raw
                .checked_add(rva - section.rva)
                .ok_or_else(invalid_image)? as usize;
            return image
                .get(
                    offset
                        ..offset
                            .checked_add(size as usize)
                            .ok_or_else(invalid_image)?,
                )
                .ok_or_else(invalid_image);
        }
    }
    Err(invalid_image())
}

fn c_string<'a>(
    image: &'a [u8],
    sections: &[Section],
    rva: u32,
    maximum: usize,
) -> Result<&'a [u8]> {
    let bytes = rva_slice(image, sections, rva, maximum)?;
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(invalid_image)?;
    Ok(&bytes[..end])
}

fn u16_at(bytes: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        bytes.get(offset..offset.checked_add(2)?)?.try_into().ok()?,
    ))
}

fn u32_at(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(offset..offset.checked_add(4)?)?.try_into().ok()?,
    ))
}

fn invalid_image() -> String {
    "twain_32 image is not Wine's single i386 data-only forwarder".into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_is_i686_only_and_has_no_rust_build() {
        assert_eq!(parse_options(&[]).unwrap().target, Target::I686);
        assert_eq!(
            parse_options(&["--target", "i686-pc-windows-gnu"])
                .unwrap()
                .target,
            Target::I686
        );
        assert!(parse_options(&["--target", "x86_64-pc-windows-gnu"]).is_err());
        assert!(parse_options(&["--build-std"]).is_err());
        assert!(parse_options(&["--unknown"]).is_err());
    }

    #[test]
    fn pinned_sources_and_link_definition_describe_the_wine_forwarder() {
        let makefile = std::str::from_utf8(SOURCE_FILES[0].1).unwrap();
        let spec = std::str::from_utf8(SOURCE_FILES[1].1).unwrap();
        assert!(makefile.contains("ENABLE_ARCHS = i386"));
        assert!(makefile.contains("-Wb,--data-only"));
        assert_eq!(
            spec.trim(),
            "@ stdcall DSM_Entry(ptr ptr long long long ptr) twaindsm.DSM_Entry"
        );
        let definition = include_str!("../../crates/mpf-twain_32-runtime/twain_32.def");
        assert!(definition.contains("DSM_Entry=twaindsm.DSM_Entry @1"));
    }
}
