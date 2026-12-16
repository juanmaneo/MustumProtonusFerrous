//! Native fontsub.dll versus the installed Wine 11.22 builtin (Linux host).
//!
//! MPF_FONTSUB_RUNTIME_LIVE=1 cargo test --locked --offline -p mpf-fontsub-runtime \
//!   --test live_runtime_oracle -- --ignored --nocapture
//!
//! MPF_FONTSUB_RUNTIME_TARGET=i686-pc-windows-gnu selects the 32-bit lane;
//! MPF_FONTSUB_RUNTIME_BUILD_STD=1 explicitly enables its offline core build.
//! Default: x86_64-pc-windows-gnu. Both use fresh win64/new-WoW64 prefixes.
//! Executable-only overrides: MPF_WINE, MPF_WINESERVER, MPF_WINEBUILD,
//! MPF_MINGW_GCC, MPF_MINGW_OBJDUMP, MPF_CLANG, MPF_MINGW_OBJCOPY,
//! MPF_MINGW_DLLTOOL. Objcopy/dlltool are needed only by the i686 SEH helper.
//! No shell argument strings are interpreted. The GCC probe has 78 observations;
//! caller-SEH adds 8 builtin rows or 12 candidate rows. Full traces are checked
//! independently before comparing the common rows; four candidate rows are native-only.
//! Download only the four PINNED_SOURCES at WINE_PIN into target/wine before live runs.
//! Use direct installed Cargo/Rustc paths and a preseeded CARGO_HOME under target/.
//! All writable state, snapshots, commands, logs and full diffs stay under target/.
//! Requires /usr/bin/bwrap with user/network namespaces; never runs unconfined.
//! Every child gets a read-only host root, masked /run and repo-backed /tmp and /dev/shm.
//! Assumes trusted tools and a repo not concurrently modified by an adversary;
//! path checks do not defend against concurrent symlink/mount replacement.
//! This file also supports rustc --test (set CARGO_MANIFEST_DIR and CARGO at build
//! time); its ordinary host tests need neither Wine nor the runtime library.

#![cfg(target_os = "linux")]

#[cfg(test)]
#[path = "data/host-contract.rs"]
mod contract;

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Seek, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};

type Result<T> = std::result::Result<T, String>;

const EXPORTS: [&str; 2] = ["CreateFontPackage", "MergeFontPackage"];
const STUB_ORDINALS: [usize; 1] = [2];
const MISSING_NAMES: [&str; 7] = [
    "createfontpackage",
    "mergefontpackage",
    "_CreateFontPackage",
    "CreateFontPackage@68",
    "_CreateFontPackage@68",
    "MergeFontPackage@0",
    "NoSuchExport",
];
const EXPECTED_OBSERVATIONS: usize = 78;
const BUILTIN_UNWIND_OBSERVATIONS: usize = 8;
const CANDIDATE_UNWIND_OBSERVATIONS: usize = 12;
const BUILTIN_COMBINED_OBSERVATIONS: usize = 86;
const CANDIDATE_COMBINED_OBSERVATIONS: usize = 90;
const EXPECTED_LOADS: usize = 1;
const PROBE_SOURCE: &str = include_str!("data/fontsub-runtime-oracle.c");
const UNWIND_SOURCE: &str = include_str!("data/fontsub-unwind-oracle.c");
const SEH_HANDLER_DEF: &str = "LIBRARY msvcrt.dll\nEXPORTS\n    _except_handler3\n";
const WINE_PIN: &str = "9f8c4ae4d35c7ff4153267aba9618c026f5f5583";
const WINE_SPEC: &str = "@ cdecl CreateFontPackage(ptr long ptr ptr ptr long long long long long long ptr long ptr ptr ptr ptr)\n@ stub MergeFontPackage\n";
const PINNED_SOURCES: [(&str, &str); 4] = [
    (
        "dlls/fontsub/main.c",
        "bb8fcfee8d99c92a33411663e1935500e62d14783c5115518b7cc0f2d81a6ace",
    ),
    (
        "dlls/fontsub/fontsub.spec",
        "e73e839bb8be15cbdd49ba8f8d124b95011b0c206373df6d3edb0cb4258ebf53",
    ),
    (
        "dlls/fontsub/Makefile.in",
        "d209584e6907d88f46d220fb8acf3711b0046320aa0382bf01e6290a7846f751",
    ),
    (
        "include/fontsub.h",
        "127068c5365590da9baac0b6aaa6b3e467d263e7379fc13a3f3f978073ee16c1",
    ),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    X86_64,
    I686,
}

impl Target {
    fn triple(self) -> &'static str {
        match self {
            Self::X86_64 => "x86_64-pc-windows-gnu",
            Self::I686 => "i686-pc-windows-gnu",
        }
    }
    fn gcc(self) -> &'static str {
        match self {
            Self::X86_64 => "/usr/bin/x86_64-w64-mingw32-gcc",
            Self::I686 => "/usr/bin/i686-w64-mingw32-gcc",
        }
    }
    fn objdump(self) -> &'static str {
        match self {
            Self::X86_64 => "/usr/bin/x86_64-w64-mingw32-objdump",
            Self::I686 => "/usr/bin/i686-w64-mingw32-objdump",
        }
    }
    fn objcopy(self) -> &'static str {
        match self {
            Self::X86_64 => "/usr/bin/x86_64-w64-mingw32-objcopy",
            Self::I686 => "/usr/bin/i686-w64-mingw32-objcopy",
        }
    }
    fn dlltool(self) -> &'static str {
        match self {
            Self::X86_64 => "/usr/bin/x86_64-w64-mingw32-dlltool",
            Self::I686 => "/usr/bin/i686-w64-mingw32-dlltool",
        }
    }
    fn candidate(self) -> &'static str {
        match self {
            Self::X86_64 => "target/fontsub-runtime/fontsub.dll",
            Self::I686 => "target/fontsub-runtime/i686/fontsub.dll",
        }
    }
    fn definition(self) -> &'static str {
        match self {
            Self::X86_64 => "fontsub.def",
            Self::I686 => "fontsub-i686.def",
        }
    }
    fn builtin_module(self) -> &'static str {
        match self {
            Self::X86_64 => "C:\\windows\\system32\\fontsub.dll",
            Self::I686 => "C:\\windows\\syswow64\\fontsub.dll",
        }
    }
    fn builtin_file(self) -> &'static str {
        match self {
            Self::X86_64 => "prefix/drive_c/windows/system32/fontsub.dll",
            Self::I686 => "prefix/drive_c/windows/syswow64/fontsub.dll",
        }
    }
    fn winebuild_target(self) -> &'static str {
        match self {
            Self::X86_64 => "x86_64-windows",
            Self::I686 => "i386-windows",
        }
    }
    fn pe_headers(self) -> (u16, u16) {
        match self {
            Self::X86_64 => (0x8664, 0x020b),
            Self::I686 => (0x014c, 0x010b),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LiveOptions {
    target: Target,
    build_std: bool,
}

impl LiveOptions {
    fn parse(target: Option<&OsStr>, build_std: Option<&OsStr>) -> Result<Self> {
        let target = match target {
            None => Target::X86_64,
            Some(value) if value == "x86_64-pc-windows-gnu" => Target::X86_64,
            Some(value) if value == "i686-pc-windows-gnu" => Target::I686,
            other => return Err(format!("unsupported MPF_FONTSUB_RUNTIME_TARGET: {other:?}")),
        };
        let build_std = match build_std {
            None => false,
            Some(value) if value == "1" => true,
            other => {
                return Err(format!(
                    "MPF_FONTSUB_RUNTIME_BUILD_STD must be unset or 1: {other:?}"
                ))
            }
        };
        if build_std && target != Target::I686 {
            return Err("MPF_FONTSUB_RUNTIME_BUILD_STD=1 requires MPF_FONTSUB_RUNTIME_TARGET=i686-pc-windows-gnu".into());
        }
        Ok(Self { target, build_std })
    }
}

fn tool(variable: &str, default: &str) -> OsString {
    let value = env::var_os(variable).unwrap_or_else(|| default.into());
    assert!(!value.is_empty(), "{variable} must name one executable");
    value
}

fn artifact_parent(root: &Path, name: &str) -> Result<PathBuf> {
    fn create_and_check(path: &Path, allowed: &Path) -> Result<PathBuf> {
        match fs::create_dir(path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(format!("create {}: {error}", path.display())),
        }
        let resolved = path.canonicalize().map_err(|error| error.to_string())?;
        if !resolved.is_dir()
            || !resolved.starts_with(allowed)
            || resolved == allowed
            || resolved != path
        {
            return Err(format!(
                "artifact directory escapes {}: {}",
                allowed.display(),
                path.display()
            ));
        }
        Ok(resolved)
    }
    let target = create_and_check(&root.join("target"), root)?;
    create_and_check(&target.join(name), &target)
}

fn new_file(path: &Path) -> io::Result<File> {
    OpenOptions::new().write(true).create_new(true).open(path)
}

fn write_new(path: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> io::Result<()> {
    new_file(path.as_ref())?.write_all(contents.as_ref())
}

fn copy_new(source: &Path, destination: &Path) -> io::Result<u64> {
    io::copy(&mut File::open(source)?, &mut new_file(destination)?)
}

fn prepare(directory: &Path) -> Result<()> {
    for name in ["home", "tmp", "xdg", "cargo-home", "run", "dev", "dev/shm"] {
        fs::create_dir(directory.join(name)).map_err(|error| error.to_string())?;
    }
    // Only /dev/null is exposed as a device; the rest of /dev is repo-backed.
    new_file(&directory.join("dev/null")).map_err(|error| error.to_string())?;
    fs::set_permissions(directory.join("xdg"), fs::Permissions::from_mode(0o700))
        .map_err(|error| error.to_string())
}

// TMPDIR alone cannot contain Wine's /tmp/.wine-UID server sockets/locks.
// Reuse the same backing directories (and prefix inode) for init, probes and
// shutdown. Filesystem Unix sockets work across these private network namespaces;
// abstract sockets cannot collide with those on the host. Never fall back.
fn bounded(root: &Path, work: &Path, program: &OsStr, duration: &str) -> Command {
    assert!(root.is_absolute() && work.starts_with(root.join("target")));
    assert!(!work
        .components()
        .any(|part| part == std::path::Component::ParentDir));
    let mut command = Command::new("/usr/bin/timeout");
    command
        .args(["--kill-after=3s", duration, "/usr/bin/bwrap"])
        .args([
            "--die-with-parent",
            "--unshare-user",
            "--disable-userns",
            "--unshare-net",
            "--cap-drop",
            "ALL",
            "--ro-bind",
            "/",
            "/",
            "--bind",
        ])
        .arg(root)
        .arg(root)
        .arg("--bind")
        .arg(work.join("tmp"))
        .arg("/tmp")
        .arg("--ro-bind")
        .arg(work.join("run"))
        .arg("/run")
        .arg("--ro-bind")
        .arg(work.join("dev"))
        .arg("/dev")
        .args(["--dev-bind", "/dev/null", "/dev/null", "--bind"])
        .arg(work.join("dev/shm"))
        .arg("/dev/shm")
        .arg("--chdir")
        .arg(root)
        .arg("--")
        .arg(program)
        .current_dir(root)
        .stdin(Stdio::null())
        .env_clear()
        .env("PATH", "/usr/bin:/bin");
    for key in ["TMPDIR", "TMP", "TEMP"] {
        command.env(key, work.join("tmp"));
    }
    for key in [
        "XDG_CONFIG_HOME",
        "XDG_CACHE_HOME",
        "XDG_DATA_HOME",
        "XDG_STATE_HOME",
        "XDG_RUNTIME_DIR",
        "XDG_CONFIG_DIRS",
        "XDG_DATA_DIRS",
    ] {
        command.env(key, work.join("xdg"));
    }
    command
        .env("HOME", work.join("home"))
        .env(
            "CARGO_HOME",
            root.join("target/version-runtime-live-runner/cargo-home"),
        )
        .env("CARGO_TARGET_DIR", root.join("target"))
        .env("RUSTUP_AUTO_INSTALL", "0")
        .env("RUSTUP_NO_UPDATE_CHECK", "1")
        .env("LC_ALL", "C")
        .env("TZ", "UTC");
    command
}

// File-backed streams cannot deadlock on a full pipe or a Wine child retaining
// the pipe, and preserve partial output when timeout kills a process group.
fn logged(command: &mut Command, artifacts: &Path, label: &str) -> Result<ExitStatus> {
    let base = artifacts.join(label);
    write_new(
        base.with_extension("invocation.txt"),
        format!("{command:?}\n"),
    )
    .map_err(|error| error.to_string())?;
    let out = new_file(&base.with_extension("stdout")).map_err(|error| error.to_string())?;
    let err = new_file(&base.with_extension("stderr")).map_err(|error| error.to_string())?;
    let status = command
        .stdout(out)
        .stderr(err)
        .status()
        .map_err(|error| format!("cannot launch {label}: {error}"))?;
    write_new(base.with_extension("status"), format!("{status}\n"))
        .map_err(|error| error.to_string())?;
    Ok(status)
}

fn checked(command: &mut Command, artifacts: &Path, label: &str) -> Result<()> {
    let status = logged(command, artifacts, label)?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "{label} failed: {status}; see {}.{{invocation.txt,stdout,stderr,status}}",
            artifacts.join(label).display()
        ))
    }
}

fn compile_probe(root: &Path, work: &Path, gcc: &OsStr) -> Command {
    let mut command = bounded(root, work, gcc, "30s");
    command
        .args([
            "-std=c11",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-Wshadow",
            "-Wstrict-prototypes",
            "-Wmissing-prototypes",
        ])
        .arg(root.join("crates/mpf-fontsub-runtime/tests/data/fontsub-runtime-oracle.c"))
        .arg("-o")
        .arg(work.join("probe.exe"));
    // No -lfontsub: all entry points are resolved from the selected HMODULE.
    command
}

struct UnwindTools {
    clang: OsString,
    objcopy: OsString,
    dlltool: OsString,
}

fn unwind_build_steps(
    root: &Path,
    work: &Path,
    tools: &UnwindTools,
    gcc: &OsStr,
    target: Target,
) -> Vec<(&'static str, Command)> {
    let source = root.join("crates/mpf-fontsub-runtime/tests/data/fontsub-unwind-oracle.c");
    let flags = [
        "-fms-extensions",
        "-std=c11",
        "-O1",
        "-Wall",
        "-Wextra",
        "-Werror",
        "-Wshadow",
        "-Wstrict-prototypes",
        "-Wmissing-prototypes",
    ];
    let mut steps = Vec::new();
    if target == Target::I686 {
        // Clang 23's GNU i686 backend leaves SEH table labels undefined. Keep
        // MinGW's headers/ABI, but use the MSVC backend to emit Win32 scope tables.
        let mut preprocess = bounded(root, work, &tools.clang, "30s");
        preprocess
            .arg("--target=i686-w64-windows-gnu")
            .args(flags)
            .arg("-E")
            .arg(&source)
            .arg("-o")
            .arg(work.join("unwind.i"));
        steps.push(("unwind-preprocess", preprocess));
        let mut compile = bounded(root, work, &tools.clang, "30s");
        compile
            .arg("--target=i686-pc-windows-msvc")
            .args(flags)
            .arg("-c")
            .arg(work.join("unwind.i"))
            .arg("-o")
            .arg(work.join("unwind-msvc.o"));
        steps.push(("unwind-compile", compile));
        // GNU ld cannot consume optional MS SafeSEH linker metadata (.sxdata);
        // removing it does not change SEH registrations, scope tables or code.
        let mut objcopy = bounded(root, work, &tools.objcopy, "30s");
        objcopy
            .arg("--remove-section=.sxdata")
            .arg(work.join("unwind-msvc.o"))
            .arg(work.join("unwind.o"));
        steps.push(("unwind-objcopy", objcopy));
        // Import this one legacy SEH handler from msvcrt, not UCRT's private
        // API set. All remaining CRT imports use the ordinary MinGW defaults.
        let mut dlltool = bounded(root, work, &tools.dlltool, "30s");
        dlltool
            .arg("-d")
            .arg(work.join("unwind-handler.def"))
            .arg("-l")
            .arg(work.join("libunwind-handler.a"));
        steps.push(("unwind-dlltool", dlltool));
    } else {
        let mut compile = bounded(root, work, &tools.clang, "30s");
        compile
            .arg("--target=x86_64-w64-windows-gnu")
            .args(flags)
            .arg("-c")
            .arg(source)
            .arg("-o")
            .arg(work.join("unwind.o"));
        steps.push(("unwind-compile", compile));
    }
    let mut link = bounded(root, work, gcc, "30s");
    link.arg("-Wl,--fatal-warnings").arg(work.join("unwind.o"));
    if target == Target::I686 {
        link.arg(work.join("libunwind-handler.a"));
    }
    link.arg("-o").arg(work.join("unwind.exe"));
    steps.push(("unwind-link", link));
    steps
}

fn build_candidate(
    root: &Path,
    work: &Path,
    cargo: &Path,
    options: LiveOptions,
) -> Result<Command> {
    if !cargo.is_absolute() {
        return Err("Cargo must be an absolute installed executable path".into());
    }
    let mut paths = vec![cargo
        .parent()
        .ok_or("Cargo has no parent directory")?
        .to_path_buf()];
    paths.extend([PathBuf::from("/usr/bin"), PathBuf::from("/bin")]);
    let mut command = bounded(root, work, cargo.as_os_str(), "420s");
    command
        .env(
            "PATH",
            env::join_paths(paths).map_err(|error| error.to_string())?,
        )
        .args([
            "run",
            "--locked",
            "--offline",
            "-p",
            "xtask",
            "--",
            "fontsub-dll",
        ]);
    if options.target == Target::I686 {
        command.args(["--target", options.target.triple()]);
    }
    if options.build_std {
        command.arg("--build-std");
    }
    Ok(command)
}

fn verify_pe(image: &[u8], target: Target) -> Result<()> {
    if image.get(..2) != Some(b"MZ") {
        return Err("missing DOS signature".into());
    }
    let offset = image.get(0x3c..0x40).ok_or("truncated DOS header")?;
    let offset = u32::from_le_bytes(offset.try_into().unwrap()) as usize;
    let header = image.get(offset..).ok_or("PE header outside image")?;
    if header.get(..4) != Some(b"PE\0\0") {
        return Err("missing PE signature".into());
    }
    if header.len() < 26 {
        return Err("truncated PE header".into());
    }
    let machine = u16::from_le_bytes(header[4..6].try_into().unwrap());
    let size = u16::from_le_bytes(header[20..22].try_into().unwrap()) as usize;
    if size < 2 || header.len() < 24 + size {
        return Err("truncated optional header".into());
    }
    let magic = u16::from_le_bytes(header[24..26].try_into().unwrap());
    if (machine, magic) != target.pe_headers() {
        return Err(format!(
            "{} expected machine/magic {:04x}/{:04x}, got {machine:04x}/{magic:04x}",
            target.triple(),
            target.pe_headers().0,
            target.pe_headers().1
        ));
    }
    Ok(())
}

fn audit_pe(path: &Path, target: Target) -> Result<()> {
    let image = fs::read(path).map_err(|error| format!("read {}: {error}", path.display()))?;
    verify_pe(&image, target).map_err(|error| format!("PE audit {}: {error}", path.display()))
}

fn verify_no_static_import(text: &str) -> Result<()> {
    if text.lines().any(|line| {
        line.trim().split_once(':').is_some_and(|(key, value)| {
            key == "DLL Name" && value.trim().eq_ignore_ascii_case("fontsub.dll")
        })
    }) {
        Err("probe must not statically import fontsub.dll".into())
    } else {
        Ok(())
    }
}

fn windows_path(path: &Path) -> Result<String> {
    if !path.is_absolute() {
        return Err(format!("expected absolute path: {}", path.display()));
    }
    let text = path.to_str().ok_or("non-UTF-8 probe path")?;
    if !text.is_ascii()
        || text.contains(['\\', '"', '\0', '\r', '\n', '\t'])
        || text.len() + 2 >= 240
    {
        return Err(format!(
            "probe requires a short unambiguous ASCII path: {text:?}"
        ));
    }
    Ok(format!("Z:{}", text.replace('/', "\\")))
}

fn normalize(stdout: &[u8]) -> Result<String> {
    Ok(std::str::from_utf8(stdout)
        .map_err(|error| error.to_string())?
        .replace("\r\n", "\n"))
}

// There is no PRIVATE bit in PE. Audit both the installed winebuild's .def and
// the actual candidate linker input, in addition to live PE/GetProcAddress checks.
fn verify_definition(text: &str, target: Target, wine_generated: bool) -> Result<()> {
    let mut in_exports = false;
    let mut library = false;
    let mut rows = Vec::new();
    for line in text.lines() {
        let line = line.split(';').next().unwrap().trim();
        if line.is_empty() {
            continue;
        }
        if line.eq_ignore_ascii_case("LIBRARY fontsub.dll") && !library && !in_exports {
            library = true;
        } else if line == "EXPORTS" && library && !in_exports {
            in_exports = true;
        } else if in_exports {
            let parts: Vec<_> = line.split_whitespace().collect();
            if !(2..=3).contains(&parts.len()) {
                return Err(format!("unexpected .def row: {line}"));
            }
            let public = parts[0].split('=').next().unwrap();
            let ordinal: usize = parts[1]
                .strip_prefix('@')
                .ok_or("missing ordinal")?
                .parse()
                .map_err(|_| "invalid ordinal")?;
            let name = EXPORTS
                .get(ordinal.wrapping_sub(1))
                .ok_or("ordinal outside 1..2")?;
            // cdecl Create is undecorated in Wine's .def; only the unknown
            // stub gets winebuild's @0 spelling on i686 (not a signature).
            let expected = if wine_generated && target == Target::I686 && ordinal == 2 {
                format!("{name}@0")
            } else {
                name.to_string()
            };
            let private = ordinal == 2;
            if public != expected
                || (parts.len() == 3) != private
                || (private && parts[2] != "PRIVATE")
            {
                return Err(format!("wrong name/PRIVATE policy: {line}"));
            }
            rows.push(ordinal);
        } else {
            return Err(format!("unexpected .def header: {line}"));
        }
    }
    if !library || !in_exports || rows != (1..=2).collect::<Vec<_>>() {
        return Err(format!(
            "incomplete/duplicate/out-of-order .def exports: {rows:?}"
        ));
    }
    Ok(())
}

fn audit_definitions(
    root: &Path,
    artifacts: &Path,
    winebuild: &OsStr,
    target: Target,
) -> Result<()> {
    checked(
        bounded(root, artifacts, winebuild, "10s").arg("--version"),
        artifacts,
        "winebuild-version",
    )?;
    let version =
        fs::read(artifacts.join("winebuild-version.stdout")).map_err(|error| error.to_string())?;
    if normalize(&version)?.trim_end() != "winebuild version 11.22" {
        return Err("expected winebuild version 11.22".into());
    }
    audit_pinned_sources(root, artifacts)?;
    let spec = root.join("target/wine/dlls/fontsub/fontsub.spec");
    if fs::read_to_string(&spec).map_err(|error| error.to_string())? != WINE_SPEC {
        return Err("pinned fontsub.spec does not match the independent ABI fixture".into());
    }
    checked(
        bounded(root, artifacts, winebuild, "10s")
            .args(["--def", "-b", target.winebuild_target(), "-E"])
            .arg(spec),
        artifacts,
        "wine-definition",
    )?;
    let reference = fs::read_to_string(artifacts.join("wine-definition.stdout"))
        .map_err(|error| error.to_string())?;
    verify_definition(&reference, target, true)?;
    let source = root
        .join("crates/mpf-fontsub-runtime")
        .join(target.definition());
    let text =
        fs::read_to_string(&source).map_err(|error| format!("{}: {error}", source.display()))?;
    write_new(artifacts.join("candidate.def"), &text).map_err(|error| error.to_string())?;
    verify_definition(&text, target, false)
}

fn verify_loaded(stderr: &[u8], expected: &str) -> Result<()> {
    let text = std::str::from_utf8(stderr).map_err(|error| error.to_string())?;
    let loaded: Vec<_> = text
        .lines()
        .filter_map(|line| line.strip_prefix("loaded module: "))
        .collect();
    if loaded.len() != EXPECTED_LOADS
        || loaded
            .iter()
            .any(|path| !path.eq_ignore_ascii_case(expected))
    {
        return Err(format!("loader proof failed: expected {EXPECTED_LOADS} loads of {expected:?}, observed {loaded:?}"));
    }
    for marker in [
        "setup/probe failure:",
        "exception failure:",
        "child failure:",
        "unhandled exception",
        "unhandled page fault",
    ] {
        if text.to_ascii_lowercase().contains(marker) {
            return Err(format!("probe stderr contains {marker:?}"));
        }
    }
    Ok(())
}

fn verify_unwind_loaded(stderr: &[u8], expected: &str) -> Result<()> {
    let text = std::str::from_utf8(stderr).map_err(|error| error.to_string())?;
    let loaded: Vec<_> = text
        .lines()
        .filter_map(|line| line.strip_prefix("loaded unwind module: "))
        .collect();
    if loaded.len() != 1 || !loaded[0].eq_ignore_ascii_case(expected) {
        return Err(format!(
            "unwind loader proof failed: expected one load of {expected:?}, observed {loaded:?}"
        ));
    }
    for marker in [
        "unwind failure:",
        "unwind unhandled:",
        "unwind payload:",
        "unwind state:",
        "unhandled exception",
        "unhandled page fault",
    ] {
        if text.to_ascii_lowercase().contains(marker) {
            return Err(format!("unwind stderr contains {marker:?}"));
        }
    }
    Ok(())
}

fn differences(builtin: &str, candidate: &str) -> String {
    let a: Vec<_> = builtin.lines().collect();
    let b: Vec<_> = candidate.lines().collect();
    let mut result = String::new();
    for index in 0..a.len().max(b.len()) {
        if a.get(index) != b.get(index) {
            result.push_str(&format!(
                "line {}\n  builtin:   {}\n  candidate: {}\n",
                index + 1,
                a.get(index).unwrap_or(&"<missing>"),
                b.get(index).unwrap_or(&"<missing>")
            ));
        }
    }
    if result.is_empty() && builtin != candidate {
        result.push_str("stdout differs in final newline or line terminators\n");
    }
    result
}

fn expected_trace(target: Target) -> String {
    let mut output = String::from("pe base=1 functions=2 names=2 forwarders=0\n");
    for (index, name) in EXPORTS.iter().enumerate() {
        output.push_str(&format!(
            "export ordinal={} name={name} named=1 ordinal_present=1 same=1\n",
            index + 1
        ));
    }
    for name in MISSING_NAMES {
        output.push_str(&format!("missing name={name} absent=1\n"));
    }
    for ordinal in [0, 3, 65535] {
        output.push_str(&format!("missing ordinal={ordinal} absent=1\n"));
    }
    for mode in ["name", "ordinal"] {
        for format in [1, 2, 65535] {
            for poison in [0, 1] {
                output.push_str(&format!("invalid via={mode} format={format} poison={poison} result=1000 untouched=1 callbacks=0 error=12345678 stack=1\n"));
            }
        }
        for size in [0u32, 1, 17, 257, u32::MAX] {
            output.push_str(&format!("failure via={mode} size={size} result=1005 dest=null lengths=untouched alloc=1 realloc=0 free=0 error=43504650 stack=1\n"));
        }
        output.push_str(&format!(
            "failure-null via={mode} result=1005 dest=null alloc=1 error=43504650 stack=1\n"
        ));
        for size in [0, 1, 2, 3, 7, 16, 257] {
            for ignored in [0, 1] {
                output.push_str(&format!("copy via={mode} size={size} ignored={ignored} result=0 pointer=1 bytes=1 guards=1 source=1 lengths={size} alloc=1 realloc=0 free=0 error=43504650 stack=1\n"));
            }
        }
        let pointer_bytes = if target == Target::I686 { 4 } else { 8 };
        output.push_str(&format!("alias via={mode} kind=source-dest-slot result=0 pointer_bytes={pointer_bytes} dest_before_copy=1 callback_before_dest=1 stack=1\n"));
        for kind in ["shared-lengths", "destination-lengths", "source-lengths"] {
            output.push_str(&format!("alias via={mode} kind={kind} result=0 copy_before_lengths=1 callback_before_dest=1 stack=1\n"));
        }
        let (gpr, xmm, xmm_rejected) = if target == Target::I686 {
            (4, 0, "na")
        } else {
            (8, 10, "1")
        };
        output.push_str(&format!("registers via={mode} gpr={gpr} xmm={xmm} result=0 copy=1 lengths=1 stack=1 callbacks=1 error=43504650\n"));
        output.push_str(&format!(
            "register-controls via={mode} gpr_rejected=1 xmm_rejected={xmm_rejected} stack=1\n"
        ));
    }
    output.push_str("complete exports=2 invalid=12 failures=12 copies=28 aliases=8 calls=60\n");
    output
}

fn verify_trace(trace: &str, target: Target) -> Result<()> {
    if trace.lines().count() != EXPECTED_OBSERVATIONS || trace != expected_trace(target) {
        return Err(format!(
            "incorrect/incomplete trace ({} of {EXPECTED_OBSERVATIONS} rows)\n{}",
            trace.lines().count(),
            differences(&expected_trace(target), trace)
        ));
    }
    Ok(())
}

// Independently generated from the intended cases, never from the C probe's
// stdout or its completion counters. Equal partial/wrong traces must fail too.
fn native_only_unwind_rows(mode: &str) -> [String; 2] {
    [
        format!("create-unwind via={mode} stage=memcpy-native code=e0424653 caught=1 finally=1 abnormal=1 continued=1 stack=1 dest=stored lengths=untouched buffer=untouched alloc=1 hook=1 usable=1"),
        format!("create-unwind via={mode} stage=length-fault-native code=c0000005 write=1 address=null caught=1 finally=1 abnormal=1 continued=1 stack=1 dest=stored length_ptr=null written=untouched buffer=copied alloc=1 usable=1"),
    ]
}

fn expected_unwind_trace(native: bool) -> String {
    let mut trace = String::from("unwind control=local caught=1 finally=1 abnormal=1 continued=1 stack=1 persistent=1 usable=1\n");
    for ordinal in STUB_ORDINALS {
        for mode in ["name", "ordinal"] {
            for (retry, calls) in [(0, 0), (2, 3)] {
                trace.push_str(&format!("unwind ordinal={ordinal} via={mode} retry={retry} hook_calls={calls} code=80000100 flags=00000001 parameters=2 module=fontsub.dll function={} caught=1 finally=1 abnormal=1 continued=1 stack=1 persistent=1 usable=1\n", EXPORTS[ordinal - 1]));
            }
        }
    }
    for mode in ["name", "ordinal"] {
        trace.push_str(&format!("create-unwind via={mode} stage=allocator code=e0424653 caught=1 finally=1 abnormal=1 continued=1 stack=1 dest=untouched lengths=untouched buffer=untouched alloc=1 usable=1\n"));
        if native {
            for row in native_only_unwind_rows(mode) {
                trace.push_str(&row);
                trace.push('\n');
            }
        }
    }
    // This legacy sentinel counts only the local control and Merge cases.
    trace.push_str("unwind complete catches=5 stubs=4 retry=2 controls=1 persisted=5 usable=5\n");
    trace
}

fn verify_unwind_trace(trace: &str, native: bool) -> Result<()> {
    let expected = expected_unwind_trace(native);
    let count = if native {
        CANDIDATE_UNWIND_OBSERVATIONS
    } else {
        BUILTIN_UNWIND_OBSERVATIONS
    };
    if trace.lines().count() != count || trace != expected {
        return Err(format!(
            "incorrect/incomplete unwind trace ({} of {count} rows)\n{}",
            trace.lines().count(),
            differences(&expected, trace)
        ));
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
struct ProbeTraces {
    main: String,
    unwind: String,
}

fn verify_traces(traces: &ProbeTraces, target: Target, native: bool) -> Result<()> {
    verify_trace(&traces.main, target)?;
    verify_unwind_trace(&traces.unwind, native)?;
    let count = traces.main.lines().count() + traces.unwind.lines().count();
    let expected = if native {
        CANDIDATE_COMBINED_OBSERVATIONS
    } else {
        BUILTIN_COMBINED_OBSERVATIONS
    };
    if count != expected {
        return Err(format!(
            "expected {expected} combined observations, got {count}"
        ));
    }
    Ok(())
}

// Projection is permitted only after exact independent validation. In particular,
// unknown, duplicated, missing, reordered or altered native rows are errors,
// never filtered by prefix. Preserve the common rows and their final newline.
fn common_candidate_unwind(trace: &str) -> Result<String> {
    verify_unwind_trace(trace, true)?;
    let rows: Vec<String> = ["name", "ordinal"]
        .into_iter()
        .flat_map(native_only_unwind_rows)
        .collect();
    let mut common = String::new();
    let mut removed = 0;
    for line in trace.lines() {
        if rows.iter().any(|row| row == line) {
            removed += 1;
        } else {
            common.push_str(line);
            common.push('\n');
        }
    }
    if removed != rows.len() {
        return Err(format!(
            "expected {} native-only rows, got {removed}",
            rows.len()
        ));
    }
    Ok(common)
}

#[derive(Clone, Copy)]
enum Probe {
    Main,
    Unwind,
}

impl Probe {
    fn label(self) -> &'static str {
        match self {
            Self::Main => "probe",
            Self::Unwind => "unwind",
        }
    }
    fn executable(self) -> &'static str {
        match self {
            Self::Main => "probe.exe",
            Self::Unwind => "unwind.exe",
        }
    }
    fn trace_file(self) -> &'static str {
        match self {
            Self::Main => "normalized.trace",
            Self::Unwind => "unwind.trace",
        }
    }
    fn duration(self) -> &'static str {
        match self {
            Self::Main => "120s",
            Self::Unwind => "60s",
        }
    }
}

struct WineSession<'a> {
    root: &'a Path,
    work: PathBuf,
    server: &'a OsStr,
    native: bool,
    active: bool,
}

impl WineSession<'_> {
    fn command(&self, program: &OsStr, duration: &str) -> Command {
        let mut command = bounded(self.root, &self.work, program, duration);
        command
            .env("WINESERVER", self.server)
            .env("WINEPREFIX", self.work.join("prefix"))
            .env("WINEARCH", "win64")
            .env("WINEDEBUG", "-all")
            .env(
                "WINEDLLOVERRIDES",
                if self.native {
                    "fontsub=n"
                } else {
                    "fontsub=b"
                },
            );
        command
    }
    fn finish(&mut self) -> Result<()> {
        self.active = false;
        let mut failures = Vec::new();
        // Always wait even when kill fails; -k status 1 also means already gone.
        for (argument, label) in [("-k", "shutdown-kill"), ("-w", "shutdown-wait")] {
            let result = logged(
                self.command(self.server, "20s").arg(argument),
                &self.work,
                label,
            );
            match result {
                Ok(status)
                    if status.success() || (argument == "-k" && status.code() == Some(1)) => {}
                other => failures.push(format!("{label}: {other:?}")),
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(format!("Wine cleanup failed: {}", failures.join("; ")))
        }
    }
}

impl Drop for WineSession<'_> {
    fn drop(&mut self) {
        if self.active {
            if let Err(error) = self.finish() {
                eprintln!("{error}; artifacts: {}", self.work.display());
            }
        }
    }
}

fn run_session_probe(
    session: &WineSession<'_>,
    artifacts: &Path,
    wine: &OsStr,
    dll: &str,
    probe: Probe,
) -> Result<String> {
    let label = probe.label();
    let run = checked(
        session
            .command(wine, probe.duration())
            .arg(artifacts.join(probe.executable()))
            .arg(dll),
        &session.work,
        label,
    );
    // Persist even partial stdout before propagating a failing process status.
    let stdout = fs::read(session.work.join(format!("{label}.stdout")))
        .map_err(|error| error.to_string())?;
    let trace = normalize(&stdout)?;
    write_new(session.work.join(probe.trace_file()), &trace).map_err(|error| error.to_string())?;
    run?;
    let stderr = fs::read(session.work.join(format!("{label}.stderr")))
        .map_err(|error| error.to_string())?;
    match probe {
        Probe::Main => verify_loaded(&stderr, dll)?,
        Probe::Unwind => verify_unwind_loaded(&stderr, dll)?,
    }
    Ok(trace)
}

fn run_probe(
    root: &Path,
    artifacts: &Path,
    wine: &OsStr,
    server: &OsStr,
    objdump: &OsStr,
    native: bool,
    target: Target,
) -> Result<ProbeTraces> {
    let work = artifacts.join(if native { "candidate" } else { "builtin" });
    fs::create_dir(&work).map_err(|error| error.to_string())?;
    prepare(&work)?;
    let dll = if native {
        let snapshot = work.join("fontsub.dll");
        copy_new(&root.join(target.candidate()), &snapshot)
            .map_err(|error| format!("snapshot candidate: {error}"))?;
        audit_pe(&snapshot, target)?;
        windows_path(&snapshot)?
    } else {
        target.builtin_module().into()
    };
    let mut session = WineSession {
        root,
        work,
        server,
        native,
        active: true,
    };
    let result: Result<ProbeTraces> = (|| {
        if session.work.join("prefix").exists() {
            return Err("Wine prefix must be fresh".into());
        }
        // Bootstrap with builtin policy; only candidate probe uses native-only n.
        checked(
            session
                .command(wine, "100s")
                .env("WINEDLLOVERRIDES", "fontsub=b")
                .args(["wineboot.exe", "--init"]),
            &session.work,
            "prefix-init",
        )?;
        let image = if native {
            session.work.join("fontsub.dll")
        } else {
            session.work.join(target.builtin_file())
        };
        audit_pe(&image, target)?;
        checked(
            session.command(objdump, "10s").arg("-p").arg(image),
            &session.work,
            "dll-pe",
        )?;
        let main = run_session_probe(&session, artifacts, wine, &dll, Probe::Main);
        // Use the same fresh prefix, snapshot and native/builtin policy, and
        // attempt the helper even when the original probe failed.
        let unwind = run_session_probe(&session, artifacts, wine, &dll, Probe::Unwind);
        match (main, unwind) {
            (Ok(main), Ok(unwind)) => Ok(ProbeTraces { main, unwind }),
            (main, unwind) => Err(format!(
                "main: {:?}; unwind: {:?}",
                main.err(),
                unwind.err()
            )),
        }
    })();
    // No status, path, payload or comparison failure may bypass kill AND wait.
    let cleanup = session.finish();
    match (result, cleanup) {
        (Ok(trace), Ok(())) => Ok(trace),
        (result, cleanup) => Err(format!(
            "probe: {:?}; cleanup: {:?}; artifacts: {}",
            result.err(),
            cleanup.err(),
            session.work.display()
        )),
    }
}

fn audit_pinned_sources(root: &Path, artifacts: &Path) -> Result<()> {
    write_new(artifacts.join("wine-pin.txt"), format!("{WINE_PIN}\n"))
        .map_err(|error| error.to_string())?;
    for (index, (relative, expected)) in PINNED_SOURCES.iter().enumerate() {
        let label = format!("source-{index}-sha256");
        checked(
            bounded(root, artifacts, OsStr::new("/usr/bin/sha256sum"), "10s")
                .arg(root.join("target/wine").join(relative)),
            artifacts,
            &label,
        )?;
        let actual = fs::read_to_string(artifacts.join(format!("{label}.stdout")))
            .map_err(|error| error.to_string())?;
        if actual.split_whitespace().next() != Some(*expected) {
            return Err(format!(
                "{relative} is not the exact Wine {WINE_PIN} source"
            ));
        }
    }
    Ok(())
}
#[test]
#[ignore = "requires MPF_FONTSUB_RUNTIME_LIVE=1, Wine 11.22, Clang, MinGW and the fontsub-dll xtask"]
fn native_fontsub_runtime_matches_wine_builtin() -> Result<()> {
    if env::var_os("MPF_FONTSUB_RUNTIME_LIVE").as_deref() != Some(OsStr::new("1")) {
        return Err("set MPF_FONTSUB_RUNTIME_LIVE=1 and run with --ignored --nocapture".into());
    }
    let options = LiveOptions::parse(
        env::var_os("MPF_FONTSUB_RUNTIME_TARGET").as_deref(),
        env::var_os("MPF_FONTSUB_RUNTIME_BUILD_STD").as_deref(),
    )?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|error| error.to_string())?;

    let parent = artifact_parent(&root, "fontsub-runtime-live-oracle")?;
    let artifacts = parent.join(std::process::id().to_string());
    fs::create_dir(&artifacts).map_err(|error| error.to_string())?;
    prepare(&artifacts)?;
    windows_path(&artifacts.join("probe.exe"))?;
    windows_path(&artifacts.join("unwind.exe"))?;
    write_new(artifacts.join("lane.txt"), format!("{options:?}\n"))
        .map_err(|error| error.to_string())?;
    write_new(
        artifacts.join("expected.trace"),
        expected_trace(options.target),
    )
    .map_err(|error| error.to_string())?;
    for (label, native) in [("builtin", false), ("candidate", true)] {
        write_new(
            artifacts.join(format!("{label}-unwind-expected.trace")),
            expected_unwind_trace(native),
        )
        .map_err(|error| error.to_string())?;
    }
    eprintln!(
        "fontsub runtime oracle {} artifacts: {}",
        options.target.triple(),
        artifacts.display()
    );
    checked(
        &mut bounded(&root, &artifacts, OsStr::new("/bin/true"), "10s"),
        &artifacts,
        "confinement-check",
    )
    .map_err(|error| {
        format!("required bubblewrap confinement unavailable (no unsafe fallback): {error}")
    })?;
    let wine = tool("MPF_WINE", "/usr/bin/wine");
    let server = tool("MPF_WINESERVER", "/usr/bin/wineserver");
    let winebuild = tool("MPF_WINEBUILD", "/usr/bin/winebuild");
    let gcc = tool("MPF_MINGW_GCC", options.target.gcc());
    let objdump = tool("MPF_MINGW_OBJDUMP", options.target.objdump());
    let unwind_tools = UnwindTools {
        clang: tool("MPF_CLANG", "/usr/bin/clang"),
        objcopy: tool("MPF_MINGW_OBJCOPY", options.target.objcopy()),
        dlltool: tool("MPF_MINGW_DLLTOOL", options.target.dlltool()),
    };
    checked(
        bounded(&root, &artifacts, &wine, "10s").arg("--version"),
        &artifacts,
        "wine-version",
    )?;
    let version =
        fs::read(artifacts.join("wine-version.stdout")).map_err(|error| error.to_string())?;
    if normalize(&version)?.trim_end() != "wine-11.22" {
        return Err(format!(
            "expected wine-11.22, got {:?}",
            normalize(&version)?
        ));
    }
    checked(
        &mut compile_probe(&root, &artifacts, &gcc),
        &artifacts,
        "compile",
    )?;
    let probe = artifacts.join("probe.exe");
    audit_pe(&probe, options.target)?;
    checked(
        bounded(&root, &artifacts, &objdump, "10s")
            .arg("-p")
            .arg(probe),
        &artifacts,
        "probe-pe",
    )?;
    verify_no_static_import(
        &fs::read_to_string(artifacts.join("probe-pe.stdout"))
            .map_err(|error| error.to_string())?,
    )?;
    checked(
        bounded(&root, &artifacts, &unwind_tools.clang, "10s").arg("--version"),
        &artifacts,
        "clang-version",
    )?;
    if options.target == Target::I686 {
        write_new(artifacts.join("unwind-handler.def"), SEH_HANDLER_DEF)
            .map_err(|error| error.to_string())?;
    }
    for (label, mut command) in
        unwind_build_steps(&root, &artifacts, &unwind_tools, &gcc, options.target)
    {
        checked(&mut command, &artifacts, label)?;
    }
    let unwind = artifacts.join("unwind.exe");
    audit_pe(&unwind, options.target)?;
    checked(
        bounded(&root, &artifacts, &objdump, "10s")
            .arg("-p")
            .arg(unwind),
        &artifacts,
        "unwind-pe",
    )?;
    verify_no_static_import(
        &fs::read_to_string(artifacts.join("unwind-pe.stdout"))
            .map_err(|error| error.to_string())?,
    )?;
    audit_definitions(&root, &artifacts, &winebuild, options.target)?;
    checked(
        &mut build_candidate(&root, &artifacts, Path::new(env!("CARGO")), options)?,
        &artifacts,
        "build",
    )?;

    // Independently finish both sessions, even when either lane's probe fails.
    let builtin = run_probe(
        &root,
        &artifacts,
        &wine,
        &server,
        &objdump,
        false,
        options.target,
    );
    let candidate = run_probe(
        &root,
        &artifacts,
        &wine,
        &server,
        &objdump,
        true,
        options.target,
    );
    // Retain a full diff even for a failed/partial run, not only on success.
    let a = fs::read_to_string(artifacts.join("builtin/normalized.trace")).unwrap_or_default();
    let b = fs::read_to_string(artifacts.join("candidate/normalized.trace")).unwrap_or_default();
    let diff = differences(&a, &b);
    write_new(artifacts.join("comparison.diff"), &diff).map_err(|error| error.to_string())?;
    let unwind_a = fs::read_to_string(artifacts.join("builtin/unwind.trace")).unwrap_or_default();
    let unwind_b = fs::read_to_string(artifacts.join("candidate/unwind.trace")).unwrap_or_default();
    // Keep the unmodified builtin/candidate traces and independent expected
    // diffs, but compare only validated common observations below.
    // A failed/partial run must never look like an empty successful comparison.
    let mut unwind_diff_file =
        new_file(&artifacts.join("unwind-comparison.diff")).map_err(|error| error.to_string())?;
    unwind_diff_file
        .write_all(b"not compared: complete independent trace validation required\n")
        .map_err(|error| error.to_string())?;
    for (label, main, unwind, native) in [
        ("builtin", &a, &unwind_a, false),
        ("candidate", &b, &unwind_b, true),
    ] {
        write_new(
            artifacts.join(format!("{label}-expected.diff")),
            differences(&expected_trace(options.target), main),
        )
        .map_err(|error| error.to_string())?;
        write_new(
            artifacts.join(format!("{label}-unwind-expected.diff")),
            differences(&expected_unwind_trace(native), unwind),
        )
        .map_err(|error| error.to_string())?;
    }
    let (builtin, candidate) = match (builtin, candidate) {
        (Ok(a), Ok(b)) => (a, b),
        (a, b) => {
            return Err(format!(
                "probe failure; builtin: {:?}; candidate: {:?}; artifacts: {}",
                a.err(),
                b.err(),
                artifacts.display()
            ))
        }
    };
    verify_traces(&builtin, options.target, false)
        .map_err(|error| format!("builtin: {error}; artifacts: {}", artifacts.display()))?;
    verify_traces(&candidate, options.target, true)
        .map_err(|error| format!("candidate: {error}; artifacts: {}", artifacts.display()))?;
    let candidate_common = common_candidate_unwind(&candidate.unwind)?;
    write_new(
        artifacts.join("candidate/unwind-common.trace"),
        &candidate_common,
    )
    .map_err(|error| error.to_string())?;
    let unwind_diff = differences(&builtin.unwind, &candidate_common);
    unwind_diff_file
        .set_len(0)
        .map_err(|error| error.to_string())?;
    unwind_diff_file
        .rewind()
        .map_err(|error| error.to_string())?;
    unwind_diff_file
        .write_all(unwind_diff.as_bytes())
        .map_err(|error| error.to_string())?;
    if builtin.main != candidate.main || builtin.unwind != candidate_common {
        return Err(format!(
            "candidate differs from builtin:\nmain:\n{diff}unwind:\n{unwind_diff}artifacts: {}",
            artifacts.display()
        ));
    }
    let register_calls = if options.target == Target::I686 { 4 } else { 6 };
    eprintln!("{}: independently verified {BUILTIN_COMBINED_OBSERVATIONS} builtin and {CANDIDATE_COMBINED_OBSERVATIONS} candidate observations; {EXPECTED_OBSERVATIONS} common ABI rows (60 baseline + {register_calls} extra Create calls), {BUILTIN_UNWIND_OBSERVATIONS} common SEH rows and 4 separately asserted native-only rows; 7 builtin and 11 candidate catches; PE, PRIVATE, exact paths and common traces verified", options.target.triple());
    Ok(())
}
