//! Native acledit.dll versus the installed Wine 11.22 builtin (Linux host).
//!
//! MPF_ACLEDIT_RUNTIME_LIVE=1 cargo test --locked --offline -p mpf-acledit-runtime \
//!   --test live_runtime_oracle -- --ignored --nocapture
//!
//! MPF_ACLEDIT_RUNTIME_TARGET=i686-pc-windows-gnu selects the 32-bit lane;
//! MPF_ACLEDIT_RUNTIME_BUILD_STD=1 explicitly enables its offline core build.
//! Default: x86_64-pc-windows-gnu. Both use fresh win64/new-WoW64 prefixes.
//! Executable-only overrides: MPF_WINE, MPF_WINESERVER, MPF_WINEBUILD,
//! MPF_MINGW_GCC, MPF_MINGW_OBJDUMP. No shell argument strings are interpreted.
//! Use direct installed Cargo/Rustc paths and a preseeded CARGO_HOME under target/.
//! All writable state, snapshots, commands, logs and full diffs stay under target/.
//! This file also supports rustc --test (set CARGO_MANIFEST_DIR and CARGO at build
//! time); its ordinary host tests need neither Wine nor the runtime library.

#![cfg(target_os = "linux")]

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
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
const EXPECTED_LOADS: usize = 13; // parent plus one process per stub/lookup mode
const PROBE_SOURCE: &str = include_str!("data/acledit-runtime-oracle.c");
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

fn prepare(directory: &Path) -> Result<()> {
    for name in ["home", "tmp", "xdg", "cargo-home"] {
        fs::create_dir_all(directory.join(name)).map_err(|error| error.to_string())?;
    }
    fs::set_permissions(directory.join("xdg"), fs::Permissions::from_mode(0o700))
        .map_err(|error| error.to_string())
}

// Generic isolation/logging follows mpf-version-runtime's live harness. No
// version.dll-specific parsing or fixtures are shared or duplicated here.
fn bounded(root: &Path, work: &Path, program: &OsStr, duration: &str) -> Command {
    let mut command = Command::new("/usr/bin/timeout");
    command
        .args(["--kill-after=3s", duration])
        .arg(program)
        .current_dir(root)
        .stdin(Stdio::null());
    for (key, _) in env::vars_os() {
        if key.as_encoded_bytes().starts_with(b"XDG_")
            || key.as_encoded_bytes().starts_with(b"WINE")
        {
            command.env_remove(key);
        }
    }
    for key in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "DBUS_SESSION_BUS_ADDRESS",
        "RUSTC_WRAPPER",
        "RUSTC_WORKSPACE_WRAPPER",
    ] {
        command.env_remove(key);
    }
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
    fs::write(
        base.with_extension("invocation.txt"),
        format!("{command:?}\n"),
    )
    .map_err(|error| error.to_string())?;
    let out = File::create(base.with_extension("stdout")).map_err(|error| error.to_string())?;
    let err = File::create(base.with_extension("stderr")).map_err(|error| error.to_string())?;
    let status = command
        .stdout(out)
        .stderr(err)
        .status()
        .map_err(|error| format!("cannot launch {label}: {error}"))?;
    fs::write(base.with_extension("status"), format!("{status}\n"))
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

fn build_candidate(
    root: &Path,
    work: &Path,
    cargo: &Path,
    options: LiveOptions,
) -> Result<Command> {
    let mut paths = vec![cargo
        .parent()
        .ok_or("Cargo has no parent directory")?
        .to_path_buf()];
    paths.extend(env::split_paths(&env::var_os("PATH").unwrap_or_default()));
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
    fs::write(&spec, WINE_SPEC).map_err(|error| error.to_string())?;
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
    fs::write(artifacts.join("candidate.def"), &text).map_err(|error| error.to_string())?;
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

fn run_probe(
    root: &Path,
    artifacts: &Path,
    wine: &OsStr,
    server: &OsStr,
    objdump: &OsStr,
    native: bool,
    target: Target,
) -> Result<String> {
    let work = artifacts.join(if native { "candidate" } else { "builtin" });
    fs::create_dir(&work).map_err(|error| error.to_string())?;
    prepare(&work)?;
    let dll = if native {
        let snapshot = work.join("acledit.dll");
        fs::copy(root.join(target.candidate()), &snapshot)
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
    let result: Result<String> = (|| {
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
        let run = checked(
            session
                .command(wine, "120s")
                .arg(artifacts.join("probe.exe"))
                .arg(&dll),
            &session.work,
            "probe",
        );
        // Persist even partial stdout before propagating a failing process status.
        let stdout =
            fs::read(session.work.join("probe.stdout")).map_err(|error| error.to_string())?;
        let trace = normalize(&stdout)?;
        fs::write(session.work.join("normalized.trace"), &trace)
            .map_err(|error| error.to_string())?;
        run?;
        let stderr =
            fs::read(session.work.join("probe.stderr")).map_err(|error| error.to_string())?;
        verify_loaded(&stderr, &dll)?;
        Ok(trace)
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
#[ignore = "requires MPF_ACLEDIT_RUNTIME_LIVE=1, Wine 11.22, MinGW and the acledit-dll xtask"]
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
    let parent = root.join("target/acledit-runtime-live-oracle");
    fs::create_dir_all(&parent).map_err(|error| error.to_string())?;
    let artifacts = parent.join(std::process::id().to_string());
    fs::create_dir(&artifacts).map_err(|error| error.to_string())?;
    prepare(&artifacts)?;
    windows_path(&artifacts.join("probe.exe"))?;
    fs::write(artifacts.join("lane.txt"), format!("{options:?}\n"))
        .map_err(|error| error.to_string())?;
    fs::write(
        artifacts.join("expected.trace"),
        expected_trace(options.target),
    )
    .map_err(|error| error.to_string())?;
    eprintln!(
        "acledit runtime oracle {} artifacts: {}",
        options.target.triple(),
        artifacts.display()
    );
    let wine = tool("MPF_WINE", "/usr/local/bin/wine");
    let server = tool("MPF_WINESERVER", "/usr/bin/wineserver");
    let winebuild = tool("MPF_WINEBUILD", "/usr/bin/winebuild");
    let gcc = tool("MPF_MINGW_GCC", options.target.gcc());
    let objdump = tool("MPF_MINGW_OBJDUMP", options.target.objdump());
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
    fs::write(artifacts.join("comparison.diff"), &diff).map_err(|error| error.to_string())?;
    for (label, trace) in [("builtin", &a), ("candidate", &b)] {
        fs::write(
            artifacts.join(format!("{label}-expected.diff")),
            differences(&expected_trace(options.target), trace),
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
    verify_trace(&builtin, options.target)?;
    verify_trace(&candidate, options.target)?;
    if builtin != candidate {
        return Err(format!(
            "candidate differs from builtin:\n{diff}artifacts: {}",
            artifacts.display()
        ));
    }
    eprintln!("all {EXPECTED_OBSERVATIONS} {} observations match Wine 11.22; eight exports, seven PRIVATE rows, PE machines, 13 loader paths, 12 isolated stub calls and four controls verified", options.target.triple());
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
        args[..2],
        [OsStr::new("--kill-after=3s"), OsStr::new("120s")]
    );
    let vars: Vec<_> = command.get_envs().collect();
    for (key, value) in [
        ("HOME", "/repo/target/work/home"),
        ("TMPDIR", "/repo/target/work/tmp"),
        ("WINEPREFIX", "/repo/target/work/prefix"),
        ("WINEARCH", "win64"),
        ("WINEDLLOVERRIDES", "acledit=n"),
    ] {
        assert!(vars.contains(&(OsStr::new(key), Some(OsStr::new(value)))));
    }
    for key in ["DISPLAY", "WAYLAND_DISPLAY", "DBUS_SESSION_BUS_ADDRESS"] {
        assert!(vars.contains(&(OsStr::new(key), None)));
    }
    let compile = compile_probe(root, &session.work, OsStr::new(Target::X86_64.gcc()));
    assert!(!compile
        .get_args()
        .any(|arg| arg.to_string_lossy().contains("-lacledit")));
    verify_no_static_import("DLL Name: KERNEL32.dll\n").unwrap();
    assert!(verify_no_static_import("  DLL Name: AcLeDiT.DlL\n").is_err());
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
