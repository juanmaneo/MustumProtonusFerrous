use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Read;
#[cfg(unix)]
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub use crate::version_dll::Target;
use crate::version_dll::{
    BuildOptions as SharedBuildOptions, Runtime, check_i686_toolchain, installed_sysroot, run_step,
};
use crate::vga_dll::{
    BuildDir, check_file, ensure_directory, prepare_stage, u16_at, u32_at, write_new,
};

type Result<T> = std::result::Result<T, String>;
const RUNTIME: Runtime = Runtime { name: "d3dim700" };
const SOURCES: [(&str, &str); 2] = [
    (
        "Makefile.in",
        include_str!("../../crates/mpf-d3dim700-runtime/tests/data/Makefile.in"),
    ),
    (
        "d3dim700.spec",
        include_str!("../../crates/mpf-d3dim700-runtime/tests/data/d3dim700.spec"),
    ),
];
const EXPORTS: [&str; 18] = [
    "D3DFree",
    "D3DMalloc",
    "D3DRealloc",
    "Direct3DCreateDevice",
    "CreateTexture",
    "D3DBreakVBLock",
    "D3DTextureUpdate",
    "DestroyTexture",
    "Direct3DCreate",
    "Direct3D_HALCleanUp",
    "FlushD3DDevices",
    "GetLOD",
    "GetPriority",
    "PaletteAssociateNotify",
    "PaletteUpdateNotify",
    "SetLOD",
    "SetPriority",
    "SurfaceFlipNotify",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuildOptions {
    pub target: Target,
    pub build_std: bool,
}

impl Default for BuildOptions {
    fn default() -> Self {
        Self {
            target: Target::I686,
            build_std: false,
        }
    }
}

impl BuildOptions {
    fn validate(self) -> Result<()> {
        if self.target != Target::I686 {
            return Err(
                "d3dim700-dll supports i686-pc-windows-gnu only; x64 is unsupported".into(),
            );
        }
        Ok(())
    }

    fn shared(self) -> SharedBuildOptions {
        SharedBuildOptions {
            target: self.target,
            build_std: self.build_std,
        }
    }
}

pub fn parse_options(args: &[&str]) -> Result<BuildOptions> {
    let mut options = BuildOptions::default();
    let mut target_seen = false;
    let mut args = args.iter().copied();
    while let Some(arg) = args.next() {
        match arg {
            "--target" if !target_seen => {
                let target = args.next().ok_or("--target requires a target triple")?;
                if target != "i686-pc-windows-gnu" {
                    return Err(format!("unsupported d3dim700-dll target: {target}"));
                }
                target_seen = true;
            }
            "--build-std" if !options.build_std => options.build_std = true,
            _ => return Err(format!("unknown or repeated d3dim700-dll option: {arg}")),
        }
    }
    options.validate()?;
    Ok(options)
}

pub fn build_with_options(root: &Path, cargo: &str, options: BuildOptions) -> Result<PathBuf> {
    options.validate()?;
    let root = root
        .canonicalize()
        .map_err(|error| format!("cannot resolve {}: {error}", root.display()))?;
    let source_dir = root.join("target/wine/dlls/d3dim700");
    for (name, expected) in SOURCES {
        let path = source_dir.join(name);
        check_file(&path, false)?;
        let actual = fs::read_to_string(&path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        if actual.replace("\r\n", "\n") != expected {
            return Err(format!(
                "{} differs from Wine 11.22 source pin",
                path.display()
            ));
        }
    }
    for input in [
        "Cargo.toml",
        "src/lib.rs",
        "d3dim700-i686.def",
        "d3dim700.rc",
    ] {
        check_file(&root.join("crates/mpf-d3dim700-runtime").join(input), false)?;
    }

    let artifacts = RUNTIME.artifacts(&root, Target::I686);
    for directory in [
        root.join("target"),
        root.join("target/d3dim700-runtime"),
        artifacts.clone(),
    ] {
        ensure_directory(&directory)?;
    }
    for directory in ["tmp", "cargo-home", "package", "build", "home", "xdg"] {
        ensure_directory(&artifacts.join(directory))?;
    }
    let destination = artifacts.join("d3dim700.dll");
    check_file(&destination, true)?;
    let stage = BuildDir::new_named(&artifacts, "d3dim700")?;
    prepare_stage(&stage.path)?;

    let mut query = RUNTIME.bounded(&root, Target::I686, Path::new("rustc"), "10s");
    query
        .env("CARGO_HOME", artifacts.join("cargo-home"))
        .stdin(Stdio::null())
        .args(["--print", "sysroot"]);
    let sysroot = installed_sysroot(query)?;
    check_i686_toolchain(&sysroot, options.build_std)?;

    let manifest = artifacts.join("package/Cargo.toml");
    check_file(&manifest, true)?;
    let manifest_text = RUNTIME.manifest(Target::I686);
    if fs::read_to_string(&manifest).ok().as_deref() != Some(manifest_text.as_str()) {
        fs::write(&manifest, manifest_text)
            .map_err(|error| format!("cannot write {}: {error}", manifest.display()))?;
    }
    let steps = build_steps(&root, cargo, &sysroot, options, &stage.path)?;
    for (label, mut command) in steps {
        println!("== {label}");
        run_step(label, &mut command)?;
    }

    let archive = artifacts.join("build/i686-pc-windows-gnu/release/libmpf_d3dim700_runtime.a");
    let archive_contents = read_cargo_output(&archive)?;
    write_new(
        &stage.path.join("libmpf_d3dim700_runtime.a"),
        &archive_contents,
    )?;
    let resource_object = stage.path.join("d3dim700-resource.o");
    let mut resource = read_output(&resource_object)?;
    normalize_resource_object(&mut resource)?;
    let normalized_resource = stage.path.join("normalized-resource.o");
    write_new(&normalized_resource, &resource)?;

    let (label, mut link) = link_step(&root, &stage.path)?;
    println!("== {label}");
    run_step(label, &mut link)?;
    let linked = stage.path.join("linked.dll");
    let image = read_output(&linked)?;
    validate_image(&image)?;
    let pending = stage.path.join("validated.dll");
    write_new(&pending, &image)?;
    check_file(&destination, true)?;
    fs::rename(&pending, &destination)
        .map_err(|error| format!("cannot install {}: {error}", destination.display()))?;
    Ok(destination)
}

fn build_steps(
    root: &Path,
    cargo: &str,
    sysroot: &Path,
    options: BuildOptions,
    stage: &Path,
) -> Result<[(&'static str, Command); 2]> {
    let artifacts = RUNTIME.artifacts(root, Target::I686);
    let rust = RUNTIME.rust_command(root, cargo, sysroot, options.shared())?;
    let mut resource = RUNTIME.bounded(
        root,
        Target::I686,
        Path::new("i686-w64-mingw32-windres"),
        "60s",
    );
    resource
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("TMPDIR", artifacts.join("tmp"))
        .env("TMP", artifacts.join("tmp"))
        .env("TEMP", artifacts.join("tmp"))
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .args(["--input-format=rc", "--output-format=coff", "-i"])
        .arg(root.join("crates/mpf-d3dim700-runtime/d3dim700.rc"))
        .arg("-o")
        .arg(stage.join("d3dim700-resource.o"));

    resource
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
        resource.env(name, artifacts.join("xdg"));
    }

    Ok([
        ("build Rust d3dim700 runtime", rust),
        ("compile d3dim700 version resource", resource),
    ])
}

fn link_step(root: &Path, stage: &Path) -> Result<(&'static str, Command)> {
    let artifacts = RUNTIME.artifacts(root, Target::I686);
    let flags = "-Wl,--entry,_mpf_d3dim700_entry@12,--exclude-all-symbols,--no-insert-timestamp,\
         --section-alignment,4096,--file-alignment,512,--subsystem,console:6.0,\
         --major-os-version,4,--minor-os-version,0,--disable-stdcall-fixup";
    let mut link = RUNTIME.bounded(root, Target::I686, Path::new("i686-w64-mingw32-gcc"), "60s");
    link.args(["-shared", "-nostdlib", flags, "-o"])
        .arg(stage.join("linked.dll"))
        .arg(root.join("crates/mpf-d3dim700-runtime/d3dim700-i686.def"))
        .arg(stage.join("normalized-resource.o"))
        .arg(stage.join("libmpf_d3dim700_runtime.a"))
        .arg("-lkernel32")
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
        link.env(name, artifacts.join("xdg"));
    }
    Ok(("link d3dim700.dll", link))
}

fn read_output(path: &Path) -> Result<Vec<u8>> {
    check_file(path, false)?;
    read_bytes(path)
}

fn read_cargo_output(path: &Path) -> Result<Vec<u8>> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("cannot inspect {}: {error}", path.display()))?;
    if !metadata.file_type().is_file() || path.canonicalize().ok().as_deref() != Some(path) {
        return Err(format!("unsafe Cargo output: {}", path.display()));
    }
    read_bytes(path)
}

fn read_bytes(path: &Path) -> Result<Vec<u8>> {
    let file =
        File::open(path).map_err(|error| format!("cannot open {}: {error}", path.display()))?;
    let metadata = file
        .metadata()
        .map_err(|error| format!("cannot inspect opened {}: {error}", path.display()))?;
    #[cfg(unix)]
    {
        let path_metadata = fs::symlink_metadata(path)
            .map_err(|error| format!("cannot inspect {}: {error}", path.display()))?;
        if metadata.dev() != path_metadata.dev() || metadata.ino() != path_metadata.ino() {
            return Err(format!(
                "build output changed while opening: {}",
                path.display()
            ));
        }
    }
    if metadata.len() > 16 * 1024 * 1024 {
        return Err(format!(
            "unexpectedly large build output: {}",
            path.display()
        ));
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take(16 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    if bytes.len() > 16 * 1024 * 1024 {
        return Err(format!(
            "unexpectedly large build output: {}",
            path.display()
        ));
    }
    Ok(bytes)
}

fn wide(value: &str) -> Vec<u8> {
    value
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

fn version_block(key: &str, kind: u16, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
    let mut bytes = vec![0; 6];
    let count = value.len() / if kind == 1 { 2 } else { 1 };
    bytes[2..4].copy_from_slice(&(count as u16).to_le_bytes());
    bytes[4..6].copy_from_slice(&kind.to_le_bytes());
    bytes.extend(wide(key));
    bytes.resize((bytes.len() + 3) & !3, 0);
    bytes.extend(value);
    for child in children {
        bytes.resize((bytes.len() + 3) & !3, 0);
        bytes.extend(child);
    }
    if !children.is_empty() {
        bytes.resize((bytes.len() + 3) & !3, 0);
    }
    let length = bytes.len() as u16;
    bytes[..2].copy_from_slice(&length.to_le_bytes());
    bytes
}

fn version_payload(windres: bool) -> Vec<u8> {
    let strings = [
        ("CompanyName", "Microsoft Corporation"),
        ("FileDescription", "Wine d3dim700"),
        ("FileVersion", "5.3.2600.5512"),
        ("InternalName", "d3dim700.dll"),
        (
            "LegalCopyright",
            "Copyright (c) 1993-2026 the Wine project authors (see the file AUTHORS for a complete list)",
        ),
        ("OriginalFilename", "d3dim700.dll"),
        ("ProductName", "Wine 11.22"),
        ("ProductVersion", "5.3.2600.5512"),
    ]
    .map(|(key, value)| version_block(key, 1, &wide(value), &[]));
    let container = u16::from(windres);
    let table = version_block("040904B0", container, &[], &strings);
    let info = version_block("StringFileInfo", container, &[], &[table]);
    let translation = version_block("Translation", 0, &[0x09, 0x04, 0xb0, 0x04], &[]);
    let vars = version_block("VarFileInfo", container, &[], &[translation]);
    let fixed: Vec<_> = [
        0xfeef04bdu32,
        0x0001_0000,
        0x0005_0003,
        0x0a28_1588,
        0x0005_0003,
        0x0a28_1588,
        0x3f,
        0,
        0x0004_0004,
        2,
        0,
        0,
        0,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect();
    version_block("VS_VERSION_INFO", 0, &fixed, &[info, vars])
}

fn resource_tree(base: u32, version: &[u8]) -> Result<Vec<u8>> {
    let mut bytes = vec![0; 88];
    for offset in [0, 24, 48] {
        put16(&mut bytes, offset + 14, 1);
    }
    for (offset, value) in [
        (16, 16),
        (20, 0x8000_0018),
        (40, 1),
        (44, 0x8000_0030),
        (64, 0),
        (68, 72),
        (72, base.checked_add(88).ok_or("resource RVA overflow")?),
        (
            76,
            u32::try_from(version.len()).map_err(|_| "version resource too large")?,
        ),
    ] {
        put32(&mut bytes, offset, value);
    }
    bytes.extend_from_slice(version);
    Ok(bytes)
}

fn put16(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn put32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn normalize_resource_object(bytes: &mut Vec<u8>) -> Result<()> {
    let expected_size = resource_tree(0, &version_payload(true))?.len();
    let padded_size = expected_size
        .checked_add(7)
        .ok_or("resource size overflow")?
        & !7;
    if u16_at(bytes, 0) != Some(0x14c)
        || u16_at(bytes, 2) != Some(1)
        || u32_at(bytes, 4) != Some(0)
        || u16_at(bytes, 16) != Some(0)
        || bytes.get(20..28) != Some(b".rsrc\0\0\0")
        || bytes.get(28..36) != Some(&[0; 8])
        || u32_at(bytes, 36) != Some(padded_size as u32)
        || u32_at(bytes, 48) != Some(0)
        || u16_at(bytes, 52) != Some(1)
        || u16_at(bytes, 54) != Some(0)
        || u32_at(bytes, 56) != Some(0x4030_0040)
        || u32_at(bytes, 12) != Some(1)
    {
        return Err("unexpected d3dim700 resource COFF object".into());
    }
    let raw = u32_at(bytes, 40).ok_or("short resource section header")? as usize;
    let reloc = u32_at(bytes, 44).ok_or("short resource section header")? as usize;
    let end = raw
        .checked_add(padded_size)
        .ok_or("resource object overflow")?;
    if raw < 60
        || reloc != end
        || u32_at(bytes, reloc) != Some(72)
        || u32_at(bytes, reloc + 4) != Some(0)
        || u16_at(bytes, reloc + 8) != Some(7)
    {
        return Err("unexpected d3dim700 resource COFF relocation".into());
    }
    let symbol_table = u32_at(bytes, 8).ok_or("short COFF symbol table pointer")? as usize;
    if symbol_table != reloc + 10
        || u32_at(bytes, symbol_table + 18).is_none_or(|length| {
            usize::try_from(length)
                .ok()
                .and_then(|length| symbol_table.checked_add(18 + length))
                != Some(bytes.len())
        })
    {
        return Err("unexpected d3dim700 resource COFF symbol table".into());
    }
    {
        let section = bytes
            .get_mut(raw..end)
            .ok_or("short resource object section")?;
        let expected_windres = resource_tree(0, &version_payload(true))?;
        if let Some(index) = section[..expected_size]
            .iter()
            .zip(&expected_windres)
            .position(|(actual, expected)| actual != expected)
        {
            return Err(format!(
                "unexpected d3dim700 windres resource tree at {index:#x}: got {:#04x}, expected {:#04x}",
                section[index], expected_windres[index]
            ));
        }
        if section[expected_size..].iter().any(|byte| *byte != 0) {
            return Err("nonzero d3dim700 windres resource padding".into());
        }
        let payload = &mut section[88..expected_size];
        for key in ["StringFileInfo", "040904B0", "VarFileInfo"] {
            let needle = wide(key);
            let matches: Vec<_> = payload
                .windows(needle.len())
                .enumerate()
                .filter_map(|(index, window)| (window == needle).then_some(index))
                .collect();
            let [index] = matches.as_slice() else {
                return Err(format!("missing unique version container {key}"));
            };
            let start = index.checked_sub(6).ok_or("invalid version block header")?;
            let type_at = start.checked_add(4).ok_or("version offset overflow")?;
            if u16_at(payload, type_at) != Some(1) {
                return Err(format!("unexpected windres type for {key}"));
            }
            put16(payload, type_at, 0);
        }
        let expected_wrc = resource_tree(0, &version_payload(false))?;
        if section[..expected_size] != expected_wrc {
            return Err("normalized d3dim700 resource differs from Wine wrc bytes".into());
        }
    }
    let padding = padded_size - expected_size;
    if padding != 0 {
        bytes.copy_within(reloc.., raw + expected_size);
        bytes.truncate(bytes.len() - padding);
        put32(bytes, 8, (symbol_table - padding) as u32);
        put32(bytes, 36, expected_size as u32);
        put32(bytes, 44, (raw + expected_size) as u32);
    }
    Ok(())
}

fn invalid_image() -> String {
    "unexpected d3dim700 PE contract".into()
}

struct Section {
    rva: u32,
    virtual_size: u32,
    raw: u32,
    raw_size: u32,
    flags: u32,
}

struct Image<'a> {
    bytes: &'a [u8],
    image_base: u32,
    size_of_headers: u32,
    sections: Vec<Section>,
}

impl Image<'_> {
    fn data(&self, rva: u32, size: usize) -> Result<&[u8]> {
        if rva < self.size_of_headers {
            let start = rva as usize;
            return self
                .bytes
                .get(start..start.checked_add(size).ok_or_else(invalid_image)?)
                .ok_or_else(invalid_image);
        }
        for section in &self.sections {
            if let Some(delta) = rva.checked_sub(section.rva) {
                if u64::from(delta) + size as u64 <= u64::from(section.raw_size) {
                    let start = (section.raw as usize)
                        .checked_add(delta as usize)
                        .ok_or_else(invalid_image)?;
                    return self
                        .bytes
                        .get(start..start.checked_add(size).ok_or_else(invalid_image)?)
                        .ok_or_else(invalid_image);
                }
            }
        }
        Err(invalid_image())
    }

    fn string(&self, rva: u32) -> Result<&str> {
        for size in 1..=1024 {
            let value = self.data(rva, size)?;
            if value[size - 1] == 0 {
                return std::str::from_utf8(&value[..size - 1]).map_err(|_| invalid_image());
            }
        }
        Err(invalid_image())
    }

    fn executable(&self, rva: u32) -> bool {
        self.sections.iter().any(|section| {
            rva.checked_sub(section.rva).is_some_and(|delta| {
                delta < section.raw_size
                    && delta < section.virtual_size
                    && section.flags & 0x2000_0020 == 0x2000_0020
            })
        })
    }
}

fn validate_image(bytes: &[u8]) -> Result<()> {
    let pe = u32_at(bytes, 0x3c).ok_or_else(invalid_image)? as usize;
    if bytes.get(..2) != Some(b"MZ")
        || bytes.get(pe..pe.checked_add(4).ok_or_else(invalid_image)?) != Some(b"PE\0\0")
        || u16_at(bytes, pe + 4) != Some(0x14c)
        || u16_at(bytes, pe + 20) != Some(224)
        || u16_at(bytes, pe + 22).is_none_or(|flags| flags & 0x2003 != 0x2002)
    {
        return Err(invalid_image());
    }
    let opt = pe + 24;
    let count = u16_at(bytes, pe + 6).ok_or_else(invalid_image)? as usize;
    let table = opt + 224;
    let size_of_headers = u32_at(bytes, opt + 60).ok_or_else(invalid_image)?;
    let image_base = u32_at(bytes, opt + 28).ok_or_else(invalid_image)?;
    if u16_at(bytes, opt) != Some(0x10b)
        || u32_at(bytes, opt + 16).is_none_or(|entry| entry == 0)
        || u32_at(bytes, opt + 32) != Some(4096)
        || u32_at(bytes, opt + 36) != Some(512)
        || u16_at(bytes, opt + 40) != Some(4)
        || u16_at(bytes, opt + 42) != Some(0)
        || u16_at(bytes, opt + 48) != Some(6)
        || u16_at(bytes, opt + 50) != Some(0)
        || u16_at(bytes, opt + 68) != Some(3)
        || u16_at(bytes, opt + 70) != Some(0x140)
        || u32_at(bytes, opt + 92) != Some(16)
        || !(3..=32).contains(&count)
        || size_of_headers as usize > bytes.len()
    {
        return Err(invalid_image());
    }
    let mut sections = Vec::with_capacity(count);
    for index in 0..count {
        let offset = table + index * 40;
        let read = |field| u32_at(bytes, offset + field).ok_or_else(invalid_image);
        let section = Section {
            virtual_size: read(8)?,
            rva: read(12)?,
            raw_size: read(16)?,
            raw: read(20)?,
            flags: read(36)?,
        };
        let end = (section.raw as usize)
            .checked_add(section.raw_size as usize)
            .ok_or_else(invalid_image)?;
        if end > bytes.len() {
            return Err(invalid_image());
        }
        sections.push(section);
    }
    let image = Image {
        bytes,
        image_base,
        size_of_headers,
        sections,
    };
    let directory = |index: usize| -> Result<(u32, u32)> {
        Ok((
            u32_at(bytes, opt + 96 + index * 8).ok_or_else(invalid_image)?,
            u32_at(bytes, opt + 100 + index * 8).ok_or_else(invalid_image)?,
        ))
    };
    for index in 0..16 {
        if !matches!(index, 0 | 1 | 2 | 5 | 12) && directory(index)? != (0, 0) {
            return Err(invalid_image());
        }
    }
    let entry = u32_at(bytes, opt + 16).ok_or_else(invalid_image)?;
    if !image.executable(entry) {
        return Err(invalid_image());
    }

    let (export_rva, export_size) = directory(0)?;
    if export_size < 40 {
        return Err(invalid_image());
    }
    let exports = image.data(export_rva, 40)?;
    if image.string(u32_at(exports, 12).ok_or_else(invalid_image)?)? != "d3dim700.dll"
        || u32_at(exports, 16) != Some(1)
        || u32_at(exports, 20) != Some(EXPORTS.len() as u32)
        || u32_at(exports, 24) != Some(EXPORTS.len() as u32)
    {
        return Err(invalid_image());
    }
    let functions_rva = u32_at(exports, 28).ok_or_else(invalid_image)?;
    let names_rva = u32_at(exports, 32).ok_or_else(invalid_image)?;
    let ordinals_rva = u32_at(exports, 36).ok_or_else(invalid_image)?;
    let functions = image.data(functions_rva, EXPORTS.len() * 4)?;
    let names = image.data(names_rva, EXPORTS.len() * 4)?;
    let ordinals = image.data(ordinals_rva, EXPORTS.len() * 2)?;
    let mut sorted: Vec<_> = (0..EXPORTS.len()).collect();
    sorted.sort_unstable_by_key(|index| EXPORTS[*index]);
    let mut function_rvas = vec![0; EXPORTS.len()];
    for (name_index, ordinal) in sorted.into_iter().enumerate() {
        let name_rva = u32_at(names, name_index * 4).ok_or_else(invalid_image)?;
        let function_rva = u32_at(functions, ordinal * 4).ok_or_else(invalid_image)?;
        if image.string(name_rva)? != EXPORTS[ordinal]
            || u16_at(ordinals, name_index * 2) != Some(ordinal as u16)
            || !image.executable(function_rva)
            || (function_rva >= export_rva
                && u64::from(function_rva) < u64::from(export_rva) + u64::from(export_size))
        {
            return Err(invalid_image());
        }
        function_rvas[ordinal] = function_rva;
    }

    let (import_rva, import_size) = directory(1)?;
    if import_size < 40 {
        return Err(invalid_image());
    }
    let import = image.data(import_rva, 40)?;
    if import[20..].iter().any(|byte| *byte != 0)
        || import[4..12].iter().any(|byte| *byte != 0)
        || !image
            .string(u32_at(import, 12).ok_or_else(invalid_image)?)?
            .eq_ignore_ascii_case("kernel32.dll")
    {
        return Err(invalid_image());
    }
    let lookup_rva = u32_at(import, 0).ok_or_else(invalid_image)?;
    let iat_rva = u32_at(import, 16).ok_or_else(invalid_image)?;
    let lookup = image.data(if lookup_rva == 0 { iat_rva } else { lookup_rva }, 12)?;
    let iat = image.data(iat_rva, 12)?;
    if lookup[8..].iter().any(|byte| *byte != 0) || iat[8..].iter().any(|byte| *byte != 0) {
        return Err(invalid_image());
    }
    let mut raise_iat = None;
    let mut disable_iat = None;
    for (index, thunk) in lookup[..8].chunks_exact(4).enumerate() {
        let name_rva = u32_at(thunk, 0).ok_or_else(invalid_image)?;
        let name = image.string(name_rva.checked_add(2).ok_or_else(invalid_image)?)?;
        match name {
            "RaiseException" if raise_iat.is_none() => {
                raise_iat = Some(iat_rva + (index * 4) as u32)
            }
            "DisableThreadLibraryCalls" if disable_iat.is_none() => {
                disable_iat = Some(iat_rva + (index * 4) as u32)
            }
            _ => return Err(invalid_image()),
        }
    }
    let raise_iat = raise_iat.ok_or_else(invalid_image)?;
    let disable_iat = disable_iat.ok_or_else(invalid_image)?;

    let stub_prefix = [0x83, 0xe4, 0xf0, 0x83, 0xec, 16, 0xe8, 12, 0, 0, 0];
    let stub_tail = [
        0x59, 0x8b, 0x01, 0x01, 0xc8, 0x89, 0x04, 0x24, 0x8b, 0x41, 4, 0x01, 0xc8, 0x89, 0x44,
        0x24, 4, 0x8b, 0x41, 8, 0x01, 0xc8, 0x89, 0x44, 0x24, 8, 0x8b, 0x54, 0x24, 8, 0x89, 0xe0,
        0x50, 0x6a, 2, 0x6a, 1, 0x68, 0, 1, 0, 0x80, 0xff, 0x12, 0xeb, 0xec,
    ];
    let mut module_rva = None;
    for (begin, expected) in function_rvas.into_iter().zip(EXPORTS) {
        let code = image.data(begin, 69)?;
        if code[..11] != stub_prefix || code[23..] != stub_tail {
            return Err(invalid_image());
        }
        let anchor = begin.checked_add(11).ok_or_else(invalid_image)?;
        let module = anchor.wrapping_add(u32_at(code, 11).ok_or_else(invalid_image)?);
        let function = anchor.wrapping_add(u32_at(code, 15).ok_or_else(invalid_image)?);
        let iat = anchor.wrapping_add(u32_at(code, 19).ok_or_else(invalid_image)?);
        if image.string(module)? != "d3dim700.dll"
            || module_rva.is_some_and(|previous| previous != module)
            || image.string(function)? != expected
            || iat != raise_iat
        {
            return Err(invalid_image());
        }
        module_rva = Some(module);
    }

    let entry_code = image.data(entry, 28)?;
    if entry_code[..9] != [0x55, 0x89, 0xe5, 0x83, 0x7d, 0x0c, 1, 0x75, 0x0a]
        || entry_code[9] != 0xa1
        || entry_code[14..19] != [0xff, 0x75, 0x08, 0xff, 0x10]
        || entry_code[19..] != [0xb8, 1, 0, 0, 0, 0x5d, 0xc2, 0x0c, 0]
    {
        return Err(invalid_image());
    }
    let reference = u32_at(entry_code, 10)
        .ok_or_else(invalid_image)?
        .checked_sub(image.image_base)
        .ok_or_else(invalid_image)?;
    let disable_va = image
        .image_base
        .checked_add(disable_iat)
        .ok_or_else(invalid_image)?;
    if u32_at(image.data(reference, 4)?, 0) != Some(disable_va) {
        return Err(invalid_image());
    }
    validate_relocations(&image, directory(5)?, &[entry + 10, reference])?;

    let (resource_rva, resource_size) = directory(2)?;
    let expected_resource = resource_tree(resource_rva, &version_payload(false))?;
    if resource_size as usize != expected_resource.len()
        || image.data(resource_rva, resource_size as usize)? != expected_resource
    {
        return Err("unexpected d3dim700 RT_VERSION/1/0 resource".into());
    }
    Ok(())
}

fn validate_relocations(image: &Image<'_>, directory: (u32, u32), required: &[u32]) -> Result<()> {
    let (rva, size) = directory;
    if rva == 0 || size < 8 {
        return Err(invalid_image());
    }
    let mut remaining = image.data(rva, size as usize)?;
    let mut highlow = BTreeSet::new();
    while !remaining.is_empty() {
        if remaining.len() < 8 {
            return Err(invalid_image());
        }
        let page = u32_at(remaining, 0).ok_or_else(invalid_image)?;
        let block_size = u32_at(remaining, 4).ok_or_else(invalid_image)? as usize;
        if page & 0xfff != 0
            || block_size < 8
            || !block_size.is_multiple_of(4)
            || block_size > remaining.len()
        {
            return Err(invalid_image());
        }
        for entry in remaining[8..block_size].chunks_exact(2) {
            let value = u16_at(entry, 0).ok_or_else(invalid_image)?;
            match value >> 12 {
                0 => {}
                3 => {
                    let target = page
                        .checked_add(u32::from(value & 0x0fff))
                        .ok_or_else(invalid_image)?;
                    image.data(target, 4)?;
                    if !highlow.insert(target) {
                        return Err(invalid_image());
                    }
                }
                _ => return Err(invalid_image()),
            }
        }
        remaining = &remaining[block_size..];
    }
    if required.iter().any(|target| !highlow.contains(target)) {
        return Err(invalid_image());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_are_i686_only_and_build_std_is_explicit() {
        assert_eq!(parse_options(&[]).unwrap(), BuildOptions::default());
        assert_eq!(parse_options(&["--build-std"]).unwrap().build_std, true);
        assert_eq!(
            parse_options(&["--target", "i686-pc-windows-gnu"])
                .unwrap()
                .target,
            Target::I686
        );
        for args in [
            vec!["--target", "x86_64-pc-windows-gnu"],
            vec!["--target", "bad"],
            vec!["--target"],
            vec![
                "--target",
                "i686-pc-windows-gnu",
                "--target",
                "i686-pc-windows-gnu",
            ],
            vec!["--build-std", "--build-std"],
            vec!["--unknown"],
        ] {
            assert!(parse_options(&args).is_err(), "{args:?}");
        }
    }

    #[test]
    fn pinned_inputs_match_the_wine_11_22_files() {
        assert_eq!(SOURCES.len(), 2);
        assert_eq!(SOURCES[0].0, "Makefile.in");
        assert_eq!(SOURCES[1].0, "d3dim700.spec");
        assert!(SOURCES[0].1.contains("VER_PRODUCTVERSION = 5,3,2600,5512"));
        assert_eq!(SOURCES[1].1.lines().count(), EXPORTS.len());
        for (line, name) in SOURCES[1].1.lines().zip(EXPORTS) {
            assert_eq!(line, format!("@ stub {name}"));
        }
    }

    #[test]
    fn version_resource_matches_source_defaults_and_exact_neutral_tree() {
        let payload = version_payload(false);
        assert_eq!(payload.len(), 892);
        let description = wide("Wine d3dim700");
        assert!(
            payload
                .windows(description.len())
                .any(|part| part == description.as_slice())
        );
        let tree = resource_tree(0x8000, &payload).unwrap();
        assert_eq!(tree.len(), 980);
        assert_eq!(u32_at(&tree, 72), Some(0x8058));
        assert_eq!(u32_at(&tree, 76), Some(892));
        let windres = version_payload(true);
        assert_eq!(windres.len(), payload.len());
        assert_ne!(windres, payload);
    }
}
