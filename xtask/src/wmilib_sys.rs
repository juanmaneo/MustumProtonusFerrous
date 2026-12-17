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
use crate::vga_dll::{check_file, ensure_directory, u16_at, u32_at, BuildDir};

type Result<T> = std::result::Result<T, String>;
const RUNTIME: Runtime = Runtime { name: "wmilib" };
const EXPORTS: [&str; 5] = [
    "DllInitialize",
    "DllUnload",
    "WmiCompleteRequest",
    "WmiFireEvent",
    "WmiSystemControl",
];

pub fn parse_options(args: &[&str]) -> Result<BuildOptions> {
    parse_runtime_options(args, "wmilib-sys")
}

fn definition(target: Target) -> &'static str {
    match target {
        Target::X86_64 => "wmilib.def",
        Target::I686 => "wmilib-i686.def",
    }
}

/// Builds wmilib.sys offline, validating a fresh linked image before installation.
/// Sub-page alignment is deliberate: Wine must classify this unmarked image as
/// a driver despite its kernel32 import, not call DriverEntry as a BOOL DllMain.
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
    let runtime = root.join("crates/mpf-wmilib-runtime");
    for name in ["Cargo.toml", "src/lib.rs", "wmilib.def", "wmilib-i686.def"] {
        check_input(&runtime.join(name))?;
    }
    let artifacts = prepare_lane(&root, options.target)?;
    let destination = artifacts.join("wmilib.sys");
    check_file(&destination, true)?;
    let stage = BuildDir::new_named(&artifacts, "wmilib")?;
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
    let [(rust_name, mut rust), (link_name, mut link)] =
        build_steps(&root, cargo, &sysroot, options, &stage.path)?;
    println!("== {rust_name}");
    run_step(rust_name, &mut rust)?;
    let triple = match options.target {
        Target::X86_64 => "x86_64-pc-windows-gnu",
        Target::I686 => "i686-pc-windows-gnu",
    };
    // Cargo hard-links its public staticlib to the deps archive. Read that
    // verified regular output into a private inode; the linker never uses an alias.
    copy_regular_output(
        &artifacts.join(format!("build/{triple}/release/libmpf_wmilib_runtime.a")),
        &stage.path.join("libmpf_wmilib_runtime.a"),
    )?;
    check_file(&stage.path.join("linked.sys"), true)?;
    println!("== {link_name}");
    run_step(link_name, &mut link)?;
    install_image(&stage.path.join("linked.sys"), &destination, options.target)?;
    Ok(destination)
}

fn check_directories(path: &Path) -> Result<()> {
    let ancestors: Vec<_> = path.ancestors().collect();
    for directory in ancestors.into_iter().rev() {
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
    let ancestors: Vec<_> = path.ancestors().collect();
    for directory in ancestors.into_iter().rev() {
        if !directory.as_os_str().is_empty() {
            ensure_directory(directory)?;
        }
    }
    Ok(())
}

// Unlike source inputs and installed destinations, Cargo-owned outputs may be
// hard-linked. Only open them read-only, and create the copy on a fresh inode.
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
    // Preserve Cargo's freshness timestamps, but only on the newly created inode.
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
            let replacement = BuildDir::new_named(parent, "wmilib-detach")?;
            ensure_directory(&replacement.path)?;
            let copy = replacement.path.join("detached");
            copy_regular_output(path, &copy)?;
            // Replacing this directory entry never truncates or chmods the old
            // inode, even when another hardlink points outside the output tree.
            fs::rename(&copy, path)
                .map_err(|error| format!("cannot detach {}: {error}", path.display()))?;
        }
    }
    check_file(path, false)
}

// Cargo creates nested output directories itself. Reject symlinks and detach
// existing hardlinks before starting it, so later writes cannot escape the tree.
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
) -> Result<[(&'static str, Command); 2]> {
    let artifacts = RUNTIME.artifacts(root, options.target);
    let (compiler, entry, subsystem) = match options.target {
        Target::X86_64 => ("x86_64-w64-mingw32-gcc", "mpf_wmilib_entry", "native:5.2"),
        Target::I686 => ("i686-w64-mingw32-gcc", "_mpf_wmilib_entry@8", "native:4.0"),
    };
    let mut rust = RUNTIME.rust_command(root, cargo, sysroot, options)?;
    let mut flags = format!(
        "-Wl,--entry,{entry},--exclude-all-symbols,--no-insert-timestamp,\
         --section-alignment,512,--file-alignment,512,--subsystem,{subsystem},\
         --major-os-version,4,--minor-os-version,0"
    );
    if options.target == Target::I686 {
        flags.push_str(",--disable-stdcall-fixup");
    }
    let mut link = RUNTIME.bounded(root, options.target, Path::new(compiler), "60s");
    link.args(["-shared", "-nostdlib", &flags, "-o"])
        .arg(stage.join("linked.sys"))
        .arg(
            root.join("crates/mpf-wmilib-runtime")
                .join(definition(options.target)),
        )
        .arg(stage.join("libmpf_wmilib_runtime.a"))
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
    Ok([
        ("build Rust wmilib runtime", rust),
        ("link wmilib.sys", link),
    ])
}

fn install_image(pending: &Path, destination: &Path, target: Target) -> Result<()> {
    check_input(pending)?;
    let size = fs::metadata(pending)
        .map_err(|error| format!("cannot stat {}: {error}", pending.display()))?
        .len();
    if size > 16 * 1024 * 1024 {
        return Err("unexpectedly large wmilib image".into());
    }
    let bytes =
        fs::read(pending).map_err(|error| format!("cannot read {}: {error}", pending.display()))?;
    validate_image(&bytes, target)?;
    ensure_output_directory(destination.parent().ok_or("destination has no parent")?)?;
    check_file(destination, true)?;
    fs::rename(pending, destination)
        .map_err(|error| format!("cannot install {}: {error}", destination.display()))
}

fn invalid_image() -> String {
    "unexpected wmilib PE contract".into()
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
        let rva = rva as usize;
        for section in &self.sections {
            if let Some(delta) = rva.checked_sub(section.rva) {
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
        // Every expected string fits here, and each byte must be backed by a section.
        for length in 1..=64 {
            let bytes = self.data(rva, length)?;
            if bytes[length - 1] == 0 {
                return std::str::from_utf8(&bytes[..length - 1]).map_err(|_| invalid_image());
            }
        }
        Err(invalid_image())
    }

    // The source-owned x64 stubs are 57 bytes, ending in an indirect call and
    // retry jump. Cover the whole body, not just the stack-allocation prologue.
    fn stub_unwind(&self, rva: u32, size: u32, functions: &[u8]) -> Result<()> {
        if !rva.is_multiple_of(4) || size != 5 * 12 {
            return Err(invalid_image());
        }
        let mut previous_end = 0;
        for entry in self.data(rva, size as usize)?.as_chunks::<12>().0 {
            let begin = u32_at(entry, 0).ok_or_else(invalid_image)?;
            let end = u32_at(entry, 4).ok_or_else(invalid_image)?;
            let unwind = u32_at(entry, 8).ok_or_else(invalid_image)?;
            if begin < previous_end
                || begin.checked_add(57) != Some(end)
                || !functions.as_chunks::<4>().0.iter().any(|f| u32_at(f, 0) == Some(begin))
                || !self.executable(begin)
                || !self.executable(end - 1)
                || !unwind.is_multiple_of(4)
                // UNWIND_INFO v1, no handlers/frame register, one ALLOC_SMALL(56).
                || self.data(unwind, 8)? != [1, 4, 1, 0, 4, 0x62, 0, 0]
            {
                return Err(invalid_image());
            }
            let code = self.data(begin, 57)?;
            if code[..4] != [0x48, 0x83, 0xec, 56]
                || code[49..51] != [0xff, 0x15]
                || code[55..] != [0xeb, 0xe3]
            {
                return Err(invalid_image());
            }
            previous_end = end;
        }
        Ok(())
    }

    // Sub-page images are never base-relocated by Wine. Check the actual x86
    // call/pop code and relative table, not merely the presence of a reloc dir.
    fn stub_pic(&self, functions: &[u8], iat: u32, relocations: (u32, u32)) -> Result<()> {
        let mut module = None;
        for (function, expected) in functions.as_chunks::<4>().0.iter().zip(EXPORTS) {
            let begin = u32_at(function, 0).ok_or_else(invalid_image)?;
            let anchor = begin.checked_add(11).ok_or_else(invalid_image)?;
            let code = self.data(begin, 69)?;
            // call skips the 12-byte table; pop ecx recovers its runtime address.
            // All subsequent instructions use only volatile registers, private
            // stack slots, and an indirect call through the computed IAT slot.
            if code[..11] != [0x83, 0xe4, 0xf0, 0x83, 0xec, 16, 0xe8, 12, 0, 0, 0]
                || code[23..]
                    != [
                        0x59, 0x8b, 0x01, 0x01, 0xc8, 0x89, 0x04, 0x24, 0x8b, 0x41, 4, 0x01, 0xc8,
                        0x89, 0x44, 0x24, 4, 0x8b, 0x41, 8, 0x01, 0xc8, 0x89, 0x44, 0x24, 8, 0x8b,
                        0x54, 0x24, 8, 0x89, 0xe0, 0x50, 0x6a, 2, 0x6a, 1, 0x68, 0, 1, 0, 0x80,
                        0xff, 0x12, 0xeb, 0xec,
                    ]
                || !self.executable(begin.checked_add(68).ok_or_else(invalid_image)?)
            {
                return Err(invalid_image());
            }
            let module_rva = anchor.wrapping_add(u32_at(code, 11).ok_or_else(invalid_image)?);
            let function_rva = anchor.wrapping_add(u32_at(code, 15).ok_or_else(invalid_image)?);
            let iat_rva = anchor.wrapping_add(u32_at(code, 19).ok_or_else(invalid_image)?);
            if self.string(module_rva)? != "wmilib.sys"
                || module.is_some_and(|previous| previous != module_rva)
                || self.string(function_rva)? != expected
                || iat_rva != iat
            {
                return Err(invalid_image());
            }
            module = Some(module_rva);
        }
        let mut blocks = if relocations == (0, 0) {
            &[][..]
        } else {
            self.data(relocations.0, relocations.1 as usize)?
        };
        while !blocks.is_empty() {
            let page = u32_at(blocks, 0).ok_or_else(invalid_image)?;
            let size = u32_at(blocks, 4).ok_or_else(invalid_image)? as usize;
            if size < 8 || !size.is_multiple_of(4) || size > blocks.len() {
                return Err(invalid_image());
            }
            for entry in blocks[8..size].as_chunks::<2>().0 {
                let entry = u16_at(entry, 0).ok_or_else(invalid_image)?;
                if entry >> 12 == 0 {
                    continue;
                }
                let rva = page
                    .checked_add(u32::from(entry & 0xfff))
                    .ok_or_else(invalid_image)?;
                if entry >> 12 != 3
                    || (0..4).any(|offset| {
                        rva.checked_add(offset)
                            .is_none_or(|rva| self.executable(rva))
                    })
                {
                    return Err(invalid_image());
                }
            }
            blocks = &blocks[size..];
        }
        Ok(())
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

fn validate_image(bytes: &[u8], target: Target) -> Result<()> {
    if bytes.get(..2) != Some(b"MZ")
        || bytes
            .windows(b"Wine builtin DLL".len())
            .any(|s| s == b"Wine builtin DLL")
    {
        return Err(invalid_image());
    }
    let pe = u32_at(bytes, 0x3c).ok_or_else(invalid_image)? as usize;
    if pe < 64 || pe > bytes.len().saturating_sub(24) {
        return Err(invalid_image());
    }
    let opt = pe + 24;
    let (machine, magic, optional_size, directory_offset, version) = match target {
        Target::X86_64 => (0x8664, 0x20b, 240, 112, (5, 2)),
        Target::I686 => (0x14c, 0x10b, 224, 96, (4, 0)),
    };
    if bytes.get(pe..pe + 4) != Some(b"PE\0\0")
        || u16_at(bytes, pe + 4) != Some(machine)
        || u32_at(bytes, pe + 8) != Some(0)
        || u16_at(bytes, pe + 20) != Some(optional_size)
        || u16_at(bytes, pe + 22).is_none_or(|flags| flags & 0x2002 != 0x2002)
        || u16_at(bytes, opt) != Some(magic)
        || u32_at(bytes, opt + 32) != Some(512)
        || u32_at(bytes, opt + 36) != Some(512)
        || u16_at(bytes, opt + 40) != Some(4)
        || u16_at(bytes, opt + 42) != Some(0)
        || u16_at(bytes, opt + 48) != Some(version.0)
        || u16_at(bytes, opt + 50) != Some(version.1)
        || u16_at(bytes, opt + 68) != Some(1)
        || u32_at(bytes, opt + directory_offset - 4) != Some(16)
    {
        return Err(invalid_image());
    }
    let table = opt + optional_size as usize;
    let count = u16_at(bytes, pe + 6).ok_or_else(invalid_image)? as usize;
    let image_size = u32_at(bytes, opt + 56).ok_or_else(invalid_image)? as usize;
    let headers_size = u32_at(bytes, opt + 60).ok_or_else(invalid_image)? as usize;
    if !(1..=96).contains(&count)
        || !image_size.is_multiple_of(512)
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
            || !section.rva.is_multiple_of(512)
            || !section.raw.is_multiple_of(512)
            || !section.raw_size.is_multiple_of(512)
            || (section.raw_size != 0 && (section.raw < headers_size || section.raw != section.rva))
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
    if !image.executable(u32_at(bytes, opt + 16).ok_or_else(invalid_image)?) {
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
        if index == 4 {
            // The certificate directory alone uses file offsets rather than RVAs.
            let end = (rva as usize)
                .checked_add(size as usize)
                .ok_or_else(invalid_image)?;
            bytes.get(rva as usize..end).ok_or_else(invalid_image)?;
        } else {
            image.data(rva, size as usize)?;
        }
    }
    for index in [2, 9, 13, 14] {
        if directory(index)? != (0, 0) {
            return Err(invalid_image());
        }
    }
    let (exports_rva, exports_size) = directory(0)?;
    if exports_size < 40 {
        return Err(invalid_image());
    }
    let exports = image.data(exports_rva, exports_size as usize)?;
    if image.string(u32_at(exports, 12).ok_or_else(invalid_image)?)? != "wmilib.sys"
        || u32_at(exports, 16) != Some(1)
        || u32_at(exports, 20) != Some(5)
        || u32_at(exports, 24) != Some(5)
    {
        return Err(invalid_image());
    }
    let functions = image.data(u32_at(exports, 28).ok_or_else(invalid_image)?, 20)?;
    let names = image.data(u32_at(exports, 32).ok_or_else(invalid_image)?, 20)?;
    let ordinals = image.data(u32_at(exports, 36).ok_or_else(invalid_image)?, 10)?;
    for (index, expected) in EXPORTS.iter().enumerate() {
        let rva = u32_at(functions, index * 4).ok_or_else(invalid_image)?;
        if image.string(u32_at(names, index * 4).ok_or_else(invalid_image)?)? != *expected
            || u16_at(ordinals, index * 2) != Some(index as u16)
            || !image.executable(rva)
            || (rva >= exports_rva
                && u64::from(rva) < u64::from(exports_rva) + u64::from(exports_size))
        {
            return Err(invalid_image());
        }
    }
    let (unwind_rva, unwind_size) = directory(3)?;
    if target == Target::X86_64 {
        image.stub_unwind(unwind_rva, unwind_size, functions)?;
    } else if (unwind_rva, unwind_size) != (0, 0) {
        return Err(invalid_image());
    }
    let (imports_rva, imports_size) = directory(1)?;
    if imports_size < 40 {
        return Err(invalid_image());
    }
    let imports = image.data(imports_rva, 40)?;
    if !imports[20..40].iter().all(|byte| *byte == 0)
        || !image
            .string(u32_at(imports, 12).ok_or_else(invalid_image)?)?
            .eq_ignore_ascii_case("kernel32.dll")
    {
        return Err(invalid_image());
    }
    let lookup = u32_at(imports, 0).ok_or_else(invalid_image)?;
    let iat_rva = u32_at(imports, 16).ok_or_else(invalid_image)?;
    let width = if target == Target::X86_64 { 8 } else { 4 };
    let lookup = image.data(if lookup != 0 { lookup } else { iat_rva }, width * 2)?;
    let iat = image.data(iat_rva, width * 2)?;
    if lookup != iat
        || lookup[width..].iter().any(|byte| *byte != 0)
        || (width == 8 && lookup[4..8].iter().any(|byte| *byte != 0))
    {
        return Err(invalid_image());
    }
    let hint_name = u32_at(lookup, 0).ok_or_else(invalid_image)?;
    if image.string(hint_name.checked_add(2).ok_or_else(invalid_image)?)? != "RaiseException" {
        return Err(invalid_image());
    }
    if target == Target::I686 {
        image.stub_pic(functions, iat_rva, directory(5)?)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(command: &Command) -> Vec<String> {
        command
            .get_args()
            .map(|s| s.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn options_and_commands_keep_the_driver_contract_and_target_local_outputs() {
        assert_eq!(parse_options(&[]).unwrap(), BuildOptions::default());
        for options in [
            vec!["--build-std"],
            vec!["--target", "aarch64-pc-windows-gnu"],
            vec![
                "--target",
                "i686-pc-windows-gnu",
                "--target",
                "i686-pc-windows-gnu",
            ],
            vec!["--help"],
        ] {
            assert!(parse_options(&options).is_err());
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
            let rust = args(&steps[0].1).join(" ");
            assert!(
                rust.contains("/toolchain/bin/cargo build")
                    || rust.contains("/toolchain/bin/cargo -Z")
            );
            assert!(rust.contains("--offline"));
            assert_eq!(rust.contains("build-std=core"), target == Target::I686);
            let link = args(&steps[1].1).join(" ");
            for flag in [
                "-shared",
                "-nostdlib",
                "--exclude-all-symbols",
                "--no-insert-timestamp",
                "--section-alignment,512,--file-alignment,512",
                "--major-os-version,4,--minor-os-version,0",
            ] {
                assert!(link.contains(flag), "{flag}: {link}");
            }
            assert!(link.contains("--subsystem,native:5.2") == (target == Target::X86_64));
            assert!(link.contains("--subsystem,native:4.0") == (target == Target::I686));
            assert!(link.contains("_mpf_wmilib_entry@8") == (target == Target::I686));
            assert!(link.contains("--disable-stdcall-fixup") == (target == Target::I686));
            assert!(link.contains("target/stage/linked.sys"));
            assert!(link.contains(definition(target)));
            assert!(link.contains("target/stage/libmpf_wmilib_runtime.a"));
            assert!(!link.contains("release/libmpf_wmilib_runtime.a"));
            assert!(link.ends_with("-lkernel32"));
            for forbidden in [
                "-lucrtbase",
                "-lntdll",
                "-lntoskrnl",
                "-lhal",
                "wine-builtin",
                "DllMain",
            ] {
                assert!(!link.contains(forbidden));
            }
            let artifacts = RUNTIME.artifacts(root, target);
            assert_eq!(
                artifacts,
                root.join(if target == Target::I686 {
                    "target/wmilib-runtime/i686"
                } else {
                    "target/wmilib-runtime"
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
                    assert!(Path::new(value).starts_with(&artifacts));
                }
            }
        }
        assert!(build_steps(
            root,
            "cargo",
            Path::new("/toolchain"),
            BuildOptions {
                target: Target::X86_64,
                build_std: true
            },
            &stage
        )
        .is_err());
    }

    // Independent PE fixtures: a leaf entry and five stubs, plus exports, one
    // import and (on x64 only) the naked stubs' pdata/xdata in the data section.
    fn fixture(target: Target) -> Vec<u8> {
        let mut b = vec![0; 0xc00];
        b[..2].copy_from_slice(b"MZ");
        put32(&mut b, 0x3c, 0x80);
        b[0x80..0x84].copy_from_slice(b"PE\0\0");
        let (machine, magic, size, dd, version) = match target {
            Target::X86_64 => (0x8664, 0x20b, 240, 112, (5, 2)),
            Target::I686 => (0x14c, 0x10b, 224, 96, (4, 0)),
        };
        put16(&mut b, 0x84, machine);
        put16(&mut b, 0x86, 2);
        put16(&mut b, 0x94, size);
        put16(&mut b, 0x96, 0x2002);
        let o = 0x98;
        put16(&mut b, o, magic);
        put32(
            &mut b,
            o + 16,
            if target == Target::I686 { 0x5a0 } else { 0x550 },
        );
        put32(&mut b, o + 32, 512);
        put32(&mut b, o + 36, 512);
        put16(&mut b, o + 40, 4);
        put16(&mut b, o + 48, version.0);
        put16(&mut b, o + 50, version.1);
        put32(&mut b, o + 56, 0xc00);
        put32(&mut b, o + 60, 0x400);
        put16(&mut b, o + 68, 1);
        put32(&mut b, o + dd - 4, 16);
        put32(&mut b, o + dd, 0x600);
        put32(&mut b, o + dd + 4, 0x100);
        put32(&mut b, o + dd + 8, 0x800);
        put32(&mut b, o + dd + 12, 40);
        for (i, rva, raw_size, flags) in [
            (0, 0x400, 0x200, 0x6000_0020),
            (1, 0x600, 0x600, 0x4000_0040),
        ] {
            let q = o + size as usize + i * 40;
            put32(&mut b, q + 8, raw_size);
            put32(&mut b, q + 12, rva);
            put32(&mut b, q + 16, raw_size);
            put32(&mut b, q + 20, rva);
            put32(&mut b, q + 36, flags);
        }
        for (off, value) in [
            (12, 0x650),
            (16, 1),
            (20, 5),
            (24, 5),
            (28, 0x628),
            (32, 0x63c),
            (36, 0x674),
        ] {
            put32(&mut b, 0x600 + off, value);
        }
        string(&mut b, 0x650, "wmilib.sys");
        let mut cursor = 0x680;
        for (i, name) in EXPORTS.iter().enumerate() {
            let stride = if target == Target::I686 { 0x50 } else { 0x40 };
            let stub = 0x400 + i * stride;
            put32(&mut b, 0x628 + i * 4, stub as u32);
            if target == Target::X86_64 {
                b[stub..stub + 57].fill(0x90);
                b[stub..stub + 4].copy_from_slice(&[0x48, 0x83, 0xec, 56]);
                b[stub + 49..stub + 57].copy_from_slice(&[0xff, 0x15, 0, 0, 0, 0, 0xeb, 0xe3]);
                put32(&mut b, 0xa00 + i * 12, stub as u32);
                put32(&mut b, 0xa04 + i * 12, stub as u32 + 57);
                put32(&mut b, 0xa08 + i * 12, 0xa40 + i as u32 * 8);
                b[0xa40 + i * 8..0xa48 + i * 8].copy_from_slice(&[1, 4, 1, 0, 4, 0x62, 0, 0]);
            } else {
                b[stub..stub + 11]
                    .copy_from_slice(&[0x83, 0xe4, 0xf0, 0x83, 0xec, 16, 0xe8, 12, 0, 0, 0]);
                let anchor = stub as u32 + 11;
                for (offset, rva) in [(11, 0x650u32), (15, cursor as u32), (19, 0x860)] {
                    put32(&mut b, stub + offset, rva.wrapping_sub(anchor));
                }
                b[stub + 23..stub + 69].copy_from_slice(&[
                    0x59, 0x8b, 0x01, 0x01, 0xc8, 0x89, 0x04, 0x24, 0x8b, 0x41, 4, 0x01, 0xc8,
                    0x89, 0x44, 0x24, 4, 0x8b, 0x41, 8, 0x01, 0xc8, 0x89, 0x44, 0x24, 8, 0x8b,
                    0x54, 0x24, 8, 0x89, 0xe0, 0x50, 0x6a, 2, 0x6a, 1, 0x68, 0, 1, 0, 0x80, 0xff,
                    0x12, 0xeb, 0xec,
                ]);
            }
            put32(&mut b, 0x63c + i * 4, cursor as u32);
            put16(&mut b, 0x674 + i * 2, i as u16);
            string(&mut b, cursor, name);
            cursor += name.len() + 1;
        }
        if target == Target::X86_64 {
            put32(&mut b, o + dd + 3 * 8, 0xa00);
            put32(&mut b, o + dd + 3 * 8 + 4, 60);
        }
        put32(&mut b, 0x800, 0x840);
        put32(&mut b, 0x80c, 0x880);
        put32(&mut b, 0x810, 0x860);
        put32(&mut b, 0x840, 0x8a0);
        put32(&mut b, 0x860, 0x8a0);
        string(&mut b, 0x880, "kernel32.dll");
        string(&mut b, 0x8a2, "RaiseException");
        b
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

    #[test]
    fn image_validation_accepts_both_architectures_and_rejects_contract_mutations() {
        for target in [Target::X86_64, Target::I686] {
            let good = fixture(target);
            validate_image(&good, target).unwrap();
            let other = if target == Target::I686 {
                Target::X86_64
            } else {
                Target::I686
            };
            assert!(validate_image(&good, other).is_err());
            let dd = 0x98 + if target == Target::X86_64 { 112 } else { 96 };
            for (offset, value) in [
                (0x3c, u32::MAX),
                (0x88, 1),
                (0x98 + 16, 0),
                (0x98 + 32, 4096),
                (0x98 + 36, 4096),
                (0x98 + 40, 1),
                (0x98 + 48, 6),
                (0x98 + 68, 3),
                (dd + 16, 0x600),
                (dd + 9 * 8, 0x600),
                (dd + 13 * 8, 0x600),
                (0x610, 2),
                (0x614, 6),
                (0x618, 4),
                (0x628, 0),
                (0x628, 0x650),
                (0x63c, u32::MAX),
                (0x674, 1),
                (0x814, 1),
                (0x840, 0x8000_0001),
                (0x860, 0),
            ] {
                let mut bad = good.clone();
                put32(&mut bad, offset, value);
                assert!(
                    validate_image(&bad, target).is_err(),
                    "offset {offset:x}, value {value:x}"
                );
            }
            for (offset, value) in [
                (0x650, "other.sys"),
                (0x680, "dllInitialize"),
                (0x880, "ntdll.dll"),
                (0x8a2, "OtherException"),
            ] {
                let mut bad = good.clone();
                string(&mut bad, offset, value);
                assert!(validate_image(&bad, target).is_err());
            }
            let mut marked = good.clone();
            string(&mut marked, 0x40, "Wine builtin DLL");
            assert!(validate_image(&marked, target).is_err());
            for end in [0, 1, 63, 0x80, 0x98, 0x400, good.len() - 1] {
                assert!(validate_image(&good[..end], target).is_err());
            }
        }
    }

    #[test]
    fn mapping_bounds_reject_invalid_headers_sections_and_directories_for_both_geometries() {
        for target in [Target::X86_64, Target::I686] {
            let good = fixture(target);
            let table = 0x98 + if target == Target::X86_64 { 240 } else { 224 };
            let dd = 0x98 + if target == Target::X86_64 { 112 } else { 96 };
            for (offset, value) in [
                (0x98 + 56, 0),
                (0x98 + 56, 512),
                (0x98 + 56, 0xa00),
                (0x98 + 56, 0xc01),
                (0x98 + 60, 0),
                (0x98 + 60, 0x100),
                (0x98 + 60, 0x401),
                (0x98 + 60, 0x600), // headers overlap code
                (0x98 + 60, 0xe00), // headers beyond file/image
                (table + 8, u32::MAX),
                (table + 48, u32::MAX),
                (table + 12, 0xffff_fe00),
                (table + 16, 0x400),      // overlapping raw extents
                (table + 8, 0x201),       // overlapping virtual extents
                (table + 40 + 16, 0x800), // raw data beyond file
                (table + 40 + 8, 0x800),  // virtual data beyond image
                (table + 20, 0x200),      // raw data in headers
                (table + 12, 0x200),      // virtual data in headers
                (dd + 8 + 4, 0x500),      // import directory beyond its section
                (dd + 10 * 8, 0xbfc),     // even unused directories must fit
            ] {
                let mut bad = good.clone();
                put32(&mut bad, offset, value);
                // Give the ancillary directory a size for its bounds test.
                if offset == dd + 10 * 8 {
                    put32(&mut bad, offset + 4, 8);
                }
                assert!(
                    validate_image(&bad, target).is_err(),
                    "{target:?}: {offset:x}={value:x}"
                );
            }
            let mut bad = good.clone();
            put32(&mut bad, 0x98 + 60, 0x200);
            put16(&mut bad, 0x86, 4); // section table extends beyond SizeOfHeaders
            assert!(validate_image(&bad, target).is_err());

            // Mapping uses max(VirtualSize, SizeOfRawData), including padding;
            // a real zero-filled virtual tail need not have file backing.
            let mut padded = good.clone();
            put32(
                &mut padded,
                table + 8,
                if target == Target::I686 { 0x1b0 } else { 0x160 },
            );
            put32(&mut padded, table + 48, 0x601);
            put32(&mut padded, 0x98 + 56, 0xe00);
            validate_image(&padded, target).unwrap();
            put32(&mut padded, dd + 10 * 8, 0xc00);
            put32(&mut padded, dd + 10 * 8 + 4, 1);
            assert!(validate_image(&padded, target).is_err());
        }
    }

    #[test]
    fn x86_requires_call_pop_relative_strings_iat_and_stable_retry_code() {
        let good = fixture(Target::I686);
        validate_image(&good, Target::I686).unwrap();
        for image_base in [0u32, 0x10000, 0x6ddc_0000, 0x7fff_0000] {
            let mut moved = good.clone();
            put32(&mut moved, 0x98 + 28, image_base);
            validate_image(&moved, Target::I686).unwrap();
        }
        for index in 0..5 {
            let stub = 0x400 + index * 0x50;
            for (offset, value) in [
                (6, 0xb8),  // old absolute mov eax, MODULE
                (7, 0),     // call must skip the three relative offsets
                (23, 0x5b), // pop ebx would clobber a nonvolatile register
                (25, 0x03), // must read the relative table through ecx, not ebx
                (50, 0x5c), // retry must reload the IAT slot into volatile edx
                (57, 3),    // exactly two exception arguments
                (65, 0xe8), // must call indirectly, not via a direct call
                (66, 0x15), // old absolute IAT call instead of call [edx]
                (68, 0),    // retry must return to the stable private stack slots
            ] {
                let mut bad = good.clone();
                bad[stub + offset] = value;
                assert!(
                    validate_image(&bad, Target::I686).is_err(),
                    "stub {index} byte {offset}"
                );
            }
            for offset in [11, 15, 19] {
                let mut absolute = good.clone();
                put32(&mut absolute, stub + offset, 0x6ddc_0600);
                assert!(validate_image(&absolute, Target::I686).is_err());
            }
        }
        let mut duplicate_module = good.clone();
        string(&mut duplicate_module, 0xb00, "wmilib.sys");
        put32(&mut duplicate_module, 0x400 + 11, 0xb00 - (0x400 + 11));
        assert!(validate_image(&duplicate_module, Target::I686).is_err());

        let directory = 0x98 + 96 + 5 * 8;
        let mut relocated = good.clone();
        put32(&mut relocated, directory, 0xb00);
        put32(&mut relocated, directory + 4, 12);
        put32(&mut relocated, 0xb00, 0);
        put32(&mut relocated, 0xb04, 12);
        for fixup in [0x40b, 0x40f, 0x413, 0x441, 0x54b] {
            put16(&mut relocated, 0xb08, 0x3000 | fixup);
            assert!(validate_image(&relocated, Target::I686).is_err());
        }
        // Unused data/unwind metadata may still have relocations; executable
        // code and the relative tables embedded in it must not depend on them.
        put16(&mut relocated, 0xb08, 0x3000 | 0xb80);
        validate_image(&relocated, Target::I686).unwrap();
    }

    #[test]
    fn x64_requires_complete_naked_stub_unwind_but_not_leaf_entry_unwind() {
        let good = fixture(Target::X86_64);
        validate_image(&good, Target::X86_64).unwrap(); // entry at 0x550 has no pdata
        let exception = 0x98 + 112 + 3 * 8;
        let mut missing = good.clone();
        put32(&mut missing, exception, 0);
        put32(&mut missing, exception + 4, 0);
        assert!(validate_image(&missing, Target::X86_64).is_err());
        for (offset, value) in [
            (exception, 0),
            (exception, 0xa01),
            (exception, 0xffff_fffc),
            (exception + 4, 0),
            (exception + 4, 48),
            (exception + 4, 59),
            (exception + 4, 72),
            (0xa00, 0x401), // coverage starts inside the exported stub
            (0xa04, 0x404), // prologue-only coverage
            (0xa04, 0x437), // excludes the call's return PC
            (0xa04, 0x600),
            (0xa0c, 0x400), // duplicate/overlapping runtime functions
            (0xa08, 0),
            (0xa08, 0xa41),
            (0xa08, 0xbfc), // truncated xdata
            (0xa08, u32::MAX),
            (0x628, 0x440), // aliased exports leave a runtime function unmatched
        ] {
            let mut bad = good.clone();
            put32(&mut bad, offset, value);
            assert!(
                validate_image(&bad, Target::X86_64).is_err(),
                "{offset:x}={value:x}"
            );
        }
        for stub in 0..5 {
            for (offset, value) in [
                (0xa00 + stub * 12, 0x550), // leaf entry is not a stub
                (0xa04 + stub * 12, 0x400 + stub as u32 * 0x40 + 56),
                (0xa40 + stub * 8, 0),           // missing UNWIND_INFO
                (0xa44 + stub * 8, 0x0000_0204), // allocation 8, not 56
            ] {
                let mut bad = good.clone();
                put32(&mut bad, offset, value);
                assert!(
                    validate_image(&bad, Target::X86_64).is_err(),
                    "stub {stub}: {offset:x}"
                );
            }
        }
        for (offset, value) in [
            (0xa40, 2),    // unwind version
            (0xa40, 9),    // unexpected exception handler
            (0xa41, 3),    // prologue size
            (0xa42, 2),    // extra unwind operation
            (0xa43, 1),    // unexpected frame register
            (0xa44, 3),    // stack allocation code offset
            (0xa45, 0x60), // wrong unwind opcode
            (0x403, 48),   // actual prologue no longer allocates 56
            (0x431, 0x90), // missing indirect call
            (0x438, 0),    // wrong retry target
        ] {
            let mut bad = good.clone();
            bad[offset] = value;
            assert!(
                validate_image(&bad, Target::X86_64).is_err(),
                "{offset:x}={value:x}"
            );
        }

        // PE32 uses caller SEH, not x64 pdata/xdata.
        let mut x86 = fixture(Target::I686);
        validate_image(&x86, Target::I686).unwrap();
        put32(&mut x86, 0x98 + 96 + 3 * 8, 0xa00);
        put32(&mut x86, 0x98 + 96 + 3 * 8 + 4, 60);
        assert!(validate_image(&x86, Target::I686).is_err());
    }

    struct TestRoot(BuildDir);
    impl TestRoot {
        fn new() -> Self {
            let target = Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .unwrap()
                .join("target");
            ensure_output_directory(&target).unwrap();
            let fixture = Self(BuildDir::new_named(&target, "wmilib-test").unwrap());
            let runtime = fixture.0.path.join("crates/mpf-wmilib-runtime");
            ensure_output_directory(&runtime.join("src")).unwrap();
            for name in ["Cargo.toml", "src/lib.rs", "wmilib.def", "wmilib-i686.def"] {
                fs::write(runtime.join(name), "fixture").unwrap();
            }
            fixture
        }
        fn path(&self) -> &Path {
            &self.0.path
        }
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_input_ancestors_files_and_every_output_ancestor() {
        use std::os::unix::fs::symlink;
        for component in [
            "crates",
            "crates/mpf-wmilib-runtime",
            "crates/mpf-wmilib-runtime/src",
            "crates/mpf-wmilib-runtime/src/lib.rs",
            "crates/mpf-wmilib-runtime/wmilib.def",
            "target",
            "target/wmilib-runtime",
            "target/wmilib-runtime/i686",
            "target/wmilib-runtime/i686/package",
            "target/wmilib-runtime/i686/build",
            "target/wmilib-runtime/i686/cargo-home",
            "target/wmilib-runtime/i686/tmp",
            "target/wmilib-runtime/i686/home",
            "target/wmilib-runtime/i686/xdg",
        ] {
            let fixture = TestRoot::new();
            let root = fixture.path();
            let outside = root.join("outside");
            ensure_directory(&outside).unwrap();
            let link = root.join(component);
            if link.is_dir() {
                fs::remove_dir_all(&link).unwrap();
            } else if link.exists() {
                fs::remove_file(&link).unwrap();
            }
            ensure_output_directory(link.parent().unwrap()).unwrap();
            symlink(&outside, &link).unwrap();
            let error = build_with_options(
                root,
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
    fn rejects_nested_cargo_aliases_and_unsafe_final_destinations() {
        use std::os::unix::fs::symlink;
        for directory in ["build/nested", "cargo-home/registry", "package"] {
            let fixture = TestRoot::new();
            let root = fixture.path();
            let parent = root.join("target/wmilib-runtime").join(directory);
            ensure_output_directory(&parent).unwrap();
            let victim = root.join("victim");
            fs::write(&victim, b"unchanged").unwrap();
            symlink(&victim, parent.join("alias")).unwrap();
            assert!(build_with_options(root, "cargo", BuildOptions::default())
                .unwrap_err()
                .contains("symlinks are forbidden"));
            assert_eq!(fs::read(victim).unwrap(), b"unchanged");
        }
        for hard_link in [false, true] {
            let test_root = TestRoot::new();
            let root = test_root.path();
            let lane = prepare_lane(root, Target::X86_64).unwrap();
            let victim = root.join("victim");
            fs::write(&victim, b"unchanged").unwrap();
            let destination = lane.join("wmilib.sys");
            if hard_link {
                fs::hard_link(&victim, &destination).unwrap();
            } else {
                symlink(&victim, &destination).unwrap();
            }
            assert!(build_with_options(root, "cargo", BuildOptions::default()).is_err());
            let pending = lane.join("pending.sys");
            fs::write(&pending, fixture(Target::X86_64)).unwrap();
            assert!(install_image(&pending, &destination, Target::X86_64).is_err());
            assert_eq!(fs::read(victim).unwrap(), b"unchanged");
            assert!(pending.exists());
        }
    }

    #[cfg(unix)]
    #[test]
    fn cargo_paired_hardlinks_can_be_staged_and_prepared_repeatedly() {
        let root = TestRoot::new();
        let lane = prepare_lane(root.path(), Target::X86_64).unwrap();
        let release = lane.join("build/x86_64-pc-windows-gnu/release");
        ensure_output_directory(&release.join("deps")).unwrap();
        let archive = release.join("libmpf_wmilib_runtime.a");
        let deps = release.join("deps/libmpf_wmilib_runtime-fixture.a");
        let contents = b"!<arch>\nfixture";
        fs::write(&deps, contents).unwrap();
        let modified = fs::metadata(&deps).unwrap().modified().unwrap();
        for _ in 0..2 {
            if archive.exists() {
                fs::remove_file(&archive).unwrap();
            }
            fs::hard_link(&deps, &archive).unwrap();
            assert!(check_input(&archive).is_err());
            let stage = BuildDir::new_named(&lane, "wmilib-test-stage").unwrap();
            let copy = stage.path.join("libmpf_wmilib_runtime.a");
            copy_regular_output(&archive, &copy).unwrap();
            check_input(&copy).unwrap();
            assert_eq!(fs::read(&copy).unwrap(), contents);
            assert_ne!(
                fs::metadata(&copy).unwrap().ino(),
                fs::metadata(&archive).unwrap().ino()
            );
            assert_eq!(fs::metadata(&copy).unwrap().modified().unwrap(), modified);
            prepare_lane(root.path(), Target::X86_64).unwrap();
            for path in [&archive, &deps] {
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
    fn detaching_output_hardlinks_never_writes_the_external_sentinel_inode() {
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
        }
        // Post-Cargo staging still rejects symlinks and never overwrites an
        // existing staging name, including an alias to the sentinel.
        let stage = BuildDir::new_named(&lane, "wmilib-test-stage").unwrap();
        let copy = stage.path.join("archive.a");
        let symlink = stage.path.join("symlink.a");
        std::os::unix::fs::symlink(&sentinel, &symlink).unwrap();
        assert!(copy_regular_output(&symlink, &copy).is_err());
        assert!(!copy.exists());
        fs::hard_link(&sentinel, &copy).unwrap();
        assert!(copy_regular_output(&sentinel, &copy).is_err());
        assert_eq!(fs::read(sentinel).unwrap(), b"untouched sentinel");
    }

    #[test]
    fn validates_before_atomic_install_and_preserves_existing_image_on_failure() {
        let root = TestRoot::new();
        let lane = prepare_lane(root.path(), Target::X86_64).unwrap();
        let pending = lane.join("pending.sys");
        let destination = lane.join("wmilib.sys");
        fs::write(&destination, b"old image").unwrap();
        fs::write(&pending, b"not PE").unwrap();
        assert!(install_image(&pending, &destination, Target::X86_64).is_err());
        assert_eq!(fs::read(&destination).unwrap(), b"old image");
        let image = fixture(Target::X86_64);
        fs::write(&pending, &image).unwrap();
        install_image(&pending, &destination, Target::X86_64).unwrap();
        assert_eq!(fs::read(destination).unwrap(), image);
        assert!(!pending.exists());
    }
}
