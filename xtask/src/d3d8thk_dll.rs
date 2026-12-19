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
const RUNTIME: Runtime = Runtime { name: "d3d8thk" };
// Ordinals follow the pinned spec; sorting PE names must not renumber exports.
const EXPORTS: [&str; 56] = [
    "OsThunkD3dContextCreate",
    "OsThunkD3dContextDestroy",
    "OsThunkD3dContextDestroyAll",
    "OsThunkD3dDrawPrimitives2",
    "OsThunkD3dValidateTextureStageState",
    "OsThunkDdAddAttachedSurface",
    "OsThunkDdAlphaBlt",
    "OsThunkDdAttachSurface",
    "OsThunkDdBeginMoCompFrame",
    "OsThunkDdBlt",
    "OsThunkDdCanCreateD3DBuffer",
    "OsThunkDdCanCreateSurface",
    "OsThunkDdColorControl",
    "OsThunkDdCreateD3DBuffer",
    "OsThunkDdCreateDirectDrawObject",
    "OsThunkDdCreateMoComp",
    "OsThunkDdCreateSurface",
    "OsThunkDdCreateSurfaceEx",
    "OsThunkDdCreateSurfaceObject",
    "OsThunkDdDeleteDirectDrawObject",
    "OsThunkDdDeleteSurfaceObject",
    "OsThunkDdDestroyD3DBuffer",
    "OsThunkDdDestroyMoComp",
    "OsThunkDdDestroySurface",
    "OsThunkDdEndMoCompFrame",
    "OsThunkDdFlip",
    "OsThunkDdFlipToGDISurface",
    "OsThunkDdGetAvailDriverMemory",
    "OsThunkDdGetBltStatus",
    "OsThunkDdGetDC",
    "OsThunkDdGetDriverInfo",
    "OsThunkDdGetDriverState",
    "OsThunkDdGetDxHandle",
    "OsThunkDdGetFlipStatus",
    "OsThunkDdGetInternalMoCompInfo",
    "OsThunkDdGetMoCompBuffInfo",
    "OsThunkDdGetMoCompFormats",
    "OsThunkDdGetMoCompGuids",
    "OsThunkDdGetScanLine",
    "OsThunkDdLock",
    "OsThunkDdLockD3D",
    "OsThunkDdQueryDirectDrawObject",
    "OsThunkDdQueryMoCompStatus",
    "OsThunkDdReenableDirectDrawObject",
    "OsThunkDdReleaseDC",
    "OsThunkDdRenderMoComp",
    "OsThunkDdResetVisrgn",
    "OsThunkDdSetColorKey",
    "OsThunkDdSetExclusiveMode",
    "OsThunkDdSetGammaRamp",
    "OsThunkDdSetOverlayPosition",
    "OsThunkDdUnattachSurface",
    "OsThunkDdUnlock",
    "OsThunkDdUnlockD3D",
    "OsThunkDdUpdateOverlay",
    "OsThunkDdWaitForVerticalBlank",
];
const IMPORTS: [&str; 2] = ["DisableThreadLibraryCalls", "RaiseException"];

pub fn parse_options(args: &[&str]) -> Result<BuildOptions> {
    parse_runtime_options(args, "d3d8thk-dll")
}

fn definition(target: Target) -> &'static str {
    match target {
        Target::X86_64 => "d3d8thk.def",
        Target::I686 => "d3d8thk-i686.def",
    }
}

/// Builds an ordinary, page-aligned native DLL, not a native-subsystem driver.
/// A fresh linked image is validated and installed without PE normalization.
/// Path checks reject pre-existing aliases, not hostile concurrent path changes.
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
    let runtime = root.join("crates/mpf-d3d8thk-runtime");
    for name in [
        "Cargo.toml",
        "src/lib.rs",
        "d3d8thk.def",
        "d3d8thk-i686.def",
        "d3d8thk.rc",
    ] {
        check_input(&runtime.join(name))?;
    }
    let artifacts = prepare_lane(&root, options.target)?;
    let destination = artifacts.join("d3d8thk.dll");
    check_file(&destination, true)?;
    let stage = BuildDir::new_named(&artifacts, "d3d8thk")?;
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
        &artifacts.join(format!("build/{triple}/release/libmpf_d3d8thk_runtime.a")),
        &stage.path.join("libmpf_d3d8thk_runtime.a"),
    )?;
    let object = stage.path.join("d3d8thk-resource.o");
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
            let replacement = BuildDir::new_named(parent, "d3d8thk-detach")?;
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
            "mpf_d3d8thk_entry",
        ),
        Target::I686 => (
            "i686-w64-mingw32-gcc",
            "i686-w64-mingw32-windres",
            "_mpf_d3d8thk_entry@12",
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
        .arg(root.join("crates/mpf-d3d8thk-runtime/d3d8thk.rc"))
        .arg("-o")
        .arg(stage.join("d3d8thk-resource.o"));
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
            root.join("crates/mpf-d3d8thk-runtime")
                .join(definition(options.target)),
        )
        .arg(stage.join("normalized-resource.o"))
        .arg(stage.join("libmpf_d3d8thk_runtime.a"))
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
        ("build Rust d3d8thk runtime", rust),
        ("compile d3d8thk version resource", resource),
        ("link d3d8thk.dll", link),
    ])
}

fn install_image(pending: &Path, destination: &Path, target: Target) -> Result<()> {
    check_input(pending)?;
    if fs::metadata(pending)
        .map_err(|error| format!("cannot stat {}: {error}", pending.display()))?
        .len()
        > 16 * 1024 * 1024
    {
        return Err("unexpectedly large d3d8thk image".into());
    }
    let bytes =
        fs::read(pending).map_err(|error| format!("cannot read {}: {error}", pending.display()))?;
    validate_image(&bytes, target)?;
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
    "unexpected d3d8thk PE contract".into()
}

// Derived from common.ver and wrc/genres.c: the installed VS_VERSION_INFO payload
// is 884 bytes; the 88-byte tree and four padding bytes occupy 976 bytes total.
const VERSION_SIZE: usize = 884;
const VERSION_END: usize = 88 + VERSION_SIZE;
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
        ("FileDescription", "Wine d3d8thk"),
        ("FileVersion", "5.3.2600.5512"),
        ("InternalName", "d3d8thk.dll"),
        ("LegalCopyright", "Copyright (c) 1993-2026 the Wine project authors (see the file AUTHORS for a complete list)"),
        ("OriginalFilename", "d3d8thk.dll"),
        ("ProductName", "Wine 11.22"),
        ("ProductVersion", "5.3.2600.5512"),
    ]
    .map(|(key, value)| version_block(key, 1, &wide(value), &[]));
    // common.ver selects 040904B0 and 0x0409,0x04b0 under _WIN32. WRC uses
    // type zero for valueless containers; windres emits type one.
    let container = u16::from(windres);
    let table = version_block("040904B0", container, &[], &strings);
    let strings = version_block("StringFileInfo", container, &[], &[table]);
    let translation = version_block("Translation", 0, &[0x09, 0x04, 0xb0, 0x04], &[]);
    let vars = version_block("VarFileInfo", container, &[], &[translation]);
    let fixed: Vec<_> = [
        0xfeef04bdu32,
        0x10000,
        0x0005_0003,
        0x0a28_1588,
        0x0005_0003,
        0x0a28_1588,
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
        || bytes
            .get(VERSION_END..)
            .is_none_or(|padding| padding.iter().any(|byte| *byte != 0))
    {
        return Err("unexpected d3d8thk version resource identity or bytes".into());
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
        return Err("unexpected d3d8thk resource COFF object".into());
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
        return Err("unexpected d3d8thk resource COFF relocation".into());
    }
    let section = bytes.get_mut(raw..end).ok_or_else(invalid_image)?;
    validate_resource_tree(section, 0, true)?;
    // After full validation, change only the three valueless container types.
    // Every child is already four-byte aligned, so no container length changes.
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

    // These are 56 source-owned fixed stubs, not a general instruction decoder.
    // Check the exact retry code, payload pointers and imported IAT slot on both ABIs.
    fn stub_code(&self, target: Target, functions: &[u8], raise_iat: u32) -> Result<()> {
        let mut module = None;
        for (function, expected) in functions.as_chunks::<4>().0.iter().zip(EXPORTS) {
            let begin = u32_at(function, 0).ok_or_else(invalid_image)?;
            let (module_rva, function_rva, iat_rva, length) = if target == Target::X86_64 {
                let code = self.data(begin, 57)?;
                if code[..7] != [0x48, 0x83, 0xec, 56, 0x48, 0x8d, 0x05]
                    || code[11..19] != [0x48, 0x89, 0x44, 0x24, 32, 0x48, 0x8d, 0x05]
                    || code[23..51]
                        != [
                            0x48, 0x89, 0x44, 0x24, 40, 0x4c, 0x8d, 0x4c, 0x24, 32, 0x41, 0xb8, 2,
                            0, 0, 0, 0xba, 1, 0, 0, 0, 0xb9, 0, 1, 0, 0x80, 0xff, 0x15,
                        ]
                    || code[55..] != [0xeb, 0xe3]
                {
                    return Err(invalid_image());
                }
                (
                    begin
                        .wrapping_add(11)
                        .wrapping_add(u32_at(code, 7).ok_or_else(invalid_image)?),
                    begin
                        .wrapping_add(23)
                        .wrapping_add(u32_at(code, 19).ok_or_else(invalid_image)?),
                    begin
                        .wrapping_add(55)
                        .wrapping_add(u32_at(code, 51).ok_or_else(invalid_image)?),
                    57,
                )
            } else {
                let code = self.data(begin, 69)?;
                if code[..11] != [0x83, 0xe4, 0xf0, 0x83, 0xec, 16, 0xe8, 12, 0, 0, 0]
                    || code[23..]
                        != [
                            0x59, 0x8b, 0x01, 0x01, 0xc8, 0x89, 0x04, 0x24, 0x8b, 0x41, 4, 0x01,
                            0xc8, 0x89, 0x44, 0x24, 4, 0x8b, 0x41, 8, 0x01, 0xc8, 0x89, 0x44, 0x24,
                            8, 0x8b, 0x54, 0x24, 8, 0x89, 0xe0, 0x50, 0x6a, 2, 0x6a, 1, 0x68, 0, 1,
                            0, 0x80, 0xff, 0x12, 0xeb, 0xec,
                        ]
                {
                    return Err(invalid_image());
                }
                let anchor = begin.checked_add(11).ok_or_else(invalid_image)?;
                (
                    anchor.wrapping_add(u32_at(code, 11).ok_or_else(invalid_image)?),
                    anchor.wrapping_add(u32_at(code, 15).ok_or_else(invalid_image)?),
                    anchor.wrapping_add(u32_at(code, 19).ok_or_else(invalid_image)?),
                    69,
                )
            };
            if !self.executable(begin.checked_add(length - 1).ok_or_else(invalid_image)?)
                || self.string(module_rva)? != "d3d8thk.dll"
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

    fn unwind(&self, rva: u32, size: u32, entry: u32, functions: &[u8]) -> Result<()> {
        // 56 complete naked stubs and the non-leaf default DllMain: 57 records.
        if !rva.is_multiple_of(4) || size != (EXPORTS.len() as u32 + 1) * 12 {
            return Err(invalid_image());
        }
        let mut starts = [0; EXPORTS.len() + 1];
        for (index, start) in starts[..EXPORTS.len()].iter_mut().enumerate() {
            *start = u32_at(functions, index * 4).ok_or_else(invalid_image)?;
        }
        starts[EXPORTS.len()] = entry;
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
                if begin.checked_add(57) != Some(end) {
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
    let (machine, magic, optional_size, directory_offset, dll_characteristics) = match target {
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
        // The pinned Makefile has no --prefer-native: bit 0x10 is forbidden.
        || u16_at(bytes, opt + 70) != Some(dll_characteristics)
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
    if image.string(u32_at(exports, 12).ok_or_else(invalid_image)?)? != "d3d8thk.dll"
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
    // PE name pointers must be sorted; their ordinals still select spec-order EAT slots.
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
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT_RAW: usize = 0x400;
    const TEXT_RVA: u32 = 0x1000;
    const DATA_RAW: usize = 0x1c00;
    const DATA_RVA: u32 = 0x3000;
    const EAT_OFF: usize = 0x28;
    const NAMES_OFF: usize = 0x108;
    const ORDINALS_OFF: usize = 0x1e8;
    const MODULE_OFF: usize = 0x258;
    const FUNCTION_NAMES_OFF: usize = 0x280;
    const IMPORT_OFF: usize = 0x800;
    const LOOKUP_OFF: usize = 0x840;
    const IAT_OFF: usize = 0x860;
    const KERNEL_OFF: usize = 0x880;
    const DISABLE_HINT_OFF: usize = 0x890;
    const RAISE_HINT_OFF: usize = 0x8c0;
    const DUPLICATE_MODULE_OFF: usize = 0x8e0;
    const UNWIND_OFF: usize = 0x900;
    const UNWIND_INFO_OFF: usize = 0xc00;
    const RESOURCE_OFF: usize = 0x1000;
    const ENTRY_RAW: usize = 0x1600;
    const ENTRY_RVA: u32 = 0x2200;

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

    fn dd(target: Target) -> usize {
        0x98 + if target == Target::X86_64 { 112 } else { 96 }
    }

    fn size_of_optional(target: Target) -> usize {
        if target == Target::X86_64 {
            240
        } else {
            224
        }
    }

    fn raw(offset: usize) -> usize {
        DATA_RAW + offset
    }

    fn rva(offset: usize) -> u32 {
        DATA_RVA + offset as u32
    }

    fn stub_spacing(target: Target) -> usize {
        if target == Target::X86_64 {
            0x40
        } else {
            0x50
        }
    }

    fn stub_raw(target: Target, index: usize) -> usize {
        TEXT_RAW + index * stub_spacing(target)
    }

    fn stub_rva(target: Target, index: usize) -> u32 {
        TEXT_RVA + (index * stub_spacing(target)) as u32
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

    #[test]
    fn options_commands_and_artifact_lanes_are_ordinary_dlls() {
        assert_eq!(parse_options(&[]).unwrap(), BuildOptions::default());
        assert_eq!(
            parse_options(&["--target", "i686-pc-windows-gnu", "--build-std"]).unwrap(),
            BuildOptions {
                target: Target::I686,
                build_std: true,
            }
        );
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
            vec!["--target", "x86_64-pc-windows-gnu", "--build-std"],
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
            assert_eq!(steps.len(), 3);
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
                "crates/mpf-d3d8thk-runtime/d3d8thk.rc",
                "target/stage/d3d8thk-resource.o",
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
                "target/stage/libmpf_d3d8thk_runtime.a",
                "target/stage/normalized-resource.o",
                definition(target),
            ] {
                assert!(link.contains(flag), "{flag}: {link}");
            }
            assert_eq!(
                link.contains("_mpf_d3d8thk_entry@12"),
                target == Target::I686
            );
            assert_eq!(
                link.contains("--disable-stdcall-fixup"),
                target == Target::I686
            );
            assert!(link.ends_with("-lkernel32"));
            for forbidden in [
                "native:",
                "prefer-native",
                "-lucrtbase",
                "-lntdll",
                "-lntoskrnl",
                "wine-builtin",
                "DllMain",
                "release/libmpf_d3d8thk_runtime.a",
            ] {
                assert!(!link.contains(forbidden));
            }
            let lane = RUNTIME.artifacts(root, target);
            assert_eq!(
                lane,
                root.join(if target == Target::I686 {
                    "target/d3d8thk-runtime/i686"
                } else {
                    "target/d3d8thk-runtime"
                })
            );
            let manifest = RUNTIME.manifest(target);
            assert!(manifest.contains("name = \"mpf-d3d8thk-runtime\""));
            assert!(manifest.contains("[workspace]"));
            assert!(manifest.contains("panic = \"abort\""));
            assert!(manifest.contains("crates/mpf-d3d8thk-runtime/src/lib.rs"));
            assert!(!manifest.contains("workspace = true"));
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

    // Independent PE fixture: text raw 0x400..0x1c00 -> RVA 0x1000;
    // data raw 0x1c00..0x3400 -> RVA 0x3000. All regions are disjoint.
    fn fixture(target: Target) -> Vec<u8> {
        let mut bytes = vec![0; 0x3400];
        bytes[..2].copy_from_slice(b"MZ");
        put32(&mut bytes, 0x3c, 0x80);
        bytes[0x80..0x84].copy_from_slice(b"PE\0\0");
        let (machine, magic, optional_size) = if target == Target::X86_64 {
            (0x8664, 0x20b, 240)
        } else {
            (0x14c, 0x10b, 224)
        };
        put16(&mut bytes, 0x84, machine);
        put16(&mut bytes, 0x86, 2);
        put16(&mut bytes, 0x94, optional_size);
        put16(&mut bytes, 0x96, 0x2002);
        let optional = 0x98;
        put16(&mut bytes, optional, magic);
        for (offset, value) in [
            (16, ENTRY_RVA),
            (32, 4096),
            (36, 512),
            (56, 0x5000),
            (60, 0x400),
        ] {
            put32(&mut bytes, optional + offset, value);
        }
        put16(&mut bytes, optional + 40, 4);
        put16(&mut bytes, optional + 48, 6);
        put16(&mut bytes, optional + 68, 3);
        put16(
            &mut bytes,
            optional + 70,
            if target == Target::X86_64 {
                0x160
            } else {
                0x140
            },
        );
        let directory = dd(target);
        put32(&mut bytes, directory - 4, 16);
        for (index, rva, size) in [
            (0, rva(0), 0x800),
            (1, rva(IMPORT_OFF), 40),
            (2, rva(RESOURCE_OFF), RESOURCE_SIZE as u32),
            (
                3,
                if target == Target::X86_64 {
                    rva(UNWIND_OFF)
                } else {
                    0
                },
                if target == Target::X86_64 {
                    (EXPORTS.len() as u32 + 1) * 12
                } else {
                    0
                },
            ),
            (
                12,
                rva(IAT_OFF),
                if target == Target::X86_64 { 24 } else { 12 },
            ),
        ] {
            put32(&mut bytes, directory + index * 8, rva);
            put32(&mut bytes, directory + index * 8 + 4, size);
        }
        for (index, section_rva, section_raw, size, flags) in [
            (0, TEXT_RVA, TEXT_RAW, 0x1800, 0x6000_0020),
            (1, DATA_RVA, DATA_RAW, 0x1800, 0x4000_0040),
        ] {
            let header = optional + size_of_optional(target) + index * 40;
            for (offset, value) in [
                (8, size),
                (12, section_rva),
                (16, size),
                (20, section_raw as u32),
                (36, flags),
            ] {
                put32(&mut bytes, header + offset, value);
            }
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
        string(&mut bytes, raw(MODULE_OFF), "d3d8thk.dll");
        let named_ordinals = named_ordinals();
        for (index, name) in EXPORTS.iter().enumerate() {
            let name_index = named_ordinals
                .iter()
                .position(|ordinal| *ordinal == index)
                .unwrap();
            let function_name = function_name_offset(index);
            put32(
                &mut bytes,
                raw(EAT_OFF) + index * 4,
                stub_rva(target, index),
            );
            put32(
                &mut bytes,
                raw(NAMES_OFF) + name_index * 4,
                rva(function_name),
            );
            put16(&mut bytes, raw(ORDINALS_OFF) + name_index * 2, index as u16);
            string(&mut bytes, raw(function_name), name);
            let stub = stub_raw(target, index);
            let begin = stub_rva(target, index);
            let width = if target == Target::X86_64 { 8 } else { 4 };
            let raise_iat = rva(IAT_OFF) + width;
            if target == Target::X86_64 {
                bytes[stub..stub + 7].copy_from_slice(&[0x48, 0x83, 0xec, 56, 0x48, 0x8d, 0x05]);
                put32(
                    &mut bytes,
                    stub + 7,
                    rva(MODULE_OFF).wrapping_sub(begin + 11),
                );
                bytes[stub + 11..stub + 19]
                    .copy_from_slice(&[0x48, 0x89, 0x44, 0x24, 32, 0x48, 0x8d, 0x05]);
                put32(
                    &mut bytes,
                    stub + 19,
                    rva(function_name).wrapping_sub(begin + 23),
                );
                bytes[stub + 23..stub + 51].copy_from_slice(&[
                    0x48, 0x89, 0x44, 0x24, 40, 0x4c, 0x8d, 0x4c, 0x24, 32, 0x41, 0xb8, 2, 0, 0, 0,
                    0xba, 1, 0, 0, 0, 0xb9, 0, 1, 0, 0x80, 0xff, 0x15,
                ]);
                put32(&mut bytes, stub + 51, raise_iat.wrapping_sub(begin + 55));
                bytes[stub + 55..stub + 57].copy_from_slice(&[0xeb, 0xe3]);
                let record = raw(UNWIND_OFF) + index * 12;
                put32(&mut bytes, record, begin);
                put32(&mut bytes, record + 4, begin + 57);
                put32(
                    &mut bytes,
                    record + 8,
                    rva(UNWIND_INFO_OFF) + index as u32 * 8,
                );
                bytes[raw(UNWIND_INFO_OFF) + index * 8..raw(UNWIND_INFO_OFF) + index * 8 + 8]
                    .copy_from_slice(&[1, 4, 1, 0, 4, 0x62, 0, 0]);
            } else {
                bytes[stub..stub + 11]
                    .copy_from_slice(&[0x83, 0xe4, 0xf0, 0x83, 0xec, 16, 0xe8, 12, 0, 0, 0]);
                for (offset, target_rva) in [
                    (11, rva(MODULE_OFF)),
                    (15, rva(function_name)),
                    (19, raise_iat),
                ] {
                    put32(
                        &mut bytes,
                        stub + offset,
                        target_rva.wrapping_sub(begin + 11),
                    );
                }
                bytes[stub + 23..stub + 69].copy_from_slice(&[
                    0x59, 0x8b, 0x01, 0x01, 0xc8, 0x89, 0x04, 0x24, 0x8b, 0x41, 4, 0x01, 0xc8,
                    0x89, 0x44, 0x24, 4, 0x8b, 0x41, 8, 0x01, 0xc8, 0x89, 0x44, 0x24, 8, 0x8b,
                    0x54, 0x24, 8, 0x89, 0xe0, 0x50, 0x6a, 2, 0x6a, 1, 0x68, 0, 1, 0, 0x80, 0xff,
                    0x12, 0xeb, 0xec,
                ]);
            }
        }
        assert!(
            function_name_offset(EXPORTS.len() - 1) + EXPORTS[55].len()
                < raw(IMPORT_OFF) - DATA_RAW
        );
        if target == Target::X86_64 {
            let record = raw(UNWIND_OFF) + EXPORTS.len() * 12;
            put32(&mut bytes, record, ENTRY_RVA);
            put32(&mut bytes, record + 4, ENTRY_RVA + 9);
            put32(
                &mut bytes,
                record + 8,
                rva(UNWIND_INFO_OFF) + EXPORTS.len() as u32 * 8,
            );
            bytes[raw(UNWIND_INFO_OFF) + EXPORTS.len() * 8
                ..raw(UNWIND_INFO_OFF) + EXPORTS.len() * 8 + 8]
                .copy_from_slice(&[1, 4, 1, 0, 4, 0x42, 0, 0]);
            bytes[ENTRY_RAW..ENTRY_RAW + 9]
                .copy_from_slice(&[0x48, 0x83, 0xec, 40, 0x48, 0x83, 0xc4, 40, 0xc3]);
        } else {
            bytes[ENTRY_RAW..ENTRY_RAW + 8].copy_from_slice(&[0xb8, 1, 0, 0, 0, 0xc2, 0x0c, 0]);
        }
        for (offset, value) in [
            (0, rva(LOOKUP_OFF)),
            (12, rva(KERNEL_OFF)),
            (16, rva(IAT_OFF)),
        ] {
            put32(&mut bytes, raw(IMPORT_OFF) + offset, value);
        }
        let width = if target == Target::X86_64 { 8 } else { 4 };
        for table in [LOOKUP_OFF, IAT_OFF] {
            put32(&mut bytes, raw(table), rva(DISABLE_HINT_OFF));
            put32(&mut bytes, raw(table) + width, rva(RAISE_HINT_OFF));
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
            for (offset, value) in [
                (0x3c, u32::MAX),
                (0x88, 1),
                (0x98 + 16, 0),
                (0x98 + 32, 512),
                (0x98 + 36, 4096),
                (0x98 + 40, 1),
                (0x98 + 48, 4),
                (0x98 + 68, 1),
                (dd(target) - 4, 15),
                (raw(0) + 16, 2),
                (raw(0) + 20, 55),
                (raw(0) + 24, 57),
                (raw(EAT_OFF), 0),
                (raw(NAMES_OFF), u32::MAX),
                (raw(IMPORT_OFF) + 12, 1),
                (raw(IAT_OFF), 0),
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
                put32(&mut bad, dd(target) + index * 8, rva(0));
                put32(&mut bad, dd(target) + index * 8 + 4, 8);
                assert!(validate_image(&bad, target).is_err());
            }
            for (offset, name) in [
                (MODULE_OFF, "other.dll"),
                (FUNCTION_NAMES_OFF, "osThunkD3dContextCreate"),
                (KERNEL_OFF, "ntdll.dll"),
                (DISABLE_HINT_OFF + 2, "OtherThreadLibraryCalls"),
                (RAISE_HINT_OFF + 2, "OtherException"),
            ] {
                let mut bad = good.clone();
                string(&mut bad, raw(offset), name);
                assert!(validate_image(&bad, target).is_err());
            }
            let width = if target == Target::X86_64 { 8 } else { 4 };
            for table in [LOOKUP_OFF, IAT_OFF] {
                let mut extra = good.clone();
                put32(&mut extra, raw(table) + 2 * width, rva(RAISE_HINT_OFF));
                assert!(validate_image(&extra, target).is_err());
            }
            if width == 8 {
                let mut ordinal = good.clone();
                put32(&mut ordinal, raw(LOOKUP_OFF) + 4, 0x8000_0000);
                put32(&mut ordinal, raw(IAT_OFF) + 4, 0x8000_0000);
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
            let mut no_lookup = good.clone();
            put32(&mut no_lookup, raw(IMPORT_OFF), 0);
            validate_image(&no_lookup, target).unwrap();
        }
    }

    #[test]
    fn ordinary_characteristics_and_checksum_are_preserved_without_normalization() {
        assert_eq!(0x80 + 0x5e, 0x98 + 70);
        for target in [Target::X86_64, Target::I686] {
            let expected = if target == Target::X86_64 {
                0x160
            } else {
                0x140
            };
            assert_eq!(expected & 0x10, 0);
            for with_checksum in [false, true] {
                let mut good = fixture(target);
                if with_checksum {
                    let checksum = pe_checksum(&good, 0x98 + 64);
                    put32(&mut good, 0x98 + 64, checksum);
                }
                validate_image(&good, target).unwrap();
                for flags in [
                    0,
                    0x10,
                    expected | 0x10,
                    expected ^ 0x40,
                    expected ^ 0x100,
                    expected ^ 0x20,
                    expected | 0x8000,
                ] {
                    let mut bad = good.clone();
                    put16(&mut bad, 0x98 + 70, flags);
                    if with_checksum {
                        let checksum = pe_checksum(&bad, 0x98 + 64);
                        put32(&mut bad, 0x98 + 64, checksum);
                    }
                    assert!(
                        validate_image(&bad, target).is_err(),
                        "{target:?}: {flags:x}"
                    );
                }
                let root = TestRoot::new();
                let lane = prepare_lane(root.path(), target).unwrap();
                let pending = lane.join("linked.dll");
                let destination = lane.join("d3d8thk.dll");
                fs::write(&pending, &good).unwrap();
                install_image(&pending, &destination, target).unwrap();
                assert_eq!(fs::read(&pending).unwrap(), good);
                assert_eq!(fs::read(&destination).unwrap(), good);
                let mut corrupt_checksum = good.clone();
                let checksum = u32_at(&good, 0x98 + 64).unwrap();
                put32(&mut corrupt_checksum, 0x98 + 64, checksum.wrapping_add(1));
                assert!(validate_image(&corrupt_checksum, target).is_err());
            }
        }
    }

    #[test]
    fn validation_rejects_bad_headers_stubs_imports_resources_and_unwind() {
        for target in [Target::X86_64, Target::I686] {
            let good = fixture(target);
            let mut cases = Vec::new();
            for (offset, value) in [
                (0x3c, u32::MAX),
                (0x84, 0),
                (0x98 + 16, 0),
                (0x98 + 32, 512),
                (0x98 + 64, 1),
                (raw(0) + 20, 55),
                (raw(NAMES_OFF), u32::MAX),
                (raw(IMPORT_OFF), u32::MAX),
                (raw(IAT_OFF), 0),
                (dd(target) + 2 * 8, 0),
            ] {
                let mut bad = good.clone();
                put32(&mut bad, offset, value);
                cases.push(bad);
            }
            let mut wrong_resource = good.clone();
            wrong_resource[raw(RESOURCE_OFF) + 88 + 40] ^= 1;
            cases.push(wrong_resource);
            for index in 0..EXPORTS.len() {
                let mut bad = good.clone();
                bad[stub_raw(target, index)] = 0xc3;
                cases.push(bad);
            }
            if target == Target::X86_64 {
                for index in 0..EXPORTS.len() + 1 {
                    let mut bad = good.clone();
                    bad[raw(UNWIND_OFF) + index * 12 + 4] ^= 1;
                    cases.push(bad);
                }
            }
            for (case, bad) in cases.into_iter().enumerate() {
                let before = bad.clone();
                assert!(
                    validate_image(&bad, target).is_err(),
                    "{target:?} case {case}"
                );
                assert_eq!(bad, before);
            }
        }
    }

    #[test]
    fn all_56_exports_are_public_callable_unknown_signature_stubs() {
        assert_eq!(EXPORTS.len(), 56);
        assert_eq!(EXPORTS[0], "OsThunkD3dContextCreate");
        assert_eq!(EXPORTS[55], "OsThunkDdWaitForVerticalBlank");
        for definition in [
            include_str!("../../crates/mpf-d3d8thk-runtime/d3d8thk.def"),
            include_str!("../../crates/mpf-d3d8thk-runtime/d3d8thk-i686.def"),
        ] {
            let rows: Vec<_> = definition.lines().skip(2).map(str::trim).collect();
            assert_eq!(rows.len(), 56);
            for (index, (row, name)) in rows.iter().zip(EXPORTS).enumerate() {
                assert_eq!(*row, format!("{name}=mpf_{name} @{}", index + 1));
            }
        }
        for target in [Target::X86_64, Target::I686] {
            let good = fixture(target);
            validate_image(&good, target).unwrap();
            for index in 0..EXPORTS.len() {
                let mut data = good.clone();
                put32(&mut data, raw(EAT_OFF) + index * 4, rva(RESOURCE_OFF));
                assert!(validate_image(&data, target).is_err());
                let mut returning = good.clone();
                returning[stub_raw(target, index)] = 0xc3;
                assert!(validate_image(&returning, target).is_err());
                let mut wrong_name = good.clone();
                wrong_name[raw(function_name_offset(index))] ^= 0x20;
                assert!(validate_image(&wrong_name, target).is_err());
            }
        }
    }

    #[test]
    fn sorted_name_table_preserves_exact_spec_ordinals_and_rejects_renumbering() {
        let named_ordinals = named_ordinals();
        assert_eq!(named_ordinals, (0..56).collect::<Vec<_>>());
        let mut sorted = EXPORTS;
        sorted.sort_unstable();
        assert_eq!(EXPORTS, sorted);
        for target in [Target::X86_64, Target::I686] {
            let good = fixture(target);
            validate_image(&good, target).unwrap();
            let mut renumbered = good.clone();
            let mut unsorted = good.clone();
            for (name_index, ordinal) in named_ordinals.iter().copied().enumerate() {
                assert_eq!(
                    u16_at(&good, raw(ORDINALS_OFF) + name_index * 2),
                    Some(ordinal as u16)
                );
                assert_eq!(
                    u32_at(&good, raw(NAMES_OFF) + name_index * 4),
                    Some(rva(function_name_offset(ordinal)))
                );
                let shifted = (ordinal + 1) % EXPORTS.len();
                put32(
                    &mut renumbered,
                    raw(EAT_OFF) + shifted * 4,
                    u32_at(&good, raw(EAT_OFF) + ordinal * 4).unwrap(),
                );
                put16(
                    &mut renumbered,
                    raw(ORDINALS_OFF) + name_index * 2,
                    shifted as u16,
                );
                let reversed = EXPORTS.len() - 1 - name_index;
                put32(
                    &mut unsorted,
                    raw(NAMES_OFF) + reversed * 4,
                    u32_at(&good, raw(NAMES_OFF) + name_index * 4).unwrap(),
                );
                put16(
                    &mut unsorted,
                    raw(ORDINALS_OFF) + reversed * 2,
                    ordinal as u16,
                );
            }
            assert!(validate_image(&renumbered, target).is_err());
            assert!(validate_image(&unsorted, target).is_err());
        }
    }

    #[test]
    fn fixture_tables_strings_code_and_unwind_regions_do_not_overlap() {
        for target in [Target::X86_64, Target::I686] {
            let bytes = fixture(target);
            let stub_size = if target == Target::X86_64 { 57 } else { 69 };
            let last_stub_end = stub_raw(target, 55) + stub_size;
            assert!(last_stub_end <= ENTRY_RAW);
            const {
                assert!(ENTRY_RAW + 9 <= TEXT_RAW + 0x1800);
                assert!(IMPORT_OFF + 40 <= LOOKUP_OFF);
                assert!(DUPLICATE_MODULE_OFF + b"d3d8thk.dll\0".len() <= UNWIND_OFF);
                assert!(UNWIND_OFF + 57 * 12 <= UNWIND_INFO_OFF);
                assert!(UNWIND_INFO_OFF + 57 * 8 <= RESOURCE_OFF);
                assert!(RESOURCE_OFF + RESOURCE_SIZE <= 0x1800);
            }
            assert!(function_name_offset(55) + EXPORTS[55].len() < IMPORT_OFF);
            assert_eq!(bytes.len(), DATA_RAW + 0x1800);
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
                (0x98 + 56, 0x5001),
                (0x98 + 60, 0),
                (0x98 + 60, 0x100),
                (0x98 + 60, 0x401),
                (0x98 + 60, 0x1000),
                (table + 8, 0x2001),
                (table + 48, u32::MAX),
                (table + 12, 0xffff_f000),
                (table + 16, 0xe00),
                (table + 20, 0x200),
                (table + 40 + 12, 0x1000),
                (table + 40 + 16, 0xe00),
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
            let mut compact_headers = good.clone();
            put32(&mut compact_headers, 0x98 + 60, 0x200);
            validate_image(&compact_headers, target).unwrap();
        }
    }

    #[test]
    fn stub_code_requires_exact_payload_stable_retry_and_volatile_registers() {
        for target in [Target::X86_64, Target::I686] {
            let good = fixture(target);
            for index in 0..EXPORTS.len() {
                let stub = stub_raw(target, index);
                let offsets: &[usize] = if target == Target::X86_64 {
                    &[0, 3, 4, 7, 15, 19, 27, 32, 35, 40, 45, 49, 51, 55, 56]
                } else {
                    &[0, 6, 7, 11, 15, 19, 23, 25, 50, 57, 59, 61, 65, 66, 67, 68]
                };
                for offset in offsets {
                    let mut bad = good.clone();
                    bad[stub + offset] ^= 1;
                    assert!(
                        validate_image(&bad, target).is_err(),
                        "{target:?} stub {index} byte {offset}"
                    );
                }
            }
            let mut duplicate = good.clone();
            string(&mut duplicate, raw(DUPLICATE_MODULE_OFF), "d3d8thk.dll");
            if target == Target::X86_64 {
                put32(
                    &mut duplicate,
                    TEXT_RAW + 7,
                    rva(DUPLICATE_MODULE_OFF).wrapping_sub(stub_rva(target, 0) + 11),
                );
            } else {
                put32(
                    &mut duplicate,
                    TEXT_RAW + 11,
                    rva(DUPLICATE_MODULE_OFF).wrapping_sub(stub_rva(target, 0) + 11),
                );
            }
            assert!(validate_image(&duplicate, target).is_err());
        }
    }

    #[test]
    fn x64_unwind_covers_all_56_stubs_and_entry_exactly_once() {
        let good = fixture(Target::X86_64);
        let directory = dd(Target::X86_64) + 3 * 8;
        assert_eq!(u32_at(&good, directory + 4), Some(57 * 12));
        validate_image(&good, Target::X86_64).unwrap();
        for index in 0..57 {
            let mut duplicate = good.clone();
            let other = if index == 0 {
                raw(UNWIND_OFF) + 12
            } else {
                raw(UNWIND_OFF)
            };
            duplicate.copy_within(other..other + 12, raw(UNWIND_OFF) + index * 12);
            assert!(validate_image(&duplicate, Target::X86_64).is_err());
            let mut omitted = good.clone();
            if index < 56 {
                omitted.copy_within(
                    raw(UNWIND_OFF) + (index + 1) * 12..raw(UNWIND_OFF) + 57 * 12,
                    raw(UNWIND_OFF) + index * 12,
                );
                put32(&mut omitted, directory + 4, 56 * 12);
                assert!(validate_image(&omitted, Target::X86_64).is_err());
            }
            for offset in [0, 4, 8] {
                let mut bad = good.clone();
                bad[raw(UNWIND_OFF) + index * 12 + offset] ^= 1;
                assert!(validate_image(&bad, Target::X86_64).is_err());
            }
            for offset in [0, 1, 2, 3, 4, 5] {
                let mut bad = good.clone();
                bad[raw(UNWIND_INFO_OFF) + index * 8 + offset] ^= 1;
                assert!(validate_image(&bad, Target::X86_64).is_err());
            }
        }
        for (offset, value) in [
            (directory, 0),
            (directory, rva(UNWIND_OFF) + 1),
            (directory + 4, 24),
            (directory + 4, 56 * 12),
            (directory + 4, 58 * 12),
            (raw(UNWIND_OFF), TEXT_RVA + 1),
            (raw(UNWIND_OFF) + 4, TEXT_RVA + 4),
            (raw(UNWIND_OFF) + 4, TEXT_RVA + 58),
            (raw(UNWIND_OFF) + 8, rva(UNWIND_INFO_OFF) + 1),
            (raw(UNWIND_OFF) + 56 * 12 + 4, ENTRY_RVA + 10),
            (ENTRY_RAW + 3, 0),
            (ENTRY_RAW + 7, 0),
            (ENTRY_RAW + 8, 0),
        ] {
            let mut bad = good.clone();
            if offset == ENTRY_RAW + 3 || offset == ENTRY_RAW + 7 || offset == ENTRY_RAW + 8 {
                bad[offset] ^= 1;
            } else {
                put32(&mut bad, offset, value);
            }
            assert!(
                validate_image(&bad, Target::X86_64).is_err(),
                "{offset:x}={value:x}"
            );
        }
        let mut x86 = fixture(Target::I686);
        put32(&mut x86, dd(Target::I686) + 3 * 8, rva(UNWIND_OFF));
        put32(&mut x86, dd(Target::I686) + 3 * 8 + 4, 57 * 12);
        assert!(validate_image(&x86, Target::I686).is_err());
    }

    #[test]
    fn resource_compilation_normalizes_only_three_wrc_container_types() {
        assert_eq!(VERSION_SIZE, 884);
        assert_eq!(VERSION_END, 972);
        assert_eq!(RESOURCE_SIZE, 976);
        assert_eq!(version_bytes(false).len(), VERSION_SIZE);
        assert_eq!(version_bytes(true).len(), VERSION_SIZE);
        let normalized = version_bytes(false);
        let fingerprint = normalized
            .iter()
            .fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| {
                (hash ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3)
            });
        assert_eq!(fingerprint, 0x2896_a3d3_2fe3_c4b8);
        for (offset, expected) in [
            (40, 0xfeef04bd),
            (44, 0x10000),
            (48, 0x0005_0003),
            (52, 0x0a28_1588),
            (56, 0x0005_0003),
            (60, 0x0a28_1588),
            (64, 0x3f),
            (68, 0),
            (72, 0x40004),
            (76, 2),
        ] {
            assert_eq!(u32_at(&normalized, offset), Some(expected));
        }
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
                [96, 132, 820]
            );
            assert!(changed
                .iter()
                .all(|(_, (before, after))| (**before, **after) == (1, 0)));
            let other = if target == Target::X86_64 {
                Target::I686
            } else {
                Target::X86_64
            };
            assert!(normalize_resource(&mut original.clone(), other).is_err());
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
    fn resource_audit_requires_one_neutral_identity_and_every_payload_byte() {
        for target in [Target::X86_64, Target::I686] {
            let good = fixture(target);
            for offset in 0..RESOURCE_SIZE {
                let mut bad = good.clone();
                bad[raw(RESOURCE_OFF) + offset] ^= 1;
                assert!(
                    validate_image(&bad, target).is_err(),
                    "{target:?} resource byte {offset:x}"
                );
            }
            for (address, size) in [
                (0, 0),
                (rva(RESOURCE_OFF), 1),
                (rva(RESOURCE_OFF), RESOURCE_SIZE as u32 - 1),
                (rva(RESOURCE_OFF), RESOURCE_SIZE as u32 + 1),
                (0xffff_fff0, RESOURCE_SIZE as u32),
            ] {
                let mut bad = good.clone();
                put32(&mut bad, dd(target) + 16, address);
                put32(&mut bad, dd(target) + 20, size);
                assert!(validate_image(&bad, target).is_err());
            }
            let mut unnormalized = good.clone();
            unnormalized[raw(RESOURCE_OFF)..raw(RESOURCE_OFF) + RESOURCE_SIZE]
                .copy_from_slice(&resource_fixture(rva(RESOURCE_OFF), true));
            assert!(validate_image(&unnormalized, target).is_err());
        }
    }

    #[test]
    fn wrc_container_lengths_and_neutral_translation_match_common_ver() {
        let wrc = version_bytes(false);
        let windres = version_bytes(true);
        for (offset, length) in [
            (0, 884),
            (92, 724),
            (128, 688),
            (752, 64),
            (816, 68),
            (848, 36),
        ] {
            assert_eq!(u16_at(&wrc, offset), Some(length));
            assert_eq!(u16_at(&windres, offset), Some(length));
        }
        for offset in [96, 132, 820] {
            assert_eq!(u16_at(&wrc, offset), Some(0));
            assert_eq!(u16_at(&windres, offset), Some(1));
        }
        assert_eq!(u16_at(&wrc, 2), Some(52));
        assert_eq!(u16_at(&wrc, 754), Some(14));
        assert_eq!(u16_at(&wrc, 850), Some(4));
        assert_eq!(&wrc[880..884], &[0x09, 0x04, 0xb0, 0x04]);
        assert_eq!(&wrc[..96], &windres[..96]);
        assert_eq!(&wrc[98..132], &windres[98..132]);
        assert_eq!(&wrc[134..820], &windres[134..820]);
        assert_eq!(&wrc[822..], &windres[822..]);
    }

    struct TestRoot(BuildDir);

    impl TestRoot {
        fn new() -> Self {
            let root = if let Some(manifest) = option_env!("CARGO_MANIFEST_DIR") {
                Path::new(manifest).parent().unwrap().to_path_buf()
            } else {
                std::env::current_dir().unwrap()
            };
            let target = root.join("target");
            ensure_output_directory(&target).unwrap();
            let root = Self(BuildDir::new_named(&target, "d3d8thk-test").unwrap());
            let runtime = root.path().join("crates/mpf-d3d8thk-runtime");
            ensure_output_directory(&runtime.join("src")).unwrap();
            for name in [
                "Cargo.toml",
                "src/lib.rs",
                "d3d8thk.def",
                "d3d8thk-i686.def",
                "d3d8thk.rc",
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
            "crates/mpf-d3d8thk-runtime",
            "crates/mpf-d3d8thk-runtime/src",
            "crates/mpf-d3d8thk-runtime/src/lib.rs",
            "crates/mpf-d3d8thk-runtime/Cargo.toml",
            "crates/mpf-d3d8thk-runtime/d3d8thk.def",
            "crates/mpf-d3d8thk-runtime/d3d8thk-i686.def",
            "crates/mpf-d3d8thk-runtime/d3d8thk.rc",
            "target",
            "target/d3d8thk-runtime",
            "target/d3d8thk-runtime/i686",
            "target/d3d8thk-runtime/i686/package",
            "target/d3d8thk-runtime/i686/build",
            "target/d3d8thk-runtime/i686/cargo-home",
            "target/d3d8thk-runtime/i686/tmp",
            "target/d3d8thk-runtime/i686/home",
            "target/d3d8thk-runtime/i686/xdg",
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
            let parent = root.path().join("target/d3d8thk-runtime").join(directory);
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
            "d3d8thk.def",
            "d3d8thk-i686.def",
            "d3d8thk.rc",
        ] {
            let input_root = TestRoot::new();
            let source = input_root
                .path()
                .join("crates/mpf-d3d8thk-runtime")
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
            let destination = lane.join("d3d8thk.dll");
            if hard_link {
                fs::hard_link(&victim, &destination).unwrap();
            } else {
                symlink(&victim, &destination).unwrap();
            }
            assert!(build_with_options(root.path(), "cargo", BuildOptions::default()).is_err());
            let pending = lane.join("pending.dll");
            fs::write(&pending, fixture(Target::X86_64)).unwrap();
            assert!(install_image(&pending, &destination, Target::X86_64).is_err());
            assert_eq!(fs::read(victim).unwrap(), b"unchanged");
            assert!(pending.exists());
        }
    }

    #[cfg(unix)]
    #[test]
    fn cargo_paired_archives_stage_and_detach_on_repeated_builds() {
        use std::os::unix::fs::MetadataExt;
        let root = TestRoot::new();
        let lane = prepare_lane(root.path(), Target::X86_64).unwrap();
        let release = lane.join("build/x86_64-pc-windows-gnu/release");
        ensure_output_directory(&release.join("deps")).unwrap();
        let archive = release.join("libmpf_d3d8thk_runtime.a");
        let deps = release.join("deps/libmpf_d3d8thk_runtime-fixture.a");
        let contents = b"!<arch>\nfixture";
        fs::write(&deps, contents).unwrap();
        let modified = fs::metadata(&deps).unwrap().modified().unwrap();
        for _ in 0..2 {
            if archive.exists() {
                fs::remove_file(&archive).unwrap();
            }
            fs::hard_link(&deps, &archive).unwrap();
            assert!(check_input(&archive).is_err());
            let stage = BuildDir::new_named(&lane, "d3d8thk-test-stage").unwrap();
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
        use std::os::unix::fs::MetadataExt;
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
        let stage = BuildDir::new_named(&lane, "d3d8thk-test-stage").unwrap();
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
    fn validated_staging_is_exclusive_and_never_follows_existing_aliases() {
        use std::os::unix::fs::{symlink, MetadataExt};
        for target in [Target::X86_64, Target::I686] {
            for hard_link in [false, true] {
                let root = TestRoot::new();
                let lane = prepare_lane(root.path(), target).unwrap();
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
                let image = fixture(target);
                fs::write(&pending, &image).unwrap();
                let destination = lane.join("d3d8thk.dll");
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
            let destination = lane.join("d3d8thk.dll");
            fs::write(&destination, b"old image").unwrap();
            let mut flagged = fixture(target);
            let flags = u16_at(&flagged, 0x98 + 70).unwrap() | 0x10;
            put16(&mut flagged, 0x98 + 70, flags);
            let checksum = pe_checksum(&flagged, 0x98 + 64);
            put32(&mut flagged, 0x98 + 64, checksum);
            for bad in [b"not PE".to_vec(), flagged] {
                fs::write(&pending, &bad).unwrap();
                assert!(install_image(&pending, &destination, target).is_err());
                assert_eq!(fs::read(&destination).unwrap(), b"old image");
                assert_eq!(fs::read(&pending).unwrap(), bad);
                assert!(!lane.join("validated.dll").exists());
            }
            let image = fixture(target);
            fs::write(&pending, &image).unwrap();
            install_image(&pending, &destination, target).unwrap();
            assert_eq!(fs::read(&destination).unwrap(), image);
            assert_eq!(fs::read(&pending).unwrap(), image);
            assert!(!lane.join("validated.dll").exists());
        }
    }
}
