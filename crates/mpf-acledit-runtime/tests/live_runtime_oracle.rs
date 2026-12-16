//! Native acledit.dll versus the installed Wine 11.22 builtin (Linux host).
//!
//! MPF_ACLEDIT_RUNTIME_LIVE=1 cargo test --locked --offline -p mpf-acledit-runtime \
//!   --test live_runtime_oracle -- --ignored --nocapture
//!
//! MPF_ACLEDIT_RUNTIME_TARGET=i686-pc-windows-gnu selects the 32-bit lane;
//! MPF_ACLEDIT_RUNTIME_BUILD_STD=1 explicitly enables its offline core build.
//! Default: x86_64-pc-windows-gnu. Both use fresh win64/new-WoW64 prefixes.
//! Executable-only overrides: MPF_WINE, MPF_WINESERVER, MPF_WINEBUILD,
//! MPF_MINGW_GCC, MPF_MINGW_OBJDUMP, MPF_CLANG, MPF_MINGW_OBJCOPY,
//! MPF_MINGW_DLLTOOL. Objcopy/dlltool are needed only by the i686 SEH helper.
//! No shell argument strings are interpreted. The unchanged GCC probe has 87
//! observations; the separate Clang caller-SEH probe adds 26, for 113 per DLL.
//! Use direct installed Cargo/Rustc paths and a preseeded CARGO_HOME under target/.
//! All writable state, snapshots, commands, logs and full diffs stay under target/.
//! Requires /usr/bin/bwrap with user/network namespaces; never runs unconfined.
//! Every child gets a read-only host root, masked /run and repo-backed /tmp and /dev/shm.
//! Assumes trusted tools and a repo not concurrently modified by an adversary;
//! path checks do not defend against concurrent symlink/mount replacement.
//! This file also supports rustc --test (set CARGO_MANIFEST_DIR and CARGO at build
//! time); its ordinary host tests need neither Wine nor the runtime library.

#![cfg(target_os = "linux")]

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};

type Result<T> = std::result::Result<T, String>;

const EXPORTS: [&str; 8] = [
    "EditAuditInfo",
    "EditOwnerInfo",
    "EditPermissionInfo",
    "FMExtensionProcW",
    "DllMain",
    "SedDiscretionaryAclEditor",
    "SedSystemAclEditor",
    "SedTakeOwnership",
];
const STUB_ORDINALS: [usize; 6] = [1, 2, 3, 6, 7, 8];
const MISSING_NAMES: [&str; 8] = [
    "fmextensionprocw",
    "dllmain",
    "FMExtensionProcW@12",
    "_FMExtensionProcW@12",
    "DllMain@12",
    "_DllMain@12",
    "EditAuditInfo@0",
    "NoSuchExport",
];
// PE + 8 exports + 11 negative lookups + 12 FM + 24 DllMain + 12*(stub,exit)
// + 2 control payloads + 4 control exits + the completion sentinel.
const EXPECTED_OBSERVATIONS: usize = 87;
// Local caller-SEH control + 6 stubs * 2 lookup modes * 2 retry modes + sentinel.
const UNWIND_OBSERVATIONS: usize = 26;
const COMBINED_OBSERVATIONS: usize = 113;
const EXPECTED_LOADS: usize = 13; // parent plus one process per stub/lookup mode
const PROBE_SOURCE: &str = include_str!("data/acledit-runtime-oracle.c");
const UNWIND_SOURCE: &str = include_str!("data/acledit-unwind-oracle.c");
const SEH_HANDLER_DEF: &str = "LIBRARY msvcrt.dll\nEXPORTS\n    _except_handler3\n";
// Verbatim Wine 11.22 dlls/acledit/acledit.spec. A tiny input for the installed
// winebuild, not a downloaded source tree or a replacement runtime definition.
const WINE_SPEC: &str = "1 stub EditAuditInfo\n2 stub EditOwnerInfo\n3 stub EditPermissionInfo\n4 stdcall FMExtensionProcW(long long long)\n5 stdcall -private DllMain(long long ptr)\n6 stub SedDiscretionaryAclEditor\n7 stub SedSystemAclEditor\n8 stub SedTakeOwnership\n";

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
            Self::X86_64 => "target/acledit-runtime/acledit.dll",
            Self::I686 => "target/acledit-runtime/i686/acledit.dll",
        }
    }
    fn definition(self) -> &'static str {
        match self {
            Self::X86_64 => "acledit.def",
            Self::I686 => "acledit-i686.def",
        }
    }
    fn builtin_module(self) -> &'static str {
        match self {
            Self::X86_64 => "C:\\windows\\system32\\acledit.dll",
            Self::I686 => "C:\\windows\\syswow64\\acledit.dll",
        }
    }
    fn builtin_file(self) -> &'static str {
        match self {
            Self::X86_64 => "prefix/drive_c/windows/system32/acledit.dll",
            Self::I686 => "prefix/drive_c/windows/syswow64/acledit.dll",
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
            other => return Err(format!("unsupported MPF_ACLEDIT_RUNTIME_TARGET: {other:?}")),
        };
        let build_std = match build_std {
            None => false,
            Some(value) if value == "1" => true,
            other => {
                return Err(format!(
                    "MPF_ACLEDIT_RUNTIME_BUILD_STD must be unset or 1: {other:?}"
                ))
            }
        };
        if build_std && target != Target::I686 {
            return Err("MPF_ACLEDIT_RUNTIME_BUILD_STD=1 requires MPF_ACLEDIT_RUNTIME_TARGET=i686-pc-windows-gnu".into());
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
    let preseeded = root.join("target/version-runtime-live-runner/cargo-home");
    let cargo_home = env::var_os("CARGO_HOME")
        .and_then(|path| PathBuf::from(path).canonicalize().ok())
        .filter(|path| path.starts_with(root.join("target")))
        .unwrap_or_else(|| {
            if preseeded.is_dir() {
                preseeded
            } else {
                work.join("cargo-home")
            }
        });
    command
        .env("HOME", work.join("home"))
        .env("CARGO_HOME", cargo_home)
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
        .arg(root.join("crates/mpf-acledit-runtime/tests/data/acledit-runtime-oracle.c"))
        .arg("-o")
        .arg(work.join("probe.exe"));
    // No -lacledit: all entry points are resolved from the selected HMODULE.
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
    let source = root.join("crates/mpf-acledit-runtime/tests/data/acledit-unwind-oracle.c");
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
            "acledit-dll",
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
            key == "DLL Name" && value.trim().eq_ignore_ascii_case("acledit.dll")
        })
    }) {
        Err("probe must not statically import acledit.dll".into())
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
        if line.eq_ignore_ascii_case("LIBRARY acledit.dll") && !library && !in_exports {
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
                .ok_or("ordinal outside 1..8")?;
            let expected = if wine_generated && target == Target::I686 {
                format!(
                    "{name}@{}",
                    if ordinal == 4 || ordinal == 5 { 12 } else { 0 }
                )
            } else {
                name.to_string()
            };
            let private = ordinal != 4;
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
    if !library || !in_exports || rows != (1..=8).collect::<Vec<_>>() {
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
    let spec = artifacts.join("acledit.spec");
    write_new(&spec, WINE_SPEC).map_err(|error| error.to_string())?;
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
        .join("crates/mpf-acledit-runtime")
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
    for rejection in [
        "expected rejection: invalid exception string pointer",
        "expected rejection: never-returning call returned",
    ] {
        if text.lines().filter(|line| *line == rejection).count() != 1 {
            return Err(format!("missing/duplicate positive control: {rejection}"));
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
    let mut output = String::from("pe base=1 functions=8 names=8 forwarders=0\n");
    for (index, name) in EXPORTS.iter().enumerate() {
        output.push_str(&format!(
            "export ordinal={} name={name} named=1 ordinal_present=1 same=1\n",
            index + 1
        ));
    }
    for name in MISSING_NAMES {
        output.push_str(&format!("missing name={name} absent=1\n"));
    }
    for ordinal in [0, 9, 65535] {
        output.push_str(&format!("missing ordinal={ordinal} absent=1\n"));
    }
    let max = if target == Target::I686 {
        u32::MAX as u64
    } else {
        u64::MAX
    };
    let high = (max >> 1) + 1;
    let args = [
        [0, 0, 0],
        [1, 0, 0],
        [0, 1, 0],
        [0, 0, 1],
        [max, max, max],
        [high, high, high],
        [high - 1, high - 1, high - 1],
        [0x7fffffff, 0x80000000, 0xffffffff],
        [max, 0, high],
        [1, max, high - 1],
        [high, 1, max],
        [0, max, 0],
    ];
    for (index, [hwnd, event, lparam]) in args.into_iter().enumerate() {
        output.push_str(&format!(
            "fm case={index} hwnd={hwnd:016x} event={event:016x} lparam={lparam:016x} result=0\n"
        ));
    }
    for reason in [0u32, 1, 2, 3, 4, 0x7fffffff, 0x80000000, 0xffffffff] {
        for args in 0..3 {
            output.push_str(&format!("dllmain reason={reason:08x} args={args} result=1 disable={} instance=1 hook_return={}\n", u8::from(reason == 1), u8::from(args == 1)));
        }
    }
    for ordinal in STUB_ORDINALS {
        for mode in ["name", "ordinal"] {
            output.push_str(&format!("stub ordinal={ordinal} via={mode} code=80000100 flags=00000001 parameters=2 module=acledit.dll function={} pointers=readable\n", EXPORTS[ordinal - 1]));
            output.push_str(&format!(
                "child kind=stub-{ordinal}-{mode} exit=81 timeout=0\n"
            ));
        }
    }
    output.push_str("control kind=valid code=80000100 flags=00000001 parameters=2 module=acledit.dll function=positive-control pointers=readable\nchild kind=control-valid exit=82 timeout=0\ncontrol kind=bad-pointer rejected=1\nchild kind=control-bad-pointer exit=83 timeout=0\nchild kind=control-return exit=84 timeout=0\nchild kind=control-timeout exit=85 timeout=1\ncomplete exports=8 fm=12 dllmain=24 stubs=12 controls=4\n");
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
fn expected_unwind_trace() -> String {
    let mut trace = String::from("unwind control=local caught=1 finally=1 abnormal=1 continued=1 stack=1 persistent=1 usable=1\n");
    for ordinal in STUB_ORDINALS {
        for mode in ["name", "ordinal"] {
            for (retry, calls) in [(0, 0), (2, 3)] {
                trace.push_str(&format!("unwind ordinal={ordinal} via={mode} retry={retry} hook_calls={calls} code=80000100 flags=00000001 parameters=2 module=acledit.dll function={} caught=1 finally=1 abnormal=1 continued=1 stack=1 persistent=1 usable=1\n", EXPORTS[ordinal - 1]));
            }
        }
    }
    trace.push_str(
        "unwind complete catches=25 stubs=24 retry=12 controls=1 persisted=25 usable=25\n",
    );
    trace
}

fn verify_unwind_trace(trace: &str) -> Result<()> {
    let expected = expected_unwind_trace();
    if trace.lines().count() != UNWIND_OBSERVATIONS || trace != expected {
        return Err(format!(
            "incorrect/incomplete unwind trace ({} of {UNWIND_OBSERVATIONS} rows)\n{}",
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

fn verify_traces(traces: &ProbeTraces, target: Target) -> Result<()> {
    verify_trace(&traces.main, target)?;
    verify_unwind_trace(&traces.unwind)?;
    let count = traces.main.lines().count() + traces.unwind.lines().count();
    if count != COMBINED_OBSERVATIONS {
        return Err(format!(
            "expected {COMBINED_OBSERVATIONS} combined observations, got {count}"
        ));
    }
    Ok(())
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
                    "acledit=n"
                } else {
                    "acledit=b"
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
        let snapshot = work.join("acledit.dll");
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
                .env("WINEDLLOVERRIDES", "acledit=b")
                .args(["wineboot.exe", "--init"]),
            &session.work,
            "prefix-init",
        )?;
        let image = if native {
            session.work.join("acledit.dll")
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

#[test]
#[ignore = "requires MPF_ACLEDIT_RUNTIME_LIVE=1, Wine 11.22, Clang, MinGW and the acledit-dll xtask"]
fn native_acledit_runtime_matches_wine_builtin() -> Result<()> {
    if env::var_os("MPF_ACLEDIT_RUNTIME_LIVE").as_deref() != Some(OsStr::new("1")) {
        return Err("set MPF_ACLEDIT_RUNTIME_LIVE=1 and run with --ignored --nocapture".into());
    }
    let options = LiveOptions::parse(
        env::var_os("MPF_ACLEDIT_RUNTIME_TARGET").as_deref(),
        env::var_os("MPF_ACLEDIT_RUNTIME_BUILD_STD").as_deref(),
    )?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|error| error.to_string())?;
    let parent = artifact_parent(&root, "acledit-runtime-live-oracle")?;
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
    write_new(
        artifacts.join("unwind-expected.trace"),
        expected_unwind_trace(),
    )
    .map_err(|error| error.to_string())?;
    eprintln!(
        "acledit runtime oracle {} artifacts: {}",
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
    let unwind_diff = differences(&unwind_a, &unwind_b);
    write_new(artifacts.join("unwind-comparison.diff"), &unwind_diff)
        .map_err(|error| error.to_string())?;
    for (label, main, unwind) in [("builtin", &a, &unwind_a), ("candidate", &b, &unwind_b)] {
        write_new(
            artifacts.join(format!("{label}-expected.diff")),
            differences(&expected_trace(options.target), main),
        )
        .map_err(|error| error.to_string())?;
        write_new(
            artifacts.join(format!("{label}-unwind-expected.diff")),
            differences(&expected_unwind_trace(), unwind),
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
    verify_traces(&builtin, options.target)
        .map_err(|error| format!("builtin: {error}; artifacts: {}", artifacts.display()))?;
    verify_traces(&candidate, options.target)
        .map_err(|error| format!("candidate: {error}; artifacts: {}", artifacts.display()))?;
    if builtin != candidate {
        return Err(format!(
            "candidate differs from builtin:\nmain:\n{diff}unwind:\n{unwind_diff}artifacts: {}",
            artifacts.display()
        ));
    }
    eprintln!("all {COMBINED_OBSERVATIONS} {} observations match Wine 11.22 ({EXPECTED_OBSERVATIONS} original + {UNWIND_OBSERVATIONS} caller-SEH); PE machines, 14 loader paths, 25 real catches/finally/continuations, 24 unwound stub calls and 12 retry-two cases verified per DLL", options.target.triple());
    Ok(())
}

#[test]
fn target_options_are_explicit_and_build_std_is_i686_only() {
    assert_eq!(
        LiveOptions::parse(None, None).unwrap(),
        LiveOptions {
            target: Target::X86_64,
            build_std: false
        }
    );
    assert_eq!(
        LiveOptions::parse(
            Some(OsStr::new("i686-pc-windows-gnu")),
            Some(OsStr::new("1"))
        )
        .unwrap(),
        LiveOptions {
            target: Target::I686,
            build_std: true
        }
    );
    for value in [
        "",
        "x86",
        "aarch64-pc-windows-msvc",
        "i686-pc-windows-gnu --build-std",
    ] {
        assert!(LiveOptions::parse(Some(OsStr::new(value)), None).is_err());
    }
    for value in ["", "0", "true"] {
        assert!(LiveOptions::parse(None, Some(OsStr::new(value))).is_err());
    }
    assert!(LiveOptions::parse(None, Some(OsStr::new("1"))).is_err());
}

#[test]
fn both_architectures_have_complete_independently_expected_traces() {
    for target in [Target::X86_64, Target::I686] {
        let trace = expected_trace(target);
        assert_eq!(trace.lines().count(), EXPECTED_OBSERVATIONS);
        assert_eq!(
            trace
                .lines()
                .filter(|line| line.starts_with("stub "))
                .count(),
            12
        );
        assert_eq!(
            trace
                .lines()
                .filter(|line| line.starts_with("child kind=control-"))
                .count(),
            4
        );
        assert_eq!(
            trace
                .lines()
                .filter(|line| line.starts_with("dllmain "))
                .count(),
            24
        );
        verify_trace(&trace, target).unwrap();
        for broken in [
            String::new(),
            trace.replacen("code=80000100", "code=00000000", 1),
            trace.replacen("flags=00000001", "flags=00000000", 1),
            trace.replacen("parameters=2", "parameters=1", 1),
            trace.replacen("exit=81", "exit=0", 1),
            trace.replacen("disable=1", "disable=0", 1),
            trace.replacen("result=0", "result=1", 1),
            trace.replacen("timeout=1", "timeout=0", 1),
            format!("{trace}extra\n"),
        ] {
            assert!(verify_trace(&broken, target).is_err());
        }
    }
    assert_ne!(expected_trace(Target::I686), expected_trace(Target::X86_64));
}

fn test_definition(target: Target, generated: bool) -> String {
    let mut text = String::from("LIBRARY acledit.dll\nEXPORTS\n");
    for (index, name) in EXPORTS.iter().enumerate() {
        let ordinal = index + 1;
        let suffix = if generated && target == Target::I686 {
            format!("@{}", if ordinal == 4 || ordinal == 5 { 12 } else { 0 })
        } else {
            String::new()
        };
        let alias = if generated { "" } else { "=implementation" };
        text.push_str(&format!(
            "{name}{suffix}{alias} @{ordinal}{}\n",
            if ordinal == 4 { "" } else { " PRIVATE" }
        ));
    }
    text
}

#[test]
fn private_is_definition_policy_not_absence_from_pe() {
    for target in [Target::X86_64, Target::I686] {
        for generated in [false, true] {
            let text = test_definition(target, generated);
            verify_definition(&text, target, generated).unwrap();
            assert_eq!(text.matches(" PRIVATE").count(), 7);
            for broken in [
                text.replacen(" PRIVATE", "", 1),
                text.replace("@4\n", "@4 PRIVATE\n"),
                text.replace("@5 PRIVATE", "@9 PRIVATE"),
                format!("{text}Extra @9\n"),
                text.replace("DllMain", "dllmain"),
                text.replace("@8 PRIVATE", "@7 PRIVATE"),
            ] {
                assert!(
                    verify_definition(&broken, target, generated).is_err(),
                    "{broken}"
                );
            }
        }
    }
}

#[test]
fn pe_audit_rejects_wrong_architecture_and_truncation() {
    for target in [Target::X86_64, Target::I686] {
        let mut image = vec![0; 0x100];
        image[..2].copy_from_slice(b"MZ");
        image[0x3c..0x40].copy_from_slice(&0x40u32.to_le_bytes());
        image[0x40..0x44].copy_from_slice(b"PE\0\0");
        image[0x44..0x46].copy_from_slice(&target.pe_headers().0.to_le_bytes());
        image[0x54..0x56].copy_from_slice(&2u16.to_le_bytes());
        image[0x58..0x5a].copy_from_slice(&target.pe_headers().1.to_le_bytes());
        verify_pe(&image, target).unwrap();
        let other = if target == Target::I686 {
            Target::X86_64
        } else {
            Target::I686
        };
        assert!(verify_pe(&image, other).is_err());
        for length in 0..0x5a {
            assert!(verify_pe(&image[..length], target).is_err());
        }
        image[0x58] ^= 1;
        assert!(verify_pe(&image, target).is_err());
        image[0x3c..0x40].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(verify_pe(&image, target).is_err());
    }
}

#[test]
fn all_thirteen_loader_paths_and_both_rejection_controls_are_required() {
    let path = "Z:\\repo\\target\\acledit.dll";
    let good = format!("{}expected rejection: invalid exception string pointer\nexpected rejection: never-returning call returned\n", format!("loaded module: {path}\n").repeat(EXPECTED_LOADS));
    verify_loaded(good.as_bytes(), path).unwrap();
    for broken in [
        good.replacen(path, "C:\\windows\\system32\\acledit.dll", 1),
        good.replacen("loaded module: ", "not-loaded: ", 1),
        format!("{good}loaded module: {path}\n"),
        good.replace("expected rejection: invalid exception string pointer", ""),
        format!("{good}setup/probe failure: test\n"),
    ] {
        assert!(verify_loaded(broken.as_bytes(), path).is_err());
    }
}

#[test]
fn trace_normalization_and_full_differences_do_not_hide_evidence() {
    assert_eq!(normalize(b"a\r\nb \r\n").unwrap(), "a\nb \n");
    assert!(normalize(&[255]).is_err());
    assert_eq!(differences("a\nb\n", "a\nb\n"), "");
    for (a, b) in [
        ("a\n", "b\n"),
        ("a\nb\n", "a\n"),
        ("a\n", "a\nb\n"),
        ("a\n", "a"),
    ] {
        assert!(!differences(a, b).is_empty());
    }
}

#[test]
fn paths_tools_and_builds_match_the_selected_lane() {
    for target in [Target::X86_64, Target::I686] {
        let options = LiveOptions {
            target,
            build_std: target == Target::I686,
        };
        let command = build_candidate(
            Path::new("/repo"),
            Path::new("/repo/target/work"),
            Path::new("/toolchain/bin/cargo"),
            options,
        )
        .unwrap();
        let args: Vec<_> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert!(format!("{command:?}").contains("env -i "));
        assert!(command.get_envs().any(|(key, value)| key == "PATH"
            && value == Some(OsStr::new("/toolchain/bin:/usr/bin:/bin"))));
        assert!(args.contains(&"420s".into()));
        for required in ["--locked", "--offline", "acledit-dll"] {
            assert!(args.iter().any(|arg| arg == required));
        }
        assert_eq!(
            args.iter().any(|arg| arg == "--build-std"),
            target == Target::I686
        );
        assert_eq!(
            args.iter().any(|arg| arg == "--target"),
            target == Target::I686
        );
        assert_eq!(
            target.builtin_module().contains("syswow64"),
            target == Target::I686
        );
        assert_eq!(
            target.candidate().contains("/i686/"),
            target == Target::I686
        );
        assert_eq!(target.gcc().contains("i686"), target == Target::I686);
        assert_eq!(target.objdump().contains("i686"), target == Target::I686);
    }
    assert_eq!(
        windows_path(Path::new("/repo/target/a b.dll")).unwrap(),
        "Z:\\repo\\target\\a b.dll"
    );
    for path in [
        "relative.dll",
        "/bad\"name",
        "/bad\\name",
        "/bad\nname",
        "/non-ascii-é",
    ] {
        assert!(windows_path(Path::new(path)).is_err());
    }
    assert!(windows_path(Path::new(&format!("/{}", "a".repeat(240)))).is_err());
}

#[test]
fn commands_are_bounded_isolated_and_native_only() {
    let root = Path::new("/repo");
    let session = WineSession {
        root,
        work: root.join("target/work"),
        server: OsStr::new("/usr/bin/wineserver"),
        native: true,
        active: false,
    };
    let command = session.command(OsStr::new("/usr/local/bin/wine"), "120s");
    assert_eq!(command.get_program(), "/usr/bin/timeout");
    let args: Vec<_> = command.get_args().collect();
    assert_eq!(
        args,
        [
            "--kill-after=3s",
            "120s",
            "/usr/bin/bwrap",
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
            "/repo",
            "/repo",
            "--bind",
            "/repo/target/work/tmp",
            "/tmp",
            "--ro-bind",
            "/repo/target/work/run",
            "/run",
            "--ro-bind",
            "/repo/target/work/dev",
            "/dev",
            "--dev-bind",
            "/dev/null",
            "/dev/null",
            "--bind",
            "/repo/target/work/dev/shm",
            "/dev/shm",
            "--chdir",
            "/repo",
            "--",
            "/usr/local/bin/wine",
        ]
        .map(OsStr::new)
    );
    // Shutdown must see exactly the same /tmp, /dev/shm and prefix as Wine.
    let shutdown = session.command(session.server, "120s");
    let shutdown_args: Vec<_> = shutdown.get_args().collect();
    assert_eq!(
        &args[..args.len() - 1],
        &shutdown_args[..shutdown_args.len() - 1]
    );
    assert_eq!(shutdown_args.last(), Some(&session.server));
    assert_eq!(
        command.get_envs().collect::<Vec<_>>(),
        shutdown.get_envs().collect::<Vec<_>>()
    );
    let vars: Vec<_> = command.get_envs().collect();
    for (key, value) in [
        ("HOME", "/repo/target/work/home"),
        ("TMPDIR", "/repo/target/work/tmp"),
        ("TMP", "/repo/target/work/tmp"),
        ("TEMP", "/repo/target/work/tmp"),
        ("XDG_RUNTIME_DIR", "/repo/target/work/xdg"),
        ("WINESERVER", "/usr/bin/wineserver"),
        ("WINEPREFIX", "/repo/target/work/prefix"),
        ("WINEARCH", "win64"),
        ("WINEDLLOVERRIDES", "acledit=n"),
    ] {
        assert!(vars.contains(&(OsStr::new(key), Some(OsStr::new(value)))));
    }
    assert!(format!("{command:?}").contains("env -i "));
    assert!(vars.iter().all(|(key, value)| value.is_some()
        && [
            "PATH",
            "HOME",
            "TMPDIR",
            "TMP",
            "TEMP",
            "XDG_CONFIG_HOME",
            "XDG_CACHE_HOME",
            "XDG_DATA_HOME",
            "XDG_STATE_HOME",
            "XDG_RUNTIME_DIR",
            "XDG_CONFIG_DIRS",
            "XDG_DATA_DIRS",
            "CARGO_HOME",
            "CARGO_TARGET_DIR",
            "RUSTUP_AUTO_INSTALL",
            "RUSTUP_NO_UPDATE_CHECK",
            "LC_ALL",
            "TZ",
            "WINESERVER",
            "WINEPREFIX",
            "WINEARCH",
            "WINEDEBUG",
            "WINEDLLOVERRIDES",
        ]
        .iter()
        .any(|allowed| *key == OsStr::new(allowed))));
    for key in [
        "LD_PRELOAD",
        "LD_AUDIT",
        "LD_LIBRARY_PATH",
        "LIBRARY_PATH",
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "DBUS_SESSION_BUS_ADDRESS",
        "RUSTC_WRAPPER",
    ] {
        assert!(!vars.iter().any(|(name, _)| *name == OsStr::new(key)));
    }
    assert!(vars.contains(&(OsStr::new("PATH"), Some(OsStr::new("/usr/bin:/bin")))));
    let compile = compile_probe(root, &session.work, OsStr::new(Target::X86_64.gcc()));
    let compile_args: Vec<_> = compile.get_args().collect();
    assert_eq!(&compile_args[2..args.len() - 1], &args[2..args.len() - 1]);
    assert!(!compile
        .get_args()
        .any(|arg| arg.to_string_lossy().contains("-lacledit")));
    verify_no_static_import("DLL Name: KERNEL32.dll\n").unwrap();
    assert!(verify_no_static_import("  DLL Name: AcLeDiT.DlL\n").is_err());
}

#[test]
fn bubblewrap_enforces_repo_backed_tmp_shm_and_private_network() {
    use std::os::unix::fs::MetadataExt;
    use std::os::unix::net::UnixListener;

    if let Some(work) = env::var_os("MPF_ORACLE_CONFINEMENT_CHILD") {
        let work = PathBuf::from(work);
        let mounts = fs::read_to_string("/proc/self/mountinfo").unwrap();
        // Check the effective mounts, without attempting any out-of-repo write.
        for path in ["/", "/run", "/run/user", "/dev"] {
            let mount = mounts
                .lines()
                .map(|line| line.split_whitespace().collect::<Vec<_>>())
                .filter(|fields| Path::new(path).starts_with(fields[4]))
                .max_by_key(|fields| fields[4].len())
                .unwrap();
            assert!(
                mount[5].split(',').any(|flag| flag == "ro"),
                "{path}: {mount:?}"
            );
        }
        let run = fs::metadata("/run").unwrap();
        let backing = fs::metadata(work.join("run")).unwrap();
        assert_eq!((run.dev(), run.ino()), (backing.dev(), backing.ino()));
        assert!(fs::read_dir("/run").unwrap().next().is_none());
        assert!(new_file(Path::new("/run/must-not-write")).is_err());
        for key in [
            "LD_PRELOAD",
            "LD_AUDIT",
            "LD_LIBRARY_PATH",
            "LIBRARY_PATH",
            "DISPLAY",
            "DBUS_SESSION_BUS_ADDRESS",
            "RUSTC_WRAPPER",
        ] {
            assert!(env::var_os(key).is_none(), "inherited {key}");
        }
        assert_eq!(env::var_os("PATH"), Some(OsString::from("/usr/bin:/bin")));
        assert_ne!(
            fs::read_link("/proc/self/ns/net").unwrap(),
            PathBuf::from(env::var_os("MPF_ORACLE_HOST_NETNS").unwrap())
        );
        for (visible, backing) in [
            ("/tmp/confinement-file", work.join("tmp/confinement-file")),
            (
                "/dev/shm/confinement-file",
                work.join("dev/shm/confinement-file"),
            ),
        ] {
            write_new(visible, b"repo-only\n").unwrap();
            assert_eq!(fs::read(&backing).unwrap(), b"repo-only\n");
            let a = fs::metadata(visible).unwrap();
            let b = fs::metadata(backing).unwrap();
            assert_eq!((a.dev(), a.ino()), (b.dev(), b.ino()));
        }
        let _socket = UnixListener::bind("/tmp/confinement.sock").unwrap();
        let a = fs::metadata("/tmp/confinement.sock").unwrap();
        let b = fs::metadata(work.join("tmp/confinement.sock")).unwrap();
        assert_eq!((a.dev(), a.ino()), (b.dev(), b.ino()));
        let mut devices = fs::read_dir("/dev")
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect::<Vec<_>>();
        devices.sort();
        assert_eq!(devices, [OsStr::new("null"), OsStr::new("shm")]);
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let parent = artifact_parent(&root, "acledit-runtime-live-oracle").unwrap();
    let work = parent.join(format!("host-confinement-{}", std::process::id()));
    fs::create_dir(&work).unwrap();
    prepare(&work).unwrap();
    let synthetic = work.join("synthetic");
    fs::create_dir(&synthetic).unwrap();
    std::os::unix::fs::symlink(root.join("target"), synthetic.join("target")).unwrap();
    assert!(artifact_parent(&synthetic, "escape").is_err());
    let synthetic = work.join("synthetic-parent");
    fs::create_dir(&synthetic).unwrap();
    fs::create_dir(synthetic.join("target")).unwrap();
    std::os::unix::fs::symlink(root.join("target"), synthetic.join("target/escape")).unwrap();
    assert!(artifact_parent(&synthetic, "escape").is_err());
    let target_file = work.join("sentinel");
    write_new(&target_file, b"unchanged").unwrap();
    let link = work.join("file-link");
    std::os::unix::fs::symlink(&target_file, &link).unwrap();
    assert!(write_new(&link, b"overwrite").is_err());
    assert!(copy_new(&target_file, &link).is_err());
    let dangling = work.join("dangling-link");
    std::os::unix::fs::symlink(work.join("absent"), &dangling).unwrap();
    assert!(write_new(&dangling, b"overwrite").is_err());
    let log_link = work.join("symlink-test.invocation.txt");
    std::os::unix::fs::symlink(&target_file, &log_link).unwrap();
    assert!(logged(
        &mut bounded(&root, &work, OsStr::new("/bin/true"), "10s"),
        &work,
        "symlink-test"
    )
    .is_err());
    assert_eq!(fs::read(&target_file).unwrap(), b"unchanged");
    for name in ["home", "tmp", "xdg", "cargo-home", "run", "dev"] {
        let existing = work.join(format!("existing-{name}"));
        fs::create_dir(&existing).unwrap();
        std::os::unix::fs::symlink(&work, existing.join(name)).unwrap();
        assert!(prepare(&existing).is_err(), "accepted symlink {name}");
    }
    checked(
        bounded(&root, &work, env::current_exe().unwrap().as_os_str(), "10s")
            .args([
                "--exact",
                "bubblewrap_enforces_repo_backed_tmp_shm_and_private_network",
                "--nocapture",
            ])
            .env("MPF_ORACLE_CONFINEMENT_CHILD", &work)
            .env(
                "MPF_ORACLE_HOST_NETNS",
                fs::read_link("/proc/self/ns/net").unwrap(),
            ),
        &work,
        "confinement-host",
    )
    .unwrap();
    for relative in [
        "tmp/confinement-file",
        "dev/shm/confinement-file",
        "tmp/confinement.sock",
    ] {
        assert!(work.join(relative).exists());
    }
}

#[test]
fn c_probe_contains_noncontinuable_exit_and_bounded_child_safety_mechanisms() {
    for marker in [
        "ReadProcessMemory(",
        "SetUnhandledExceptionFilter(exception_filter)",
        "AddVectoredExceptionHandler(1, exception_filter)",
        "EXCEPTION_NONCONTINUABLE",
        "ExitProcess(control_mode == 1 ? CONTROL_EXIT : STUB_EXIT)",
        "typedef void (WINAPI *noarg_function)(void)",
        "call_never_returning(function)",
        "CreateProcessA(",
        "WaitForSingleObject(process.hProcess, expect_timeout ? 500 : CHILD_WAIT_MS)",
        "TerminateProcess(process.hProcess, TIMEOUT_EXIT)",
        "WaitForSingleObject(process.hProcess, 2000)",
        "write_slot(slot, original)",
        "disable_result = j == 1 ? TRUE : FALSE",
    ] {
        assert!(
            PROBE_SOURCE.contains(marker),
            "missing safety mechanism: {marker}"
        );
    }
    assert!(!PROBE_SOURCE.contains("return EXCEPTION_CONTINUE_EXECUTION"));
    assert!(!PROBE_SOURCE.contains("#pragma comment(lib"));
}

#[test]
fn unwind_expectations_require_every_catch_finally_continuation_and_retry() {
    let trace = expected_unwind_trace();
    assert_eq!(trace.lines().count(), UNWIND_OBSERVATIONS);
    assert_eq!(
        trace
            .lines()
            .filter(|line| line.starts_with("unwind ordinal="))
            .count(),
        24
    );
    assert_eq!(
        trace
            .lines()
            .filter(|line| line.contains("retry=2 hook_calls=3"))
            .count(),
        12
    );
    assert_eq!(
        trace
            .lines()
            .filter(|line| line.starts_with("unwind control="))
            .count(),
        1
    );
    assert_eq!(
        trace
            .matches("caught=1 finally=1 abnormal=1 continued=1 stack=1 persistent=1 usable=1")
            .count(),
        25
    );
    assert_eq!(
        EXPECTED_OBSERVATIONS + UNWIND_OBSERVATIONS,
        COMBINED_OBSERVATIONS
    );
    assert_eq!(COMBINED_OBSERVATIONS, 113);
    verify_unwind_trace(&trace).unwrap();
    let mut broken = vec![
        String::new(),
        trace.lines().skip(1).collect::<Vec<_>>().join("\n"),
        format!("{trace}extra\n"),
        trace.trim_end().to_string(),
    ];
    for (from, to) in [
        ("code=80000100", "code=80000000"),
        ("flags=00000001", "flags=00000000"),
        ("parameters=2", "parameters=1"),
        ("function=EditAuditInfo", "function=EditOwnerInfo"),
        ("caught=1", "caught=0"),
        ("finally=1", "finally=0"),
        ("abnormal=1", "abnormal=0"),
        ("continued=1", "continued=0"),
        ("stack=1", "stack=0"),
        ("persistent=1", "persistent=0"),
        ("usable=1", "usable=0"),
        ("retry=2", "retry=1"),
        ("hook_calls=3", "hook_calls=2"),
        ("catches=25", "catches=24"),
        ("persisted=25", "persisted=24"),
    ] {
        broken.push(trace.replacen(from, to, 1));
    }
    for target in [Target::X86_64, Target::I686] {
        verify_traces(
            &ProbeTraces {
                main: expected_trace(target),
                unwind: trace.clone(),
            },
            target,
        )
        .unwrap();
        for unwind in &broken {
            assert!(verify_unwind_trace(unwind).is_err());
            // Matching false/partial results on both DLLs are still failures.
            let a = ProbeTraces {
                main: expected_trace(target),
                unwind: unwind.clone(),
            };
            let b = ProbeTraces {
                main: expected_trace(target),
                unwind: unwind.clone(),
            };
            assert_eq!(a, b);
            assert!(verify_traces(&a, target).is_err());
            assert!(verify_traces(&b, target).is_err());
        }
        assert!(verify_traces(
            &ProbeTraces {
                main: String::new(),
                unwind: trace.clone()
            },
            target
        )
        .is_err());
    }
}

#[test]
fn unwind_loader_requires_exactly_one_requested_path_and_no_failure_markers() {
    let path = "Z:\\repo\\target\\acledit.dll";
    let good = format!("loaded unwind module: {path}\n");
    verify_unwind_loaded(good.as_bytes(), path).unwrap();
    for broken in [
        String::new(),
        good.replace(path, "C:\\windows\\system32\\acledit.dll"),
        format!("{good}{good}"),
        good.replace("loaded unwind module:", "loaded module:"),
    ] {
        assert!(verify_unwind_loaded(broken.as_bytes(), path).is_err());
    }
    for marker in [
        "unwind failure:",
        "unwind unhandled:",
        "unwind payload:",
        "unwind state:",
        "Unhandled exception",
        "Unhandled page fault",
    ] {
        assert!(verify_unwind_loaded(format!("{good}{marker} test\n").as_bytes(), path).is_err());
    }
    assert!(verify_unwind_loaded(&[255], path).is_err());
}

#[test]
fn unwind_build_steps_are_explicit_strict_and_use_only_selected_tools() {
    let root = Path::new("/repo");
    let work = root.join("target/work");
    let tools = UnwindTools {
        clang: "/chosen/clang".into(),
        objcopy: "/chosen/objcopy".into(),
        dlltool: "/chosen/dlltool".into(),
    };
    for target in [Target::X86_64, Target::I686] {
        let steps = unwind_build_steps(root, &work, &tools, OsStr::new("/chosen/gcc"), target);
        let labels: Vec<_> = steps.iter().map(|(label, _)| *label).collect();
        if target == Target::I686 {
            assert_eq!(
                labels,
                [
                    "unwind-preprocess",
                    "unwind-compile",
                    "unwind-objcopy",
                    "unwind-dlltool",
                    "unwind-link"
                ]
            );
        } else {
            assert_eq!(labels, ["unwind-compile", "unwind-link"]);
        }
        for (label, command) in steps {
            assert_eq!(command.get_program(), "/usr/bin/timeout");
            let args: Vec<_> = command
                .get_args()
                .map(|arg| arg.to_str().unwrap())
                .collect();
            assert_eq!(&args[..2], ["--kill-after=3s", "30s"]);
            assert_eq!(args[2], "/usr/bin/bwrap");
            let args = &args[args.iter().position(|arg| *arg == "--").unwrap() + 1..];
            assert_eq!(command.get_current_dir(), Some(root));
            assert!(!args.iter().any(|arg| arg.starts_with("-lacledit")));
            match label {
                "unwind-preprocess" | "unwind-compile" => {
                    assert_eq!(args[0], "/chosen/clang");
                    for flag in [
                        "-fms-extensions",
                        "-std=c11",
                        "-O1",
                        "-Wall",
                        "-Wextra",
                        "-Werror",
                        "-Wshadow",
                        "-Wstrict-prototypes",
                        "-Wmissing-prototypes",
                    ] {
                        assert!(args.contains(&flag));
                    }
                    let triple = if label == "unwind-preprocess" {
                        "--target=i686-w64-windows-gnu"
                    } else if target == Target::I686 {
                        "--target=i686-pc-windows-msvc"
                    } else {
                        "--target=x86_64-w64-windows-gnu"
                    };
                    assert!(args.contains(&triple));
                    if label == "unwind-preprocess" {
                        assert!(args.contains(&"-E"));
                    }
                    if target == Target::I686 && label == "unwind-compile" {
                        assert!(args.contains(&"/repo/target/work/unwind.i"));
                    }
                }
                "unwind-objcopy" => {
                    assert_eq!(
                        args,
                        [
                            "/chosen/objcopy",
                            "--remove-section=.sxdata",
                            "/repo/target/work/unwind-msvc.o",
                            "/repo/target/work/unwind.o"
                        ]
                    );
                }
                "unwind-dlltool" => {
                    assert_eq!(
                        args,
                        [
                            "/chosen/dlltool",
                            "-d",
                            "/repo/target/work/unwind-handler.def",
                            "-l",
                            "/repo/target/work/libunwind-handler.a"
                        ]
                    );
                }
                "unwind-link" => {
                    assert_eq!(args[0], "/chosen/gcc");
                    assert!(args.contains(&"-Wl,--fatal-warnings"));
                    assert!(args.contains(&"/repo/target/work/unwind.o"));
                    assert!(args.contains(&"/repo/target/work/unwind.exe"));
                    assert_eq!(
                        args.contains(&"/repo/target/work/libunwind-handler.a"),
                        target == Target::I686
                    );
                }
                other => panic!("unexpected build step {other}"),
            }
        }
        assert_eq!(target.objcopy().contains("i686"), target == Target::I686);
        assert_eq!(target.dlltool().contains("i686"), target == Target::I686);
    }
    assert_eq!(
        SEH_HANDLER_DEF,
        "LIBRARY msvcrt.dll\nEXPORTS\n    _except_handler3\n"
    );
    assert_ne!(Probe::Main.executable(), Probe::Unwind.executable());
    assert_ne!(Probe::Main.label(), Probe::Unwind.label());
    assert_ne!(Probe::Main.trace_file(), Probe::Unwind.trace_file());
    assert_eq!(Probe::Unwind.duration(), "60s");
}

#[test]
fn missing_unwind_tool_fails_with_retained_bounded_command_logs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let parent = artifact_parent(&root, "acledit-runtime-live-oracle").unwrap();
    let work = parent.join(format!("host-missing-{}", std::process::id()));
    fs::create_dir(&work).unwrap();
    prepare(&work).unwrap();
    let tools = UnwindTools {
        clang: work.join("missing-clang").into_os_string(),
        objcopy: "/unused/objcopy".into(),
        dlltool: "/unused/dlltool".into(),
    };
    let (label, mut command) = unwind_build_steps(
        &root,
        &work,
        &tools,
        OsStr::new("/unused/gcc"),
        Target::X86_64,
    )
    .into_iter()
    .next()
    .unwrap();
    let error = checked(&mut command, &work, label).unwrap_err();
    assert!(error.contains("unwind-compile failed:"));
    for extension in ["invocation.txt", "stdout", "stderr", "status"] {
        assert!(work.join(format!("{label}.{extension}")).is_file());
    }
    let stderr = fs::read_to_string(work.join("unwind-compile.stderr")).unwrap();
    assert!(stderr.contains("bwrap: execvp") && stderr.contains("missing-clang"));
}

#[test]
fn unwind_source_uses_caller_seh_and_continues_without_veh_or_longjmp() {
    for marker in [
        "__try",
        "__finally",
        "__except(catch_filter(GetExceptionInformation()))",
        "return EXCEPTION_EXECUTE_HANDLER",
        "AbnormalTermination() != 0",
        "volatile ULONG_PTR before, after",
        "READ_SP(before)",
        "READ_SP(after)",
        "clobber_stack()",
        "check_persistent(observation)",
        "WaitForSingleObject(event, 0)",
        "if (raise_calls <= 2) return",
        "raise_calls != 3",
        "real_raise(code, flags, count, information)",
        "write_slot(slot, original)",
        "for (i = 0; i < used; ++i) check_persistent(&observations[i])",
    ] {
        assert!(
            UNWIND_SOURCE.contains(marker),
            "missing unwind mechanism: {marker}"
        );
    }
    assert!(!UNWIND_SOURCE.contains("AddVectoredExceptionHandler"));
    assert!(!UNWIND_SOURCE.contains("longjmp("));
    assert!(!UNWIND_SOURCE.contains("return EXCEPTION_CONTINUE_EXECUTION"));
}
