use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(unix)]
use std::os::unix::fs::MetadataExt;

use crate::version_dll::{
    check_i686_toolchain, installed_sysroot, parse_runtime_options, run_step, Runtime,
};
pub use crate::version_dll::{BuildOptions, Target};
use crate::vga_dll::{
    check_file, ensure_directory, pe_checksum, u16_at, u32_at, write_new, BuildDir,
};

type Result<T> = std::result::Result<T, String>;
const RUNTIME: Runtime = Runtime { name: "xpsprint" };
// EAT order is ordinal 3..7, not declaration or alphabetical order. NONAME
// entries pass their literal ordinal to winecrt0's exception helper.
const EXPORT_BASE: u32 = 3;
const EXPORTS: [Option<&str>; 5] = [
    None,
    Some("DllMain"),
    None,
    Some("StartXpsPrintJob1"),
    Some("StartXpsPrintJob"),
];
// Sorted PE name table and EAT indices (not absolute ordinals).
const NAMED_EXPORTS: [(&str, usize); 3] = [
    ("DllMain", 1),
    ("StartXpsPrintJob", 4),
    ("StartXpsPrintJob1", 3),
];

fn stub_length(target: Target, index: usize) -> u32 {
    match (target, EXPORTS[index].is_some()) {
        (Target::X86_64, true) => 57,
        (Target::X86_64, false) => 55,
        (Target::I686, true) => 69,
        (Target::I686, false) => 67,
    }
}
// Wine tools/winebuild/{build.h,main.c,spec32.c} at the runtime's pinned revision.
const PREFER_NATIVE: u16 = 0x0010;
const IMPORTS: [&str; 2] = ["DisableThreadLibraryCalls", "RaiseException"];

pub fn parse_options(args: &[&str]) -> Result<BuildOptions> {
    parse_runtime_options(args, "xpsprint-dll")
}

fn definition(target: Target) -> &'static str {
    match target {
        Target::X86_64 => "xpsprint.def",
        Target::I686 => "xpsprint-i686.def",
    }
}

/// Builds an ordinary, page-aligned native DLL, not a native-subsystem driver.
/// A fresh linked image is validated before prefer-native normalization and
/// installation. Path checks reject pre-existing aliases, not hostile concurrent
/// path changes.
pub fn build_with_options(root: &Path, cargo: &str, options: BuildOptions) -> Result<PathBuf> {
    options.validate()?;
    let root = if root.is_absolute() {
        root.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|error| format!("cannot get working directory: {error}"))?
            .join(root)
    };
    check_directories(&root)?;
    let root = root
        .canonicalize()
        .map_err(|error| format!("cannot resolve {}: {error}", root.display()))?;
    let runtime = root.join("crates/mpf-xpsprint-runtime");
    for name in [
        "Cargo.toml",
        "src/lib.rs",
        "xpsprint.def",
        "xpsprint-i686.def",
        "xpsprint.rc",
    ] {
        check_input(&runtime.join(name))?;
    }
    let artifacts = prepare_lane(&root, options.target)?;
    let destination = artifacts.join("xpsprint.dll");
    check_file(&destination, true)?;
    let stage = BuildDir::new_named(&artifacts, "xpsprint")?;
    ensure_directory(&stage.path)?;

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
    let contents = RUNTIME.manifest(options.target);
    if fs::read_to_string(&manifest).ok().as_deref() != Some(contents.as_str()) {
        fs::write(&manifest, contents)
            .map_err(|error| format!("cannot write {}: {error}", manifest.display()))?;
    }
    let [(rust_name, mut rust), (resource_name, mut resource), (link_name, mut link)] =
        build_steps(&root, cargo, &sysroot, options, &stage.path)?;
    println!("== {rust_name}");
    run_step(rust_name, &mut rust)?;
    let triple = match options.target {
        Target::X86_64 => "x86_64-pc-windows-gnu",
        Target::I686 => "i686-pc-windows-gnu",
    };
    // Cargo's public staticlib is normally hard-linked to its deps archive.
    // Only read it; link from a new, private inode in the staging directory.
    copy_regular_output(
        &artifacts.join(format!("build/{triple}/release/libmpf_xpsprint_runtime.a")),
        &stage.path.join("libmpf_xpsprint_runtime.a"),
    )?;
    let object = stage.path.join("xpsprint-resource.o");
    check_file(&object, true)?;
    println!("== {resource_name}");
    run_step(resource_name, &mut resource)?;
    check_input(&object)?;
    let mut bytes =
        fs::read(&object).map_err(|error| format!("cannot read {}: {error}", object.display()))?;
    normalize_resource(&mut bytes, options.target)?;
    write_new(&stage.path.join("normalized-resource.o"), &bytes)?;
    check_file(&stage.path.join("linked.dll"), true)?;
    println!("== {link_name}");
    run_step(link_name, &mut link)?;
    install_image(&stage.path.join("linked.dll"), &destination, options.target)?;
    Ok(destination)
}

fn check_directories(path: &Path) -> Result<()> {
    for directory in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
        if directory.as_os_str().is_empty() {
            continue;
        }
        let metadata = fs::symlink_metadata(directory)
            .map_err(|error| format!("cannot inspect {}: {error}", directory.display()))?;
        if !metadata.file_type().is_dir() {
            return Err(format!(
                "not a real directory (symlinks are forbidden): {}",
                directory.display()
            ));
        }
    }
    Ok(())
}

fn check_input(path: &Path) -> Result<()> {
    check_directories(path.parent().ok_or("input has no parent")?)?;
    check_file(path, false)
}

fn ensure_output_directory(path: &Path) -> Result<()> {
    for directory in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
        if !directory.as_os_str().is_empty() {
            ensure_directory(directory)?;
        }
    }
    Ok(())
}

// Cargo-owned outputs may be hard-linked; source inputs and final destinations
// may not. Create copies exclusively, without modifying the source inode.
fn copy_regular_output(source: &Path, destination: &Path) -> Result<()> {
    check_directories(source.parent().ok_or("output has no parent")?)?;
    let metadata = fs::symlink_metadata(source)
        .map_err(|error| format!("cannot inspect {}: {error}", source.display()))?;
    if !metadata.file_type().is_file() {
        return Err(format!(
            "not a regular file (symlinks are forbidden): {}",
            source.display()
        ));
    }
    let mut input = fs::File::open(source)
        .map_err(|error| format!("cannot read {}: {error}", source.display()))?;
    let opened = input
        .metadata()
        .map_err(|error| format!("cannot inspect {}: {error}", source.display()))?;
    #[cfg(unix)]
    if opened.dev() != metadata.dev() || opened.ino() != metadata.ino() {
        return Err(format!(
            "output changed while opening: {}",
            source.display()
        ));
    }
    ensure_output_directory(destination.parent().ok_or("copy has no parent")?)?;
    let mut output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)
        .map_err(|error| format!("cannot create {}: {error}", destination.display()))?;
    io::copy(&mut input, &mut output)
        .map_err(|error| format!("cannot copy {}: {error}", source.display()))?;
    output
        .set_permissions(opened.permissions())
        .map_err(|error| {
            format!(
                "cannot set permissions on {}: {error}",
                destination.display()
            )
        })?;
    let modified = opened
        .modified()
        .map_err(|error| format!("cannot read timestamp of {}: {error}", source.display()))?;
    // Preserve Cargo freshness, but only on the newly created inode.
    output
        .set_times(fs::FileTimes::new().set_modified(modified))
        .map_err(|error| format!("cannot set timestamp on {}: {error}", destination.display()))?;
    check_file(destination, false)
}

fn prepare_output_file(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        let metadata = fs::symlink_metadata(path)
            .map_err(|error| format!("cannot inspect {}: {error}", path.display()))?;
        if metadata.file_type().is_file() && metadata.nlink() > 1 {
            let parent = path.parent().ok_or("output has no parent")?;
            ensure_output_directory(parent)?;
            let replacement = BuildDir::new_named(parent, "xpsprint-detach")?;
            ensure_directory(&replacement.path)?;
            let copy = replacement.path.join("detached");
            copy_regular_output(path, &copy)?;
            // Rename only the directory entry. Even an external hardlink's
            // contents, permissions and modification time are left untouched.
            fs::rename(&copy, path)
                .map_err(|error| format!("cannot detach {}: {error}", path.display()))?;
        }
    }
    check_file(path, false)
}

fn check_output_tree(path: &Path) -> Result<()> {
    ensure_directory(path)?;
    for entry in
        fs::read_dir(path).map_err(|error| format!("cannot list {}: {error}", path.display()))?
    {
        let entry = entry.map_err(|error| format!("cannot inspect output: {error}"))?;
        let path = entry.path();
        if entry
            .file_type()
            .map_err(|error| format!("cannot inspect {}: {error}", path.display()))?
            .is_dir()
        {
            check_output_tree(&path)?;
        } else {
            prepare_output_file(&path)?;
        }
    }
    Ok(())
}

fn prepare_lane(root: &Path, target: Target) -> Result<PathBuf> {
    let artifacts = RUNTIME.artifacts(root, target);
    ensure_output_directory(&artifacts)?;
    for directory in ["tmp", "cargo-home", "package", "build", "home", "xdg"] {
        let path = artifacts.join(directory);
        ensure_output_directory(&path)?;
        check_output_tree(&path)?;
    }
    Ok(artifacts)
}

fn build_steps(
    root: &Path,
    cargo: &str,
    sysroot: &Path,
    options: BuildOptions,
    stage: &Path,
) -> Result<[(&'static str, Command); 3]> {
    let artifacts = RUNTIME.artifacts(root, options.target);
    let (compiler, windres, entry) = match options.target {
        Target::X86_64 => (
            "x86_64-w64-mingw32-gcc",
            "x86_64-w64-mingw32-windres",
            "mpf_xpsprint_entry",
        ),
        Target::I686 => (
            "i686-w64-mingw32-gcc",
            "i686-w64-mingw32-windres",
            "_mpf_xpsprint_entry@12",
        ),
    };
    let mut rust = RUNTIME.rust_command(root, cargo, sysroot, options)?;
    let mut resource = RUNTIME.bounded(root, options.target, Path::new(windres), "60s");
    resource
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("TMPDIR", artifacts.join("tmp"))
        .env("TMP", artifacts.join("tmp"))
        .env("TEMP", artifacts.join("tmp"))
        .env("LC_ALL", "C")
        .env("RUSTUP_AUTO_INSTALL", "0")
        .args(["--input-format=rc", "--output-format=coff", "-i"])
        .arg(root.join("crates/mpf-xpsprint-runtime/xpsprint.rc"))
        .arg("-o")
        .arg(stage.join("xpsprint-resource.o"));
    // Ordinary winegcc DLL defaults, unlike wmilib's deliberate driver packaging.
    let mut flags = format!(
        "-Wl,--entry,{entry},--exclude-all-symbols,--no-insert-timestamp,\
         --section-alignment,4096,--file-alignment,512,--subsystem,console:6.0,\
         --major-os-version,4,--minor-os-version,0"
    );
    if options.target == Target::I686 {
        flags.push_str(",--disable-stdcall-fixup");
    }
    let mut link = RUNTIME.bounded(root, options.target, Path::new(compiler), "60s");
    link.args(["-shared", "-nostdlib", &flags, "-o"])
        .arg(stage.join("linked.dll"))
        .arg(
            root.join("crates/mpf-xpsprint-runtime")
                .join(definition(options.target)),
        )
        .arg(stage.join("normalized-resource.o"))
        .arg(stage.join("libmpf_xpsprint_runtime.a"))
        .arg("-lkernel32");
    for command in [&mut rust, &mut resource, &mut link] {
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
    Ok([
        ("build Rust xpsprint runtime", rust),
        ("compile xpsprint version resource", resource),
        ("link xpsprint.dll", link),
    ])
}

fn install_image(pending: &Path, destination: &Path, target: Target) -> Result<()> {
    check_input(pending)?;
    if fs::metadata(pending)
        .map_err(|error| format!("cannot stat {}: {error}", pending.display()))?
        .len()
        > 16 * 1024 * 1024
    {
        return Err("unexpectedly large xpsprint image".into());
    }
    let mut bytes =
        fs::read(pending).map_err(|error| format!("cannot read {}: {error}", pending.display()))?;
    normalize_image(&mut bytes, target)?;
    ensure_output_directory(destination.parent().ok_or("destination has no parent")?)?;
    check_file(destination, true)?;
    let normalized = pending.with_file_name("normalized.dll");
    write_new(&normalized, &bytes)?;
    check_file(&normalized, false)?;
    check_file(destination, true)?;
    fs::rename(&normalized, destination)
        .map_err(|error| format!("cannot install {}: {error}", destination.display()))
}

fn invalid_image() -> String {
    "unexpected xpsprint PE contract".into()
}

const VERSION_SIZE: usize = 912;
const VERSION_END: usize = 88 + VERSION_SIZE;
// The tree plus 912-byte leaf is already aligned to windres's eight-byte boundary.
const RESOURCE_SIZE: usize = (VERSION_END + 7) & !7;

fn wide(value: &str) -> Vec<u8> {
    value
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

// Independent expected common.ver encoding, never an input to the resource compiler.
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
        // wrc/genres.c versionblock2res aligns after every value before
        // recording a container length, including the final string's padding.
        // These type-zero containers differ from windres's type-one encoding.
        if kind == 0 {
            bytes.resize((bytes.len() + 3) & !3, 0);
        }
    }
    let length = bytes.len() as u16;
    bytes[..2].copy_from_slice(&length.to_le_bytes());
    bytes
}

fn version_bytes(windres: bool) -> Vec<u8> {
    let strings = [
        ("CompanyName", "Microsoft Corporation"),
        ("FileDescription", "Wine XPS Print dll"),
        ("FileVersion", "7.0.6002.18363"),
        ("InternalName", "xpsprint.dll"),
        ("LegalCopyright", "Copyright (c) 1993-2026 the Wine project authors (see the file AUTHORS for a complete list)"),
        ("OriginalFilename", "xpsprint.dll"),
        ("ProductName", "Wine 11.22"),
        ("ProductVersion", "7.0.6002.18363"),
    ].map(|(key, value)| version_block(key, 1, &wide(value), &[]));
    // Wine wrc uses type zero for the three valueless containers; windres uses one.
    let container = u16::from(windres);
    let table = version_block("040904B0", container, &[], &strings);
    let strings = version_block("StringFileInfo", container, &[], &[table]);
    let translation = version_block("Translation", 0, &[0x09, 0x04, 0xb0, 0x04], &[]);
    let vars = version_block("VarFileInfo", container, &[], &[translation]);
    let fixed: Vec<_> = [
        0xfeef04bdu32,
        0x10000,
        0x70000,
        0x1772_47bb,
        0x70000,
        0x1772_47bb,
        0x3f,
        0,
        0x40004,
        2,
        0,
        0,
        0,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect();
    version_block("VS_VERSION_INFO", 0, &fixed, &[strings, vars])
}

// One exact, neutral RT_VERSION/1 leaf, including all metadata and padding bytes.
fn validate_resource_tree(bytes: &[u8], base: u32, windres: bool) -> Result<()> {
    const TABLE: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0];
    if bytes.len() != RESOURCE_SIZE
        || bytes.get(0..16) != Some(&TABLE)
        || bytes.get(16..24) != Some(&[16, 0, 0, 0, 24, 0, 0, 0x80])
        || bytes.get(24..40) != Some(&TABLE)
        || bytes.get(40..48) != Some(&[1, 0, 0, 0, 48, 0, 0, 0x80])
        || bytes.get(48..64) != Some(&TABLE)
        || bytes.get(64..72) != Some(&[0, 0, 0, 0, 72, 0, 0, 0])
        || u32_at(bytes, 72) != base.checked_add(88)
        || u32_at(bytes, 76) != Some(VERSION_SIZE as u32)
        || bytes.get(80..88) != Some(&[0; 8])
        || bytes.get(88..VERSION_END) != Some(version_bytes(windres).as_slice())
        || bytes.get(VERSION_END..) != Some(&[])
    {
        return Err("unexpected xpsprint version resource identity or bytes".into());
    }
    Ok(())
}

fn normalize_resource(bytes: &mut [u8], target: Target) -> Result<()> {
    let (machine, relocation) = match target {
        Target::X86_64 => (0x8664, 3),
        Target::I686 => (0x14c, 7),
    };
    if u16_at(bytes, 0) != Some(machine)
        || u16_at(bytes, 2) != Some(1)
        || u32_at(bytes, 4) != Some(0)
        || u16_at(bytes, 16) != Some(0)
        || bytes.get(20..28) != Some(b".rsrc\0\0\0")
        || bytes.get(28..36) != Some(&[0; 8])
        || u32_at(bytes, 36) != Some(RESOURCE_SIZE as u32)
        || u32_at(bytes, 48) != Some(0)
        || u16_at(bytes, 52) != Some(1)
        || u16_at(bytes, 54) != Some(0)
        || u32_at(bytes, 56) != Some(0x4030_0040)
    {
        return Err("unexpected xpsprint resource COFF object".into());
    }
    let raw = u32_at(bytes, 40).ok_or_else(invalid_image)? as usize;
    let reloc = u32_at(bytes, 44).ok_or_else(invalid_image)? as usize;
    let end = raw.checked_add(RESOURCE_SIZE).ok_or_else(invalid_image)?;
    if raw < 60
        || reloc != end
        || u32_at(bytes, reloc) != Some(72)
        || u32_at(bytes, reloc + 4) != Some(0)
        || u16_at(bytes, reloc + 8) != Some(relocation)
    {
        return Err("unexpected xpsprint resource COFF relocation".into());
    }
    let section = bytes.get_mut(raw..end).ok_or_else(invalid_image)?;
    validate_resource_tree(section, 0, true)?;
    // After full validation, change only the three container types and the
    // two container lengths that must include their final string's padding.
    section[88..VERSION_END].copy_from_slice(&version_bytes(false));
    validate_resource_tree(section, 0, false)
}

struct Section {
    rva: usize,
    raw: usize,
    raw_size: usize,
    virtual_size: usize,
    flags: u32,
}

struct Image<'a> {
    bytes: &'a [u8],
    sections: Vec<Section>,
}

impl<'a> Image<'a> {
    fn data(&self, rva: u32, length: usize) -> Result<&'a [u8]> {
        for section in &self.sections {
            if let Some(delta) = (rva as usize).checked_sub(section.rva) {
                if delta
                    .checked_add(length)
                    .is_some_and(|end| end <= section.raw_size)
                {
                    let start = section.raw + delta;
                    return self
                        .bytes
                        .get(start..start + length)
                        .ok_or_else(invalid_image);
                }
            }
        }
        Err(invalid_image())
    }

    fn string(&self, rva: u32) -> Result<&'a str> {
        for length in 1..=64 {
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

    // These are five source-owned fixed stubs, not a general instruction decoder.
    // Check the exact retry code, payload pointers and imported IAT slot on both ABIs.
    fn stub_code(&self, target: Target, functions: &[u8], raise_iat: u32) -> Result<()> {
        let mut module = None;
        for (index, (function, expected)) in
            functions.as_chunks::<4>().0.iter().zip(EXPORTS).enumerate()
        {
            let begin = u32_at(function, 0).ok_or_else(invalid_image)?;
            let ordinal = EXPORT_BASE + index as u32;
            let length = stub_length(target, index);
            let code = self.data(begin, length as usize)?;
            let (module_rva, function_value, iat_rva) = if target == Target::X86_64 {
                let store = if expected.is_some() { 23 } else { 21 };
                if code[..7] != [0x48, 0x83, 0xec, 56, 0x48, 0x8d, 0x05]
                    || code[11..16] != [0x48, 0x89, 0x44, 0x24, 32]
                    || code[store..store + 28]
                        != [
                            0x48, 0x89, 0x44, 0x24, 40, 0x4c, 0x8d, 0x4c, 0x24, 32, 0x41, 0xb8, 2,
                            0, 0, 0, 0xba, 1, 0, 0, 0, 0xb9, 0, 1, 0, 0x80, 0xff, 0x15,
                        ]
                    || code[store + 32..] != [0xeb, 0xe3]
                {
                    return Err(invalid_image());
                }
                let value = if expected.is_some() {
                    if code[16..19] != [0x48, 0x8d, 0x05] {
                        return Err(invalid_image());
                    }
                    begin
                        .wrapping_add(23)
                        .wrapping_add(u32_at(code, 19).ok_or_else(invalid_image)?)
                } else {
                    // mov eax, imm32 zero-extends the ordinal; this is not an address.
                    if code[16] != 0xb8 {
                        return Err(invalid_image());
                    }
                    u32_at(code, 17).ok_or_else(invalid_image)?
                };
                (
                    begin
                        .wrapping_add(11)
                        .wrapping_add(u32_at(code, 7).ok_or_else(invalid_image)?),
                    value,
                    begin
                        .wrapping_add(store as u32 + 32)
                        .wrapping_add(u32_at(code, store + 28).ok_or_else(invalid_image)?),
                )
            } else {
                const NAMED: &[u8] = &[
                    0x59, 0x8b, 0x01, 0x01, 0xc8, 0x89, 0x04, 0x24, 0x8b, 0x41, 4, 0x01, 0xc8,
                    0x89, 0x44, 0x24, 4, 0x8b, 0x41, 8, 0x01, 0xc8, 0x89, 0x44, 0x24, 8, 0x8b,
                    0x54, 0x24, 8, 0x89, 0xe0, 0x50, 0x6a, 2, 0x6a, 1, 0x68, 0, 1, 0, 0x80, 0xff,
                    0x12, 0xeb, 0xec,
                ];
                const NONAME: &[u8] = &[
                    0x59, 0x8b, 0x01, 0x01, 0xc8, 0x89, 0x04, 0x24, 0x8b, 0x41, 4, 0x89, 0x44,
                    0x24, 4, 0x8b, 0x41, 8, 0x01, 0xc8, 0x89, 0x44, 0x24, 8, 0x8b, 0x54, 0x24, 8,
                    0x89, 0xe0, 0x50, 0x6a, 2, 0x6a, 1, 0x68, 0, 1, 0, 0x80, 0xff, 0x12, 0xeb,
                    0xec,
                ];
                if code[..11] != [0x83, 0xe4, 0xf0, 0x83, 0xec, 16, 0xe8, 12, 0, 0, 0]
                    || &code[23..] != if expected.is_some() { NAMED } else { NONAME }
                {
                    return Err(invalid_image());
                }
                let anchor = begin.checked_add(11).ok_or_else(invalid_image)?;
                let value = u32_at(code, 15).ok_or_else(invalid_image)?;
                (
                    anchor.wrapping_add(u32_at(code, 11).ok_or_else(invalid_image)?),
                    if expected.is_some() {
                        anchor.wrapping_add(value)
                    } else {
                        value
                    },
                    anchor.wrapping_add(u32_at(code, 19).ok_or_else(invalid_image)?),
                )
            };
            if !self.executable(begin.checked_add(length - 1).ok_or_else(invalid_image)?)
                || self.string(module_rva)? != "xpsprint.dll"
                || module.is_some_and(|previous| previous != module_rva)
                || match expected {
                    Some(name) => self.string(function_value)? != name,
                    None => function_value != ordinal,
                }
                || iat_rva != raise_iat
            {
                return Err(invalid_image());
            }
            module = Some(module_rva);
        }
        Ok(())
    }

    fn unwind(&self, rva: u32, size: u32, entry: u32, functions: &[u8]) -> Result<()> {
        // Five complete naked stubs and the distinct non-leaf loader entry. No CRT code.
        if !rva.is_multiple_of(4) || size != (EXPORTS.len() as u32 + 1) * 12 {
            return Err(invalid_image());
        }
        let starts = [
            u32_at(functions, 0).ok_or_else(invalid_image)?,
            u32_at(functions, 4).ok_or_else(invalid_image)?,
            u32_at(functions, 8).ok_or_else(invalid_image)?,
            u32_at(functions, 12).ok_or_else(invalid_image)?,
            u32_at(functions, 16).ok_or_else(invalid_image)?,
            entry,
        ];
        let mut seen = [false; EXPORTS.len() + 1];
        let mut previous_end = 0;
        for record in self.data(rva, size as usize)?.as_chunks::<12>().0 {
            let begin = u32_at(record, 0).ok_or_else(invalid_image)?;
            let end = u32_at(record, 4).ok_or_else(invalid_image)?;
            let unwind = u32_at(record, 8).ok_or_else(invalid_image)?;
            let index = starts
                .iter()
                .position(|rva| *rva == begin)
                .ok_or_else(invalid_image)?;
            if seen[index]
                || begin < previous_end
                || end <= begin
                || !self.executable(begin)
                || !self.executable(end - 1)
                || !unwind.is_multiple_of(4)
            {
                return Err(invalid_image());
            }
            self.data(begin, (end - begin) as usize)?;
            let allocation = if index == EXPORTS.len() {
                // Rust's ordinary non-leaf loader entry: 32-byte shadow space
                // plus alignment, with no saved nonvolatile registers/handlers.
                if self.data(begin, 4)? != [0x48, 0x83, 0xec, 40]
                    || !(9..=128).contains(&(end - begin))
                    || self.data(end - 5, 5)? != [0x48, 0x83, 0xc4, 40, 0xc3]
                {
                    return Err(invalid_image());
                }
                0x42
            } else {
                if begin.checked_add(stub_length(Target::X86_64, index)) != Some(end) {
                    return Err(invalid_image());
                }
                0x62
            };
            if self.data(unwind, 8)? != [1, 4, 1, 0, 4, allocation, 0, 0] {
                return Err(invalid_image());
            }
            seen[index] = true;
            previous_end = end;
        }
        if seen != [true; EXPORTS.len() + 1] {
            return Err(invalid_image());
        }
        Ok(())
    }
}

fn validate_image(bytes: &[u8], target: Target) -> Result<()> {
    validate_contract(bytes, target, true).map(|_| ())
}

// Validate the entire fresh link before changing anything. This preserves Wine's
// --prefer-native extension, not its independent builtin signature stamping.
fn normalize_image(bytes: &mut [u8], target: Target) -> Result<()> {
    let opt = validate_contract(bytes, target, false)?;
    let flags = u16_at(bytes, opt + 70).ok_or_else(invalid_image)? | PREFER_NATIVE;
    let checksum = u32_at(bytes, opt + 64).ok_or_else(invalid_image)?;
    // OptionalHeader.DllCharacteristics is e_lfanew + 0x5e on both architectures.
    bytes[opt + 70..opt + 72].copy_from_slice(&flags.to_le_bytes());
    if checksum != 0 {
        let updated = pe_checksum(bytes, opt + 64);
        bytes[opt + 64..opt + 68].copy_from_slice(&updated.to_le_bytes());
    }
    validate_image(bytes, target)
}

fn validate_contract(bytes: &[u8], target: Target, prefer_native: bool) -> Result<usize> {
    if bytes.get(..2) != Some(b"MZ")
        || [
            b"Wine builtin DLL".as_slice(),
            b"Wine placeholder DLL".as_slice(),
        ]
        .iter()
        .any(|marker| bytes.windows(marker.len()).any(|window| window == *marker))
    {
        return Err(invalid_image());
    }
    let pe = u32_at(bytes, 0x3c).ok_or_else(invalid_image)? as usize;
    if pe < 64 || pe > bytes.len().saturating_sub(24) {
        return Err(invalid_image());
    }
    let opt = pe + 24;
    let (machine, magic, optional_size, directory_offset, flags) = match target {
        Target::X86_64 => (0x8664, 0x20b, 240, 112, 0x160),
        Target::I686 => (0x14c, 0x10b, 224, 96, 0x140),
    };
    if bytes.get(pe..pe + 4) != Some(b"PE\0\0")
        || u16_at(bytes, pe + 4) != Some(machine)
        || u32_at(bytes, pe + 8) != Some(0)
        || u16_at(bytes, pe + 20) != Some(optional_size)
        || u16_at(bytes, pe + 22).is_none_or(|flags| flags & 0x2002 != 0x2002)
        || u16_at(bytes, opt) != Some(magic)
        || u32_at(bytes, opt + 32) != Some(4096)
        || u32_at(bytes, opt + 36) != Some(512)
        || u16_at(bytes, opt + 40) != Some(4)
        || u16_at(bytes, opt + 42) != Some(0)
        || u16_at(bytes, opt + 48) != Some(6)
        || u16_at(bytes, opt + 50) != Some(0)
        || u16_at(bytes, opt + 68) != Some(3)
        || u16_at(bytes, opt + 70) != Some(flags | if prefer_native { PREFER_NATIVE } else { 0 })
        || u32_at(bytes, opt + directory_offset - 4) != Some(16)
    {
        return Err(invalid_image());
    }
    let checksum = u32_at(bytes, opt + 64).ok_or_else(invalid_image)?;
    if checksum != 0 && checksum != pe_checksum(bytes, opt + 64) {
        return Err(invalid_image());
    }
    let table = opt + optional_size as usize;
    let count = u16_at(bytes, pe + 6).ok_or_else(invalid_image)? as usize;
    let image_size = u32_at(bytes, opt + 56).ok_or_else(invalid_image)? as usize;
    let headers_size = u32_at(bytes, opt + 60).ok_or_else(invalid_image)? as usize;
    if !(1..=96).contains(&count)
        || !image_size.is_multiple_of(4096)
        || !headers_size.is_multiple_of(512)
        || headers_size < table + count * 40
        || headers_size > bytes.len()
        || headers_size > image_size
    {
        return Err(invalid_image());
    }
    let mut image = Image {
        bytes,
        sections: Vec::new(),
    };
    for index in 0..count {
        let offset = table + index * 40;
        let section = Section {
            virtual_size: u32_at(bytes, offset + 8).ok_or_else(invalid_image)? as usize,
            rva: u32_at(bytes, offset + 12).ok_or_else(invalid_image)? as usize,
            raw_size: u32_at(bytes, offset + 16).ok_or_else(invalid_image)? as usize,
            raw: u32_at(bytes, offset + 20).ok_or_else(invalid_image)? as usize,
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
        if raw_end > bytes.len()
            || virtual_end > image_size
            || section.rva < headers_size
            || !section.rva.is_multiple_of(4096)
            || !section.raw.is_multiple_of(512)
            || !section.raw_size.is_multiple_of(512)
            || (section.raw_size != 0 && section.raw < headers_size)
            || image.sections.iter().any(|other| {
                (section.rva < other.rva + other.virtual_size.max(other.raw_size)
                    && other.rva < virtual_end)
                    || (section.raw_size != 0
                        && other.raw_size != 0
                        && section.raw < other.raw + other.raw_size
                        && other.raw < raw_end)
            })
        {
            return Err(invalid_image());
        }
        image.sections.push(section);
    }
    let entry = u32_at(bytes, opt + 16).ok_or_else(invalid_image)?;
    if !image.executable(entry) {
        return Err(invalid_image());
    }
    let directory = |index: usize| -> Result<(u32, u32)> {
        let offset = opt + directory_offset + index * 8;
        Ok((
            u32_at(bytes, offset).ok_or_else(invalid_image)?,
            u32_at(bytes, offset + 4).ok_or_else(invalid_image)?,
        ))
    };
    for index in 0..16 {
        let (rva, size) = directory(index)?;
        if (rva, size) == (0, 0) {
            continue;
        }
        if rva == 0 || size == 0 {
            return Err(invalid_image());
        }
        if index == 4 {
            // Certificates alone use file offsets instead of RVAs.
            let end = (rva as usize)
                .checked_add(size as usize)
                .ok_or_else(invalid_image)?;
            bytes.get(rva as usize..end).ok_or_else(invalid_image)?;
        } else {
            image.data(rva, size as usize)?;
        }
    }
    for index in 0..16 {
        // Only exports, imports, version resource, x64 unwind, relocations and IAT.
        if !matches!(index, 0 | 1 | 2 | 3 | 5 | 12) && directory(index)? != (0, 0) {
            return Err(invalid_image());
        }
    }
    let (resource_rva, resource_size) = directory(2)?;
    validate_resource_tree(
        image.data(resource_rva, resource_size as usize)?,
        resource_rva,
        false,
    )?;
    let (exports_rva, exports_size) = directory(0)?;
    if exports_size < 40 {
        return Err(invalid_image());
    }
    let exports = image.data(exports_rva, exports_size as usize)?;
    if image.string(u32_at(exports, 12).ok_or_else(invalid_image)?)? != "xpsprint.dll"
        || u32_at(exports, 16) != Some(EXPORT_BASE)
        || u32_at(exports, 20) != Some(EXPORTS.len() as u32)
        || u32_at(exports, 24) != Some(NAMED_EXPORTS.len() as u32)
    {
        return Err(invalid_image());
    }
    let functions = image.data(
        u32_at(exports, 28).ok_or_else(invalid_image)?,
        EXPORTS.len() * 4,
    )?;
    let names = image.data(
        u32_at(exports, 32).ok_or_else(invalid_image)?,
        NAMED_EXPORTS.len() * 4,
    )?;
    let ordinals = image.data(
        u32_at(exports, 36).ok_or_else(invalid_image)?,
        NAMED_EXPORTS.len() * 2,
    )?;
    for (name_index, (name, ordinal)) in NAMED_EXPORTS.into_iter().enumerate() {
        if image.string(u32_at(names, name_index * 4).ok_or_else(invalid_image)?)? != name
            || u16_at(ordinals, name_index * 2) != Some(ordinal as u16)
        {
            return Err(invalid_image());
        }
    }
    // Also audit the two nameless EAT slots; no forwarders or loader-entry aliases.
    for function in functions.as_chunks::<4>().0 {
        let rva = u32_at(function, 0).ok_or_else(invalid_image)?;
        if !image.executable(rva)
            || rva == entry
            || (rva >= exports_rva
                && u64::from(rva) < u64::from(exports_rva) + u64::from(exports_size))
        {
            return Err(invalid_image());
        }
    }
    let (unwind_rva, unwind_size) = directory(3)?;
    if target == Target::X86_64 {
        image.unwind(unwind_rva, unwind_size, entry, functions)?;
    } else if (unwind_rva, unwind_size) != (0, 0) {
        return Err(invalid_image());
    }
    let (imports_rva, imports_size) = directory(1)?;
    if imports_size < 40 {
        return Err(invalid_image());
    }
    let imports = image.data(imports_rva, 40)?;
    if imports[20..].iter().any(|byte| *byte != 0)
        || !image
            .string(u32_at(imports, 12).ok_or_else(invalid_image)?)?
            .eq_ignore_ascii_case("kernel32.dll")
    {
        return Err(invalid_image());
    }
    let lookup = u32_at(imports, 0).ok_or_else(invalid_image)?;
    let iat_rva = u32_at(imports, 16).ok_or_else(invalid_image)?;
    let width = if target == Target::X86_64 { 8 } else { 4 };
    let lookup = image.data(if lookup != 0 { lookup } else { iat_rva }, width * 3)?;
    let iat = image.data(iat_rva, width * 3)?;
    if lookup != iat || lookup[width * 2..].iter().any(|byte| *byte != 0) {
        return Err(invalid_image());
    }
    for (thunk, expected) in lookup[..width * 2].chunks_exact(width).zip(IMPORTS) {
        if width == 8 && thunk[4..].iter().any(|byte| *byte != 0) {
            return Err(invalid_image());
        }
        let hint_name = u32_at(thunk, 0).ok_or_else(invalid_image)?;
        if image.string(hint_name.checked_add(2).ok_or_else(invalid_image)?)? != expected {
            return Err(invalid_image());
        }
    }
    image.stub_code(
        target,
        functions,
        iat_rva
            .checked_add(width as u32)
            .ok_or_else(invalid_image)?,
    )?;
    Ok(opt)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(command: &Command) -> String {
        command
            .get_args()
            .map(|s| s.to_string_lossy())
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn options_commands_and_artifact_lanes_are_ordinary_dlls() {
        assert_eq!(parse_options(&[]).unwrap(), BuildOptions::default());
        for bad in [
            vec!["--build-std"],
            vec!["--help"],
            vec!["--target", "aarch64-pc-windows-gnu"],
            vec![
                "--target",
                "i686-pc-windows-gnu",
                "--target",
                "i686-pc-windows-gnu",
            ],
        ] {
            assert!(parse_options(&bad).is_err());
        }
        let root = Path::new("/repo with spaces");
        let stage = root.join("target/stage");
        for target in [Target::X86_64, Target::I686] {
            let options = BuildOptions {
                target,
                build_std: target == Target::I686,
            };
            let steps =
                build_steps(root, "cargo", Path::new("/toolchain"), options, &stage).unwrap();
            let rust = args(&steps[0].1);
            assert!(rust.contains("/toolchain/bin/cargo"));
            assert!(rust.contains("--offline"));
            assert_eq!(rust.contains("build-std=core"), target == Target::I686);
            let resource = args(&steps[1].1);
            for flag in [
                if target == Target::X86_64 {
                    "x86_64-w64-mingw32-windres"
                } else {
                    "i686-w64-mingw32-windres"
                },
                "--input-format=rc --output-format=coff",
                "crates/mpf-xpsprint-runtime/xpsprint.rc",
                "target/stage/xpsprint-resource.o",
            ] {
                assert!(resource.contains(flag), "{flag}: {resource}");
            }
            let link = args(&steps[2].1);
            for flag in [
                "-shared",
                "-nostdlib",
                "--exclude-all-symbols",
                "--no-insert-timestamp",
                "--section-alignment,4096,--file-alignment,512",
                "--subsystem,console:6.0",
                "--major-os-version,4,--minor-os-version,0",
                "target/stage/linked.dll",
                "target/stage/libmpf_xpsprint_runtime.a",
                "target/stage/normalized-resource.o",
                definition(target),
            ] {
                assert!(link.contains(flag), "{flag}: {link}");
            }
            assert_eq!(
                link.contains("_mpf_xpsprint_entry@12"),
                target == Target::I686
            );
            assert_eq!(
                link.contains("--disable-stdcall-fixup"),
                target == Target::I686
            );
            assert!(link.ends_with("-lkernel32"));
            for forbidden in [
                "native:",
                "-lucrtbase",
                "-lntdll",
                "-lntoskrnl",
                "wine-builtin",
                "DllMain",
                "windres",
                "release/libmpf_xpsprint_runtime.a",
            ] {
                assert!(!link.contains(forbidden));
            }
            let lane = RUNTIME.artifacts(root, target);
            assert_eq!(
                lane,
                root.join(if target == Target::I686 {
                    "target/xpsprint-runtime/i686"
                } else {
                    "target/xpsprint-runtime"
                })
            );
            for (_, command) in &steps {
                assert_eq!(command.get_program(), "/usr/bin/timeout");
                assert_eq!(command.get_current_dir(), Some(root));
                for key in ["HOME", "CARGO_HOME", "TMPDIR", "XDG_CACHE_HOME"] {
                    let value = command
                        .get_envs()
                        .find(|(k, _)| *k == key)
                        .unwrap()
                        .1
                        .unwrap();
                    assert!(Path::new(value).starts_with(&lane));
                }
            }
        }
        assert!(build_with_options(
            root,
            "cargo",
            BuildOptions {
                target: Target::X86_64,
                build_std: true,
            }
        )
        .is_err());
    }

    fn put16(b: &mut [u8], off: usize, value: u16) {
        b[off..off + 2].copy_from_slice(&value.to_le_bytes());
    }
    fn put32(b: &mut [u8], off: usize, value: u32) {
        b[off..off + 4].copy_from_slice(&value.to_le_bytes());
    }
    fn string(b: &mut [u8], off: usize, value: &str) {
        b[off..off + value.len()].copy_from_slice(value.as_bytes());
        b[off + value.len()] = 0;
    }
    fn dd(target: Target) -> usize {
        0x98 + if target == Target::X86_64 { 112 } else { 96 }
    }

    fn resource_fixture(base: u32, windres: bool) -> Vec<u8> {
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
            (72, base + 88),
            (76, VERSION_SIZE as u32),
        ] {
            put32(&mut bytes, offset, value);
        }
        bytes.extend(version_bytes(windres));
        bytes.resize(RESOURCE_SIZE, 0);
        bytes
    }

    fn resource_object_fixture(target: Target) -> Vec<u8> {
        let mut bytes = vec![0; 60];
        put16(
            &mut bytes,
            0,
            if target == Target::X86_64 {
                0x8664
            } else {
                0x14c
            },
        );
        put16(&mut bytes, 2, 1);
        bytes[20..28].copy_from_slice(b".rsrc\0\0\0");
        put32(&mut bytes, 36, RESOURCE_SIZE as u32);
        put32(&mut bytes, 40, 60);
        put32(&mut bytes, 44, (60 + RESOURCE_SIZE) as u32);
        put16(&mut bytes, 52, 1);
        put32(&mut bytes, 56, 0x4030_0040);
        bytes.extend(resource_fixture(0, true));
        bytes.extend(72u32.to_le_bytes());
        bytes.extend(0u32.to_le_bytes());
        bytes.extend(if target == Target::X86_64 { 3u16 } else { 7 }.to_le_bytes());
        bytes
    }

    // Independent, narrow PE fixtures: text raw 0x400..0x600 -> RVA 0x1000;
    // data raw 0x600..0x1000 -> RVA 0x2000. Tables, resource and code are disjoint.
    fn fixture(target: Target) -> Vec<u8> {
        let mut b = vec![0; 0x1000];
        b[..2].copy_from_slice(b"MZ");
        put32(&mut b, 0x3c, 0x80);
        b[0x80..0x84].copy_from_slice(b"PE\0\0");
        let (machine, magic, size) = if target == Target::X86_64 {
            (0x8664, 0x20b, 240)
        } else {
            (0x14c, 0x10b, 224)
        };
        put16(&mut b, 0x84, machine);
        put16(&mut b, 0x86, 2);
        put16(&mut b, 0x94, size);
        put16(&mut b, 0x96, 0x2002);
        let o = 0x98;
        put16(&mut b, o, magic);
        for (offset, value) in [
            (16, 0x11c0),
            (32, 4096),
            (36, 512),
            (56, 0x3000),
            (60, 0x400),
        ] {
            put32(&mut b, o + offset, value);
        }
        put16(&mut b, o + 40, 4);
        put16(&mut b, o + 48, 6);
        put16(&mut b, o + 68, 3);
        put16(
            &mut b,
            o + 70,
            if target == Target::X86_64 {
                0x170
            } else {
                0x150
            },
        );
        let d = dd(target);
        put32(&mut b, d - 4, 16);
        for (offset, value) in [(0, 0x2000), (4, 0x200), (8, 0x2200), (12, 40)] {
            put32(&mut b, d + offset, value);
        }
        for (i, rva, raw, size, flags) in [
            (0, 0x1000, 0x400, 0x200, 0x6000_0020),
            (1, 0x2000, 0x600, 0xa00, 0x4000_0040),
        ] {
            let q = o + size_of_optional(target) + i * 40;
            for (offset, value) in [(8, size), (12, rva), (16, size), (20, raw), (36, flags)] {
                put32(&mut b, q + offset, value);
            }
        }
        for (offset, value) in [
            (12, 0x2080),
            (16, EXPORT_BASE),
            (20, EXPORTS.len() as u32),
            (24, NAMED_EXPORTS.len() as u32),
            (28, 0x2028),
            (32, 0x2040),
            (36, 0x2060),
        ] {
            put32(&mut b, 0x600 + offset, value);
        }
        string(&mut b, 0x680, "xpsprint.dll");
        let mut cursor = 0x6a0;
        for (i, name) in EXPORTS.iter().enumerate() {
            let stub = 0x400 + i * if target == Target::X86_64 { 0x40 } else { 0x50 };
            let begin = stub as u32 + 0xc00;
            let function = if let Some(name) = name {
                let rva = cursor as u32 + 0x1a00;
                let name_index = NAMED_EXPORTS
                    .iter()
                    .position(|(_, ordinal)| *ordinal == i)
                    .unwrap();
                put32(&mut b, 0x640 + name_index * 4, rva);
                put16(&mut b, 0x660 + name_index * 2, i as u16);
                string(&mut b, cursor, name);
                cursor += name.len() + 1;
                rva
            } else {
                EXPORT_BASE + i as u32
            };
            put32(&mut b, 0x628 + i * 4, begin);
            if target == Target::X86_64 {
                b[stub..stub + 7].copy_from_slice(&[0x48, 0x83, 0xec, 56, 0x48, 0x8d, 0x05]);
                put32(&mut b, stub + 7, 0x2080u32.wrapping_sub(begin + 11));
                b[stub + 11..stub + 19]
                    .copy_from_slice(&[0x48, 0x89, 0x44, 0x24, 32, 0x48, 0x8d, 0x05]);
                put32(&mut b, stub + 19, function.wrapping_sub(begin + 23));
                b[stub + 23..stub + 51].copy_from_slice(&[
                    0x48, 0x89, 0x44, 0x24, 40, 0x4c, 0x8d, 0x4c, 0x24, 32, 0x41, 0xb8, 2, 0, 0, 0,
                    0xba, 1, 0, 0, 0, 0xb9, 0, 1, 0, 0x80, 0xff, 0x15,
                ]);
                put32(&mut b, stub + 51, 0x2268u32.wrapping_sub(begin + 55));
                b[stub + 55..stub + 57].copy_from_slice(&[0xeb, 0xe3]);
                put32(&mut b, 0xa00 + i * 12, begin);
                if name.is_none() {
                    b[stub + 16] = 0xb8;
                    put32(&mut b, stub + 17, function);
                    b.copy_within(stub + 23..stub + 57, stub + 21);
                    put32(&mut b, stub + 49, 0x2268u32.wrapping_sub(begin + 53));
                }
                put32(&mut b, 0xa04 + i * 12, begin + stub_length(target, i));
                put32(&mut b, 0xa08 + i * 12, 0x2460 + i as u32 * 8);
                b[0xa60 + i * 8..0xa68 + i * 8].copy_from_slice(&[1, 4, 1, 0, 4, 0x62, 0, 0]);
            } else {
                b[stub..stub + 11]
                    .copy_from_slice(&[0x83, 0xe4, 0xf0, 0x83, 0xec, 16, 0xe8, 12, 0, 0, 0]);
                for (offset, rva) in [(11, 0x2080u32), (15, function), (19, 0x2264)] {
                    put32(
                        &mut b,
                        stub + offset,
                        if offset == 15 && name.is_none() {
                            rva
                        } else {
                            rva.wrapping_sub(begin + 11)
                        },
                    );
                }
                b[stub + 23..stub + 69].copy_from_slice(&[
                    0x59, 0x8b, 0x01, 0x01, 0xc8, 0x89, 0x04, 0x24, 0x8b, 0x41, 4, 0x01, 0xc8,
                    0x89, 0x44, 0x24, 4, 0x8b, 0x41, 8, 0x01, 0xc8, 0x89, 0x44, 0x24, 8, 0x8b,
                    0x54, 0x24, 8, 0x89, 0xe0, 0x50, 0x6a, 2, 0x6a, 1, 0x68, 0, 1, 0, 0x80, 0xff,
                    0x12, 0xeb, 0xec,
                ]);
                if name.is_none() {
                    b.copy_within(stub + 36..stub + 69, stub + 34);
                }
            }
        }
        assert!(cursor <= 0x800, "export strings overlap imports");
        if target == Target::X86_64 {
            put32(&mut b, d + 3 * 8, 0x2400);
            put32(&mut b, d + 3 * 8 + 4, (EXPORTS.len() as u32 + 1) * 12);
            for (offset, value) in [(0xa3c, 0x11c0), (0xa40, 0x11c9), (0xa44, 0x2488)] {
                put32(&mut b, offset, value);
            }
            b[0xa88..0xa90].copy_from_slice(&[1, 4, 1, 0, 4, 0x42, 0, 0]);
            b[0x5c0..0x5c9].copy_from_slice(&[0x48, 0x83, 0xec, 40, 0x48, 0x83, 0xc4, 40, 0xc3]);
        }
        for (offset, value) in [
            (0x800, 0x2240),
            (0x80c, 0x2280),
            (0x810, 0x2260),
            (0x840, 0x22a0),
            (0x860, 0x22a0),
        ] {
            put32(&mut b, offset, value);
        }
        let width = if target == Target::X86_64 { 8 } else { 4 };
        put32(&mut b, 0x840 + width, 0x22d0);
        put32(&mut b, 0x860 + width, 0x22d0);
        string(&mut b, 0x880, "kernel32.dll");
        string(&mut b, 0x8a2, "DisableThreadLibraryCalls");
        string(&mut b, 0x8d2, "RaiseException");
        let resource = resource_fixture(0x2600, false);
        b[0xc00..0xc00 + resource.len()].copy_from_slice(&resource);
        put32(&mut b, d + 2 * 8, 0x2600);
        put32(&mut b, d + 2 * 8 + 4, resource.len() as u32);
        b
    }

    fn linked_fixture(target: Target) -> Vec<u8> {
        let mut bytes = fixture(target);
        put16(
            &mut bytes,
            0x98 + 70,
            if target == Target::X86_64 {
                0x160
            } else {
                0x140
            },
        );
        bytes
    }

    fn size_of_optional(target: Target) -> usize {
        if target == Target::X86_64 {
            240
        } else {
            224
        }
    }

    #[test]
    fn validates_exact_headers_exports_imports_and_no_builtin_marker() {
        for target in [Target::X86_64, Target::I686] {
            let good = fixture(target);
            validate_image(&good, target).unwrap();
            let other = if target == Target::X86_64 {
                Target::I686
            } else {
                Target::X86_64
            };
            assert!(validate_image(&good, other).is_err());
            let d = dd(target);
            for (offset, value) in [
                (0x3c, u32::MAX),
                (0x88, 1),
                (0x98 + 16, 0),
                (0x98 + 32, 512),
                (0x98 + 36, 4096),
                (0x98 + 40, 1),
                (0x98 + 48, 4),
                (0x98 + 68, 1),
                (d - 4, 15),
                (0x610, 2),
                (0x614, 3),
                (0x618, 1),
                (0x628, 0),
                (0x628, 0x2080),
                (0x640, u32::MAX),
                (0x660, 0),
                (0x814, 1),
                (0x840, 0x8000_0001),
                (0x860, 0),
            ] {
                let mut bad = good.clone();
                put32(&mut bad, offset, value);
                assert!(
                    validate_image(&bad, target).is_err(),
                    "{target:?}: {offset:x}={value:x}"
                );
            }
            for index in (0..16).filter(|index| !matches!(index, 0 | 1 | 2 | 3 | 5 | 12)) {
                let mut bad = good.clone();
                put32(&mut bad, d + index * 8, 0x2000);
                put32(&mut bad, d + index * 8 + 4, 8);
                assert!(validate_image(&bad, target).is_err());
            }
            for (offset, name) in [
                (0x680, "other.dll"),
                (0x6a0, "dllMain"),
                (0x880, "ntdll.dll"),
                (0x8a2, "OtherThreadLibraryCalls"),
                (0x8d2, "OtherException"),
            ] {
                let mut bad = good.clone();
                string(&mut bad, offset, name);
                assert!(validate_image(&bad, target).is_err());
            }
            let width = if target == Target::X86_64 { 8 } else { 4 };
            for offset in [0x840 + 2 * width, 0x860 + 2 * width] {
                let mut extra = good.clone();
                put32(&mut extra, offset, 0x22d0);
                assert!(validate_image(&extra, target).is_err());
            }
            if width == 8 {
                let mut ordinal = good.clone();
                put32(&mut ordinal, 0x844, 0x8000_0000);
                put32(&mut ordinal, 0x864, 0x8000_0000);
                assert!(validate_image(&ordinal, target).is_err());
            }
            for marker in ["Wine builtin DLL", "Wine placeholder DLL"] {
                let mut marked = good.clone();
                string(&mut marked, 0x40, marker);
                assert!(validate_image(&marked, target).is_err());
            }
            for end in [0, 1, 63, 0x80, 0x98, 0x400, good.len() - 1] {
                assert!(validate_image(&good[..end], target).is_err());
            }
            // The loader may use the IAT as lookup when OriginalFirstThunk is zero.
            let mut no_lookup = good.clone();
            put32(&mut no_lookup, 0x800, 0);
            validate_image(&no_lookup, target).unwrap();
        }
    }

    #[test]
    fn prefer_native_normalization_changes_only_its_bit_and_a_present_checksum() {
        assert_eq!(PREFER_NATIVE, 0x10);
        assert_eq!(0x80 + 0x5e, 0x98 + 70);
        for target in [Target::X86_64, Target::I686] {
            let flags = if target == Target::X86_64 {
                0x160
            } else {
                0x140
            };
            for with_checksum in [false, true] {
                let mut original = linked_fixture(target);
                assert_eq!(u16_at(&original, 0x98 + 70), Some(flags));
                if with_checksum {
                    let checksum = pe_checksum(&original, 0x98 + 64);
                    put32(&mut original, 0x98 + 64, checksum);
                }
                assert!(validate_image(&original, target).is_err());
                validate_contract(&original, target, false).unwrap();
                let mut bytes = original.clone();
                normalize_image(&mut bytes, target).unwrap();
                validate_image(&bytes, target).unwrap();
                assert_eq!(u16_at(&bytes, 0x98 + 70), Some(flags | 0x10));
                assert_eq!(
                    u32_at(&bytes, 0x98 + 64),
                    Some(if with_checksum {
                        pe_checksum(&bytes, 0x98 + 64)
                    } else {
                        0
                    })
                );
                for (offset, (before, after)) in original.iter().zip(&bytes).enumerate() {
                    if offset == 0x98 + 70 {
                        assert_eq!(*after, *before | 0x10);
                    } else if !with_checksum || !(0x98 + 64..0x98 + 68).contains(&offset) {
                        assert_eq!(before, after, "unexpected mutation at {offset:x}");
                    }
                }
                for invalid_flags in [
                    0,
                    0x10,
                    flags | 0x10,
                    flags ^ 0x40,
                    flags ^ 0x100,
                    flags ^ 0x20,
                    flags | 0x8000,
                ] {
                    let mut bad = original.clone();
                    put16(&mut bad, 0x98 + 70, invalid_flags);
                    if with_checksum {
                        let checksum = pe_checksum(&bad, 0x98 + 64);
                        put32(&mut bad, 0x98 + 64, checksum);
                    }
                    let before = bad.clone();
                    assert!(normalize_image(&mut bad, target).is_err());
                    assert_eq!(bad, before);
                }
            }
        }
    }

    #[test]
    fn normalization_rejects_bad_headers_stubs_imports_and_unwind_before_mutation() {
        for target in [Target::X86_64, Target::I686] {
            let good = linked_fixture(target);
            let mut cases = Vec::new();
            for (offset, value) in [
                (0x3c, u32::MAX),
                (0x84, 0),
                (0x98 + 16, 0),
                (0x98 + 32, 512),
                (0x98 + 64, 1),
                (0x98 + 70, 0x10),
                (0x614, 6),
                (0x640, u32::MAX),
                (0x800, u32::MAX),
                (0x860, 0),
                (dd(target) + 2 * 8, 0),
            ] {
                let mut bad = good.clone();
                put32(&mut bad, offset, value);
                cases.push(bad);
            }
            let mut wrong_resource = good.clone();
            wrong_resource[0xc00 + 88 + 92] ^= 1;
            cases.push(wrong_resource);
            for index in 0..EXPORTS.len() {
                let mut bad = good.clone();
                bad[0x400 + index * if target == Target::X86_64 { 0x40 } else { 0x50 }] = 0xc3;
                cases.push(bad);
            }
            if target == Target::X86_64 {
                for index in 0..EXPORTS.len() + 1 {
                    let mut bad = good.clone();
                    bad[0xa04 + index * 12] ^= 1;
                    cases.push(bad);
                }
            }
            for marker in ["Wine builtin DLL", "Wine placeholder DLL"] {
                let mut bad = good.clone();
                string(&mut bad, 0x40, marker);
                cases.push(bad);
            }
            for (case, mut bad) in cases.into_iter().enumerate() {
                let before = bad.clone();
                assert!(
                    normalize_image(&mut bad, target).is_err(),
                    "{target:?} case {case}"
                );
                assert_eq!(bad, before);
            }
            let other = if target == Target::X86_64 {
                Target::I686
            } else {
                Target::X86_64
            };
            let mut bad = good.clone();
            assert!(normalize_image(&mut bad, other).is_err());
            assert_eq!(bad, good);
            for end in [0, 1, 63, 0x80, 0x98, 0x400, good.len() - 1] {
                let mut bad = good[..end].to_vec();
                let before = bad.clone();
                assert!(normalize_image(&mut bad, target).is_err());
                assert_eq!(bad, before);
            }
        }
    }

    #[test]
    fn all_five_exports_are_public_callable_unknown_signature_stubs() {
        assert_eq!(EXPORT_BASE, 3);
        assert_eq!(
            EXPORTS,
            [
                None,
                Some("DllMain"),
                None,
                Some("StartXpsPrintJob1"),
                Some("StartXpsPrintJob")
            ]
        );
        for target in [Target::X86_64, Target::I686] {
            let good = fixture(target);
            validate_image(&good, target).unwrap();
            for index in 0..EXPORTS.len() {
                for rva in [0, 0x2500, 0x2080, 0x11c0] {
                    let mut bad = good.clone();
                    put32(&mut bad, 0x628 + index * 4, rva);
                    assert!(
                        validate_image(&bad, target).is_err(),
                        "{target:?} ordinal {} rva {rva:x}",
                        EXPORT_BASE + index as u32
                    );
                }
                let mut returning = good.clone();
                returning[0x400 + index * if target == Target::X86_64 { 0x40 } else { 0x50 }] =
                    0xc3;
                assert!(validate_image(&returning, target).is_err());
            }
            // DllMain is a raising export, never the successful loader entry.
            let mut aliased = good.clone();
            put32(&mut aliased, 0x98 + 16, u32_at(&good, 0x628 + 4).unwrap());
            assert!(validate_image(&aliased, target).is_err());
        }
    }

    #[test]
    fn sorted_name_table_preserves_declared_ordinals_and_rejects_renumbering() {
        assert_eq!(
            NAMED_EXPORTS,
            [
                ("DllMain", 1),
                ("StartXpsPrintJob", 4),
                ("StartXpsPrintJob1", 3)
            ]
        );
        let mut derived: Vec<_> = EXPORTS
            .iter()
            .enumerate()
            .filter_map(|(i, name)| name.map(|name| (name, i)))
            .collect();
        derived.sort_unstable();
        assert_eq!(derived, NAMED_EXPORTS);
        for target in [Target::X86_64, Target::I686] {
            let good = fixture(target);
            assert_eq!(u32_at(&good, 0x610), Some(3));
            assert_eq!(u32_at(&good, 0x614), Some(5));
            assert_eq!(u32_at(&good, 0x618), Some(3));
            for (name_index, (_, ordinal)) in NAMED_EXPORTS.iter().copied().enumerate() {
                assert_eq!(u16_at(&good, 0x660 + name_index * 2), Some(ordinal as u16));
                for replacement in 0..EXPORTS.len() {
                    if replacement == ordinal {
                        continue;
                    }
                    let mut bad = good.clone();
                    put16(&mut bad, 0x660 + name_index * 2, replacement as u16);
                    assert!(validate_image(&bad, target).is_err());
                    // A consistent EAT/name permutation still changes ordinal ABI.
                    bad = good.clone();
                    let first = u32_at(&good, 0x628 + ordinal * 4).unwrap();
                    let second = u32_at(&good, 0x628 + replacement * 4).unwrap();
                    put32(&mut bad, 0x628 + ordinal * 4, second);
                    put32(&mut bad, 0x628 + replacement * 4, first);
                    put16(&mut bad, 0x660 + name_index * 2, replacement as u16);
                    assert!(validate_image(&bad, target).is_err());
                }
            }
            for count in [0, 2, 4, 5] {
                let mut bad = good.clone();
                put32(&mut bad, 0x618, count);
                assert!(validate_image(&bad, target).is_err());
            }
            let mut unsorted = good.clone();
            let a = u32_at(&good, 0x644).unwrap();
            let b = u32_at(&good, 0x648).unwrap();
            put32(&mut unsorted, 0x644, b);
            put32(&mut unsorted, 0x648, a);
            put16(&mut unsorted, 0x662, 3);
            put16(&mut unsorted, 0x664, 4);
            assert!(validate_image(&unsorted, target).is_err());
        }
    }

    #[test]
    fn fixture_tables_strings_code_and_unwind_regions_do_not_overlap() {
        for target in [Target::X86_64, Target::I686] {
            let bytes = fixture(target);
            let width = if target == Target::X86_64 { 8 } else { 4 };
            let spacing = if target == Target::X86_64 { 0x40 } else { 0x50 };
            let stub_size = stub_length(target, EXPORTS.len() - 1) as usize;
            let regions = [
                (0, 0x400),
                (0x400, 0x400 + (EXPORTS.len() - 1) * spacing + stub_size),
                (0x5c0, 0x5c9),
                (0x600, 0x628),
                (0x628, 0x628 + EXPORTS.len() * 4),
                (0x640, 0x640 + NAMED_EXPORTS.len() * 4),
                (0x660, 0x660 + NAMED_EXPORTS.len() * 2),
                (0x680, 0x680 + b"xpsprint.dll\0".len()),
                (
                    0x6a0,
                    0x6a0
                        + EXPORTS
                            .iter()
                            .flatten()
                            .map(|name| name.len() + 1)
                            .sum::<usize>(),
                ),
                (0x800, 0x828),
                (0x840, 0x840 + 3 * width),
                (0x860, 0x860 + 3 * width),
                (0x880, 0x880 + b"kernel32.dll\0".len()),
                (0x8a0, 0x8a2 + b"DisableThreadLibraryCalls\0".len()),
                (0x8d0, 0x8d2 + b"RaiseException\0".len()),
                (0xa00, 0xa00 + (EXPORTS.len() + 1) * 12),
                (0xa60, 0xa60 + EXPORTS.len() * 8),
                (0xa88, 0xa90),
                (0xb00, 0xb00 + b"xpsprint.dll\0".len()),
                (0xc00, 0xc00 + RESOURCE_SIZE),
            ];
            for (index, (start, end)) in regions.iter().copied().enumerate() {
                assert!(
                    start < end && end <= bytes.len(),
                    "{target:?} region {index}"
                );
                if let Some((_, previous_end)) = index.checked_sub(1).map(|i| regions[i]) {
                    assert!(
                        previous_end <= start,
                        "{target:?} overlapping region {index}"
                    );
                }
            }
        }
    }

    #[test]
    fn page_geometry_rejects_overlapping_or_unbacked_mappings() {
        for target in [Target::X86_64, Target::I686] {
            let good = fixture(target);
            let table = 0x98 + size_of_optional(target);
            for (offset, value) in [
                (0x98 + 56, 0),
                (0x98 + 56, 0x2000),
                (0x98 + 56, 0x3001),
                (0x98 + 60, 0),
                (0x98 + 60, 0x100),
                (0x98 + 60, 0x401),
                (0x98 + 60, 0x1000),
                (table + 8, 0x2001),
                (table + 48, u32::MAX),
                (table + 12, 0xffff_f000),
                (table + 16, 0xc00),
                (table + 20, 0x200),
                (table + 40 + 12, 0x1000),
                (table + 40 + 16, 0xc00),
                (table + 40 + 20, 0x400),
                (dd(target) + 8 + 4, 0x2000),
            ] {
                let mut bad = good.clone();
                put32(&mut bad, offset, value);
                assert!(
                    validate_image(&bad, target).is_err(),
                    "{target:?}: {offset:x}={value:x}"
                );
            }
            // The two-section header table fits in 512 bytes; a gap before
            // the first raw section is valid for an ordinary page-aligned DLL.
            let mut compact_headers = good.clone();
            put32(&mut compact_headers, 0x98 + 60, 0x200);
            validate_image(&compact_headers, target).unwrap();
            let mut tail = good.clone();
            put32(&mut tail, table + 8, 0x1d0);
            put32(&mut tail, table + 48, 0xa01);
            validate_image(&tail, target).unwrap();
            put32(&mut tail, dd(target) + 10 * 8, 0x2a00);
            put32(&mut tail, dd(target) + 10 * 8 + 4, 1);
            assert!(validate_image(&tail, target).is_err());
        }
    }

    #[test]
    fn stub_code_requires_exact_payload_stable_retry_and_volatile_registers() {
        for target in [Target::X86_64, Target::I686] {
            let good = fixture(target);
            for index in 0..EXPORTS.len() {
                let stub = 0x400 + index * if target == Target::X86_64 { 0x40 } else { 0x50 };
                for offset in 0..stub_length(target, index) as usize {
                    let mut bad = good.clone();
                    bad[stub + offset] ^= 1;
                    assert!(
                        validate_image(&bad, target).is_err(),
                        "{target:?} stub {index} byte {offset}"
                    );
                }
            }
            // Ordinal payloads must be literal 3/5, never an address of "3"/"5".
            for index in [0, 2] {
                let stub = 0x400 + index * if target == Target::X86_64 { 0x40 } else { 0x50 };
                for value in [0, 1, 3, 5, 0x2500, u32::MAX] {
                    if value == EXPORT_BASE + index as u32 {
                        continue;
                    }
                    let mut bad = good.clone();
                    put32(
                        &mut bad,
                        stub + if target == Target::X86_64 { 17 } else { 15 },
                        value,
                    );
                    assert!(validate_image(&bad, target).is_err());
                }
            }
            // Equal module contents at another address do not preserve pointer identity.
            let mut duplicate = good.clone();
            string(&mut duplicate, 0xb00, "xpsprint.dll");
            put32(
                &mut duplicate,
                if target == Target::X86_64 {
                    0x407
                } else {
                    0x40b
                },
                0x2500 - 0x100b,
            );
            assert!(validate_image(&duplicate, target).is_err());
        }
    }

    #[test]
    fn x64_unwind_covers_whole_stubs_and_the_nonleaf_entry_exactly_once() {
        let good = fixture(Target::X86_64);
        let d = dd(Target::X86_64) + 3 * 8;
        assert_eq!(EXPORTS.len(), 5);
        assert_eq!(u32_at(&good, d + 4), Some(6 * 12));
        validate_image(&good, Target::X86_64).unwrap();
        // Every stub and the non-leaf entry must have independent unwind coverage.
        for index in 0..EXPORTS.len() + 1 {
            let mut duplicate = good.clone();
            let other = if index == 0 { 0xa0c } else { 0xa00 };
            duplicate.copy_within(other..other + 12, 0xa00 + index * 12);
            assert!(validate_image(&duplicate, Target::X86_64).is_err());
            let mut omitted = good.clone();
            omitted.copy_within(0xa00 + (index + 1) * 12..0xa48, 0xa00 + index * 12);
            put32(&mut omitted, d + 4, 5 * 12);
            assert!(validate_image(&omitted, Target::X86_64).is_err());
        }
        for (offset, value) in [
            (d, 0),
            (d, 0x2401),
            (d + 4, 24),
            (d + 4, 35),
            (d + 4, 48),
            (0xa00, 0x1001),
            (0xa04, 0x1004),
            (0xa04, 0x1038),
            (0xa04, 0x103a),
            (0xa08, 0x2461),
            (0xa08, 0x29fc),
            (0xa0c, 0x1000),
            (0xa10, 0x1044), // complete stub coverage, not just the prologue
            (0xa10, 0x1078), // include the whole retry jump
            (0xa3c, 0x1040),
            (0xa40, 0x11c1),
            (0xa40, 0x11d0), // coverage must stop after the actual entry epilogue
            (0xa44, 0),
        ] {
            let mut bad = good.clone();
            put32(&mut bad, offset, value);
            assert!(
                validate_image(&bad, Target::X86_64).is_err(),
                "{offset:x}={value:x}"
            );
        }
        for offset in [
            0xa60, 0xa61, 0xa62, 0xa63, 0xa64, 0xa65, 0xa68, 0xa6d, 0xa88, 0xa8d, 0x5c3, 0x5c7,
            0x5c8, // entry stack allocation, restoration, return
        ] {
            let mut bad = good.clone();
            bad[offset] ^= 1;
            assert!(
                validate_image(&bad, Target::X86_64).is_err(),
                "unwind byte {offset:x}"
            );
        }
        for index in 0..EXPORTS.len() {
            for offset in [
                0xa00 + index * 12,
                0xa04 + index * 12,
                0xa08 + index * 12,
                0xa60 + index * 8,
                0xa65 + index * 8,
            ] {
                let mut bad = good.clone();
                bad[offset] ^= 1;
                assert!(
                    validate_image(&bad, Target::X86_64).is_err(),
                    "unwind byte {offset:x}"
                );
            }
        }
        let mut x86 = fixture(Target::I686);
        put32(&mut x86, dd(Target::I686) + 3 * 8, 0x2400);
        put32(&mut x86, dd(Target::I686) + 3 * 8 + 4, 36);
        assert!(validate_image(&x86, Target::I686).is_err());
    }

    #[test]
    fn resource_compilation_normalizes_only_wrc_container_types_and_padded_lengths() {
        assert_eq!(version_bytes(false).len(), 912);
        assert_eq!(version_bytes(true).len(), 912);
        let normalized = version_bytes(false);
        // Independent fingerprint of the pinned Wine 11.22 RT_VERSION leaf.
        let fingerprint = normalized
            .iter()
            .fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| {
                (hash ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3)
            });
        assert_eq!(fingerprint, 0xb0e7_62fb_c59d_3a50);
        assert_eq!(u32_at(&normalized, 40), Some(0xfeef04bd));
        assert_eq!(u32_at(&normalized, 48), Some(0x70000));
        assert_eq!(u32_at(&normalized, 52), Some(0x1772_47bb));
        assert_eq!(u32_at(&normalized, 56), Some(0x70000));
        assert_eq!(u32_at(&normalized, 60), Some(0x1772_47bb));
        for target in [Target::X86_64, Target::I686] {
            let original = resource_object_fixture(target);
            let mut object = original.clone();
            normalize_resource(&mut object, target).unwrap();
            assert_eq!(&object[60 + 88..60 + VERSION_END], &normalized);
            let changed: Vec<_> = original
                .iter()
                .zip(&object)
                .enumerate()
                .filter(|(_, (a, b))| a != b)
                .collect();
            assert_eq!(
                changed
                    .iter()
                    .map(|(offset, _)| *offset - 60 - 88)
                    .collect::<Vec<_>>(),
                [92, 96, 128, 132, 848]
            );
            assert_eq!(
                changed
                    .iter()
                    .map(|(_, (before, after))| (**before, **after))
                    .collect::<Vec<_>>(),
                [(0xee, 0xf0), (1, 0), (0xca, 0xcc), (1, 0), (1, 0)]
            );
            let other = if target == Target::X86_64 {
                Target::I686
            } else {
                Target::X86_64
            };
            assert!(normalize_resource(&mut original.clone(), other).is_err());
            for offset in [
                0, 2, 4, 16, 20, 28, 36, 40, 44, 48, 52, 54, 56, 1060, 1064, 1068,
            ] {
                let mut bad = original.clone();
                bad[offset] ^= 1;
                let before = bad.clone();
                assert!(
                    normalize_resource(&mut bad, target).is_err(),
                    "object byte {offset:x}"
                );
                assert_eq!(bad, before);
            }
            for offset in 0..RESOURCE_SIZE {
                let mut bad = original.clone();
                bad[60 + offset] ^= 1;
                let before = bad.clone();
                assert!(
                    normalize_resource(&mut bad, target).is_err(),
                    "resource byte {offset:x}"
                );
                assert_eq!(bad, before);
            }
        }
    }

    #[test]
    fn resource_audit_requires_full_neutral_identity_and_every_version_byte() {
        for target in [Target::X86_64, Target::I686] {
            let good = fixture(target);
            for offset in 0..RESOURCE_SIZE {
                let mut bad = good.clone();
                bad[0xc00 + offset] ^= 1;
                assert!(
                    validate_image(&bad, target).is_err(),
                    "{target:?} resource byte {offset:x}"
                );
            }
            for (rva, size) in [(0, 0), (0x2600, 999), (0x2600, 1001), (0xffff_fff0, 1000)] {
                let mut bad = good.clone();
                put32(&mut bad, dd(target) + 16, rva);
                put32(&mut bad, dd(target) + 20, size);
                assert!(validate_image(&bad, target).is_err());
            }
            let mut unnormalized = good.clone();
            unnormalized[0xc00..0xc00 + RESOURCE_SIZE]
                .copy_from_slice(&resource_fixture(0x2600, true));
            assert!(validate_image(&unnormalized, target).is_err());
        }
    }

    #[test]
    fn wrc_container_lengths_include_final_string_padding_unlike_windres() {
        let wrc = version_bytes(false);
        let windres = version_bytes(true);
        assert_eq!(wrc.len(), VERSION_SIZE);
        assert_eq!(windres.len(), VERSION_SIZE);
        assert_eq!(u16_at(&wrc, 92), Some(752));
        assert_eq!(u16_at(&wrc, 128), Some(716));
        assert_eq!(u16_at(&windres, 92), Some(750));
        assert_eq!(u16_at(&windres, 128), Some(714));
        assert_eq!(u16_at(&wrc, 776), Some(66)); // ProductVersion leaf excludes padding.
        assert_eq!(&wrc[842..844], &[0, 0]); // Both containers include this padding.
        assert_eq!(u16_at(&wrc, 844), Some(68)); // VarFileInfo starts after padding.
        assert_eq!(u16_at(&wrc, 848), Some(0));
        assert_eq!(u16_at(&windres, 848), Some(1));
        assert_eq!(&wrc[850..], &windres[850..]);
    }

    struct TestRoot(BuildDir);
    impl TestRoot {
        fn new() -> Self {
            let target = Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .unwrap()
                .join("target");
            ensure_output_directory(&target).unwrap();
            let root = Self(BuildDir::new_named(&target, "xpsprint-test").unwrap());
            let runtime = root.path().join("crates/mpf-xpsprint-runtime");
            ensure_output_directory(&runtime.join("src")).unwrap();
            for name in [
                "Cargo.toml",
                "src/lib.rs",
                "xpsprint.def",
                "xpsprint-i686.def",
                "xpsprint.rc",
            ] {
                fs::write(runtime.join(name), "fixture").unwrap();
            }
            root
        }
        fn path(&self) -> &Path {
            &self.0.path
        }
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_inputs_and_every_output_ancestor_before_spawning() {
        use std::os::unix::fs::symlink;
        for component in [
            "crates",
            "crates/mpf-xpsprint-runtime",
            "crates/mpf-xpsprint-runtime/src",
            "crates/mpf-xpsprint-runtime/src/lib.rs",
            "crates/mpf-xpsprint-runtime/Cargo.toml",
            "crates/mpf-xpsprint-runtime/xpsprint.def",
            "crates/mpf-xpsprint-runtime/xpsprint-i686.def",
            "crates/mpf-xpsprint-runtime/xpsprint.rc",
            "target",
            "target/xpsprint-runtime",
            "target/xpsprint-runtime/i686",
            "target/xpsprint-runtime/i686/package",
            "target/xpsprint-runtime/i686/build",
            "target/xpsprint-runtime/i686/cargo-home",
            "target/xpsprint-runtime/i686/tmp",
            "target/xpsprint-runtime/i686/home",
            "target/xpsprint-runtime/i686/xdg",
        ] {
            let root = TestRoot::new();
            let outside = root.path().join("outside");
            ensure_directory(&outside).unwrap();
            let link = root.path().join(component);
            if link.is_dir() {
                fs::remove_dir_all(&link).unwrap();
            } else if link.exists() {
                fs::remove_file(&link).unwrap();
            }
            ensure_output_directory(link.parent().unwrap()).unwrap();
            symlink(&outside, &link).unwrap();
            let error = build_with_options(
                root.path(),
                "cargo",
                BuildOptions {
                    target: Target::I686,
                    build_std: false,
                },
            )
            .unwrap_err();
            assert!(
                error.contains("symlinks are forbidden"),
                "{component}: {error}"
            );
            assert!(fs::read_dir(&outside).unwrap().next().is_none());
        }
    }

    #[cfg(unix)]
    #[test]
    fn rejects_nested_symlinks_hardlinked_inputs_and_unsafe_install_destinations() {
        use std::os::unix::fs::symlink;
        for directory in ["build/nested", "cargo-home/registry", "package"] {
            let root = TestRoot::new();
            let parent = root.path().join("target/xpsprint-runtime").join(directory);
            ensure_output_directory(&parent).unwrap();
            let victim = root.path().join("victim");
            fs::write(&victim, b"unchanged").unwrap();
            symlink(&victim, parent.join("alias")).unwrap();
            assert!(
                build_with_options(root.path(), "cargo", BuildOptions::default())
                    .unwrap_err()
                    .contains("symlinks are forbidden")
            );
            assert_eq!(fs::read(victim).unwrap(), b"unchanged");
        }
        for name in [
            "Cargo.toml",
            "src/lib.rs",
            "xpsprint.def",
            "xpsprint-i686.def",
            "xpsprint.rc",
        ] {
            let input_root = TestRoot::new();
            let source = input_root
                .path()
                .join("crates/mpf-xpsprint-runtime")
                .join(name);
            fs::hard_link(&source, input_root.path().join("input-alias")).unwrap();
            assert!(
                build_with_options(input_root.path(), "cargo", BuildOptions::default())
                    .unwrap_err()
                    .contains("hard-linked"),
                "{name}"
            );
        }
        for hard_link in [false, true] {
            let root = TestRoot::new();
            let lane = prepare_lane(root.path(), Target::X86_64).unwrap();
            let victim = root.path().join("victim");
            fs::write(&victim, b"unchanged").unwrap();
            let destination = lane.join("xpsprint.dll");
            if hard_link {
                fs::hard_link(&victim, &destination).unwrap();
            } else {
                symlink(&victim, &destination).unwrap();
            }
            assert!(build_with_options(root.path(), "cargo", BuildOptions::default()).is_err());
            let pending = lane.join("pending.dll");
            fs::write(&pending, linked_fixture(Target::X86_64)).unwrap();
            assert!(install_image(&pending, &destination, Target::X86_64).is_err());
            assert_eq!(fs::read(victim).unwrap(), b"unchanged");
            assert!(pending.exists());
        }
    }

    #[cfg(unix)]
    #[test]
    fn cargo_paired_archives_stage_and_detach_on_repeated_builds() {
        let root = TestRoot::new();
        let lane = prepare_lane(root.path(), Target::X86_64).unwrap();
        let release = lane.join("build/x86_64-pc-windows-gnu/release");
        ensure_output_directory(&release.join("deps")).unwrap();
        let archive = release.join("libmpf_xpsprint_runtime.a");
        let deps = release.join("deps/libmpf_xpsprint_runtime-fixture.a");
        let contents = b"!<arch>\nfixture";
        fs::write(&deps, contents).unwrap();
        let modified = fs::metadata(&deps).unwrap().modified().unwrap();
        for _ in 0..2 {
            if archive.exists() {
                fs::remove_file(&archive).unwrap();
            }
            fs::hard_link(&deps, &archive).unwrap();
            assert!(check_input(&archive).is_err());
            let stage = BuildDir::new_named(&lane, "xpsprint-test-stage").unwrap();
            let copy = stage.path.join("archive.a");
            copy_regular_output(&archive, &copy).unwrap();
            check_input(&copy).unwrap();
            assert_eq!(fs::read(&copy).unwrap(), contents);
            assert_ne!(
                fs::metadata(&copy).unwrap().ino(),
                fs::metadata(&archive).unwrap().ino()
            );
            prepare_lane(root.path(), Target::X86_64).unwrap();
            for path in [&archive, &deps, &copy] {
                check_input(path).unwrap();
                assert_eq!(fs::read(path).unwrap(), contents);
                assert_eq!(fs::metadata(path).unwrap().modified().unwrap(), modified);
            }
            assert_ne!(
                fs::metadata(&archive).unwrap().ino(),
                fs::metadata(&deps).unwrap().ino()
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn output_detachment_never_writes_external_hardlink_inodes() {
        let root = TestRoot::new();
        let lane = prepare_lane(root.path(), Target::X86_64).unwrap();
        let sentinel = root.path().join("external-sentinel");
        fs::write(&sentinel, b"untouched sentinel").unwrap();
        let original = fs::metadata(&sentinel).unwrap();
        for directory in [
            "build/nested",
            "cargo-home/registry",
            "package",
            "tmp",
            "home",
            "xdg",
        ] {
            let parent = lane.join(directory);
            ensure_output_directory(&parent).unwrap();
            let alias = parent.join("external-alias");
            fs::hard_link(&sentinel, &alias).unwrap();
            prepare_lane(root.path(), Target::X86_64).unwrap();
            check_input(&alias).unwrap();
            assert_ne!(fs::metadata(&alias).unwrap().ino(), original.ino());
            fs::write(&alias, b"Cargo may overwrite its output").unwrap();
            assert_eq!(fs::read(&sentinel).unwrap(), b"untouched sentinel");
            let current = fs::metadata(&sentinel).unwrap();
            assert_eq!(
                (current.dev(), current.ino()),
                (original.dev(), original.ino())
            );
            assert_eq!(current.modified().unwrap(), original.modified().unwrap());
            assert_eq!(current.mode(), original.mode());
        }
        let stage = BuildDir::new_named(&lane, "xpsprint-test-stage").unwrap();
        let copy = stage.path.join("archive.a");
        let symlink = stage.path.join("symlink.a");
        std::os::unix::fs::symlink(&sentinel, &symlink).unwrap();
        assert!(copy_regular_output(&symlink, &copy).is_err());
        assert!(!copy.exists());
        fs::hard_link(&sentinel, &copy).unwrap();
        assert!(copy_regular_output(&sentinel, &copy).is_err());
        assert_eq!(fs::read(sentinel).unwrap(), b"untouched sentinel");
    }

    #[cfg(unix)]
    #[test]
    fn normalized_staging_is_exclusive_and_never_follows_existing_aliases() {
        use std::os::unix::fs::symlink;
        for target in [Target::X86_64, Target::I686] {
            for hard_link in [false, true] {
                let root = TestRoot::new();
                let lane = prepare_lane(root.path(), target).unwrap();
                let sentinel = root.path().join("sentinel");
                fs::write(&sentinel, b"unchanged").unwrap();
                let original = fs::metadata(&sentinel).unwrap();
                let normalized = lane.join("normalized.dll");
                if hard_link {
                    fs::hard_link(&sentinel, &normalized).unwrap();
                } else {
                    symlink(&sentinel, &normalized).unwrap();
                }
                let pending = lane.join("linked.dll");
                let image = linked_fixture(target);
                fs::write(&pending, &image).unwrap();
                let destination = lane.join("xpsprint.dll");
                fs::write(&destination, b"old image").unwrap();
                assert!(install_image(&pending, &destination, target).is_err());
                assert_eq!(fs::read(&destination).unwrap(), b"old image");
                assert_eq!(fs::read(&pending).unwrap(), image);
                assert_eq!(fs::read(&sentinel).unwrap(), b"unchanged");
                let current = fs::metadata(&sentinel).unwrap();
                assert_eq!(
                    (current.dev(), current.ino(), current.mode()),
                    (original.dev(), original.ino(), original.mode())
                );
                assert_eq!(current.modified().unwrap(), original.modified().unwrap());
            }
        }
    }

    #[test]
    fn validates_before_atomic_install_preserving_old_image_on_failure() {
        for target in [Target::X86_64, Target::I686] {
            let root = TestRoot::new();
            let lane = prepare_lane(root.path(), target).unwrap();
            let pending = lane.join("pending.dll");
            let destination = lane.join("xpsprint.dll");
            fs::write(&destination, b"old image").unwrap();
            let already_normalized = fixture(target);
            for bad in [b"not PE".to_vec(), already_normalized] {
                fs::write(&pending, &bad).unwrap();
                assert!(install_image(&pending, &destination, target).is_err());
                assert_eq!(fs::read(&destination).unwrap(), b"old image");
                assert_eq!(fs::read(&pending).unwrap(), bad);
                assert!(!lane.join("normalized.dll").exists());
            }
            for with_checksum in [false, true] {
                let mut linked = linked_fixture(target);
                if with_checksum {
                    let checksum = pe_checksum(&linked, 0x98 + 64);
                    put32(&mut linked, 0x98 + 64, checksum);
                }
                let mut expected = linked.clone();
                normalize_image(&mut expected, target).unwrap();
                fs::write(&pending, &linked).unwrap();
                install_image(&pending, &destination, target).unwrap();
                assert_eq!(fs::read(&destination).unwrap(), expected);
                assert_eq!(fs::read(&pending).unwrap(), linked);
                assert!(!lane.join("normalized.dll").exists());
            }
        }
    }
}
