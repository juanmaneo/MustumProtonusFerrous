use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(unix)]
use std::os::unix::fs::MetadataExt;

pub use crate::version_dll::Target;
use crate::version_dll::{
    check_i686_toolchain, installed_sysroot, run_step, BuildOptions as SharedBuildOptions, Runtime,
};
use crate::vga_dll::{
    check_file, ensure_directory, pe_checksum, u16_at, u32_at, write_new, BuildDir,
};

type Result<T> = std::result::Result<T, String>;
const RUNTIME: Runtime = Runtime { name: "d3dim" };
const DEFINITION: &str = "d3dim-i686.def";
// Literal d3dim.spec order. PE's sorted name table must not renumber these slots.
const EXPORTS: [&str; 13] = [
    "D3DFree",
    "D3DMalloc",
    "D3DRealloc",
    "Direct3DCreate",
    "Direct3DCreateDevice",
    "Direct3DCreateTexture",
    "Direct3DGetSWRastZPixFmts",
    "Direct3D_HALCleanUp",
    "FlushD3DDevices2",
    "FlushD3DDevices",
    "PaletteAssociateNotify",
    "PaletteUpdateNotify",
    "SurfaceFlipNotify",
];
const IMPORTS: [&str; 2] = ["DisableThreadLibraryCalls", "RaiseException"];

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
            return Err("d3dim-dll supports i686-pc-windows-gnu only; x64 is unsupported".into());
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

fn validate_options(options: BuildOptions) -> Result<()> {
    options.validate()
}

pub fn parse_options(args: &[&str]) -> Result<BuildOptions> {
    let mut options = BuildOptions {
        target: Target::I686,
        build_std: false,
    };
    let mut target_seen = false;
    let mut args = args.iter().copied();
    while let Some(arg) = args.next() {
        match arg {
            "--target" if !target_seen => {
                let target = args.next().ok_or("--target requires a target triple")?;
                if target != "i686-pc-windows-gnu" {
                    return Err(format!("unsupported d3dim-dll target: {target}"));
                }
                options.target = Target::I686;
                target_seen = true;
            }
            "--build-std" if !options.build_std => options.build_std = true,
            _ => return Err(format!("unknown or repeated d3dim-dll option: {arg}")),
        }
    }
    validate_options(options)?;
    Ok(options)
}

/// Builds an ordinary i686 DLL with 4096/512 section/file alignment. A fresh linked
/// image is fully validated and atomically installed without PE normalization.
/// Path checks reject pre-existing aliases, not hostile concurrent path changes.
pub fn build_with_options(root: &Path, cargo: &str, options: BuildOptions) -> Result<PathBuf> {
    validate_options(options)?;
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
    let runtime = root.join("crates/mpf-d3dim-runtime");
    for name in ["Cargo.toml", "src/lib.rs", DEFINITION, "d3dim.rc"] {
        check_input(&runtime.join(name))?;
    }
    let artifacts = prepare_lane(&root)?;
    let destination = artifacts.join("d3dim.dll");
    check_file(&destination, true)?;
    let stage = BuildDir::new_named(&artifacts, "d3dim")?;
    ensure_directory(&stage.path)?;

    let mut query = RUNTIME.bounded(&root, options.target, Path::new("rustc"), "10s");
    query
        .env("CARGO_HOME", artifacts.join("cargo-home"))
        .env("RUSTUP_NO_UPDATE_CHECK", "1")
        .stdin(Stdio::null())
        .args(["--print", "sysroot"]);
    let sysroot = installed_sysroot(query)?;
    check_i686_toolchain(&sysroot, options.build_std)?;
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
    // Cargo may hard-link its public staticlib to deps. Link only from a new inode.
    copy_regular_output(
        &artifacts.join("build/i686-pc-windows-gnu/release/libmpf_d3dim_runtime.a"),
        &stage.path.join("libmpf_d3dim_runtime.a"),
    )?;
    let object = stage.path.join("d3dim-resource.o");
    check_file(&object, true)?;
    println!("== {resource_name}");
    run_step(resource_name, &mut resource)?;
    check_input(&object)?;
    let mut bytes =
        fs::read(&object).map_err(|error| format!("cannot read {}: {error}", object.display()))?;
    normalize_resource(&mut bytes)?;
    write_new(&stage.path.join("normalized-resource.o"), &bytes)?;
    check_file(&stage.path.join("linked.dll"), true)?;
    println!("== {link_name}");
    run_step(link_name, &mut link)?;
    install_image(&stage.path.join("linked.dll"), &destination)?;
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

// Cargo-owned outputs may be hard-linked; source inputs and final destinations may not.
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
            let replacement = BuildDir::new_named(parent, "d3dim-detach")?;
            ensure_directory(&replacement.path)?;
            let copy = replacement.path.join("detached");
            copy_regular_output(path, &copy)?;
            // Rename only the directory entry; external hardlink inodes stay untouched.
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

fn prepare_lane(root: &Path) -> Result<PathBuf> {
    let artifacts = RUNTIME.artifacts(root, Target::I686);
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
    validate_options(options)?;
    let artifacts = RUNTIME.artifacts(root, Target::I686);
    let mut rust = RUNTIME.rust_command(root, cargo, sysroot, options.shared())?;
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
        .env("RUSTUP_AUTO_INSTALL", "0")
        .args(["--input-format=rc", "--output-format=coff", "-i"])
        .arg(root.join("crates/mpf-d3dim-runtime/d3dim.rc"))
        .arg("-o")
        .arg(stage.join("d3dim-resource.o"));
    let flags = "-Wl,--entry,_mpf_d3dim_entry@12,--exclude-all-symbols,--no-insert-timestamp,\
         --section-alignment,4096,--file-alignment,512,--subsystem,console:6.0,\
         --major-os-version,4,--minor-os-version,0,--disable-stdcall-fixup";
    let mut link = RUNTIME.bounded(root, Target::I686, Path::new("i686-w64-mingw32-gcc"), "60s");
    link.args(["-shared", "-nostdlib", flags, "-o"])
        .arg(stage.join("linked.dll"))
        .arg(root.join("crates/mpf-d3dim-runtime").join(DEFINITION))
        .arg(stage.join("normalized-resource.o"))
        .arg(stage.join("libmpf_d3dim_runtime.a"))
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
        ("build Rust d3dim runtime", rust),
        ("compile d3dim version resource", resource),
        ("link d3dim.dll", link),
    ])
}

fn install_image(pending: &Path, destination: &Path) -> Result<()> {
    check_input(pending)?;
    if fs::metadata(pending)
        .map_err(|error| format!("cannot stat {}: {error}", pending.display()))?
        .len()
        > 16 * 1024 * 1024
    {
        return Err("unexpectedly large d3dim image".into());
    }
    let bytes =
        fs::read(pending).map_err(|error| format!("cannot read {}: {error}", pending.display()))?;
    validate_image(&bytes)?;
    ensure_output_directory(destination.parent().ok_or("destination has no parent")?)?;
    check_file(destination, true)?;
    let validated = pending.with_file_name("validated.dll");
    write_new(&validated, &bytes)?;
    check_file(&validated, false)?;
    check_file(destination, true)?;
    fs::rename(&validated, destination)
        .map_err(|error| format!("cannot install {}: {error}", destination.display()))
}

fn invalid_image() -> String {
    "unexpected d3dim PE contract".into()
}

const VERSION_SIZE: usize = 936;
const VERSION_END: usize = 88 + VERSION_SIZE;
const RESOURCE_SIZE: usize = VERSION_END;
const NORMALIZE_OFFSETS: [usize; 3] = [96, 132, 872];

fn wide(value: &str) -> Vec<u8> {
    value
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

// Independent common.ver encoding; this is never an input to windres.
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
        // WRC includes final child padding in valueless container lengths.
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
        (
            "FileDescription",
            "Wine Direct3D Immediate Mode Utility Functions",
        ),
        ("FileVersion", "5.3.2180.14"),
        ("InternalName", "d3dim.dll"),
        ("LegalCopyright", "Copyright (c) 1993-2026 the Wine project authors (see the file AUTHORS for a complete list)"),
        ("OriginalFilename", "d3dim.dll"),
        ("ProductName", "Wine 11.22"),
        ("ProductVersion", "5.3.2180.14"),
    ]
    .map(|(key, value)| version_block(key, 1, &wide(value), &[]));
    // WRC uses type zero for these three containers; windres emits type one.
    let container = u16::from(windres);
    let table = version_block("040904B0", container, &[], &strings);
    let strings = version_block("StringFileInfo", container, &[], &[table]);
    let translation = version_block("Translation", 0, &[0x09, 0x04, 0xb0, 0x04], &[]);
    let vars = version_block("VarFileInfo", container, &[], &[translation]);
    let fixed: Vec<_> = [
        0xfeef04bdu32,
        0x10000,
        0x0005_0003,
        0x0884_000e,
        0x0005_0003,
        0x0884_000e,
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

// Exactly one neutral RT_VERSION/1/0 leaf, including every metadata and payload byte.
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
    {
        return Err("unexpected d3dim version resource identity or bytes".into());
    }
    Ok(())
}

fn normalize_resource(bytes: &mut [u8]) -> Result<()> {
    if u16_at(bytes, 0) != Some(0x14c)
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
        return Err("unexpected d3dim resource COFF object".into());
    }
    let raw = u32_at(bytes, 40).ok_or_else(invalid_image)? as usize;
    let reloc = u32_at(bytes, 44).ok_or_else(invalid_image)? as usize;
    let end = raw.checked_add(RESOURCE_SIZE).ok_or_else(invalid_image)?;
    if raw < 60
        || reloc != end
        || u32_at(bytes, reloc) != Some(72)
        || u32_at(bytes, reloc + 4) != Some(0)
        || u16_at(bytes, reloc + 8) != Some(7)
    {
        return Err("unexpected d3dim resource COFF relocation".into());
    }
    let section = bytes.get_mut(raw..end).ok_or_else(invalid_image)?;
    validate_resource_tree(section, 0, true)?;
    // Payload offsets 96, 132 and 872 are the three container type fields.
    // All lengths and padding already match WRC, so no other byte may change.
    for offset in NORMALIZE_OFFSETS {
        section[88 + offset] = 0;
    }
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
    image_base: u32,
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
        for length in 1..=96 {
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

    // Thirteen source-owned fixed stubs, not a general instruction decoder.
    fn stub_code(&self, functions: &[u8], raise_iat: u32) -> Result<()> {
        let mut module = None;
        for (function, expected) in functions.as_chunks::<4>().0.iter().zip(EXPORTS) {
            let begin = u32_at(function, 0).ok_or_else(invalid_image)?;
            let code = self.data(begin, 69)?;
            if code[..11] != [0x83, 0xe4, 0xf0, 0x83, 0xec, 16, 0xe8, 12, 0, 0, 0]
                || code[23..]
                    != [
                        0x59, 0x8b, 0x01, 0x01, 0xc8, 0x89, 0x04, 0x24, 0x8b, 0x41, 4, 0x01, 0xc8,
                        0x89, 0x44, 0x24, 4, 0x8b, 0x41, 8, 0x01, 0xc8, 0x89, 0x44, 0x24, 8, 0x8b,
                        0x54, 0x24, 8, 0x89, 0xe0, 0x50, 0x6a, 2, 0x6a, 1, 0x68, 0, 1, 0, 0x80,
                        0xff, 0x12, 0xeb, 0xec,
                    ]
            {
                return Err(invalid_image());
            }
            let anchor = begin.checked_add(11).ok_or_else(invalid_image)?;
            let module_rva = anchor.wrapping_add(u32_at(code, 11).ok_or_else(invalid_image)?);
            let function_rva = anchor.wrapping_add(u32_at(code, 15).ok_or_else(invalid_image)?);
            let iat_rva = anchor.wrapping_add(u32_at(code, 19).ok_or_else(invalid_image)?);
            if !self.executable(begin + 68)
                || self.string(module_rva)? != "d3dim.dll"
                || module.is_some_and(|previous| previous != module_rva)
                || self.string(function_rva)? != expected
                || iat_rva != raise_iat
            {
                return Err(invalid_image());
            }
            module = Some(module_rva);
        }
        Ok(())
    }

    // This implements default DllMain plus the pinned installed image's verified no-op
    // CRT callback effects, not a general CRT callback-list executor. The sequence calls
    // DisableThreadLibraryCalls only on attach, ignores its result, returns TRUE for every
    // reason, preserves EBP, and cleans 12 bytes.
    fn entry_code(&self, entry: u32, disable_iat: u32) -> Result<[u32; 2]> {
        let code = self.data(entry, 28)?;
        if code[..9] != [0x55, 0x89, 0xe5, 0x83, 0x7d, 0x0c, 1, 0x75, 0x0a]
            || code[9] != 0xa1
            || code[14..19] != [0xff, 0x75, 0x08, 0xff, 0x10]
            || code[19..] != [0xb8, 1, 0, 0, 0, 0x5d, 0xc2, 0x0c, 0]
            || !self.executable(entry + 27)
        {
            return Err(invalid_image());
        }
        let reference = u32_at(code, 10)
            .ok_or_else(invalid_image)?
            .checked_sub(self.image_base)
            .ok_or_else(invalid_image)?;
        let disable_va = self
            .image_base
            .checked_add(disable_iat)
            .ok_or_else(invalid_image)?;
        if u32_at(self.data(reference, 4)?, 0) != Some(disable_va) {
            return Err(invalid_image());
        }
        Ok([entry.checked_add(10).ok_or_else(invalid_image)?, reference])
    }

    fn base_relocations(&self, directory: (u32, u32), required: &[u32]) -> Result<()> {
        let (rva, size) = directory;
        if rva == 0 || size == 0 {
            return Err(invalid_image());
        }
        let mut blocks = self.data(rva, size as usize)?;
        let mut highlow = BTreeSet::new();
        while !blocks.is_empty() {
            if blocks.len() < 8 {
                return Err(invalid_image());
            }
            let page = u32_at(blocks, 0).ok_or_else(invalid_image)?;
            let size = u32_at(blocks, 4).ok_or_else(invalid_image)? as usize;
            if page & 0xfff != 0 || size < 8 || !size.is_multiple_of(4) || size > blocks.len() {
                return Err(invalid_image());
            }
            for entry in blocks[8..size].as_chunks::<2>().0 {
                let entry = u16_at(entry, 0).ok_or_else(invalid_image)?;
                let kind = entry >> 12;
                if kind == 0 {
                    // IMAGE_REL_BASED_ABSOLUTE is padding and has no target.
                    continue;
                }
                let target = page
                    .checked_add(u32::from(entry & 0xfff))
                    .ok_or_else(invalid_image)?;
                if kind != 3 {
                    return Err(invalid_image());
                }
                // HIGHLOW replaces a complete i386 32-bit absolute address.
                self.data(target, 4)?;
                if !highlow.insert(target) {
                    return Err(invalid_image());
                }
            }
            blocks = &blocks[size..];
        }
        if required.iter().any(|target| !highlow.contains(target)) {
            return Err(invalid_image());
        }
        Ok(())
    }
}

fn validate_image(bytes: &[u8]) -> Result<()> {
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
    if bytes.get(pe..pe + 4) != Some(b"PE\0\0")
        || u16_at(bytes, pe + 4) != Some(0x14c)
        || u32_at(bytes, pe + 8) != Some(0)
        || u16_at(bytes, pe + 20) != Some(224)
        || u16_at(bytes, pe + 22).is_none_or(|flags| flags & 0x2003 != 0x2002)
        || u16_at(bytes, opt) != Some(0x10b)
        || u32_at(bytes, opt + 32) != Some(4096)
        || u32_at(bytes, opt + 36) != Some(512)
        || u16_at(bytes, opt + 40) != Some(4)
        || u16_at(bytes, opt + 42) != Some(0)
        || u16_at(bytes, opt + 48) != Some(6)
        || u16_at(bytes, opt + 50) != Some(0)
        || u16_at(bytes, opt + 68) != Some(3)
        || u16_at(bytes, opt + 70) != Some(0x140)
        || u32_at(bytes, opt + 92) != Some(16)
    {
        return Err(invalid_image());
    }
    let checksum = u32_at(bytes, opt + 64).ok_or_else(invalid_image)?;
    if checksum != 0 && checksum != pe_checksum(bytes, opt + 64) {
        return Err(invalid_image());
    }
    let table = opt + 224;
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
        image_base: u32_at(bytes, opt + 28).ok_or_else(invalid_image)?,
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
        let offset = opt + 96 + index * 8;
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
            let end = (rva as usize)
                .checked_add(size as usize)
                .ok_or_else(invalid_image)?;
            bytes.get(rva as usize..end).ok_or_else(invalid_image)?;
        } else {
            image.data(rva, size as usize)?;
        }
    }
    for index in 0..16 {
        // Only exports, imports, version resource, relocations and IAT are permitted.
        if !matches!(index, 0 | 1 | 2 | 5 | 12) && directory(index)? != (0, 0) {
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
    if image.string(u32_at(exports, 12).ok_or_else(invalid_image)?)? != "d3dim.dll"
        || u32_at(exports, 16) != Some(1)
        || u32_at(exports, 20) != Some(EXPORTS.len() as u32)
        || u32_at(exports, 24) != Some(EXPORTS.len() as u32)
    {
        return Err(invalid_image());
    }
    let functions = image.data(
        u32_at(exports, 28).ok_or_else(invalid_image)?,
        EXPORTS.len() * 4,
    )?;
    let names = image.data(
        u32_at(exports, 32).ok_or_else(invalid_image)?,
        EXPORTS.len() * 4,
    )?;
    let ordinals = image.data(
        u32_at(exports, 36).ok_or_else(invalid_image)?,
        EXPORTS.len() * 2,
    )?;
    let mut named_ordinals: Vec<_> = (0..EXPORTS.len()).collect();
    named_ordinals.sort_unstable_by_key(|index| EXPORTS[*index]);
    for (name_index, ordinal) in named_ordinals.into_iter().enumerate() {
        let rva = u32_at(functions, ordinal * 4).ok_or_else(invalid_image)?;
        if image.string(u32_at(names, name_index * 4).ok_or_else(invalid_image)?)?
            != EXPORTS[ordinal]
            || u16_at(ordinals, name_index * 2) != Some(ordinal as u16)
            || !image.executable(rva)
            || (rva >= exports_rva
                && u64::from(rva) < u64::from(exports_rva) + u64::from(exports_size))
        {
            return Err(invalid_image());
        }
    }
    let (imports_rva, imports_size) = directory(1)?;
    if imports_size < 40 {
        return Err(invalid_image());
    }
    let imports = image.data(imports_rva, 40)?;
    if imports[4..12].iter().any(|byte| *byte != 0)
        || imports[20..].iter().any(|byte| *byte != 0)
        || !image
            .string(u32_at(imports, 12).ok_or_else(invalid_image)?)?
            .eq_ignore_ascii_case("kernel32.dll")
    {
        return Err(invalid_image());
    }
    let lookup = u32_at(imports, 0).ok_or_else(invalid_image)?;
    let iat_rva = u32_at(imports, 16).ok_or_else(invalid_image)?;
    if directory(12)? != (iat_rva, 12) {
        return Err(invalid_image());
    }
    let lookup = image.data(if lookup != 0 { lookup } else { iat_rva }, 12)?;
    let iat = image.data(iat_rva, 12)?;
    if lookup != iat || lookup[8..].iter().any(|byte| *byte != 0) {
        return Err(invalid_image());
    }
    for (thunk, expected) in lookup[..8].as_chunks::<4>().0.iter().zip(IMPORTS) {
        let hint_name = u32_at(thunk, 0).ok_or_else(invalid_image)?;
        if image.string(hint_name.checked_add(2).ok_or_else(invalid_image)?)? != expected {
            return Err(invalid_image());
        }
    }
    image.stub_code(functions, iat_rva.checked_add(4).ok_or_else(invalid_image)?)?;
    // Stub tables are call/pop-relative and need no fixups. The entry's A1 operand
    // and the absolute IAT pointer it references both need i386 HIGHLOW coverage.
    let required = image.entry_code(entry, iat_rva)?;
    image.base_relocations(directory(5)?, &required)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const IMAGE_BASE: u32 = 0x1000_0000;
    const TEXT_RAW: usize = 0x400;
    const TEXT_RVA: u32 = 0x1000;
    const DATA_RAW: usize = 0x1c00;
    const DATA_RVA: u32 = 0x3000;
    const EAT_OFF: usize = 0x28;
    const NAMES_OFF: usize = 0x5c;
    const ORDINALS_OFF: usize = 0x90;
    const MODULE_OFF: usize = 0xaa;
    const FUNCTION_NAMES_OFF: usize = 0xc0;
    const IMPORT_OFF: usize = 0x400;
    const LOOKUP_OFF: usize = 0x428;
    const IAT_OFF: usize = 0x434;
    const KERNEL_OFF: usize = 0x478;
    const DISABLE_HINT_OFF: usize = 0x490;
    const RAISE_HINT_OFF: usize = 0x4d0;
    const DUPLICATE_MODULE_OFF: usize = 0x500;
    const REFERENCE_OFF: usize = 0x510;
    const RESOURCE_OFF: usize = 0x600;
    const RELOC_RAW: usize = 0x3400;
    const RELOC_RVA: u32 = 0x5000;
    const ENTRY_RAW: usize = TEXT_RAW + 0x800;
    const ENTRY_RVA: u32 = TEXT_RVA + 0x800;
    const OPTIONAL: usize = 0x98;
    const DIRECTORY: usize = OPTIONAL + 96;
    const SECTION_TABLE: usize = OPTIONAL + 224;

    fn args(command: &Command) -> String {
        command
            .get_args()
            .map(|s| s.to_string_lossy())
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn put16(bytes: &mut [u8], offset: usize, value: u16) {
        bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    }

    fn put32(bytes: &mut [u8], offset: usize, value: u32) {
        bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn string(bytes: &mut [u8], offset: usize, value: &str) {
        bytes[offset..offset + value.len()].copy_from_slice(value.as_bytes());
        bytes[offset + value.len()] = 0;
    }

    fn raw(offset: usize) -> usize {
        DATA_RAW + offset
    }

    fn rva(offset: usize) -> u32 {
        DATA_RVA + offset as u32
    }

    fn stub_raw(index: usize) -> usize {
        TEXT_RAW + index * 0x50
    }

    fn stub_rva(index: usize) -> u32 {
        TEXT_RVA + (index * 0x50) as u32
    }

    fn function_name_offset(index: usize) -> usize {
        FUNCTION_NAMES_OFF
            + EXPORTS[..index]
                .iter()
                .map(|name| name.len() + 1)
                .sum::<usize>()
    }

    fn named_ordinals() -> Vec<usize> {
        let mut ordinals: Vec<_> = (0..EXPORTS.len()).collect();
        ordinals.sort_unstable_by_key(|index| EXPORTS[*index]);
        ordinals
    }

    fn options(build_std: bool) -> BuildOptions {
        BuildOptions {
            target: Target::I686,
            build_std,
        }
    }

    #[test]
    fn options_and_build_commands_are_i686_only_and_offline() {
        assert_eq!(BuildOptions::default(), options(false));
        assert_eq!(parse_options(&[]).unwrap(), options(false));
        assert_eq!(parse_options(&["--build-std"]).unwrap(), options(true));
        assert_eq!(
            parse_options(&["--target", "i686-pc-windows-gnu", "--build-std"]).unwrap(),
            options(true)
        );
        assert_eq!(
            parse_options(&["--build-std", "--target", "i686-pc-windows-gnu"]).unwrap(),
            options(true)
        );
        for bad in [
            vec!["--help"],
            vec!["d3dim-dll"],
            vec!["--target"],
            vec!["--target", "x86_64-pc-windows-gnu"],
            vec!["--target", "x86_64-pc-windows-gnu", "--build-std"],
            vec!["--target", "aarch64-pc-windows-gnu"],
            vec![
                "--target",
                "i686-pc-windows-gnu",
                "--target",
                "i686-pc-windows-gnu",
            ],
            vec!["--build-std", "--build-std"],
            vec!["--unknown"],
        ] {
            assert!(parse_options(&bad).is_err(), "{bad:?}");
        }
        let error = build_with_options(
            Path::new("/path/that/must/not/be/inspected"),
            "cargo",
            BuildOptions {
                target: Target::X86_64,
                build_std: false,
            },
        )
        .unwrap_err();
        assert!(error.contains("x64 is unsupported"));

        let root = Path::new("/repo with spaces");
        let stage = root.join("target/stage");
        for build_std in [false, true] {
            let steps = build_steps(
                root,
                "cargo",
                Path::new("/toolchain"),
                options(build_std),
                &stage,
            )
            .unwrap();
            assert_eq!(steps.len(), 3);
            let rust = args(&steps[0].1);
            assert!(rust.contains("/toolchain/bin/cargo"));
            assert!(rust.contains("--offline"));
            assert!(rust.contains("i686-pc-windows-gnu"));
            assert_eq!(rust.contains("build-std=core"), build_std);
            let resource = args(&steps[1].1);
            for flag in [
                "i686-w64-mingw32-windres",
                "--input-format=rc --output-format=coff",
                "crates/mpf-d3dim-runtime/d3dim.rc",
                "target/stage/d3dim-resource.o",
            ] {
                assert!(resource.contains(flag), "{flag}: {resource}");
            }
            let link = args(&steps[2].1);
            for flag in [
                "i686-w64-mingw32-gcc",
                "-shared",
                "-nostdlib",
                "--entry,_mpf_d3dim_entry@12",
                "--exclude-all-symbols",
                "--no-insert-timestamp",
                "--section-alignment,4096,--file-alignment,512",
                "--subsystem,console:6.0",
                "--major-os-version,4,--minor-os-version,0",
                "--disable-stdcall-fixup",
                "target/stage/linked.dll",
                "target/stage/libmpf_d3dim_runtime.a",
                "target/stage/normalized-resource.o",
                DEFINITION,
            ] {
                assert!(link.contains(flag), "{flag}: {link}");
            }
            assert!(link.ends_with("-lkernel32"));
            for forbidden in [
                "native:",
                "prefer-native",
                "-lucrtbase",
                "-lntdll",
                "-lntoskrnl",
                "wine-builtin",
                "DllMain",
                "x86_64",
                "release/libmpf_d3dim_runtime.a",
            ] {
                assert!(!link.contains(forbidden), "{forbidden}: {link}");
            }
            let lane = RUNTIME.artifacts(root, Target::I686);
            assert_eq!(lane, root.join("target/d3dim-runtime/i686"));
            let manifest = RUNTIME.manifest(Target::I686);
            assert!(manifest.contains("name = \"mpf-d3dim-runtime\""));
            assert!(manifest.contains("[workspace]"));
            assert!(manifest.contains("panic = \"abort\""));
            assert!(manifest.contains("crates/mpf-d3dim-runtime/src/lib.rs"));
            assert!(!manifest.contains("workspace = true"));
            for (_, command) in &steps {
                assert_eq!(command.get_program(), "/usr/bin/timeout");
                assert_eq!(command.get_current_dir(), Some(root));
                for key in ["HOME", "CARGO_HOME", "TMPDIR", "XDG_CACHE_HOME"] {
                    let value = command
                        .get_envs()
                        .find(|(name, _)| *name == key)
                        .unwrap()
                        .1
                        .unwrap();
                    assert!(Path::new(value).starts_with(&lane));
                }
            }
        }
        assert!(build_steps(
            root,
            "cargo",
            Path::new("/toolchain"),
            BuildOptions {
                target: Target::X86_64,
                build_std: false,
            },
            &stage
        )
        .is_err());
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
        assert_eq!(bytes.len(), RESOURCE_SIZE);
        bytes
    }

    fn resource_object_fixture() -> Vec<u8> {
        let mut bytes = vec![0; 60];
        put16(&mut bytes, 0, 0x14c);
        put16(&mut bytes, 2, 1);
        put16(&mut bytes, 18, 0x104);
        bytes[20..28].copy_from_slice(b".rsrc\0\0\0");
        put32(&mut bytes, 36, RESOURCE_SIZE as u32);
        put32(&mut bytes, 40, 60);
        put32(&mut bytes, 44, (60 + RESOURCE_SIZE) as u32);
        put16(&mut bytes, 52, 1);
        put32(&mut bytes, 56, 0x4030_0040);
        bytes.extend(resource_fixture(0, true));
        bytes.extend(72u32.to_le_bytes());
        bytes.extend(0u32.to_le_bytes());
        bytes.extend(7u16.to_le_bytes());
        // Preserve the real windres symbol table and string-table trailer.
        let symbol_table = bytes.len() as u32;
        put32(&mut bytes, 8, symbol_table);
        put32(&mut bytes, 12, 1);
        bytes.resize(bytes.len() + 18, 0);
        bytes.extend(4u32.to_le_bytes());
        assert_eq!(bytes.len(), 1116);
        bytes
    }

    // Independent PE fixture: text raw 0x400..0x1c00 -> RVA 0x1000;
    // data raw 0x1c00..0x3400 -> RVA 0x3000; reloc raw 0x3400..0x3600 -> RVA 0x5000.
    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0; 0x3600];
        bytes[..2].copy_from_slice(b"MZ");
        put32(&mut bytes, 0x3c, 0x80);
        bytes[0x80..0x84].copy_from_slice(b"PE\0\0");
        put16(&mut bytes, 0x84, 0x14c);
        put16(&mut bytes, 0x86, 3);
        put16(&mut bytes, 0x94, 224);
        put16(&mut bytes, 0x96, 0x2002);
        put16(&mut bytes, OPTIONAL, 0x10b);
        for (offset, value) in [
            (16, ENTRY_RVA),
            (28, IMAGE_BASE),
            (32, 4096),
            (36, 512),
            (56, 0x6000),
            (60, 0x400),
        ] {
            put32(&mut bytes, OPTIONAL + offset, value);
        }
        put16(&mut bytes, OPTIONAL + 40, 4);
        put16(&mut bytes, OPTIONAL + 48, 6);
        put16(&mut bytes, OPTIONAL + 68, 3);
        put16(&mut bytes, OPTIONAL + 70, 0x140);
        put32(&mut bytes, DIRECTORY - 4, 16);
        for (index, address, size) in [
            (0, rva(0), 0x400),
            (1, rva(IMPORT_OFF), 40),
            (2, rva(RESOURCE_OFF), RESOURCE_SIZE as u32),
            (5, RELOC_RVA, 24),
            (12, rva(IAT_OFF), 12),
        ] {
            put32(&mut bytes, DIRECTORY + index * 8, address);
            put32(&mut bytes, DIRECTORY + index * 8 + 4, size);
        }
        for (index, section_rva, section_raw, virtual_size, raw_size, flags) in [
            (0, TEXT_RVA, TEXT_RAW, 0x1800, 0x1800, 0x6000_0020),
            (1, DATA_RVA, DATA_RAW, 0x1800, 0x1800, 0x4000_0040),
            (2, RELOC_RVA, RELOC_RAW, 24, 0x200, 0x4200_0040),
        ] {
            let header = SECTION_TABLE + index * 40;
            for (offset, value) in [
                (8, virtual_size),
                (12, section_rva),
                (16, raw_size),
                (20, section_raw as u32),
                (36, flags),
            ] {
                put32(&mut bytes, header + offset, value);
            }
        }
        bytes[SECTION_TABLE..SECTION_TABLE + 8].copy_from_slice(b".text\0\0\0");
        bytes[SECTION_TABLE + 40..SECTION_TABLE + 48].copy_from_slice(b".data\0\0\0");
        bytes[SECTION_TABLE + 80..SECTION_TABLE + 88].copy_from_slice(b".reloc\0\0");
        for (index, page, offset) in [
            (0, TEXT_RVA, ENTRY_RVA + 10 - TEXT_RVA),
            (1, DATA_RVA, REFERENCE_OFF as u32),
        ] {
            let block = RELOC_RAW + index * 12;
            put32(&mut bytes, block, page);
            put32(&mut bytes, block + 4, 12);
            put16(&mut bytes, block + 8, 0x3000u16 | offset as u16);
            put16(&mut bytes, block + 10, 0);
        }
        for (offset, value) in [
            (12, rva(MODULE_OFF)),
            (16, 1),
            (20, EXPORTS.len() as u32),
            (24, EXPORTS.len() as u32),
            (28, rva(EAT_OFF)),
            (32, rva(NAMES_OFF)),
            (36, rva(ORDINALS_OFF)),
        ] {
            put32(&mut bytes, raw(0) + offset, value);
        }
        string(&mut bytes, raw(MODULE_OFF), "d3dim.dll");
        let named_ordinals = named_ordinals();
        for (index, name) in EXPORTS.iter().enumerate() {
            let name_index = named_ordinals
                .iter()
                .position(|ordinal| *ordinal == index)
                .unwrap();
            let function_name = function_name_offset(index);
            put32(&mut bytes, raw(EAT_OFF) + index * 4, stub_rva(index));
            put32(
                &mut bytes,
                raw(NAMES_OFF) + name_index * 4,
                rva(function_name),
            );
            put16(&mut bytes, raw(ORDINALS_OFF) + name_index * 2, index as u16);
            string(&mut bytes, raw(function_name), name);
            let stub = stub_raw(index);
            let begin = stub_rva(index);
            bytes[stub..stub + 11]
                .copy_from_slice(&[0x83, 0xe4, 0xf0, 0x83, 0xec, 16, 0xe8, 12, 0, 0, 0]);
            for (offset, target_rva) in [
                (11, rva(MODULE_OFF)),
                (15, rva(function_name)),
                (19, rva(IAT_OFF) + 4),
            ] {
                put32(
                    &mut bytes,
                    stub + offset,
                    target_rva.wrapping_sub(begin + 11),
                );
            }
            bytes[stub + 23..stub + 69].copy_from_slice(&[
                0x59, 0x8b, 0x01, 0x01, 0xc8, 0x89, 0x04, 0x24, 0x8b, 0x41, 4, 0x01, 0xc8, 0x89,
                0x44, 0x24, 4, 0x8b, 0x41, 8, 0x01, 0xc8, 0x89, 0x44, 0x24, 8, 0x8b, 0x54, 0x24, 8,
                0x89, 0xe0, 0x50, 0x6a, 2, 0x6a, 1, 0x68, 0, 1, 0, 0x80, 0xff, 0x12, 0xeb, 0xec,
            ]);
        }
        assert!(function_name_offset(12) + EXPORTS[12].len() < IMPORT_OFF);
        bytes[ENTRY_RAW..ENTRY_RAW + 9]
            .copy_from_slice(&[0x55, 0x89, 0xe5, 0x83, 0x7d, 0x0c, 1, 0x75, 0x0a]);
        bytes[ENTRY_RAW + 9] = 0xa1;
        put32(&mut bytes, ENTRY_RAW + 10, IMAGE_BASE + rva(REFERENCE_OFF));
        bytes[ENTRY_RAW + 14..ENTRY_RAW + 19].copy_from_slice(&[0xff, 0x75, 0x08, 0xff, 0x10]);
        bytes[ENTRY_RAW + 19..ENTRY_RAW + 28]
            .copy_from_slice(&[0xb8, 1, 0, 0, 0, 0x5d, 0xc2, 0x0c, 0]);
        put32(&mut bytes, raw(REFERENCE_OFF), IMAGE_BASE + rva(IAT_OFF));
        for (offset, value) in [
            (0, rva(LOOKUP_OFF)),
            (12, rva(KERNEL_OFF)),
            (16, rva(IAT_OFF)),
        ] {
            put32(&mut bytes, raw(IMPORT_OFF) + offset, value);
        }
        for table in [LOOKUP_OFF, IAT_OFF] {
            put32(&mut bytes, raw(table), rva(DISABLE_HINT_OFF));
            put32(&mut bytes, raw(table) + 4, rva(RAISE_HINT_OFF));
        }
        string(&mut bytes, raw(KERNEL_OFF), "kernel32.dll");
        string(
            &mut bytes,
            raw(DISABLE_HINT_OFF) + 2,
            "DisableThreadLibraryCalls",
        );
        string(&mut bytes, raw(RAISE_HINT_OFF) + 2, "RaiseException");
        let resource = resource_fixture(rva(RESOURCE_OFF), false);
        bytes[raw(RESOURCE_OFF)..raw(RESOURCE_OFF) + resource.len()].copy_from_slice(&resource);
        bytes
    }

    #[test]
    fn validates_exact_headers_exports_imports_entry_and_no_builtin_marker() {
        let good = fixture();
        validate_image(&good).unwrap();
        for (offset, value) in [
            (0x84, 0x8664),
            (OPTIONAL, 0x20b),
            (OPTIONAL + 40, 1),
            (OPTIONAL + 48, 4),
            (OPTIONAL + 68, 1),
        ] {
            let mut bad = good.clone();
            put16(&mut bad, offset, value);
            assert!(validate_image(&bad).is_err(), "{offset:x}={value:x}");
        }
        for (offset, value) in [
            (0x3c, u32::MAX),
            (0x88, 1),
            (OPTIONAL + 16, 0),
            (OPTIONAL + 32, 512),
            (OPTIONAL + 36, 4096),
            (DIRECTORY - 4, 15),
            (raw(0) + 16, 2),
            (raw(0) + 20, 12),
            (raw(0) + 24, 14),
            (raw(EAT_OFF), 0),
            (raw(NAMES_OFF), u32::MAX),
            (raw(IMPORT_OFF) + 4, 1),
            (raw(IMPORT_OFF) + 12, 1),
            (raw(IAT_OFF), 0),
            (DIRECTORY + 12 * 8 + 4, 8),
        ] {
            let mut bad = good.clone();
            put32(&mut bad, offset, value);
            assert!(validate_image(&bad).is_err(), "{offset:x}={value:x}");
        }
        for index in (0..16).filter(|index| !matches!(index, 0 | 1 | 2 | 5 | 12)) {
            let mut bad = good.clone();
            put32(&mut bad, DIRECTORY + index * 8, rva(0));
            put32(&mut bad, DIRECTORY + index * 8 + 4, 8);
            assert!(validate_image(&bad).is_err(), "directory {index}");
        }
        for (offset, name) in [
            (MODULE_OFF, "other.dll"),
            (FUNCTION_NAMES_OFF, "d3DFree"),
            (KERNEL_OFF, "ntdll.dll"),
            (DISABLE_HINT_OFF + 2, "OtherThreadLibraryCalls"),
            (RAISE_HINT_OFF + 2, "OtherException"),
        ] {
            let mut bad = good.clone();
            string(&mut bad, raw(offset), name);
            assert!(validate_image(&bad).is_err(), "{name}");
        }
        for table in [LOOKUP_OFF, IAT_OFF] {
            let mut extra = good.clone();
            put32(&mut extra, raw(table) + 8, rva(RAISE_HINT_OFF));
            assert!(validate_image(&extra).is_err());
        }
        for marker in ["Wine builtin DLL", "Wine placeholder DLL"] {
            let mut marked = good.clone();
            string(&mut marked, 0x40, marker);
            assert!(validate_image(&marked).is_err());
        }
        for end in [0, 1, 63, 0x80, OPTIONAL, 0x400, good.len() - 1] {
            assert!(validate_image(&good[..end]).is_err());
        }
        let mut no_lookup = good.clone();
        put32(&mut no_lookup, raw(IMPORT_OFF), 0);
        validate_image(&no_lookup).unwrap();
    }

    #[test]
    fn ordinary_characteristics_and_checksum_are_exact_and_preserved() {
        assert_eq!(0x140 & 0x10, 0);
        for with_checksum in [false, true] {
            let mut good = fixture();
            if with_checksum {
                let checksum = pe_checksum(&good, OPTIONAL + 64);
                put32(&mut good, OPTIONAL + 64, checksum);
            }
            validate_image(&good).unwrap();
            for flags in [0, 0x10, 0x150, 0x100, 0x40, 0x140 | 0x20, 0x140 | 0x8000] {
                let mut bad = good.clone();
                put16(&mut bad, OPTIONAL + 70, flags);
                if with_checksum {
                    let checksum = pe_checksum(&bad, OPTIONAL + 64);
                    put32(&mut bad, OPTIONAL + 64, checksum);
                }
                assert!(validate_image(&bad).is_err(), "{flags:x}");
            }
            let root = TestRoot::new();
            let lane = prepare_lane(root.path()).unwrap();
            let pending = lane.join("linked.dll");
            let destination = lane.join("d3dim.dll");
            fs::write(&pending, &good).unwrap();
            install_image(&pending, &destination).unwrap();
            assert_eq!(fs::read(&pending).unwrap(), good);
            assert_eq!(fs::read(&destination).unwrap(), good);
            let mut corrupt = good.clone();
            let checksum = u32_at(&good, OPTIONAL + 64).unwrap();
            put32(&mut corrupt, OPTIONAL + 64, checksum.wrapping_add(1));
            assert!(validate_image(&corrupt).is_err());
        }
    }

    #[test]
    fn sorted_name_table_preserves_spec_ordinals_and_rejects_renumbering() {
        assert_eq!(
            named_ordinals(),
            vec![0, 1, 2, 3, 4, 5, 6, 7, 9, 8, 10, 11, 12]
        );
        let mut sorted = EXPORTS;
        sorted.sort_unstable();
        assert_ne!(EXPORTS, sorted);
        assert_eq!(sorted[8], "FlushD3DDevices");
        assert_eq!(sorted[9], "FlushD3DDevices2");
        let good = fixture();
        validate_image(&good).unwrap();
        assert_eq!(u16_at(&good, raw(ORDINALS_OFF) + 8 * 2), Some(9));
        assert_eq!(u16_at(&good, raw(ORDINALS_OFF) + 9 * 2), Some(8));
        assert_eq!(
            u32_at(&good, raw(NAMES_OFF) + 8 * 4),
            Some(rva(function_name_offset(9)))
        );
        assert_eq!(
            u32_at(&good, raw(NAMES_OFF) + 9 * 4),
            Some(rva(function_name_offset(8)))
        );
        let definition = include_str!("../../crates/mpf-d3dim-runtime/d3dim-i686.def");
        // Pinned from Wine 9f8c4ae4d35c7ff4153267aba9618c026f5f5583.
        let spec = include_str!("d3dim_dll_fixtures/d3dim.spec");
        let spec_names: Vec<_> = spec
            .lines()
            .map(|line| line.strip_prefix("@ stub ").unwrap())
            .collect();
        assert_eq!(spec_names, EXPORTS);
        let rows: Vec<_> = definition.lines().skip(2).map(str::trim).collect();
        assert_eq!(rows.len(), 13);
        for (index, (row, name)) in rows.iter().zip(EXPORTS).enumerate() {
            assert_eq!(*row, format!("{name}=mpf_{name} @{}", index + 1));
        }
        assert_eq!(rows[8], "FlushD3DDevices2=mpf_FlushD3DDevices2 @9");
        assert_eq!(rows[9], "FlushD3DDevices=mpf_FlushD3DDevices @10");

        let mut renumbered = good.clone();
        put16(&mut renumbered, raw(ORDINALS_OFF) + 8 * 2, 8);
        put16(&mut renumbered, raw(ORDINALS_OFF) + 9 * 2, 9);
        assert!(validate_image(&renumbered).is_err());
        let mut unsorted = good.clone();
        for offset in [NAMES_OFF, ORDINALS_OFF] {
            let width = if offset == NAMES_OFF { 4 } else { 2 };
            let first = raw(offset) + 8 * width;
            let second = raw(offset) + 9 * width;
            for byte in 0..width {
                unsorted.swap(first + byte, second + byte);
            }
        }
        assert!(validate_image(&unsorted).is_err());
        let mut swapped_code = good.clone();
        let ninth = u32_at(&good, raw(EAT_OFF) + 8 * 4).unwrap();
        put32(
            &mut swapped_code,
            raw(EAT_OFF) + 8 * 4,
            u32_at(&good, raw(EAT_OFF) + 9 * 4).unwrap(),
        );
        put32(&mut swapped_code, raw(EAT_OFF) + 9 * 4, ninth);
        assert!(validate_image(&swapped_code).is_err());
    }

    #[test]
    fn all_13_exports_are_exact_persistent_retry_stubs_not_forwarders() {
        let good = fixture();
        for index in 0..EXPORTS.len() {
            let mut forwarder = good.clone();
            put32(&mut forwarder, raw(EAT_OFF) + index * 4, rva(RESOURCE_OFF));
            assert!(validate_image(&forwarder).is_err());
            let mut returning = good.clone();
            returning[stub_raw(index)] = 0xc3;
            assert!(validate_image(&returning).is_err());
            let mut wrong_name = good.clone();
            wrong_name[raw(function_name_offset(index))] ^= 0x20;
            assert!(validate_image(&wrong_name).is_err());
            for offset in [0, 6, 7, 11, 15, 19, 23, 25, 50, 57, 59, 61, 65, 66, 67, 68] {
                let mut bad = good.clone();
                bad[stub_raw(index) + offset] ^= 1;
                assert!(validate_image(&bad).is_err(), "stub {index} byte {offset}");
            }
        }
        let mut duplicate = good.clone();
        string(&mut duplicate, raw(DUPLICATE_MODULE_OFF), "d3dim.dll");
        put32(
            &mut duplicate,
            TEXT_RAW + 11,
            rva(DUPLICATE_MODULE_OFF).wrapping_sub(stub_rva(0) + 11),
        );
        assert!(validate_image(&duplicate).is_err());
        let mut wrong_raise = good.clone();
        put32(
            &mut wrong_raise,
            TEXT_RAW + 19,
            rva(IAT_OFF).wrapping_sub(stub_rva(0) + 11),
        );
        assert!(validate_image(&wrong_raise).is_err());
    }

    #[test]
    fn entry_is_attach_only_disable_then_true_with_stdcall_cleanup() {
        let good = fixture();
        for offset in 0..28 {
            let mut bad = good.clone();
            bad[ENTRY_RAW + offset] ^= 1;
            assert!(validate_image(&bad).is_err(), "entry byte {offset}");
        }
        let mut wrong_reference = good.clone();
        put32(
            &mut wrong_reference,
            raw(REFERENCE_OFF),
            IMAGE_BASE + rva(IAT_OFF) + 4,
        );
        assert!(validate_image(&wrong_reference).is_err());
        let mut wrong_entry = good.clone();
        put32(&mut wrong_entry, OPTIONAL + 16, stub_rva(0));
        assert!(validate_image(&wrong_entry).is_err());
        let mut non_executable = good.clone();
        put32(&mut non_executable, SECTION_TABLE + 36, 0x4000_0040);
        assert!(validate_image(&non_executable).is_err());
    }

    #[test]
    fn base_relocations_are_well_formed_and_cover_absolute_entry_addresses() {
        let good = fixture();
        validate_image(&good).unwrap();

        let mut stripped = good.clone();
        put16(&mut stripped, 0x96, 0x2003);
        assert_eq!(u16_at(&stripped, 0x94), Some(224));
        assert_eq!(u16_at(&stripped, OPTIONAL), Some(0x10b));
        assert!(validate_image(&stripped).is_err());

        for (address, size) in [(0, 0), (0, 24), (RELOC_RVA, 0)] {
            let mut removed = good.clone();
            put32(&mut removed, DIRECTORY + 5 * 8, address);
            put32(&mut removed, DIRECTORY + 5 * 8 + 4, size);
            assert!(validate_image(&removed).is_err());
        }
        // Removing either the A1 operand fixup or its referenced IAT-pointer fixup
        // must fail even though the other block and all code bytes remain intact.
        for offset in [RELOC_RAW + 8, RELOC_RAW + 20] {
            let mut missing = good.clone();
            put16(&mut missing, offset, 0);
            assert!(validate_image(&missing).is_err(), "relocation {offset:x}");
        }
        for size in [0, 4, 7, 10, 13, 25, u32::MAX] {
            let mut bad = good.clone();
            put32(&mut bad, RELOC_RAW + 4, size);
            assert!(validate_image(&bad).is_err(), "block size {size:x}");
        }
        let mut unaligned_page = good.clone();
        put32(&mut unaligned_page, RELOC_RAW, TEXT_RVA + 1);
        assert!(validate_image(&unaligned_page).is_err());
        let mut wrong_type = good.clone();
        put16(&mut wrong_type, RELOC_RAW + 8, 0x180a);
        assert!(validate_image(&wrong_type).is_err());
        let mut unmapped_target = good.clone();
        put32(&mut unmapped_target, RELOC_RAW + 12, 0x9000);
        assert!(validate_image(&unmapped_target).is_err());
        let mut truncated = good.clone();
        put32(&mut truncated, DIRECTORY + 5 * 8 + 4, 23);
        assert!(validate_image(&truncated).is_err());

        // Relocation coverage is a required subset, not an exact inventory: a
        // real additional absolute data address may have its own HIGHLOW fixup.
        let mut extra = good.clone();
        let extra_offset = REFERENCE_OFF + 0x10;
        put32(
            &mut extra,
            raw(extra_offset),
            IMAGE_BASE + rva(extra_offset),
        );
        put16(&mut extra, RELOC_RAW + 22, 0x3000u16 | extra_offset as u16);
        validate_image(&extra).unwrap();
    }

    #[test]
    fn resource_compilation_normalizes_only_three_wrc_container_types() {
        assert_eq!(VERSION_SIZE, 936);
        assert_eq!(VERSION_END, 1024);
        assert_eq!(RESOURCE_SIZE, 1024);
        let normalized = version_bytes(false);
        let windres = version_bytes(true);
        assert_eq!(normalized.len(), VERSION_SIZE);
        assert_eq!(windres.len(), VERSION_SIZE);
        let fingerprint = |bytes: &[u8]| {
            bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| {
                (hash ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3)
            })
        };
        assert_eq!(fingerprint(&normalized), 0xf3b1_87d7_298e_6f94);
        assert_eq!(fingerprint(&windres), 0x5a14_ec4d_abee_9c81);
        for (offset, expected) in [
            (40, 0xfeef04bd),
            (44, 0x10000),
            (48, 0x0005_0003),
            (52, 0x0884_000e),
            (56, 0x0005_0003),
            (60, 0x0884_000e),
            (64, 0x3f),
            (68, 0),
            (72, 0x40004),
            (76, 2),
        ] {
            assert_eq!(u32_at(&normalized, offset), Some(expected));
        }
        for (offset, length) in [(0, 936), (92, 776), (128, 740), (868, 68), (900, 36)] {
            assert_eq!(u16_at(&normalized, offset), Some(length));
            assert_eq!(u16_at(&windres, offset), Some(length));
        }
        for offset in NORMALIZE_OFFSETS {
            assert_eq!(u16_at(&normalized, offset), Some(0));
            assert_eq!(u16_at(&windres, offset), Some(1));
        }
        assert_eq!(u16_at(&normalized, 2), Some(52));
        assert_eq!(u16_at(&normalized, 902), Some(4));
        assert_eq!(&normalized[932..936], &[0x09, 0x04, 0xb0, 0x04]);

        let original = resource_object_fixture();
        let mut object = original.clone();
        normalize_resource(&mut object).unwrap();
        assert_eq!(&object[60 + 88..60 + VERSION_END], &normalized);
        let changed: Vec<_> = original
            .iter()
            .zip(&object)
            .enumerate()
            .filter(|(_, (before, after))| before != after)
            .collect();
        assert_eq!(
            changed
                .iter()
                .map(|(offset, _)| *offset)
                .collect::<Vec<_>>(),
            [244, 280, 1020]
        );
        assert!(changed
            .iter()
            .all(|(_, (before, after))| (**before, **after) == (1, 0)));
        assert_eq!(&object[1084..], &original[1084..]);

        let relocation = 60 + RESOURCE_SIZE;
        for offset in [
            0,
            2,
            4,
            16,
            20,
            28,
            36,
            40,
            44,
            48,
            52,
            54,
            56,
            relocation,
            relocation + 4,
            relocation + 8,
        ] {
            let mut bad = original.clone();
            bad[offset] ^= 1;
            let before = bad.clone();
            assert!(
                normalize_resource(&mut bad).is_err(),
                "object byte {offset:x}"
            );
            assert_eq!(bad, before);
        }
        for offset in 0..RESOURCE_SIZE {
            let mut bad = original.clone();
            bad[60 + offset] ^= 1;
            let before = bad.clone();
            assert!(
                normalize_resource(&mut bad).is_err(),
                "resource byte {offset:x}"
            );
            assert_eq!(bad, before);
        }
    }

    #[test]
    fn resource_audit_requires_one_neutral_identity_and_every_payload_byte() {
        let good = fixture();
        for offset in 0..RESOURCE_SIZE {
            let mut bad = good.clone();
            bad[raw(RESOURCE_OFF) + offset] ^= 1;
            assert!(validate_image(&bad).is_err(), "resource byte {offset:x}");
        }
        for (address, size) in [
            (0, 0),
            (rva(RESOURCE_OFF), 1),
            (rva(RESOURCE_OFF), RESOURCE_SIZE as u32 - 1),
            (rva(RESOURCE_OFF), RESOURCE_SIZE as u32 + 1),
            (0xffff_fff0, RESOURCE_SIZE as u32),
        ] {
            let mut bad = good.clone();
            put32(&mut bad, DIRECTORY + 16, address);
            put32(&mut bad, DIRECTORY + 20, size);
            assert!(validate_image(&bad).is_err());
        }
        let mut unnormalized = good.clone();
        unnormalized[raw(RESOURCE_OFF)..raw(RESOURCE_OFF) + RESOURCE_SIZE]
            .copy_from_slice(&resource_fixture(rva(RESOURCE_OFF), true));
        assert!(validate_image(&unnormalized).is_err());
    }

    #[test]
    fn page_geometry_rejects_overlapping_or_unbacked_mappings() {
        let good = fixture();
        for (offset, value) in [
            (OPTIONAL + 56, 0),
            (OPTIONAL + 56, 0x2000),
            (OPTIONAL + 56, 0x5001),
            (OPTIONAL + 60, 0),
            (OPTIONAL + 60, 0x100),
            (OPTIONAL + 60, 0x401),
            (OPTIONAL + 60, 0x1000),
            (SECTION_TABLE + 8, 0x2001),
            (SECTION_TABLE + 48, u32::MAX),
            (SECTION_TABLE + 12, 0xffff_f000),
            (SECTION_TABLE + 16, 0x400),
            (SECTION_TABLE + 20, 0x200),
            (SECTION_TABLE + 40 + 12, 0x1000),
            (SECTION_TABLE + 40 + 16, 0x400),
            (SECTION_TABLE + 40 + 20, 0x400),
            (DIRECTORY + 8 + 4, 0x2000),
        ] {
            let mut bad = good.clone();
            put32(&mut bad, offset, value);
            assert!(validate_image(&bad).is_err(), "{offset:x}={value:x}");
        }
        let mut compact_headers = good.clone();
        put32(&mut compact_headers, OPTIONAL + 60, 0x200);
        validate_image(&compact_headers).unwrap();
    }

    struct TestRoot(BuildDir);

    impl TestRoot {
        fn new() -> Self {
            let root = option_env!("CARGO_MANIFEST_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| std::env::current_dir().unwrap());
            let root = if root.file_name().is_some_and(|name| name == "xtask") {
                root.parent().unwrap().to_path_buf()
            } else {
                root
            };
            let work = root.join("target/d3dim-runtime-work");
            ensure_output_directory(&work).unwrap();
            let root = Self(BuildDir::new_named(&work, "d3dim-test").unwrap());
            let runtime = root.path().join("crates/mpf-d3dim-runtime");
            ensure_output_directory(&runtime.join("src")).unwrap();
            for name in ["Cargo.toml", "src/lib.rs", DEFINITION, "d3dim.rc"] {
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
            "crates/mpf-d3dim-runtime",
            "crates/mpf-d3dim-runtime/src",
            "crates/mpf-d3dim-runtime/src/lib.rs",
            "crates/mpf-d3dim-runtime/Cargo.toml",
            "crates/mpf-d3dim-runtime/d3dim-i686.def",
            "crates/mpf-d3dim-runtime/d3dim.rc",
            "target",
            "target/d3dim-runtime",
            "target/d3dim-runtime/i686",
            "target/d3dim-runtime/i686/package",
            "target/d3dim-runtime/i686/build",
            "target/d3dim-runtime/i686/cargo-home",
            "target/d3dim-runtime/i686/tmp",
            "target/d3dim-runtime/i686/home",
            "target/d3dim-runtime/i686/xdg",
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
            let error = build_with_options(root.path(), "cargo", options(false)).unwrap_err();
            assert!(
                error.contains("symlinks are forbidden"),
                "{component}: {error}"
            );
            assert!(fs::read_dir(&outside).unwrap().next().is_none());
        }
    }

    #[cfg(unix)]
    #[test]
    fn rejects_nested_symlinks_hardlinked_inputs_and_unsafe_destinations() {
        use std::os::unix::fs::symlink;
        for directory in ["build/nested", "cargo-home/registry", "package"] {
            let root = TestRoot::new();
            let parent = root
                .path()
                .join("target/d3dim-runtime/i686")
                .join(directory);
            ensure_output_directory(&parent).unwrap();
            let victim = root.path().join("victim");
            fs::write(&victim, b"unchanged").unwrap();
            symlink(&victim, parent.join("alias")).unwrap();
            assert!(build_with_options(root.path(), "cargo", options(false))
                .unwrap_err()
                .contains("symlinks are forbidden"));
            assert_eq!(fs::read(victim).unwrap(), b"unchanged");
        }
        for name in ["Cargo.toml", "src/lib.rs", DEFINITION, "d3dim.rc"] {
            let root = TestRoot::new();
            let source = root.path().join("crates/mpf-d3dim-runtime").join(name);
            fs::hard_link(&source, root.path().join("input-alias")).unwrap();
            assert!(
                build_with_options(root.path(), "cargo", options(false))
                    .unwrap_err()
                    .contains("hard-linked"),
                "{name}"
            );
        }
        for hard_link in [false, true] {
            let root = TestRoot::new();
            let lane = prepare_lane(root.path()).unwrap();
            let victim = root.path().join("victim");
            fs::write(&victim, b"unchanged").unwrap();
            let destination = lane.join("d3dim.dll");
            if hard_link {
                fs::hard_link(&victim, &destination).unwrap();
            } else {
                symlink(&victim, &destination).unwrap();
            }
            assert!(build_with_options(root.path(), "cargo", options(false)).is_err());
            let pending = lane.join("pending.dll");
            fs::write(&pending, fixture()).unwrap();
            assert!(install_image(&pending, &destination).is_err());
            assert_eq!(fs::read(victim).unwrap(), b"unchanged");
            assert!(pending.exists());
        }
    }

    #[cfg(unix)]
    #[test]
    fn cargo_outputs_are_detached_without_touching_external_hardlinks() {
        use std::os::unix::fs::{symlink, MetadataExt};
        let root = TestRoot::new();
        let lane = prepare_lane(root.path()).unwrap();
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
            prepare_lane(root.path()).unwrap();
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
            fs::remove_file(&alias).unwrap();
        }
        let stage = BuildDir::new_named(&lane, "d3dim-test-stage").unwrap();
        let copy = stage.path.join("archive.a");
        let link = stage.path.join("symlink.a");
        symlink(&sentinel, &link).unwrap();
        assert!(copy_regular_output(&link, &copy).is_err());
        assert!(!copy.exists());
        fs::hard_link(&sentinel, &copy).unwrap();
        assert!(copy_regular_output(&sentinel, &copy).is_err());
        assert_eq!(fs::read(sentinel).unwrap(), b"untouched sentinel");
    }

    #[cfg(unix)]
    #[test]
    fn validated_staging_is_exclusive_and_never_follows_existing_aliases() {
        use std::os::unix::fs::{symlink, MetadataExt};
        for hard_link in [false, true] {
            let root = TestRoot::new();
            let lane = prepare_lane(root.path()).unwrap();
            let sentinel = root.path().join("sentinel");
            fs::write(&sentinel, b"unchanged").unwrap();
            let original = fs::metadata(&sentinel).unwrap();
            let validated = lane.join("validated.dll");
            if hard_link {
                fs::hard_link(&sentinel, &validated).unwrap();
            } else {
                symlink(&sentinel, &validated).unwrap();
            }
            let pending = lane.join("linked.dll");
            let image = fixture();
            fs::write(&pending, &image).unwrap();
            let destination = lane.join("d3dim.dll");
            fs::write(&destination, b"old image").unwrap();
            assert!(install_image(&pending, &destination).is_err());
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

    #[test]
    fn validates_before_atomic_install_preserving_old_image_on_failure() {
        let root = TestRoot::new();
        let lane = prepare_lane(root.path()).unwrap();
        let pending = lane.join("pending.dll");
        let destination = lane.join("d3dim.dll");
        fs::write(&destination, b"old image").unwrap();
        let mut flagged = fixture();
        put16(&mut flagged, OPTIONAL + 70, 0x150);
        let checksum = pe_checksum(&flagged, OPTIONAL + 64);
        put32(&mut flagged, OPTIONAL + 64, checksum);
        for bad in [b"not PE".to_vec(), flagged] {
            fs::write(&pending, &bad).unwrap();
            assert!(install_image(&pending, &destination).is_err());
            assert_eq!(fs::read(&destination).unwrap(), b"old image");
            assert_eq!(fs::read(&pending).unwrap(), bad);
            assert!(!lane.join("validated.dll").exists());
        }
        let image = fixture();
        fs::write(&pending, &image).unwrap();
        install_image(&pending, &destination).unwrap();
        assert_eq!(fs::read(&destination).unwrap(), image);
        assert_eq!(fs::read(&pending).unwrap(), image);
        assert!(!lane.join("validated.dll").exists());
    }
}
