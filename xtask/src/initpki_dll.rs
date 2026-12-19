use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use crate::version_dll::{
    check_i686_toolchain, installed_sysroot, parse_runtime_options, run_step, Runtime,
};
pub use crate::version_dll::{BuildOptions, Target};
use crate::vga_dll::{
    check_file, ensure_directory, pe_checksum, u16_at, u32_at, write_new, BuildDir,
};

type Result<T> = std::result::Result<T, String>;
const RUNTIME: Runtime = Runtime { name: "initpki" };
const EXPORTS: [&str; 4] = [
    "DllInstall",
    "DllRegisterServer",
    "DllUnregisterServer",
    "InitializePKI",
];
const IMPORTS: [&str; 3] = [
    "DisableThreadLibraryCalls",
    "EnumResourceNamesW",
    "RaiseException",
];

const SOURCE_FILES: [(&str, &str); 6] = [
    (
        "dlls/initpki/Makefile.in",
        include_str!("../../crates/mpf-initpki-runtime/tests/data/Makefile.in"),
    ),
    (
        "dlls/initpki/initpki.spec",
        include_str!("../../crates/mpf-initpki-runtime/tests/data/initpki.spec"),
    ),
    (
        "libs/winecrt0/dll_main.c",
        include_str!("../../crates/mpf-initpki-runtime/tests/data/dll_main.c"),
    ),
    (
        "libs/winecrt0/dll_register.c",
        include_str!("../../crates/mpf-initpki-runtime/tests/data/dll_register.c"),
    ),
    (
        "libs/winecrt0/register.c",
        include_str!("../../crates/mpf-initpki-runtime/tests/data/register.c"),
    ),
    (
        "libs/winecrt0/stub.c",
        include_str!("../../crates/mpf-initpki-runtime/tests/data/stub.c"),
    ),
];

pub fn parse_options(args: &[&str]) -> Result<BuildOptions> {
    parse_runtime_options(args, "initpki-dll")
}

pub fn build_with_options(root: &Path, cargo: &str, options: BuildOptions) -> Result<PathBuf> {
    options.validate()?;
    let root = if root.is_absolute() {
        root.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|error| format!("cannot get working directory: {error}"))?
            .join(root)
    };
    let root = root
        .canonicalize()
        .map_err(|error| format!("cannot resolve {}: {error}", root.display()))?;
    check_sources(&root)?;

    let runtime = root.join("crates/mpf-initpki-runtime");
    for name in ["Cargo.toml", "src/lib.rs", "initpki.def"] {
        check_file(&runtime.join(name), false)?;
    }

    ensure_directory(&root.join("target"))?;
    ensure_directory(&root.join("target/initpki-runtime"))?;
    let artifacts = RUNTIME.artifacts(&root, options.target);
    if options.target == Target::I686 {
        ensure_directory(&artifacts)?;
    }
    for directory in ["tmp", "cargo-home", "package", "build", "home", "xdg"] {
        ensure_directory(&artifacts.join(directory))?;
    }
    let destination = artifacts.join("initpki.dll");
    check_file(&destination, true)?;
    let stage = BuildDir::new_named(&artifacts, "initpki")?;

    let mut query = RUNTIME.bounded(&root, options.target, Path::new("rustc"), "10s");
    query
        .env("CARGO_HOME", artifacts.join("cargo-home"))
        .env("RUSTUP_NO_UPDATE_CHECK", "1")
        .stdin(Stdio::null())
        .args(["--print", "sysroot"]);
    let sysroot = installed_sysroot(query)?;
    if options.target == Target::I686 {
        check_i686_toolchain(&sysroot, options.build_std)?;
    }

    let manifest = artifacts.join("package/Cargo.toml");
    check_file(&manifest, true)?;
    let manifest_text = RUNTIME.manifest(options.target);
    if fs::read_to_string(&manifest).ok().as_deref() != Some(manifest_text.as_str()) {
        fs::write(&manifest, manifest_text)
            .map_err(|error| format!("cannot write {}: {error}", manifest.display()))?;
    }

    let (compiler, entry) = match options.target {
        Target::X86_64 => ("x86_64-w64-mingw32-gcc", "mpf_initpki_entry"),
        Target::I686 => ("i686-w64-mingw32-gcc", "_mpf_initpki_entry@12"),
    };
    let mut rust = RUNTIME.rust_command(&root, cargo, &sysroot, options)?;
    let mut flags = format!(
        "-Wl,--entry,{entry},--exclude-all-symbols,--no-insert-timestamp,\
         --section-alignment,4096,--file-alignment,512,--subsystem,console:6.0,\
         --major-os-version,4,--minor-os-version,0"
    );
    if options.target == Target::I686 {
        flags.push_str(",--enable-stdcall-fixup");
    }
    let mut link = RUNTIME.bounded(&root, options.target, Path::new(compiler), "60s");
    let linked = stage.path.join("linked.dll");
    link.args(["-shared", "-nostdlib", &flags, "-o"])
        .arg(&linked)
        .arg(runtime.join("initpki.def"))
        .arg(stage.path.join("libmpf_initpki_runtime.a"))
        .arg("-lkernel32");
    for command in [&mut rust, &mut link] {
        command
            .stdin(Stdio::null())
            .env("HOME", artifacts.join("home"))
            .env("CARGO_HOME", artifacts.join("cargo-home"))
            .env("RUSTUP_NO_UPDATE_CHECK", "1");
        for name in [
            "XDG_CONFIG_HOME",
            "XDG_CACHE_HOME",
            "XDG_DATA_HOME",
            "XDG_STATE_HOME",
            "XDG_RUNTIME_DIR",
        ] {
            command.env(name, artifacts.join("xdg"));
        }
    }

    println!("== build Rust initpki runtime");
    run_step("build Rust initpki runtime", &mut rust)?;
    let triple = match options.target {
        Target::X86_64 => "x86_64-pc-windows-gnu",
        Target::I686 => "i686-pc-windows-gnu",
    };
    let archive = artifacts.join(format!("build/{triple}/release/libmpf_initpki_runtime.a"));
    let metadata = fs::symlink_metadata(&archive)
        .map_err(|error| format!("cannot inspect {}: {error}", archive.display()))?;
    if !metadata.file_type().is_file() {
        return Err(format!(
            "not a regular Cargo archive: {}",
            archive.display()
        ));
    }
    let archive_bytes = fs::read(&archive)
        .map_err(|error| format!("cannot read {}: {error}", archive.display()))?;
    write_new(&stage.path.join("libmpf_initpki_runtime.a"), &archive_bytes)?;

    println!("== link initpki.dll");
    run_step("link initpki.dll", &mut link)?;
    let mut image = read_output(&linked)?;
    set_prefer_native(&mut image, options.target)?;
    validate_image(&image, options.target)?;
    let pending = stage.path.join("validated.dll");
    write_new(&pending, &image)?;
    check_file(&destination, true)?;
    fs::rename(&pending, &destination)
        .map_err(|error| format!("cannot install {}: {error}", destination.display()))?;
    Ok(destination)
}

fn check_sources(root: &Path) -> Result<()> {
    let root = root
        .canonicalize()
        .map_err(|error| format!("cannot resolve {}: {error}", root.display()))?;
    let wine = root.join("target/wine");
    let dll_dir = wine.join("dlls/initpki");
    if dll_dir.canonicalize().ok().as_deref() != Some(dll_dir.as_path()) {
        return Err("pinned initpki source directory must remain under target/wine".into());
    }
    let mut names = fs::read_dir(&dll_dir)
        .map_err(|error| format!("cannot list {}: {error}", dll_dir.display()))?
        .map(|entry| {
            entry
                .map_err(|error| error.to_string())?
                .file_name()
                .into_string()
                .map_err(|_| "non-UTF8 Wine source filename".to_owned())
        })
        .collect::<Result<Vec<_>>>()?;
    names.sort();
    if names != ["Makefile.in", "initpki.spec"] {
        return Err(format!(
            "unexpected initpki Wine source inventory: {names:?}"
        ));
    }
    for (relative, expected) in SOURCE_FILES {
        let source = wine.join(relative);
        check_file(&source, false)?;
        let contents = fs::read_to_string(&source)
            .map_err(|error| format!("cannot read {}: {error}", source.display()))?;
        if contents.replace("\r\n", "\n") != expected.replace("\r\n", "\n") {
            return Err(format!(
                "{} differs from the Wine 11.22 source pin",
                source.display()
            ));
        }
    }
    Ok(())
}

fn read_output(path: &Path) -> Result<Vec<u8>> {
    check_file(path, false)?;
    let size = fs::metadata(path)
        .map_err(|error| format!("cannot stat {}: {error}", path.display()))?
        .len();
    if size > 8 * 1024 * 1024 {
        return Err("unexpectedly large initpki PE image".into());
    }
    fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))
}

fn set_prefer_native(bytes: &mut [u8], target: Target) -> Result<()> {
    let pe = u32_at(bytes, 0x3c).ok_or_else(invalid_image)? as usize;
    let opt = pe.checked_add(24).ok_or_else(invalid_image)?;
    let characteristics = opt.checked_add(70).ok_or_else(invalid_image)?;
    let current = u16_at(bytes, characteristics).ok_or_else(invalid_image)?;
    let expected = match target {
        Target::X86_64 => 0x160,
        Target::I686 => 0x140,
    };
    if current != expected {
        return Err(format!(
            "unexpected linker DLL characteristics before prefer-native flag: {current:#06x}"
        ));
    }
    put16(bytes, characteristics, current | 0x10)?;
    let checksum_offset = opt.checked_add(64).ok_or_else(invalid_image)?;
    let checksum = u32_at(bytes, checksum_offset).ok_or_else(invalid_image)?;
    if checksum != 0 {
        put32(bytes, checksum_offset, 0)?;
        let checksum = pe_checksum(bytes, checksum_offset);
        put32(bytes, checksum_offset, checksum)?;
    }
    Ok(())
}

fn validate_image(bytes: &[u8], target: Target) -> Result<()> {
    if bytes.len() < 256
        || bytes.get(..2) != Some(b"MZ")
        || bytes
            .windows(b"Wine builtin DLL".len())
            .any(|window| window == b"Wine builtin DLL")
    {
        return Err(invalid_image());
    }
    let pe = u32_at(bytes, 0x3c).ok_or_else(invalid_image)? as usize;
    if pe < 64 || pe > bytes.len().saturating_sub(24) || bytes.get(pe..pe + 4) != Some(b"PE\0\0") {
        return Err(invalid_image());
    }
    let opt = pe + 24;
    let (machine, magic, optional_size, directory_offset, expected_characteristics, thunk_size) =
        match target {
            Target::X86_64 => (0x8664, 0x20b, 240, 112, 0x170, 8),
            Target::I686 => (0x14c, 0x10b, 224, 96, 0x150, 4),
        };
    let section_count = u16_at(bytes, pe + 6).ok_or_else(invalid_image)? as usize;
    let table = pe
        .checked_add(24 + optional_size)
        .ok_or_else(invalid_image)?;
    let headers_size = u32_at(bytes, opt + 60).ok_or_else(invalid_image)? as usize;
    let image_size = u32_at(bytes, opt + 56).ok_or_else(invalid_image)? as usize;
    if u16_at(bytes, pe + 4) != Some(machine)
        || u32_at(bytes, pe + 8) != Some(0)
        || u16_at(bytes, pe + 20) != Some(optional_size as u16)
        || u16_at(bytes, pe + 22).is_none_or(|flags| flags & 0x2002 != 0x2002)
        || u16_at(bytes, opt) != Some(magic)
        || u32_at(bytes, opt + 32) != Some(4096)
        || u32_at(bytes, opt + 36) != Some(512)
        || u16_at(bytes, opt + 40) != Some(4)
        || u16_at(bytes, opt + 42) != Some(0)
        || u16_at(bytes, opt + 48) != Some(6)
        || u16_at(bytes, opt + 50) != Some(0)
        || u16_at(bytes, opt + 68) != Some(3)
        || u16_at(bytes, opt + 70) != Some(expected_characteristics)
        || u32_at(bytes, opt + directory_offset - 4) != Some(16)
        || !(1..=32).contains(&section_count)
        || table
            .checked_add(section_count * 40)
            .is_none_or(|end| end > headers_size || end > bytes.len())
        || !headers_size.is_multiple_of(512)
        || !image_size.is_multiple_of(4096)
        || headers_size > image_size
    {
        return Err(invalid_image());
    }
    let entry = u32_at(bytes, opt + 16).ok_or_else(invalid_image)?;
    let export_rva = u32_at(bytes, opt + directory_offset).ok_or_else(invalid_image)?;
    let export_size = u32_at(bytes, opt + directory_offset + 4).ok_or_else(invalid_image)?;
    let import_rva = u32_at(bytes, opt + directory_offset + 8).ok_or_else(invalid_image)?;
    let import_size = u32_at(bytes, opt + directory_offset + 12).ok_or_else(invalid_image)?;
    let resource_rva = u32_at(bytes, opt + directory_offset + 16).ok_or_else(invalid_image)?;
    let resource_size = u32_at(bytes, opt + directory_offset + 20).ok_or_else(invalid_image)?;
    let reloc_rva = u32_at(bytes, opt + directory_offset + 40).ok_or_else(invalid_image)?;
    let reloc_size = u32_at(bytes, opt + directory_offset + 44).ok_or_else(invalid_image)?;
    if entry == 0
        || export_rva == 0
        || export_size < 40
        || import_rva == 0
        || import_size < 20
        || resource_rva != 0
        || resource_size != 0
        || reloc_rva == 0
        || reloc_size < 8
    {
        return Err(invalid_image());
    }

    let mut image = Image {
        bytes,
        sections: Vec::with_capacity(section_count),
    };
    for index in 0..section_count {
        let offset = table + index * 40;
        let section = Section {
            rva: u32_at(bytes, offset + 12).ok_or_else(invalid_image)? as usize,
            virtual_size: u32_at(bytes, offset + 8).ok_or_else(invalid_image)? as usize,
            raw: u32_at(bytes, offset + 20).ok_or_else(invalid_image)? as usize,
            raw_size: u32_at(bytes, offset + 16).ok_or_else(invalid_image)? as usize,
            flags: u32_at(bytes, offset + 36).ok_or_else(invalid_image)?,
        };
        let raw_end = section
            .raw
            .checked_add(section.raw_size)
            .ok_or_else(invalid_image)?;
        let virtual_end = section
            .rva
            .checked_add(section.virtual_size.max(section.raw_size))
            .ok_or_else(invalid_image)?;
        if section.rva < headers_size
            || !section.rva.is_multiple_of(4096)
            || (section.raw_size != 0
                && (!section.raw.is_multiple_of(512) || !section.raw_size.is_multiple_of(512)))
            || raw_end > bytes.len()
            || virtual_end > image_size
            || image.sections.iter().any(|other| {
                section.rva < other.rva + other.virtual_size.max(other.raw_size)
                    && other.rva < virtual_end
                    || section.raw_size != 0
                        && other.raw_size != 0
                        && section.raw < other.raw + other.raw_size
                        && other.raw < raw_end
            })
        {
            return Err(invalid_image());
        }
        image.sections.push(section);
    }
    if !image.executable(entry) {
        return Err(invalid_image());
    }
    validate_exports(&image, export_rva, export_size)?;
    validate_imports(&image, import_rva, import_size, thunk_size)?;
    Ok(())
}

fn validate_exports(image: &Image<'_>, rva: u32, size: u32) -> Result<()> {
    let directory = image.data(rva, 40)?;
    if u32_at(directory, 16) != Some(1)
        || u32_at(directory, 20) != Some(EXPORTS.len() as u32)
        || u32_at(directory, 24) != Some(EXPORTS.len() as u32)
    {
        return Err(invalid_image());
    }
    let name_rva = u32_at(directory, 12).ok_or_else(invalid_image)?;
    if image.string(name_rva)? != "initpki.dll" {
        return Err(invalid_image());
    }
    let funcs_rva = u32_at(directory, 28).ok_or_else(invalid_image)?;
    let names_rva = u32_at(directory, 32).ok_or_else(invalid_image)?;
    let ordinals_rva = u32_at(directory, 36).ok_or_else(invalid_image)?;
    let funcs = image.data(funcs_rva, EXPORTS.len() * 4)?;
    let names = image.data(names_rva, EXPORTS.len() * 4)?;
    let ordinals = image.data(ordinals_rva, EXPORTS.len() * 2)?;
    let mut found = BTreeSet::new();
    for index in 0..EXPORTS.len() {
        let name_rva = u32_at(names, index * 4).ok_or_else(invalid_image)?;
        let name = image.string(name_rva)?;
        let ordinal_index = u16_at(ordinals, index * 2).ok_or_else(invalid_image)? as usize;
        let function_rva = u32_at(funcs, ordinal_index * 4).ok_or_else(invalid_image)?;
        if ordinal_index >= EXPORTS.len()
            || !EXPORTS.contains(&name)
            || !found.insert(name)
            || (function_rva >= rva && function_rva < rva.saturating_add(size))
            || !image.executable(function_rva)
        {
            return Err(invalid_image());
        }
        if EXPORTS[ordinal_index] != name {
            return Err(invalid_image());
        }
    }
    if found.len() != EXPORTS.len() {
        return Err(invalid_image());
    }
    Ok(())
}

fn validate_imports(image: &Image<'_>, rva: u32, size: u32, thunk_size: usize) -> Result<()> {
    let mut offset = 0usize;
    let mut found = BTreeSet::new();
    let ordinal_mask = if thunk_size == 8 {
        0x8000_0000_0000_0000u64
    } else {
        0x8000_0000u64
    };
    let mut terminated = false;
    while offset
        .checked_add(20)
        .is_some_and(|end| end <= size as usize)
    {
        let descriptor = image.data(
            rva.checked_add(offset as u32).ok_or_else(invalid_image)?,
            20,
        )?;
        let lookup_rva = u32_at(descriptor, 0).ok_or_else(invalid_image)?;
        let name_rva = u32_at(descriptor, 12).ok_or_else(invalid_image)?;
        let address_rva = u32_at(descriptor, 16).ok_or_else(invalid_image)?;
        if lookup_rva == 0 && name_rva == 0 && address_rva == 0 {
            terminated = true;
            break;
        }
        if image.string(name_rva)?.to_ascii_lowercase() != "kernel32.dll" {
            return Err(invalid_image());
        }
        let mut index = 0usize;
        loop {
            let thunk_rva = lookup_rva
                .checked_add(
                    u32::try_from(index.checked_mul(thunk_size).ok_or_else(invalid_image)?)
                        .map_err(|_| invalid_image())?,
                )
                .ok_or_else(invalid_image)?;
            let value = if thunk_size == 8 {
                u64_at(image.data(thunk_rva, 8)?, 0).ok_or_else(invalid_image)?
            } else {
                u64::from(u32_at(image.data(thunk_rva, 4)?, 0).ok_or_else(invalid_image)?)
            };
            if value == 0 {
                break;
            }
            if value & ordinal_mask == 0 {
                let import_name = u32::try_from(value).map_err(|_| invalid_image())?;
                let name = image.string(import_name.checked_add(2).ok_or_else(invalid_image)?)?;
                if !IMPORTS.contains(&name) || !found.insert(name) {
                    return Err(invalid_image());
                }
            } else {
                return Err(invalid_image());
            }
            index += 1;
            if index > 128 {
                return Err(invalid_image());
            }
        }
        offset += 20;
    }
    if !terminated || found.len() != IMPORTS.len() {
        return Err(invalid_image());
    }
    Ok(())
}

fn invalid_image() -> String {
    "unexpected initpki PE contract".into()
}

struct Section {
    rva: usize,
    virtual_size: usize,
    raw: usize,
    raw_size: usize,
    flags: u32,
}

struct Image<'a> {
    bytes: &'a [u8],
    sections: Vec<Section>,
}

impl Image<'_> {
    fn data(&self, rva: u32, length: usize) -> Result<&[u8]> {
        for section in &self.sections {
            if let Some(delta) = (rva as usize).checked_sub(section.rva) {
                if delta
                    .checked_add(length)
                    .is_some_and(|end| end <= section.raw_size)
                {
                    let start = section.raw.checked_add(delta).ok_or_else(invalid_image)?;
                    return self
                        .bytes
                        .get(start..start + length)
                        .ok_or_else(invalid_image);
                }
            }
        }
        Err(invalid_image())
    }

    fn string(&self, rva: u32) -> Result<&str> {
        for length in 1..=256 {
            let bytes = self.data(rva, length)?;
            if bytes[length - 1] == 0 {
                return std::str::from_utf8(&bytes[..length - 1]).map_err(|_| invalid_image());
            }
        }
        Err(invalid_image())
    }

    fn executable(&self, rva: u32) -> bool {
        rva != 0
            && self.sections.iter().any(|section| {
                (rva as usize)
                    .checked_sub(section.rva)
                    .is_some_and(|delta| {
                        delta < section.raw_size
                            && delta < section.virtual_size
                            && section.flags & 0x2000_0000 != 0
                    })
            })
    }
}

fn u64_at(bytes: &[u8], offset: usize) -> Option<u64> {
    Some(u64::from_le_bytes(
        bytes.get(offset..offset.checked_add(8)?)?.try_into().ok()?,
    ))
}

fn put16(bytes: &mut [u8], offset: usize, value: u16) -> Result<()> {
    bytes
        .get_mut(offset..offset.checked_add(2).ok_or_else(invalid_image)?)
        .ok_or_else(invalid_image)?
        .copy_from_slice(&value.to_le_bytes());
    Ok(())
}

fn put32(bytes: &mut [u8], offset: usize, value: u32) -> Result<()> {
    bytes
        .get_mut(offset..offset.checked_add(4).ok_or_else(invalid_image)?)
        .ok_or_else(invalid_image)?
        .copy_from_slice(&value.to_le_bytes());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_accepts_both_architectures_and_opt_in_build_std() {
        assert_eq!(parse_options(&[]).unwrap(), BuildOptions::default());
        assert_eq!(
            parse_options(&["--target", "i686-pc-windows-gnu", "--build-std"]).unwrap(),
            BuildOptions {
                target: Target::I686,
                build_std: true,
            }
        );
        assert!(parse_options(&["--target", "x86_64-pc-windows-gnu", "--build-std"]).is_err());
        assert!(parse_options(&["--target", "bad"]).is_err());
        assert!(parse_options(&["--build-std", "--build-std"]).is_err());
    }

    #[test]
    fn pinned_source_snapshots_match_wine_11_22() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        check_sources(&root).unwrap();
        let makefile = SOURCE_FILES[0].1;
        let spec = SOURCE_FILES[1].1;
        assert!(makefile.contains("EXTRADLLFLAGS = -Wb,--prefer-native"));

        assert_eq!(
            EXPORTS,
            [
                "DllInstall",
                "DllRegisterServer",
                "DllUnregisterServer",
                "InitializePKI"
            ]
        );

        assert!(spec.contains("@ stdcall -private DllRegisterServer()"));
        assert!(spec.contains("@ stdcall -private DllUnregisterServer()"));
    }

    #[test]
    fn resource_free_registration_source_contract_is_pinned() {
        assert!(SOURCE_FILES[3]
            .1
            .contains("return __wine_register_resources();"));
        assert!(SOURCE_FILES[3]
            .1
            .contains("return __wine_unregister_resources();"));
        assert!(SOURCE_FILES[4]
            .1
            .contains("EnumResourceNamesW( image_base(), regtypeW"));
        assert!(SOURCE_FILES[4].1.contains("info.result = S_OK;"));
        assert!(SOURCE_FILES[2]
            .1
            .contains("DisableThreadLibraryCalls( inst )"));
        assert!(SOURCE_FILES[5].1.contains("for (;;) RaiseException"));
    }
}
