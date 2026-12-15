//! Opt-in native version.dll versus Wine 11.22 builtin ABI comparison.
//!
//! MPF_VERSION_RUNTIME_LIVE=1 cargo test --locked --offline -p mpf-version-runtime \
//!   --test live_runtime_oracle -- --ignored --nocapture
//!
//! Optional executable-only overrides: MPF_WINE, MPF_WINESERVER, MPF_MINGW_GCC,
//! MPF_MINGW_OBJDUMP (no shell arguments). Builds, caches, fresh Wine prefixes,
//! raw stdout/stderr, normalized traces and invocation records stay under target/.
//! Set CARGO_HOME to a preseeded directory under target/ for offline workspace
//! resolution. Installed toolchains are read-only (use direct Cargo/Rustc paths).
//! MPF_VERSION_RUNTIME_TARGET=i686-pc-windows-gnu selects the 32-bit lane (default:
//! x86_64-pc-windows-gnu). MPF_VERSION_RUNTIME_BUILD_STD=1 is an explicit i686-only
//! opt-in to rebuild core offline from installed sources, with output under target/.
//! Both lanes use fresh win64 prefixes (Wine's new WoW64 supports 32-bit processes).
//! The probe intentionally excludes Wine's uninitialized successful W output.

#![cfg(target_os = "linux")]

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};

type Result<T> = std::result::Result<T, String>;

// 73 original observations, 30 fixed-version comparisons, 9 safe long-curdir cases
// and 11 compressed/read-only input and handle-cleanup observations.
const EXPECTED_OBSERVATIONS: usize = 123;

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
            Self::X86_64 => "target/version-runtime/version.dll",
            Self::I686 => "target/version-runtime/i686/version.dll",
        }
    }

    fn builtin_module(self) -> &'static str {
        match self {
            Self::X86_64 => "C:\\windows\\system32\\version.dll",
            Self::I686 => "C:\\windows\\syswow64\\version.dll",
        }
    }

    fn pe_headers(self) -> (u16, u16) {
        match self {
            Self::X86_64 => (0x8664, 0x020b), // AMD64, PE32+
            Self::I686 => (0x014c, 0x010b),   // I386, PE32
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
            Some(value) => {
                return Err(format!("unsupported MPF_VERSION_RUNTIME_TARGET: {value:?}"))
            }
        };
        let build_std = match build_std {
            None => false,
            Some(value) if value == "1" => true,
            Some(value) => {
                return Err(format!(
                    "MPF_VERSION_RUNTIME_BUILD_STD must be unset or 1, got {value:?}"
                ))
            }
        };
        if build_std && target != Target::I686 {
            return Err("MPF_VERSION_RUNTIME_BUILD_STD=1 requires MPF_VERSION_RUNTIME_TARGET=i686-pc-windows-gnu".into());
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
    for name in ["home", "tmp", "xdg", "cargo-home", "files"] {
        fs::create_dir_all(directory.join(name)).map_err(|error| error.to_string())?;
    }
    fs::set_permissions(directory.join("xdg"), fs::Permissions::from_mode(0o700))
        .map_err(|error| error.to_string())
}

fn bounded(root: &Path, work: &Path, program: &OsStr, duration: &str) -> Command {
    let mut command = Command::new("/usr/bin/timeout");
    command
        .args(["--kill-after=3s", duration])
        .arg(program)
        .current_dir(root)
        .stdin(Stdio::null());
    // Do not inherit a user's Wine session, display, DLL search path or XDG locations.
    for (key, _) in env::vars_os() {
        if key.as_encoded_bytes().starts_with(b"XDG_")
            || key.as_encoded_bytes().starts_with(b"WINE")
        {
            command.env_remove(key);
        }
    }
    for key in ["DISPLAY", "WAYLAND_DISPLAY", "DBUS_SESSION_BUS_ADDRESS"] {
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
    let cargo_home = env::var_os("CARGO_HOME")
        .and_then(|path| PathBuf::from(path).canonicalize().ok())
        .filter(|path| path.starts_with(root.join("target")))
        .unwrap_or_else(|| work.join("cargo-home"));
    command
        .env("HOME", work.join("home"))
        .env("CARGO_HOME", cargo_home)
        .env("CARGO_TARGET_DIR", root.join("target"))
        .env("RUSTUP_AUTO_INSTALL", "0")
        .env("RUSTUP_NO_UPDATE_CHECK", "1");
    command
}

// File-backed streams avoid pipe deadlocks (including inherited Wine descriptors),
// and preserve partial evidence when timeout kills a process group.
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
        .map_err(|error| format!("cannot launch {label}: {command:?}: {error}"))?;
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
        .arg(root.join("crates/mpf-version-runtime/tests/data/version-runtime-oracle.c"))
        .arg("-o")
        .arg(work.join("version-runtime-oracle.exe"));
    // Deliberately no -lversion: LoadLibrary/GetProcAddress select every tested API.
    command
}

fn build_candidate(
    root: &Path,
    work: &Path,
    cargo: &Path,
    options: LiveOptions,
) -> Result<Command> {
    // xtask invokes "cargo" and "rustc" by name: use the same installed toolchain,
    // not rustup shims whose settings live outside the isolated HOME.
    let mut path = vec![cargo
        .parent()
        .ok_or("Cargo has no parent directory")?
        .to_path_buf()];
    path.extend(env::split_paths(&env::var_os("PATH").unwrap_or_default()));
    let mut command = bounded(root, work, cargo.as_os_str(), "420s");
    command
        .env(
            "PATH",
            env::join_paths(path).map_err(|error| error.to_string())?,
        )
        .args([
            "run",
            "--locked",
            "--offline",
            "-p",
            "xtask",
            "--",
            "version-dll",
            "--target",
            options.target.triple(),
        ]);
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
    let optional_size = u16::from_le_bytes(header[20..22].try_into().unwrap()) as usize;
    if optional_size < 2 || header.len() < 24 + optional_size {
        return Err("truncated optional header".into());
    }
    let magic = u16::from_le_bytes(header[24..26].try_into().unwrap());
    if (machine, magic) != target.pe_headers() {
        return Err(format!(
            "expected {} machine/magic {:04x}/{:04x}, got {machine:04x}/{magic:04x}",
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

fn windows_path(path: &Path) -> Result<String> {
    if !path.is_absolute() {
        return Err(format!("expected absolute Unix path: {}", path.display()));
    }
    let text = path
        .to_str()
        .ok_or_else(|| format!("non-UTF-8 probe path: {}", path.display()))?;
    // The C probe uses CP_ACP and bounded ANSI paths; reject lossy conversions.
    if !text.is_ascii() || text.contains(['\\', '\0', '\r', '\n']) {
        return Err(format!(
            "probe requires an unambiguous ASCII path: {text:?}"
        ));
    }
    Ok(format!("Z:{}", text.replace('/', "\\")))
}

fn normalize(stdout: &[u8]) -> Result<String> {
    let text = std::str::from_utf8(stdout).map_err(|error| error.to_string())?;
    // Nothing else is variable: the C probe already normalizes paths/temp names.
    Ok(text.replace("\r\n", "\n"))
}

fn verify_loaded(stderr: &[u8], expected: &str) -> Result<()> {
    let text = std::str::from_utf8(stderr).map_err(|error| error.to_string())?;
    let loaded: Vec<_> = text
        .lines()
        .filter_map(|line| line.strip_prefix("loaded module: "))
        .collect();
    if loaded.len() != 1 || !loaded[0].eq_ignore_ascii_case(expected) {
        return Err(format!(
            "loader proof failed: expected exactly {expected:?}, observed {loaded:?}"
        ));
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

fn long_curdir_rows() -> Vec<String> {
    let mut rows = Vec::new();
    for (name, result, last_error) in [
        ("missing", 0x0001_0000, 2),
        ("readonly", 0x0040, 0),
        ("mismatch", 0x0007, 0x0714),
        ("lock-dst", 0x1400, 0x20),
        ("keep", 0, 2),
    ] {
        for w in [false, true] {
            if w && result == 0 {
                continue;
            }
            let mismatch = name == "mismatch";
            let shape = mismatch && !w;
            let protected = name == "readonly" || name == "lock-dst";
            let keep = name == "keep";
            rows.push(format!(
                "install cur-{name}-{} result={result:08x} unchanged={} length_ok=1 \
                 name_length={} shape={} retained={} canary=1 beyond_cap=1 dst_original={} \
                 dst_protected={} dst_versioned={} old={} old_stale={} temps={} source_ok=1 temp_original={} last_error={last_error:08x}",
                if w { 'W' } else { 'A' },
                u8::from(!shape),
                u8::from(shape),
                u8::from(shape),
                u8::from(shape),
                u8::from(keep),
                u8::from(protected),
                u8::from(mismatch),
                u8::from(keep),
                u8::from(keep),
                u8::from(mismatch),
                u8::from(mismatch),
            ));
        }
    }
    rows
}

fn input_rows() -> Vec<String> {
    let mut rows = Vec::new();
    for (name, compressed, mismatch, readonly_src, readonly_dst) in [
        ("szdd-copy", true, false, false, false),
        ("szdd-fallback", true, false, false, false),
        ("szdd-mismatch", true, true, false, false),
        ("szdd-fb-mismatch", true, true, false, false),
        ("readonly-src", false, false, true, false),
        ("ro-dst-source", false, false, false, true),
        ("szdd-readonly", true, false, false, true),
    ] {
        for w in [false, true] {
            if w && !mismatch && !readonly_dst {
                continue;
            }
            let result = if readonly_dst {
                0x40
            } else if mismatch {
                7
            } else {
                0
            };
            let last_error = if readonly_dst {
                0
            } else if mismatch {
                0x0714
            } else {
                2
            };
            let shape = mismatch && !w;
            rows.push(format!(
                "input {name}-{} result={result:08x} unchanged={} length_ok=1 shape={} canary=1 beyond_length=1 \
                 source_ok=1 source_readonly={} plain_absent={} src_closed=1 temp_closed=1 dst_closed=1 \
                 dst_original={} dst_protected={} dst_versioned={} temp_original={} temps={} last_error={last_error:08x}",
                if w { 'W' } else { 'A' },
                u8::from(!shape),
                u8::from(shape),
                u8::from(readonly_src),
                u8::from(compressed),
                u8::from(!mismatch && !readonly_dst),
                u8::from(readonly_dst),
                u8::from(mismatch),
                u8::from(mismatch),
                u8::from(mismatch),
            ));
        }
    }
    rows
}

fn null_install_rows() -> Vec<String> {
    let mut rows = Vec::new();
    for api in ['A', 'W'] {
        for name in ["null-dir", "null-name"] {
            rows.push(format!(
                "install {name}-{api} result=00010000 unchanged=1 length_ok=1 name_length=0 shape=0 retained=0 \
                 canary=1 beyond_cap=1 dst_original=0 dst_protected=0 dst_versioned=0 old=0 old_stale=0 temps=0 last_error=1234abcd"
            ));
        }
    }
    rows
}

fn verify_rows(trace: &str, prefixes: &[&str], expected: &[String]) -> Result<()> {
    let actual = trace
        .lines()
        .filter(|line| prefixes.iter().any(|prefix| line.starts_with(prefix)))
        .collect::<Vec<_>>()
        .join("\n");
    let expected = expected.join("\n");
    if actual != expected {
        return Err(format!(
            "unexpected {prefixes:?} observations:\n{}",
            differences(&expected, &actual)
        ));
    }
    Ok(())
}

fn verify_long_curdir_rows(trace: &str) -> Result<()> {
    verify_rows(trace, &["install cur-"], &long_curdir_rows())
}

fn verify_input_rows(trace: &str) -> Result<()> {
    verify_rows(trace, &["input "], &input_rows())
}

fn verify_null_install_rows(trace: &str) -> Result<()> {
    verify_rows(
        trace,
        &["install null-dir-", "install null-name-"],
        &null_install_rows(),
    )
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
            // Never permit builtin fallback for the candidate.
            .env(
                "WINEDLLOVERRIDES",
                if self.native {
                    "version=n"
                } else {
                    "version=b"
                },
            );
        command
    }

    fn finish(&mut self) -> Result<()> {
        self.active = false;
        let mut failures = Vec::new();
        // Always wait even if kill fails. Exit 1 from -k also means already exited.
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
    native: bool,
    target: Target,
) -> Result<String> {
    let work = artifacts.join(if native { "candidate" } else { "builtin" });
    fs::create_dir(&work).map_err(|error| error.to_string())?;
    prepare(&work)?;
    let fixture = windows_path(&root.join("crates/mpf-kernelbase/tests/data/version-fixture.dll"))?;
    let files = windows_path(&work.join("files"))?;
    if files.len() + "\\szdd-fb-mismatch-A\\dst\\verFFFF.tmp".len() >= 128 || fixture.len() >= 240 {
        return Err("checkout path exceeds the probe's OFSTRUCT/fixture path capacity".into());
    }
    let dll = if native {
        // Keep the exact tested image even if another developer rebuilds the DLL.
        let snapshot = work.join("version.dll");
        fs::copy(root.join(target.candidate()), &snapshot)
            .map_err(|error| format!("snapshot candidate DLL: {error}"))?;
        // Audit the snapshot actually loaded, not a possibly rebuilt shared output.
        audit_pe(&snapshot, target)?;
        windows_path(&snapshot)?
    } else {
        // A basename can report the redirected logical system32 path in WoW64.
        // Load the selected system directory explicitly for an unambiguous proof.
        target.builtin_module().into()
    };
    let mut session = WineSession {
        root,
        work,
        server,
        native,
        active: true,
    };
    assert!(
        !session.work.join("prefix").exists(),
        "Wine prefix must be fresh"
    );
    // Wine's own first-run helpers need builtin components. Bootstrap both
    // fresh prefixes identically; only the subsequent candidate probe uses n.
    let init = checked(
        session
            .command(wine, "100s")
            .env("WINEDLLOVERRIDES", "version=b")
            .args(["wineboot.exe", "--init"]),
        &session.work,
        "prefix-init",
    );
    if let Err(error) = init {
        let cleanup = session.finish();
        return Err(format!("{error}; cleanup: {cleanup:?}"));
    }
    let run = checked(
        session
            .command(wine, "100s")
            .arg(artifacts.join("version-runtime-oracle.exe"))
            .arg(&dll)
            .arg(files)
            .arg(fixture),
        &session.work,
        "probe",
    );
    // Shut down before checking status, decoding output, loader proof or parity.
    let cleanup = session.finish();
    let stdout = fs::read(session.work.join("probe.stdout")).map_err(|error| error.to_string())?;
    let trace = normalize(&stdout)?;
    fs::write(session.work.join("normalized.trace"), &trace).map_err(|error| error.to_string())?;
    run.and(cleanup)?;
    let expected = if native {
        &dll
    } else {
        target.builtin_module()
    };
    let stderr = fs::read(session.work.join("probe.stderr")).map_err(|error| error.to_string())?;
    verify_loaded(&stderr, expected)?;
    if [
        "setup/probe failure:",
        "Unhandled page fault",
        "Unhandled exception",
    ]
    .iter()
    .any(|message| String::from_utf8_lossy(&stderr).contains(message))
        || trace.lines().count() != EXPECTED_OBSERVATIONS
    {
        return Err(format!(
            "incomplete/failed probe ({} of {EXPECTED_OBSERVATIONS} rows); see {}",
            trace.lines().count(),
            session.work.display()
        ));
    }
    Ok(trace)
}

#[test]
#[ignore = "requires MPF_VERSION_RUNTIME_LIVE=1, Wine 11.22, MinGW and Windows Rust std or explicit i686 build-std"]
fn native_version_runtime_matches_wine_builtin() -> Result<()> {
    if env::var_os("MPF_VERSION_RUNTIME_LIVE").as_deref() != Some(OsStr::new("1")) {
        return Err("set MPF_VERSION_RUNTIME_LIVE=1 and run with --ignored --nocapture".into());
    }
    let options = LiveOptions::parse(
        env::var_os("MPF_VERSION_RUNTIME_TARGET").as_deref(),
        env::var_os("MPF_VERSION_RUNTIME_BUILD_STD").as_deref(),
    )?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|error| error.to_string())?;
    let parent = root.join("target/version-runtime-live-oracle");
    fs::create_dir_all(&parent).map_err(|error| error.to_string())?;
    // LZOpenFileA uses OFSTRUCT's 128-byte path, not just MAX_PATH. A long
    // timestamp here can make both DLLs fail before the trace is complete.
    let artifacts = parent.join(std::process::id().to_string());
    fs::create_dir(&artifacts).map_err(|error| error.to_string())?;
    prepare(&artifacts)?;
    fs::write(artifacts.join("lane.txt"), format!("{options:?}\n"))
        .map_err(|error| error.to_string())?;
    eprintln!(
        "version runtime oracle {} artifacts: {}",
        options.target.triple(),
        artifacts.display()
    );
    let wine = tool("MPF_WINE", "/usr/local/bin/wine");
    let server = tool("MPF_WINESERVER", "/usr/bin/wineserver");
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
    // Compiler overrides must still produce the selected architecture.
    audit_pe(
        &artifacts.join("version-runtime-oracle.exe"),
        options.target,
    )?;
    checked(
        bounded(&root, &artifacts, &objdump, "10s")
            .arg("-p")
            .arg(artifacts.join("version-runtime-oracle.exe")),
        &artifacts,
        "probe-pe",
    )?;
    let imports =
        fs::read_to_string(artifacts.join("probe-pe.stdout")).map_err(|error| error.to_string())?;
    if imports.lines().any(|line| {
        line.trim()
            .strip_prefix("DLL Name:")
            .is_some_and(|name| name.trim().eq_ignore_ascii_case("version.dll"))
    }) {
        return Err("probe must not statically import version.dll".into());
    }
    checked(
        &mut build_candidate(&root, &artifacts, Path::new(env!("CARGO")), options)?,
        &artifacts,
        "build",
    )?;

    // Run both, even when one probe fails; each independently kills and waits.
    let builtin = run_probe(&root, &artifacts, &wine, &server, false, options.target);
    let candidate = run_probe(&root, &artifacts, &wine, &server, true, options.target);
    let (builtin, candidate) = match (builtin, candidate) {
        (Ok(builtin), Ok(candidate)) => (builtin, candidate),
        (builtin, candidate) => {
            return Err(format!(
                "probe failure; builtin: {:?}; candidate: {:?}; artifacts: {}",
                builtin.as_ref().err(),
                candidate.as_ref().err(),
                artifacts.display()
            ))
        }
    };
    let diff = differences(&builtin, &candidate);
    fs::write(artifacts.join("comparison.diff"), &diff).map_err(|error| error.to_string())?;
    // Check the reference's statuses, output guards and files, without hiding a candidate diff.
    for validation in [
        verify_long_curdir_rows(&builtin),
        verify_input_rows(&builtin),
        verify_null_install_rows(&builtin),
    ] {
        validation.map_err(|error| format!("{error}; artifacts: {}", artifacts.display()))?;
    }
    if builtin != candidate {
        return Err(format!(
            "candidate differs from Wine builtin:\n{diff}artifacts: {}",
            artifacts.display()
        ));
    }
    // Equal empty/partial output is not a successful oracle.
    if builtin.lines().count() != EXPECTED_OBSERVATIONS {
        return Err(format!(
            "expected {EXPECTED_OBSERVATIONS} complete observations, got {}; artifacts: {}",
            builtin.lines().count(),
            artifacts.display()
        ));
    }
    eprintln!("all {EXPECTED_OBSERVATIONS} {} native version.dll observations match Wine builtin; PE architecture and loader paths verified", options.target.triple());
    Ok(())
}

#[test]
fn fixed_version_rows_include_only_nonzero_w_cases() {
    let source = include_str!("data/version-runtime-oracle.c");
    let table = source
        .split_once("static const struct comparison comparisons[] = {")
        .unwrap()
        .1
        .split_once("\n    };")
        .unwrap()
        .0;
    let rows: Vec<_> = table
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("{\""))
        .collect();
    let w_rows = rows
        .iter()
        .filter(|line| {
            line.trim_end_matches(',')
                .trim_end_matches('}')
                .rsplit(',')
                .next()
                .unwrap()
                .trim()
                != "0"
        })
        .count();
    assert_eq!((rows.len(), w_rows), (20, 10));
    assert_eq!(
        EXPECTED_OBSERVATIONS,
        73 + rows.len() + w_rows + long_curdir_rows().len() + input_rows().len()
    );
    assert!(source.contains("if (comparisons[i].expected) compare_install"));
    assert!(source.contains("REQUIRE(!w || (mismatch && !(s->flags & VIFF_FORCEINSTALL)))"));
    assert!(source.contains("REQUIRE(result == s->expected)"));
}

#[test]
fn long_curdir_cases_are_bounded_and_w_never_succeeds() {
    let source = include_str!("data/version-runtime-oracle.c");
    let table = source
        .split_once("static const struct scenario long_current[] = {")
        .unwrap()
        .1
        .split_once("\n    };")
        .unwrap()
        .0;
    assert_eq!(table.matches("{\"").count(), 5);
    for (name, kind) in [
        ("missing", "MISSING"),
        ("readonly", "READONLY"),
        ("mismatch", "MISMATCH"),
        ("lock-dst", "LOCK_DST"),
        ("keep", "OLD_KEEP"),
    ] {
        assert!(table.contains(&format!("{{\"cur-{name}\", {kind}, CAP}}")));
    }
    assert!(source.contains("current[301]"));
    assert!(source
        .contains("memset(current, 'x', sizeof(current) - 1); current[sizeof(current) - 1] = 0;"));
    assert!(source.contains(
        "MultiByteToWideChar(CP_ACP, MB_ERR_INVALID_CHARS, current, -1, wc, 301) == 301"
    ));
    assert!(source.contains("REQUIRE(!long_curdir || s->kind == MISSING || s->kind == READONLY || s->kind == MISMATCH ||"));
    assert!(source.contains("s->kind == LOCK_DST || (!w && s->kind == OLD_KEEP)"));
    assert!(source.contains(
        "if (long_current[i].kind != OLD_KEEP) install(argv[2], argv[3], &long_current[i], 1, 1)"
    ));
    assert!(source.contains("REQUIRE(strlen(sf) < 128 && strlen(df) < 128 && strlen(dst) + sizeof(\"\\\\verFFFF.tmp\") <= 128)"));
    assert!(source.contains("long_curdir ? current : (has_old ? old : NULL)"));
    assert!(source.contains("long_curdir ? wc : (has_old ? wo : NULL)"));
    assert_eq!(long_curdir_rows().len(), 9);
}

#[test]
fn long_curdir_validation_checks_status_output_guards_and_files() {
    let trace = long_curdir_rows().join("\n") + "\n";
    verify_long_curdir_rows(&trace).unwrap();
    for (before, after) in [
        ("result=00010000", "result=00004000"),
        ("unchanged=1", "unchanged=0"),
        ("length_ok=1", "length_ok=0"),
        ("canary=1", "canary=0"),
        ("beyond_cap=1", "beyond_cap=0"),
        ("dst_protected=1", "dst_protected=0"),
        ("dst_versioned=1", "dst_versioned=0"),
        ("old_stale=1", "old_stale=0"),
        ("temps=1", "temps=0"),
        ("source_ok=1", "source_ok=0"),
        ("temp_original=1", "temp_original=0"),
        ("last_error=00000714", "last_error=1234abcd"),
    ] {
        assert!(
            verify_long_curdir_rows(&trace.replacen(before, after, 1)).is_err(),
            "{before}"
        );
    }
    assert!(verify_long_curdir_rows(&long_curdir_rows()[1..].join("\n")).is_err());
    assert!(verify_long_curdir_rows(&(trace + "install cur-keep-W result=00000000\n")).is_err());
}

#[test]
fn input_cases_cover_szdd_fallback_and_cleanup_without_w_success() {
    let source = include_str!("data/version-runtime-oracle.c");
    let table = source
        .split_once("static const struct input_scenario inputs[] = {")
        .unwrap()
        .1
        .split_once("\n    };")
        .unwrap()
        .0;
    assert_eq!(table.matches("{\"").count(), 7);
    for (name, flags) in [
        ("szdd-copy", "1, 0, 0, 0, 0"),
        ("szdd-fallback", "1, 1, 0, 0, 0"),
        ("szdd-mismatch", "1, 0, 1, 0, 0"),
        ("szdd-fb-mismatch", "1, 1, 1, 0, 0"),
        ("readonly-src", "0, 0, 0, 1, 0"),
        ("ro-dst-source", "0, 0, 0, 0, 1"),
        ("szdd-readonly", "1, 0, 0, 0, 1"),
    ] {
        assert!(table
            .lines()
            .any(|line| line.contains(name) && line.contains(flags)));
    }
    assert!(source.contains("REQUIRE(!w || s->mismatch || s->readonly_dst)"));
    assert!(source.contains("if (inputs[i].mismatch || inputs[i].readonly_dst) input_install"));
    assert!(source.contains("s->compressed && !s->fallback ? L\"file.dl_\" : L\"file.dll\""));
    assert!(source.contains("s->compressed && !s->fallback ? \"file.dl_\" : \"file.dll\""));
    let szdd = source
        .split_once("static const BYTE szdd[] = {")
        .unwrap()
        .1
        .split_once("};")
        .unwrap()
        .0
        .split(',')
        .map(|byte| u8::from_str_radix(byte.trim().trim_start_matches("0x"), 16).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(szdd, b"SZDD\x88\xf0\x27\x33Al\x08\0\0\0\xfforiginal");
    assert!(source.contains("bytes_content(sf, szdd, sizeof(szdd))"));
    assert!(
        source.contains("temp_original = content(tf, \"original\"); temp_closed = exclusive(tf)")
    );
    assert!(source.contains("exclusive(sf), temp_closed, exclusive(df)"));
    assert!(source.contains("GENERIC_READ, 0, NULL, OPEN_EXISTING"));
    assert_eq!(input_rows().len(), 11);
    assert!(input_rows()
        .iter()
        .filter(|row| row.contains("-W "))
        .all(|row| { row.contains("result=00000007") || row.contains("result=00000040") }));
}

#[test]
fn input_validation_checks_decompression_outputs_guards_handles_and_errors() {
    let trace = input_rows().join("\n") + "\n";
    verify_input_rows(&trace).unwrap();
    for (before, after) in [
        ("result=00000007", "result=00000000"),
        ("unchanged=1", "unchanged=0"),
        ("length_ok=1", "length_ok=0"),
        ("shape=1", "shape=0"),
        ("canary=1", "canary=0"),
        ("beyond_length=1", "beyond_length=0"),
        ("source_ok=1", "source_ok=0"),
        ("source_readonly=1", "source_readonly=0"),
        ("plain_absent=1", "plain_absent=0"),
        ("src_closed=1", "src_closed=0"),
        ("temp_closed=1", "temp_closed=0"),
        ("dst_closed=1", "dst_closed=0"),
        ("dst_original=1", "dst_original=0"),
        ("dst_protected=1", "dst_protected=0"),
        ("dst_versioned=1", "dst_versioned=0"),
        ("temp_original=1", "temp_original=0"),
        ("temps=1", "temps=0"),
        ("last_error=00000714", "last_error=00000000"),
    ] {
        assert!(
            verify_input_rows(&trace.replacen(before, after, 1)).is_err(),
            "{before}"
        );
    }
    assert!(verify_input_rows(&input_rows()[1..].join("\n")).is_err());
    assert!(verify_input_rows(&(trace.clone() + &input_rows()[0] + "\n")).is_err());
    assert!(verify_input_rows(&(trace + "input szdd-copy-W result=00000000\n")).is_err());
}

#[test]
fn install_calls_seed_and_immediately_capture_last_error() {
    let source = include_str!("data/version-runtime-oracle.c");
    let lines = source.lines().collect::<Vec<_>>();
    let mut calls = 0;
    for (index, line) in lines.iter().enumerate() {
        if line.trim_start().starts_with("result = pVerInstallFile") {
            calls += 1;
            assert_eq!(
                lines[index - 1].trim(),
                "SetLastError(LAST_ERROR_SENTINEL);"
            );
            let end = index
                + lines[index..]
                    .iter()
                    .position(|line| line.ends_with(";"))
                    .unwrap();
            assert_eq!(lines[end + 1].trim(), "last_error = GetLastError();");
        }
    }
    assert_eq!(calls, 7);
    assert!(source.contains("#define LAST_ERROR_SENTINEL 0x1234abcd"));
    let trace = null_install_rows().join("\n") + "\n";
    verify_null_install_rows(&trace).unwrap();
    for (before, after) in [
        ("last_error=1234abcd", "last_error=00000000"),
        ("unchanged=1", "unchanged=0"),
        ("length_ok=1", "length_ok=0"),
        ("canary=1", "canary=0"),
    ] {
        assert!(verify_null_install_rows(&trace.replacen(before, after, 1)).is_err());
    }
    assert!(verify_null_install_rows(&null_install_rows()[1..].join("\n")).is_err());
    assert!(verify_null_install_rows(&(trace + &null_install_rows()[0] + "\n")).is_err());
}

#[test]
fn live_target_and_build_std_options_are_explicit_and_validated() {
    let parse = |target: Option<&str>, build_std: Option<&str>| {
        LiveOptions::parse(target.map(OsStr::new), build_std.map(OsStr::new))
    };
    for (target, build_std, expected) in [
        (
            None,
            None,
            LiveOptions {
                target: Target::X86_64,
                build_std: false,
            },
        ),
        (
            Some("x86_64-pc-windows-gnu"),
            None,
            LiveOptions {
                target: Target::X86_64,
                build_std: false,
            },
        ),
        (
            Some("i686-pc-windows-gnu"),
            None,
            LiveOptions {
                target: Target::I686,
                build_std: false,
            },
        ),
        (
            Some("i686-pc-windows-gnu"),
            Some("1"),
            LiveOptions {
                target: Target::I686,
                build_std: true,
            },
        ),
    ] {
        assert_eq!(parse(target, build_std).unwrap(), expected);
    }
    for (target, build_std) in [
        (None, Some("1")),
        (Some("x86_64-pc-windows-gnu"), Some("1")),
        (Some("i686-pc-windows-gnu"), Some("0")),
        (Some("i686-pc-windows-gnu"), Some("true")),
        (Some("i686-pc-windows-gnu"), Some("")),
        (Some("i686"), None),
        (Some("aarch64-pc-windows-msvc"), None),
        (Some(""), None),
    ] {
        assert!(
            parse(target, build_std).is_err(),
            "{target:?}, {build_std:?}"
        );
    }
    use std::os::unix::ffi::OsStrExt;
    assert!(LiveOptions::parse(Some(OsStr::from_bytes(&[0xff])), None).is_err());
    assert!(LiveOptions::parse(
        Some(OsStr::new("i686-pc-windows-gnu")),
        Some(OsStr::from_bytes(&[0xff]))
    )
    .is_err());
}

#[test]
fn target_selects_matching_tools_snapshot_and_builtin_module() {
    for (target, prefix, candidate, module, headers) in [
        (
            Target::X86_64,
            "x86_64",
            "target/version-runtime/version.dll",
            "C:\\windows\\system32\\version.dll",
            (0x8664, 0x020b),
        ),
        (
            Target::I686,
            "i686",
            "target/version-runtime/i686/version.dll",
            "C:\\windows\\syswow64\\version.dll",
            (0x014c, 0x010b),
        ),
    ] {
        assert_eq!(target.triple(), format!("{prefix}-pc-windows-gnu"));
        assert_eq!(target.gcc(), format!("/usr/bin/{prefix}-w64-mingw32-gcc"));
        assert_eq!(
            target.objdump(),
            format!("/usr/bin/{prefix}-w64-mingw32-objdump")
        );
        assert_eq!(target.candidate(), candidate);
        assert_eq!(target.builtin_module(), module);
        assert_eq!(target.pe_headers(), headers);
        verify_loaded(
            format!("loaded module: {}\r\n", module.to_uppercase()).as_bytes(),
            module,
        )
        .unwrap();
        let other = if target == Target::I686 {
            Target::X86_64
        } else {
            Target::I686
        };
        assert!(verify_loaded(
            format!("loaded module: {}\n", other.builtin_module()).as_bytes(),
            module
        )
        .is_err());
        assert!(verify_loaded(
            format!("loaded module: {module}.other\n").as_bytes(),
            module
        )
        .is_err());
        assert!(verify_loaded(
            format!("loaded module: {module}\nloaded module: {module}\n").as_bytes(),
            module
        )
        .is_err());
    }
}

#[test]
fn candidate_build_commands_are_targeted_offline_and_build_std_is_opt_in() {
    let root = Path::new("/repo");
    let work = root.join("target/oracle");
    let cargo = Path::new("/toolchain/bin/cargo");
    for (target, build_std) in [
        (Target::X86_64, false),
        (Target::I686, false),
        (Target::I686, true),
    ] {
        let options = LiveOptions { target, build_std };
        let command = build_candidate(root, &work, cargo, options).unwrap();
        assert_eq!(command.get_program(), "/usr/bin/timeout");
        let mut expected = vec![
            "--kill-after=3s",
            "420s",
            "/toolchain/bin/cargo",
            "run",
            "--locked",
            "--offline",
            "-p",
            "xtask",
            "--",
            "version-dll",
            "--target",
            target.triple(),
        ];
        if build_std {
            expected.push("--build-std");
        }
        assert_eq!(command.get_args().collect::<Vec<_>>(), expected);
        let value = |key: &str| {
            command
                .get_envs()
                .find(|(name, _)| *name == OsStr::new(key))
                .and_then(|(_, value)| value)
        };
        assert_eq!(
            env::split_paths(value("PATH").unwrap()).next().unwrap(),
            cargo.parent().unwrap()
        );
        assert_eq!(
            value("CARGO_TARGET_DIR"),
            Some(root.join("target").as_os_str())
        );
        assert_eq!(value("RUSTUP_AUTO_INSTALL"), Some(OsStr::new("0")));
        for key in ["HOME", "CARGO_HOME", "TMPDIR", "XDG_CACHE_HOME"] {
            assert!(Path::new(value(key).unwrap()).starts_with(root.join("target")));
        }
    }
}

#[test]
fn pe_audit_rejects_wrong_machine_magic_and_truncated_headers() {
    for target in [Target::X86_64, Target::I686] {
        let (machine, magic) = target.pe_headers();
        let mut image = vec![0; 64 + 24 + 240];
        image[..2].copy_from_slice(b"MZ");
        image[0x3c..0x40].copy_from_slice(&64u32.to_le_bytes());
        image[64..68].copy_from_slice(b"PE\0\0");
        image[68..70].copy_from_slice(&machine.to_le_bytes());
        image[84..86].copy_from_slice(&240u16.to_le_bytes());
        image[88..90].copy_from_slice(&magic.to_le_bytes());
        verify_pe(&image, target).unwrap();
        let other = if target == Target::I686 {
            Target::X86_64
        } else {
            Target::I686
        };
        assert!(verify_pe(&image, other).is_err());
        for end in 0..image.len() {
            assert!(
                verify_pe(&image[..end], target).is_err(),
                "{target:?} truncated at {end}"
            );
        }
        for (offset, bytes) in [
            (0, &b"xx"[..]),
            (0x3c, &u32::MAX.to_le_bytes()[..]),
            (64, &b"PX"[..]),
            (68, &other.pe_headers().0.to_le_bytes()[..]),
            (84, &0u16.to_le_bytes()[..]),
            (88, &other.pe_headers().1.to_le_bytes()[..]),
        ] {
            let mut corrupt = image.clone();
            corrupt[offset..offset + bytes.len()].copy_from_slice(bytes);
            assert!(
                verify_pe(&corrupt, target).is_err(),
                "{target:?} header at {offset}"
            );
        }
    }
}

#[test]
fn normalization_only_changes_crlf() {
    assert_eq!(normalize(b"a\r\nb \r\n").unwrap(), "a\nb \n");
    assert_ne!(normalize(b"a\n").unwrap(), normalize(b"a").unwrap());
    assert_eq!(normalize(b"a\rb\n").unwrap(), "a\rb\n");
    assert!(normalize(&[0xff]).is_err());
}

#[test]
fn loader_proof_rejects_fallback_and_ambiguous_modules() {
    let expected = "Z:\\repo\\target\\candidate\\version.dll";
    assert!(verify_loaded(
        b"Wine setup diagnostic\r\nloaded module: z:\\repo\\target\\candidate\\VERSION.DLL\r\n",
        expected
    )
    .is_ok());
    for bad in [
        "",
        "loaded module: C:\\windows\\system32\\version.dll\n",
        "loaded module: Z:\\repo\\target\\candidate\\version.dll.other\n",
        "loaded module: Z:\\repo\\target\\candidate\\version.dll\nloaded module: Z:\\repo\\target\\candidate\\version.dll\n",
    ] {
        assert!(verify_loaded(bad.as_bytes(), expected).is_err(), "{bad:?}");
    }
    assert!(verify_loaded(&[0xff], expected).is_err());
}

#[test]
fn full_comparison_reports_changed_missing_and_extra_rows() {
    assert!(differences("a\nb\n", "a\nb\n").is_empty());
    assert!(differences("a\nb\n", "a\nc\n").contains("line 2\n  builtin:   b\n  candidate: c"));
    assert!(differences("a\nb\n", "a\n").contains("candidate: <missing>"));
    assert!(differences("a\n", "a\nb\n").contains("builtin:   <missing>"));
    assert!(differences("a\n", "a").contains("final newline"));
}

#[test]
fn windows_arguments_are_absolute_and_unambiguous() {
    assert_eq!(
        windows_path(Path::new("/repo with spaces/target/run")).unwrap(),
        "Z:\\repo with spaces\\target\\run"
    );
    for path in ["relative/path", "/repo/é", "/repo/a\\b", "/repo/a\nb"] {
        assert!(windows_path(Path::new(path)).is_err());
    }
}

#[test]
fn commands_are_bounded_isolated_and_native_only_without_version_linking() {
    let root = Path::new("/repo");
    let work = root.join("target/oracle");
    let compile = compile_probe(root, &work, OsStr::new("gcc"));
    let arguments: Vec<_> = compile.get_args().collect();
    for flag in [
        "-std=c11",
        "-Wall",
        "-Wextra",
        "-Werror",
        "-Wshadow",
        "-Wstrict-prototypes",
        "-Wmissing-prototypes",
    ] {
        assert!(arguments.contains(&OsStr::new(flag)));
    }
    assert!(!arguments.contains(&OsStr::new("-lversion")));
    for native in [false, true] {
        let session = WineSession {
            root,
            work: work.clone(),
            server: OsStr::new("wineserver"),
            native,
            active: false,
        };
        let command = session.command(OsStr::new("wine"), "100s");
        assert_eq!(command.get_program(), "/usr/bin/timeout");
        assert_eq!(
            command.get_args().take(3).collect::<Vec<_>>(),
            ["--kill-after=3s", "100s", "wine"]
        );
        let value = |key: &str| {
            command
                .get_envs()
                .find(|(name, _)| *name == OsStr::new(key))
                .and_then(|(_, value)| value)
        };
        assert_eq!(
            value("WINEDLLOVERRIDES"),
            Some(OsStr::new(if native { "version=n" } else { "version=b" }))
        );
        assert_eq!(value("WINEPREFIX"), Some(work.join("prefix").as_os_str()));
        assert_eq!(value("WINEARCH"), Some(OsStr::new("win64")));
        for key in [
            "HOME",
            "TMPDIR",
            "TMP",
            "TEMP",
            "CARGO_HOME",
            "CARGO_TARGET_DIR",
            "XDG_RUNTIME_DIR",
            "XDG_CACHE_HOME",
            "XDG_CONFIG_HOME",
            "XDG_DATA_HOME",
            "XDG_STATE_HOME",
            "XDG_DATA_DIRS",
            "XDG_CONFIG_DIRS",
        ] {
            assert!(
                Path::new(value(key).unwrap()).starts_with(root.join("target")),
                "{key}"
            );
        }
    }
}
