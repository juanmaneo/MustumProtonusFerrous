use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, MetadataExt};

use crate::version_dll::{parse_runtime_options, run_step, Runtime};
pub use crate::version_dll::{BuildOptions, Target};

type Result<T> = std::result::Result<T, String>;
const RUNTIME: Runtime = Runtime { name: "vga" };
const TOOL_PATH: &str = "/usr/local/bin:/usr/bin:/bin";
const VERSION_SIZE: usize = 868;
// lld aligns the resource leaf to 16 bytes and the directory size to 8 bytes.
const RESOURCE_DATA: usize = 96;
const RESOURCE_SIZE: usize = (RESOURCE_DATA + VERSION_SIZE + 7) & !7;
const VERSION_STRINGS: [(&str, &str); 8] = [
    ("CompanyName", "Microsoft Corporation"),
    ("FileDescription", "Wine vga"),
    ("FileVersion", "6.1.7600.16385"),
    ("InternalName", "vga.dll"),
    (
        "LegalCopyright",
        "Copyright (c) 1993-2026 the Wine project authors (see the file AUTHORS for a complete list)",
    ),
    ("OriginalFilename", "vga.dll"),
    ("ProductName", "Wine 11.22"),
    ("ProductVersion", "6.1.7600.16385"),
];
const FIXED_VERSION: [u32; 13] = [
    0xfeef04bd, 0x10000, 0x60001, 0x1db04001, 0x60001, 0x1db04001, 0x3f, 0, 0x40004, 2, 0, 0, 0,
];
static NEXT_BUILD: AtomicU64 = AtomicU64::new(0);

pub fn parse_options(args: &[&str]) -> Result<BuildOptions> {
    let options = parse_runtime_options(args, "vga-dll")?;
    validate(options)?;
    Ok(options)
}

fn validate(options: BuildOptions) -> Result<()> {
    if options.build_std {
        return Err("vga-dll has no Rust DLL code; --build-std is not applicable".into());
    }
    Ok(())
}

/// Builds a source-owned resource image, with no CRT or Windows Rust libraries.
/// Every tool runs in a mandatory, bounded sandbox; only repository target/ is writable.
pub fn build_with_options(root: &Path, options: BuildOptions) -> Result<PathBuf> {
    validate(options)?;
    let root = root
        .canonicalize()
        .map_err(|error| format!("cannot resolve {}: {error}", root.display()))?;
    let resource = root.join("crates/mpf-vga-runtime/vga.rc");
    check_file(&resource, false)?;
    let artifacts = prepare_lane(&root, options.target)?;
    let dll = artifacts.join("vga.dll");
    check_file(&dll, true)?;
    let stage = BuildDir::new(&artifacts)?;
    prepare_stage(&stage.path)?;
    let [(resource_name, mut resource), (link_name, mut link)] =
        build_steps(&root, options.target, &stage.path);
    println!("== {resource_name}");
    run_step(resource_name, &mut resource)?;
    let mut res = read_output(&stage.path.join("vga.res"))?;
    normalize_resource(&mut res)?;
    write_new(&stage.path.join("normalized.res"), &res)?;
    println!("== {link_name}");
    run_step(link_name, &mut link)?;
    let mut image = read_output(&stage.path.join("linked.dll"))?;
    normalize_image(&mut image, options.target, &res[64..])?;
    let pending = stage.path.join("vga.dll");
    write_new(&pending, &image)?;
    check_file(&pending, false)?;
    // Like dpnaddr, reject unsafe destinations even though rename doesn't follow them.
    check_file(&dll, true)?;
    fs::rename(&pending, &dll)
        .map_err(|error| format!("cannot install {}: {error}", dll.display()))?;
    Ok(dll)
}

pub(super) fn ensure_directory(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => match fs::create_dir(path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(format!("cannot create {}: {error}", path.display())),
        },
        Err(error) => return Err(format!("cannot inspect {}: {error}", path.display())),
        Ok(_) => {}
    }
    if !fs::symlink_metadata(path)
        .map_err(|error| format!("cannot inspect {}: {error}", path.display()))?
        .file_type()
        .is_dir()
    {
        return Err(format!(
            "not a real directory (symlinks are forbidden): {}",
            path.display()
        ));
    }
    Ok(())
}

fn prepare_lane(root: &Path, target: Target) -> Result<PathBuf> {
    ensure_directory(&root.join("target"))?;
    ensure_directory(&root.join("target/vga-runtime"))?;
    let lane = RUNTIME.artifacts(root, target);
    if target == Target::I686 {
        ensure_directory(&lane)?;
    }
    Ok(lane)
}

pub(super) fn check_file(path: &Path, allow_missing: bool) -> Result<()> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if allow_missing && error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("cannot inspect {}: {error}", path.display())),
    };
    if !metadata.file_type().is_file() {
        return Err(format!(
            "not a regular file (symlinks are forbidden): {}",
            path.display()
        ));
    }
    #[cfg(unix)]
    if metadata.nlink() != 1 {
        return Err(format!("hard-linked file is forbidden: {}", path.display()));
    }
    #[cfg(not(unix))]
    return Err("vga-dll requires Unix hard-link checks".into());
    #[cfg(unix)]
    Ok(())
}

fn read_output(path: &Path) -> Result<Vec<u8>> {
    check_file(path, false)?;
    let size = fs::metadata(path)
        .map_err(|error| format!("cannot stat {}: {error}", path.display()))?
        .len();
    if size > 1024 * 1024 {
        return Err(format!("unexpectedly large vga output: {}", path.display()));
    }
    fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))
}

pub(super) fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| format!("cannot create {}: {error}", path.display()))?;
    file.write_all(bytes)
        .map_err(|error| format!("cannot write {}: {error}", path.display()))
}

pub(super) fn prepare_stage(stage: &Path) -> Result<()> {
    for directory in ["home", "tmp", "xdg", "shm", "run", "dev", "dev/shm"] {
        create_private_dir(&stage.join(directory))
            .map_err(|error| format!("cannot create {directory}: {error}"))?;
    }
    write_new(&stage.join("dev/null"), b"")
}

fn create_private_dir(path: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    builder.mode(0o700);
    builder.create(path)
}

pub(super) struct BuildDir {
    pub(super) path: PathBuf,
}
impl BuildDir {
    fn new(artifacts: &Path) -> Result<Self> {
        Self::new_named(artifacts, "vga")
    }

    pub(super) fn new_named(artifacts: &Path, name: &str) -> Result<Self> {
        for _ in 0..128 {
            let id = NEXT_BUILD.fetch_add(1, Ordering::Relaxed);
            let path = artifacts.join(format!(".{name}-build-{}-{id}", std::process::id()));
            match create_private_dir(&path) {
                Ok(()) => return Ok(Self { path }),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(format!("cannot create {}: {error}", path.display())),
            }
        }
        Err(format!(
            "cannot allocate a fresh build directory in {}",
            artifacts.display()
        ))
    }
}
impl Drop for BuildDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

pub(super) fn u16_at(bytes: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        bytes.get(offset..offset.checked_add(2)?)?.try_into().ok()?,
    ))
}
pub(super) fn u32_at(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(offset..offset.checked_add(4)?)?.try_into().ok()?,
    ))
}
fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}
fn align4(value: usize) -> usize {
    (value + 3) & !3
}

struct VersionBlock {
    key: String,
    kind: u16,
    type_offset: usize,
    value: Range<usize>,
    end: usize,
    children: Vec<VersionBlock>,
}

fn resource_error() -> String {
    "unexpected vga version resource layout".into()
}

fn version_block(data: &[u8], start: usize, limit: usize, depth: usize) -> Result<VersionBlock> {
    if depth > 3 {
        return Err(resource_error());
    }
    let end = start
        .checked_add(u16_at(data, start).ok_or_else(resource_error)? as usize)
        .filter(|end| *end <= limit && *end > start)
        .ok_or_else(resource_error)?;
    let length = u16_at(data, start + 2).ok_or_else(resource_error)? as usize;
    let kind = u16_at(data, start + 4)
        .filter(|kind| *kind <= 1)
        .ok_or_else(resource_error)?;
    let mut cursor = start + 6;
    let mut key = Vec::new();
    loop {
        if cursor + 2 > end {
            return Err(resource_error());
        }
        let ch = u16_at(data, cursor).ok_or_else(resource_error)?;
        cursor += 2;
        if ch == 0 {
            break;
        }
        key.push(ch);
    }
    let value_start = align4(cursor);
    let value_end = value_start
        .checked_add(length * if kind == 1 { 2 } else { 1 })
        .filter(|value_end| *value_end <= end)
        .ok_or_else(resource_error)?;
    if value_start > end || value_end > end || data[cursor..value_start].iter().any(|b| *b != 0) {
        return Err(resource_error());
    }
    cursor = value_end;
    let mut children = Vec::new();
    while cursor < end {
        let aligned = align4(cursor).min(end);
        if data[cursor..aligned].iter().any(|b| *b != 0) {
            return Err(resource_error());
        }
        cursor = aligned;
        if cursor == end {
            break;
        }
        let child = version_block(data, cursor, end, depth + 1)?;
        cursor = child.end;
        children.push(child);
    }
    Ok(VersionBlock {
        key: String::from_utf16(&key).map_err(|_| resource_error())?,
        kind,
        type_offset: start + 4,
        value: value_start..value_end,
        end,
        children,
    })
}

fn expect_block(block: &VersionBlock, key: &str, kind: u16, children: usize) -> Result<()> {
    if block.key != key || block.kind != kind || block.children.len() != children {
        return Err(resource_error());
    }
    Ok(())
}

fn version_offsets(data: &[u8], container_kind: u16) -> Result<[usize; 3]> {
    if data.len() != VERSION_SIZE {
        return Err(resource_error());
    }
    let root = version_block(data, 0, data.len(), 0)?;
    expect_block(&root, "VS_VERSION_INFO", 0, 2)?;
    let fixed: Vec<u8> = FIXED_VERSION
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    if root.end != data.len() || data[root.value.clone()] != fixed {
        return Err(resource_error());
    }
    let strings = &root.children[0];
    let vars = &root.children[1];
    expect_block(strings, "StringFileInfo", container_kind, 1)?;
    expect_block(vars, "VarFileInfo", container_kind, 1)?;
    let table = &strings.children[0];
    expect_block(table, "040904B0", container_kind, VERSION_STRINGS.len())?;
    if [strings, table, vars]
        .iter()
        .any(|block| !block.value.is_empty() || (container_kind == 0 && block.end % 4 != 0))
    {
        return Err(resource_error());
    }
    for (block, (key, value)) in table.children.iter().zip(VERSION_STRINGS) {
        expect_block(block, key, 1, 0)?;
        if data[block.value.clone()] != wide(value) {
            return Err(resource_error());
        }
    }
    let translation = &vars.children[0];
    expect_block(translation, "Translation", 0, 0)?;
    if data[translation.value.clone()] != [0x09, 0x04, 0xb0, 0x04] {
        return Err(resource_error());
    }
    Ok([strings.type_offset, table.type_offset, vars.type_offset])
}

// Wine wrc uses wType=0 for valueless containers and includes trailing DWORD
// padding in their lengths; windres uses 1 and excludes that padding. Validate
// the complete tree first so a rejected input is never partly rewritten.
fn normalize_resource(bytes: &mut [u8]) -> Result<()> {
    if bytes.len() != 64 + VERSION_SIZE
        || u32_at(bytes, 0) != Some(0)
        || u32_at(bytes, 4) != Some(32)
        || u32_at(bytes, 32) != Some(VERSION_SIZE as u32)
        || u32_at(bytes, 36) != Some(32)
        || bytes.get(40..48) != Some(&[0xff, 0xff, 16, 0, 0xff, 0xff, 1, 0])
        || bytes.get(54..56) != Some(&[0, 0])
    {
        return Err(resource_error());
    }
    let offsets = version_offsets(&bytes[64..], 1)?;
    let mut lengths = [0u16; 3];
    for (length, offset) in lengths.iter_mut().zip(offsets) {
        *length = align4(u16_at(bytes, 60 + offset).ok_or_else(resource_error)? as usize) as u16;
    }
    for (offset, length) in offsets.into_iter().zip(lengths) {
        bytes[60 + offset..62 + offset].copy_from_slice(&length.to_le_bytes());
        bytes[64 + offset..66 + offset].copy_from_slice(&[0, 0]);
    }
    version_offsets(&bytes[64..], 0)?;
    Ok(())
}

fn image_error() -> String {
    "unexpected vga PE resource-only/native image layout".into()
}

// This deliberately accepts only the single-section layout produced by our link
// command, not arbitrary PE files. The resource leaf must be the source-built one.
fn validate_image(bytes: &[u8], target: Target, version: &[u8], linked: bool) -> Result<usize> {
    version_offsets(version, 0)?;
    let pe = u32_at(bytes, 60).ok_or_else(image_error)? as usize;
    if pe > bytes.len().saturating_sub(24) {
        return Err(image_error());
    }
    let opt = pe + 24;
    let (machine, magic, opt_size, dirs_offset) = match target {
        Target::X86_64 => (0x8664, 0x20b, 240, 112),
        Target::I686 => (0x14c, 0x10b, 224, 96),
    };
    let flags = u16_at(bytes, pe + 22).ok_or_else(image_error)?;
    let dirs = opt + dirs_offset;
    let section = opt + opt_size;
    let resource_size = RESOURCE_SIZE;
    if bytes.get(..2) != Some(b"MZ")
        || bytes.get(pe..pe + 4) != Some(b"PE\0\0")
        || u16_at(bytes, pe + 4) != Some(machine)
        || u16_at(bytes, pe + 6) != Some(1)
        || u32_at(bytes, pe + 8) != Some(0)
        || u16_at(bytes, pe + 20) != Some(opt_size as u16)
        || flags
            != (if target == Target::I686 { 0x102 } else { 0x22 }) | if linked { 0x2000 } else { 0 }
        || u16_at(bytes, opt) != Some(magic)
        || u32_at(bytes, opt + 4) != Some(0)
        || u32_at(bytes, opt + 16) != Some(0)
        || u32_at(bytes, opt + 32) != Some(4096)
        || u32_at(bytes, opt + 36) != Some(4096)
        || u16_at(bytes, opt + 40) != Some(if linked { 4 } else { 1 })
        || u16_at(bytes, opt + 42) != Some(0)
        || u16_at(bytes, opt + 48) != Some(4)
        || u16_at(bytes, opt + 50) != Some(0)
        || u32_at(bytes, opt + 56) != Some(8192)
        || u32_at(bytes, opt + 60) != Some(4096)
        || u16_at(bytes, opt + 68) != Some(1)
        || u32_at(bytes, dirs - 4) != Some(16)
        || bytes.get(section..section + 8) != Some(b".rsrc\0\0\0")
        || u32_at(bytes, section + 8) != Some(resource_size as u32)
        || u32_at(bytes, section + 12) != Some(4096)
        || u32_at(bytes, section + 16) != Some(4096)
        || u32_at(bytes, section + 20) != Some(4096)
        || u32_at(bytes, section + 36) != Some(0x40000040)
        || section + 40 > 4096
        || bytes.len() != 8192
    {
        return Err(image_error());
    }
    for index in 0..16 {
        let expected = if index == 2 {
            (4096, resource_size as u32)
        } else {
            (0, 0)
        };
        if u32_at(bytes, dirs + index * 8) != Some(expected.0)
            || u32_at(bytes, dirs + index * 8 + 4) != Some(expected.1)
        {
            return Err(image_error());
        }
    }
    let data = &bytes[4096..];
    const TABLE: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0];
    if data[..16] != TABLE
        || data[24..40] != TABLE
        || data[48..64] != TABLE
        || data[16..24] != [16, 0, 0, 0, 24, 0, 0, 0x80]
        || data[40..48] != [1, 0, 0, 0, 48, 0, 0, 0x80]
        || data[64..72] != [0, 0, 0, 0, 72, 0, 0, 0]
        || u32_at(data, 72) != Some((4096 + RESOURCE_DATA) as u32)
        || u32_at(data, 76) != Some(VERSION_SIZE as u32)
        || data[80..RESOURCE_DATA].iter().any(|b| *b != 0)
        || &data[RESOURCE_DATA..RESOURCE_DATA + VERSION_SIZE] != version
        || data[RESOURCE_DATA + VERSION_SIZE..].iter().any(|b| *b != 0)
    {
        return Err(image_error());
    }
    let checksum = opt + 64;
    let expected = if linked {
        0
    } else {
        pe_checksum(bytes, checksum)
    };
    if u32_at(bytes, checksum) != Some(expected) {
        return Err(image_error());
    }
    Ok(opt)
}

pub(super) fn pe_checksum(bytes: &[u8], offset: usize) -> u32 {
    let mut sum = 0u32;
    for (index, word) in bytes.chunks(2).enumerate() {
        if index * 2 == offset || index * 2 == offset + 2 {
            continue;
        }
        sum += u16::from_le_bytes([word[0], *word.get(1).unwrap_or(&0)]) as u32;
        sum = (sum & 0xffff) + (sum >> 16);
    }
    ((sum & 0xffff) + (sum >> 16)) + bytes.len() as u32
}

fn normalize_image(bytes: &mut [u8], target: Target, version: &[u8]) -> Result<()> {
    let opt = validate_image(bytes, target, version, true)?;
    let flags = opt - 2;
    let native_flags = u16_at(bytes, flags).ok_or_else(image_error)? & !0x2000;
    bytes[flags..flags + 2].copy_from_slice(&native_flags.to_le_bytes());
    // spec32.c writes OS version 1.0 independently of subsystem version 4.0.
    bytes[opt + 40..opt + 42].copy_from_slice(&1u16.to_le_bytes());
    let checksum = pe_checksum(bytes, opt + 64);
    bytes[opt + 64..opt + 68].copy_from_slice(&checksum.to_le_bytes());
    validate_image(bytes, target, version, false)?;
    Ok(())
}

pub(super) fn option_path(prefix: &str, path: &Path) -> OsString {
    let mut option = OsString::from(prefix);
    option.push(path);
    option
}

pub(super) fn bounded(root: &Path, stage: &Path, program: &str) -> Command {
    let mut command = Command::new("/usr/bin/timeout");
    command
        .env_clear()
        .args([
            "--kill-after=5s",
            "60s",
            "/usr/bin/bwrap",
            "--die-with-parent",
            "--new-session",
            "--unshare-user",
            "--disable-userns",
            "--unshare-pid",
            "--unshare-net",
            "--unshare-ipc",
            "--unshare-uts",
            "--cap-drop",
            "ALL",
            "--ro-bind",
            "/",
            "/",
            "--bind",
        ])
        .arg(root.join("target"))
        .arg(root.join("target"))
        .arg("--bind")
        .arg(stage.join("tmp"))
        .arg("/tmp")
        .arg("--ro-bind")
        .arg(stage.join("run"))
        .arg("/run")
        .arg("--ro-bind")
        .arg(stage.join("dev"))
        .arg("/dev")
        .args(["--dev-bind", "/dev/null", "/dev/null", "--bind"])
        .arg(stage.join("shm"))
        .arg("/dev/shm")
        .args(["--proc", "/proc", "--chdir"])
        .arg(root)
        .args(["--", program])
        .current_dir(root)
        .stdin(Stdio::null())
        .env("PATH", TOOL_PATH)
        .env("LC_ALL", "C")
        .env("HOME", stage.join("home"));
    for name in ["TMPDIR", "TMP", "TEMP"] {
        command.env(name, stage.join("tmp"));
    }
    for name in [
        "XDG_CONFIG_HOME",
        "XDG_CACHE_HOME",
        "XDG_DATA_HOME",
        "XDG_STATE_HOME",
        "XDG_RUNTIME_DIR",
    ] {
        command.env(name, stage.join("xdg"));
    }
    command
}

fn build_steps(root: &Path, target: Target, stage: &Path) -> [(&'static str, Command); 2] {
    let (windres, machine) = match target {
        Target::X86_64 => ("x86_64-w64-mingw32-windres", "/machine:x64"),
        Target::I686 => ("i686-w64-mingw32-windres", "/machine:x86"),
    };
    let mut resource = bounded(root, stage, windres);
    resource
        .args(["--input-format=rc", "--output-format=res", "-i"])
        .arg(root.join("crates/mpf-vga-runtime/vga.rc"))
        .arg("-o")
        .arg(stage.join("vga.res"));
    // lld's /noentry is for DLL links. After a resource-only image audit, clear
    // IMAGE_FILE_DLL and lower the OS version to winebuild's native source header.
    let mut link = bounded(root, stage, "lld-link");
    link.args([
        "/dll",
        "/noentry",
        "/nodefaultlib",
        "/lldignoreenv",
        "/timestamp:0",
        "/manifest:no",
        "/subsystem:native,4.0",
        "/filealign:4096",
        machine,
    ]);
    if target == Target::I686 {
        link.arg("/safeseh:no");
    }
    link.arg(option_path("/out:", &stage.join("linked.dll")))
        .arg(option_path("/implib:", &stage.join("vga.lib")))
        .arg(stage.join("normalized.res"));
    [
        ("compile vga version resource", resource),
        ("link vga native resource image", link),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::os::unix::fs::{symlink, PermissionsExt};

    fn put16(bytes: &mut [u8], offset: usize, value: u16) {
        bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    }
    fn put32(bytes: &mut [u8], offset: usize, value: u32) {
        bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    fn block(key: &str, kind: u16, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
        let mut bytes = vec![0; 6];
        put16(
            &mut bytes,
            2,
            (value.len() / if kind == 1 { 2 } else { 1 }) as u16,
        );
        put16(&mut bytes, 4, kind);
        bytes.extend(wide(key));
        bytes.resize(align4(bytes.len()), 0);
        bytes.extend(value);
        for child in children {
            bytes.resize(align4(bytes.len()), 0);
            bytes.extend(child);
        }
        let len = bytes.len() as u16;
        put16(&mut bytes, 0, len);
        bytes
    }
    fn version() -> Vec<u8> {
        let strings: Vec<_> = VERSION_STRINGS
            .iter()
            .map(|(key, value)| block(key, 1, &wide(value), &[]))
            .collect();
        let table = block("040904B0", 1, &[], &strings);
        let strings = block("StringFileInfo", 1, &[], &[table]);
        let translation = block("Translation", 0, &[0x09, 0x04, 0xb0, 0x04], &[]);
        let vars = block("VarFileInfo", 1, &[], &[translation]);
        let fixed: Vec<_> = FIXED_VERSION
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect();
        let data = block("VS_VERSION_INFO", 0, &fixed, &[strings, vars]);
        assert_eq!(data.len(), VERSION_SIZE);
        data
    }
    fn res() -> Vec<u8> {
        let mut bytes = vec![0; 64];
        put32(&mut bytes, 4, 32);
        put32(&mut bytes, 32, VERSION_SIZE as u32);
        put32(&mut bytes, 36, 32);
        bytes[40..48].copy_from_slice(&[0xff, 0xff, 16, 0, 0xff, 0xff, 1, 0]);
        bytes.extend(version());
        bytes
    }
    fn linked_image(target: Target, version: &[u8]) -> Vec<u8> {
        let mut bytes = vec![0; 8192];
        bytes[..2].copy_from_slice(b"MZ");
        put32(&mut bytes, 60, 0x80);
        bytes[0x80..0x84].copy_from_slice(b"PE\0\0");
        let (machine, magic, opt_size, dirs_offset, flags) = match target {
            Target::X86_64 => (0x8664, 0x20b, 240, 112, 0x2022),
            Target::I686 => (0x14c, 0x10b, 224, 96, 0x2102),
        };
        put16(&mut bytes, 0x84, machine);
        put16(&mut bytes, 0x86, 1);
        put16(&mut bytes, 0x94, opt_size as u16);
        put16(&mut bytes, 0x96, flags);
        let opt = 0x98;
        put16(&mut bytes, opt, magic);
        for (offset, value) in [(32, 4096), (36, 4096), (56, 8192), (60, 4096)] {
            put32(&mut bytes, opt + offset, value);
        }
        put16(&mut bytes, opt + 40, 4);
        put16(&mut bytes, opt + 48, 4);
        put16(&mut bytes, opt + 68, 1);
        let dirs = opt + dirs_offset;
        put32(&mut bytes, dirs - 4, 16);
        put32(&mut bytes, dirs + 16, 4096);
        put32(&mut bytes, dirs + 20, RESOURCE_SIZE as u32);
        let section = opt + opt_size;
        bytes[section..section + 8].copy_from_slice(b".rsrc\0\0\0");
        for (offset, value) in [
            (8, RESOURCE_SIZE as u32),
            (12, 4096),
            (16, 4096),
            (20, 4096),
            (36, 0x40000040),
        ] {
            put32(&mut bytes, section + offset, value);
        }
        for offset in [4096, 4120, 4144] {
            put16(&mut bytes, offset + 14, 1);
        }
        bytes[4112..4120].copy_from_slice(&[16, 0, 0, 0, 24, 0, 0, 0x80]);
        bytes[4136..4144].copy_from_slice(&[1, 0, 0, 0, 48, 0, 0, 0x80]);
        put32(&mut bytes, 4164, 72);
        put32(&mut bytes, 4168, (4096 + RESOURCE_DATA) as u32);
        put32(&mut bytes, 4172, VERSION_SIZE as u32);
        let leaf = 4096 + RESOURCE_DATA;
        bytes[leaf..leaf + VERSION_SIZE].copy_from_slice(version);
        bytes
    }

    #[test]
    fn options_are_only_the_two_resource_only_targets() {
        assert_eq!(parse_options(&[]).unwrap(), BuildOptions::default());
        for (triple, target) in [
            ("x86_64-pc-windows-gnu", Target::X86_64),
            ("i686-pc-windows-gnu", Target::I686),
        ] {
            assert_eq!(
                parse_options(&["--target", triple]).unwrap(),
                BuildOptions {
                    target,
                    build_std: false
                }
            );
            assert!(parse_options(&["--target", triple, "--build-std"]).is_err());
            assert!(validate(BuildOptions {
                target,
                build_std: true
            })
            .is_err());
        }
        for args in [
            vec!["--build-std"],
            vec!["--target"],
            vec!["--target", "bad"],
            vec!["extra"],
            vec![
                "--target",
                "i686-pc-windows-gnu",
                "--target",
                "i686-pc-windows-gnu",
            ],
        ] {
            assert!(parse_options(&args).is_err(), "{args:?}");
        }
    }

    #[test]
    fn resource_normalization_changes_only_container_types_and_lengths() {
        let mut bytes = res();
        let offsets = version_offsets(&bytes[64..], 1).unwrap();
        let mut expected = bytes.clone();
        for offset in offsets {
            let length = align4(u16_at(&expected, 60 + offset).unwrap() as usize) as u16;
            put16(&mut expected, 60 + offset, length);
            put16(&mut expected, 64 + offset, 0);
        }
        normalize_resource(&mut bytes).unwrap();
        assert_eq!(bytes, expected);
        version_offsets(&bytes[64..], 0).unwrap();
        assert!(normalize_resource(&mut bytes).is_err());
    }

    #[test]
    fn corrupt_resources_are_rejected_without_partial_rewrites() {
        let original = res();
        for len in 0..original.len() {
            assert!(normalize_resource(&mut original[..len].to_vec()).is_err());
        }
        let containers = version_offsets(&original[64..], 1).unwrap();
        for offset in [
            0,
            4,
            32,
            36,
            40,
            44,
            54,
            64,
            66,
            68,
            70,
            104,
            64 + containers[2],
            original.len() - 1,
        ] {
            let mut bad = original.clone();
            bad[offset] ^= 0x80;
            let before = bad.clone();
            assert!(normalize_resource(&mut bad).is_err(), "offset {offset}");
            assert_eq!(bad, before);
        }
        let mut bad = original.clone();
        bad[66..68].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(normalize_resource(&mut bad).is_err());
        let mut bad = original;
        bad.extend([0; 4]);
        assert!(normalize_resource(&mut bad).is_err());
    }

    #[test]
    fn image_normalization_changes_only_dll_bit_os_major_and_checksum() {
        let mut resource = res();
        normalize_resource(&mut resource).unwrap();
        let version = &resource[64..];
        for target in [Target::X86_64, Target::I686] {
            let mut image = linked_image(target, version);
            let before = image.clone();
            let opt = validate_image(&image, target, version, true).unwrap();
            normalize_image(&mut image, target, version).unwrap();
            assert_eq!(validate_image(&image, target, version, false).unwrap(), opt);
            assert_eq!(u16_at(&image, opt - 2).unwrap() & 0x2000, 0);
            assert_eq!(u16_at(&image, opt + 40), Some(1));
            assert_eq!(u16_at(&image, opt + 42), Some(0));
            assert_eq!(u16_at(&image, opt + 48), Some(4));
            assert_eq!(u16_at(&image, opt + 50), Some(0));
            let mut expected = before;
            expected[opt - 1] &= !0x20;
            put16(&mut expected, opt + 40, 1);
            let checksum = pe_checksum(&expected, opt + 64);
            put32(&mut expected, opt + 64, checksum);
            assert_eq!(image, expected);
            assert!(normalize_image(&mut image, target, version).is_err());
            image[opt + 64] ^= 1;
            assert!(validate_image(&image, target, version, false).is_err());
        }
    }

    #[test]
    fn corrupt_images_are_rejected_without_partial_rewrites() {
        let mut resource = res();
        normalize_resource(&mut resource).unwrap();
        let version = &resource[64..];
        for target in [Target::X86_64, Target::I686] {
            let original = linked_image(target, version);
            let opt = 0x98;
            let (dirs, section) = match target {
                Target::X86_64 => (opt + 112, opt + 240),
                Target::I686 => (opt + 96, opt + 224),
            };
            for len in [0, 1, 60, 64, 0x80, opt, section, 4096, 8191] {
                assert!(normalize_image(&mut original[..len].to_vec(), target, version).is_err());
            }
            let mut offsets = vec![
                0,
                60,
                0x80,
                0x84,
                0x86,
                0x88,
                0x94,
                0x97,
                opt,
                opt + 4,
                opt + 16,
                opt + 32,
                opt + 36,
                opt + 40,
                opt + 41,
                opt + 42,
                opt + 43,
                opt + 48,
                opt + 49,
                opt + 50,
                opt + 51,
                opt + 56,
                opt + 60,
                opt + 64,
                opt + 68,
                dirs - 4,
                section,
                section + 8,
                section + 12,
                section + 16,
                section + 20,
                section + 36,
                4096,
                4112,
                4136,
                4160,
                4168,
                4172,
                4176,
                4184,
                8191,
            ];
            offsets.extend((0..16).flat_map(|i| [dirs + i * 8, dirs + i * 8 + 4]));
            for offset in offsets {
                let mut bad = original.clone();
                bad[offset] ^= 0x80;
                let before = bad.clone();
                assert!(
                    normalize_image(&mut bad, target, version).is_err(),
                    "offset {offset}"
                );
                assert_eq!(bad, before);
            }
            let mut bad = original.clone();
            put32(&mut bad, 60, u32::MAX);
            assert!(normalize_image(&mut bad, target, version).is_err());
            let other = if target == Target::I686 {
                Target::X86_64
            } else {
                Target::I686
            };
            assert!(normalize_image(&mut original.clone(), other, version).is_err());
        }
    }

    #[test]
    fn os_and_subsystem_versions_are_checked_before_and_after_normalization() {
        let mut resource = res();
        normalize_resource(&mut resource).unwrap();
        let version = &resource[64..];
        let opt = 0x98;
        for target in [Target::X86_64, Target::I686] {
            let linked = linked_image(target, version);
            for (offset, value) in [(40, 1), (40, 5), (42, 1), (48, 1), (50, 1)] {
                let mut bad = linked.clone();
                put16(&mut bad, opt + offset, value);
                let before = bad.clone();
                assert!(normalize_image(&mut bad, target, version).is_err());
                assert_eq!(bad, before);
            }
            let mut native = linked;
            normalize_image(&mut native, target, version).unwrap();
            for (offset, value) in [(40, 0), (40, 4), (42, 1), (48, 1), (50, 1)] {
                let mut bad = native.clone();
                put16(&mut bad, opt + offset, value);
                // Keep the checksum valid so the header version check must reject it.
                let checksum = pe_checksum(&bad, opt + 64);
                put32(&mut bad, opt + 64, checksum);
                assert!(validate_image(&bad, target, version, false).is_err());
            }
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn sandbox_hides_host_devices_and_detaches_stdin() {
        use std::io::{IsTerminal, Read};
        use std::os::unix::fs::FileTypeExt;

        const MARKER: &str = "MPF_VGA_BUILDER_SANDBOX_PROBE";
        const ARGS: [&str; 3] = [
            "--exact",
            "vga_dll::tests::sandbox_hides_host_devices_and_detaches_stdin",
            "--nocapture",
        ];
        let mode = std::env::var(MARKER).unwrap_or_default();
        if mode == "probe" {
            let mut devices: Vec<_> = fs::read_dir("/dev")
                .unwrap()
                .map(|entry| entry.unwrap().file_name())
                .collect();
            devices.sort();
            assert_eq!(devices, ["null", "shm"]);
            let stdin = fs::metadata("/proc/self/fd/0").unwrap();
            assert!(stdin.file_type().is_char_device());
            assert_eq!(stdin.rdev(), fs::metadata("/dev/null").unwrap().rdev());
            assert!(!std::io::stdin().is_terminal());
            assert_eq!(std::io::stdin().read_to_end(&mut Vec::new()).unwrap(), 0);
            let stat = fs::read_to_string("/proc/self/stat").unwrap();
            let fields: Vec<_> = stat
                .rsplit_once(") ")
                .unwrap()
                .1
                .split_whitespace()
                .collect();
            assert_eq!(fields[4], "0", "child must have no controlling terminal");
            assert!(fs::write("/dev/escape", b"forbidden").is_err());
            fs::write("/dev/shm/probe", b"target-backed shm").unwrap();
            return;
        }

        let fixture = TestRoot::new();
        let lane = prepare_lane(fixture.path(), Target::X86_64).unwrap();
        let stage = BuildDir::new(&lane).unwrap();
        prepare_stage(&stage.path).unwrap();
        let executable = std::env::current_exe().unwrap();
        let output = if mode == "parent" {
            let mut command = bounded(fixture.path(), &stage.path, executable.to_str().unwrap());
            command
                .args(ARGS)
                .env(MARKER, "probe")
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            // Unlike Command::output(), spawn() preserves inherited stdin unless
            // bounded() explicitly overrides it. This parent has a regular-file stdin.
            let output = command.spawn().unwrap().wait_with_output().unwrap();
            if output.status.success() {
                assert_eq!(
                    fs::read(stage.path.join("shm/probe")).unwrap(),
                    b"target-backed shm"
                );
            }
            output
        } else {
            let input = stage.path.join("inherited-input");
            write_new(&input, b"must not reach the sandbox").unwrap();
            Command::new("/usr/bin/timeout")
                .args(["--kill-after=5s", "70s"])
                .arg(executable)
                .args(ARGS)
                .env(MARKER, "parent")
                .stdin(fs::File::open(input).unwrap())
                .output()
                .unwrap()
        };
        assert!(
            output.status.success(),
            "sandbox probe failed: {}\n{}\n{}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn tools_are_bounded_sandboxed_resource_only_and_space_safe() {
        let root = Path::new("/workspace with spaces");
        let stage = root.join("target/vga-runtime/.fresh-build");
        for (target, machine, windres) in [
            (Target::X86_64, "/machine:x64", "x86_64-w64-mingw32-windres"),
            (Target::I686, "/machine:x86", "i686-w64-mingw32-windres"),
        ] {
            let steps = build_steps(root, target, &stage);
            for (_, command) in &steps {
                assert_eq!(command.get_program(), "/usr/bin/timeout");
                let args: Vec<_> = command.get_args().collect();
                for required in [
                    "--kill-after=5s",
                    "60s",
                    "/usr/bin/bwrap",
                    "--die-with-parent",
                    "--new-session",
                    "--unshare-user",
                    "--disable-userns",
                    "--unshare-pid",
                    "--unshare-net",
                    "--unshare-ipc",
                    "--unshare-uts",
                    "--cap-drop",
                    "ALL",
                    "--ro-bind",
                    "/tmp",
                    "/run",
                    "/dev/shm",
                    "/proc",
                ] {
                    assert!(args.contains(&std::ffi::OsStr::new(required)), "{required}");
                }
                assert!(args.windows(3).any(|a| a == ["--ro-bind", "/", "/"]));
                assert!(args
                    .windows(3)
                    .any(|a| a[0] == "--ro-bind" && a[1] == stage.join("dev") && a[2] == "/dev"));
                assert!(!args.windows(3).any(|a| a == ["--ro-bind", "/dev", "/dev"]));
                assert!(args
                    .windows(3)
                    .any(|a| a == ["--dev-bind", "/dev/null", "/dev/null"]));
                assert!(args
                    .windows(3)
                    .any(|a| a[0] == "--bind" && a[1] == stage.join("shm") && a[2] == "/dev/shm"));
                let target_dir = root.join("target");
                assert!(args
                    .windows(3)
                    .any(|a| a[0] == "--bind" && a[1] == target_dir && a[2] == target_dir));
                assert_eq!(command.get_current_dir(), Some(root));
                let env: std::collections::BTreeMap<_, _> = command.get_envs().collect();
                assert_eq!(env.len(), 11);
                assert_eq!(
                    env[std::ffi::OsStr::new("PATH")],
                    Some(std::ffi::OsStr::new(TOOL_PATH))
                );
                assert_eq!(
                    env[std::ffi::OsStr::new("HOME")],
                    Some(stage.join("home").as_os_str())
                );
            }
            let resource: Vec<_> = steps[0].1.get_args().collect();
            assert!(resource.contains(&std::ffi::OsStr::new(windres)));
            assert!(resource.contains(&root.join("crates/mpf-vga-runtime/vga.rc").as_os_str()));
            let link: Vec<_> = steps[1].1.get_args().collect();
            for flag in [
                "/dll",
                "/noentry",
                "/nodefaultlib",
                "/lldignoreenv",
                "/timestamp:0",
                "/manifest:no",
                "/subsystem:native,4.0",
                "/filealign:4096",
                machine,
            ] {
                assert!(link.contains(&std::ffi::OsStr::new(flag)), "{flag}");
            }
            assert!(link.contains(&option_path("/out:", &stage.join("linked.dll")).as_os_str()));
            assert!(link.contains(&stage.join("normalized.res").as_os_str()));
            assert_eq!(
                link.contains(&std::ffi::OsStr::new("/safeseh:no")),
                target == Target::I686
            );
            assert!(!link
                .iter()
                .any(|arg| arg.to_string_lossy().ends_with(".def")));
        }
    }

    struct TestRoot(BuildDir);
    impl TestRoot {
        fn new() -> Self {
            let target = Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .unwrap()
                .join("target");
            ensure_directory(&target).unwrap();
            let root = Self(BuildDir::new(&target).unwrap());
            let resource = root.path().join("crates/mpf-vga-runtime");
            fs::create_dir_all(&resource).unwrap();
            fs::write(resource.join("vga.rc"), "fixture").unwrap();
            root
        }
        fn path(&self) -> &Path {
            &self.0.path
        }
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinks_in_every_lane_ancestor() {
        for component in ["target", "target/vga-runtime", "target/vga-runtime/i686"] {
            let fixture = TestRoot::new();
            let root = fixture.path();
            let outside = root.join("outside");
            fs::create_dir(&outside).unwrap();
            let link = root.join(component);
            fs::create_dir_all(link.parent().unwrap()).unwrap();
            symlink(&outside, &link).unwrap();
            let error = build_with_options(
                root,
                BuildOptions {
                    target: Target::I686,
                    build_std: false,
                },
            )
            .unwrap_err();
            assert!(error.contains("symlinks are forbidden"), "{error}");
            assert!(fs::read_dir(&outside).unwrap().next().is_none());
        }
    }

    #[cfg(unix)]
    #[test]
    fn rejects_linked_and_nonregular_destinations_without_touching_them() {
        for target in [Target::X86_64, Target::I686] {
            for kind in ["symlink", "hardlink", "directory"] {
                let fixture = TestRoot::new();
                let lane = prepare_lane(fixture.path(), target).unwrap();
                let sentinel = fixture.path().join("sentinel");
                fs::write(&sentinel, b"unchanged").unwrap();
                let destination = lane.join("vga.dll");
                match kind {
                    "symlink" => symlink(&sentinel, &destination).unwrap(),
                    "hardlink" => fs::hard_link(&sentinel, &destination).unwrap(),
                    _ => fs::create_dir(&destination).unwrap(),
                }
                let error = build_with_options(
                    fixture.path(),
                    BuildOptions {
                        target,
                        build_std: false,
                    },
                )
                .unwrap_err();
                assert!(
                    error.contains(if kind == "hardlink" {
                        "hard-linked"
                    } else {
                        "symlinks are forbidden"
                    }),
                    "{error}"
                );
                assert_eq!(fs::read(&sentinel).unwrap(), b"unchanged");
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn stages_are_private_fresh_and_outputs_are_create_new() {
        let fixture = TestRoot::new();
        let lane = prepare_lane(fixture.path(), Target::X86_64).unwrap();
        let sentinel = fixture.path().join("sentinel");
        fs::write(&sentinel, b"unchanged").unwrap();
        symlink(&sentinel, lane.join("vga.res")).unwrap();
        let first = BuildDir::new(&lane).unwrap();
        let second = BuildDir::new(&lane).unwrap();
        assert_ne!(first.path, second.path);
        assert_eq!(
            fs::metadata(&first.path).unwrap().permissions().mode() & 0o777,
            0o700
        );
        let output = first.path.join("normalized.res");
        symlink(&sentinel, &output).unwrap();
        assert!(write_new(&output, b"bad").is_err());
        assert_eq!(fs::read(&sentinel).unwrap(), b"unchanged");
        let path = second.path.clone();
        drop(second);
        assert!(!path.exists());
    }

    #[test]
    fn missing_input_and_forbidden_options_fail_before_artifacts() {
        let fixture = TestRoot::new();
        fs::remove_file(fixture.path().join("crates/mpf-vga-runtime/vga.rc")).unwrap();
        assert!(build_with_options(fixture.path(), BuildOptions::default()).is_err());
        assert!(build_with_options(
            fixture.path(),
            BuildOptions {
                target: Target::I686,
                build_std: true
            }
        )
        .unwrap_err()
        .contains("no Rust DLL code"));
        assert!(!fixture.path().join("target").exists());
    }
}
