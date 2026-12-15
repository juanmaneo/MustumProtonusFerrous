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
//! The probe intentionally excludes Wine's uninitialized successful W output.

#![cfg(target_os = "linux")]

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};

type Result<T> = std::result::Result<T, String>;

// 73 original observations, 30 fixed-version comparisons and 9 safe long-curdir cases.
const EXPECTED_OBSERVATIONS: usize = 112;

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
    for (name, result) in [
        ("missing", 0x0001_0000),
        ("readonly", 0x0040),
        ("mismatch", 0x0007),
        ("lock-dst", 0x1400),
        ("keep", 0),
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
                 dst_protected={} dst_versioned={} old={} old_stale={} temps={} source_ok=1 temp_original={}",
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

fn verify_long_curdir_rows(trace: &str) -> Result<()> {
    let actual = trace
        .lines()
        .filter(|line| line.starts_with("install cur-"))
        .collect::<Vec<_>>()
        .join("\n");
    let expected = long_curdir_rows().join("\n");
    if actual != expected {
        return Err(format!(
            "unexpected long-curdir observations:\n{}",
            differences(&expected, &actual)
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
) -> Result<String> {
    let work = artifacts.join(if native { "candidate" } else { "builtin" });
    fs::create_dir(&work).map_err(|error| error.to_string())?;
    prepare(&work)?;
    let fixture = windows_path(&root.join("crates/mpf-kernelbase/tests/data/version-fixture.dll"))?;
    let files = windows_path(&work.join("files"))?;
    if files.len() + "\\v-type-subtype-A\\dst\\verFFFF.tmp".len() >= 128 || fixture.len() >= 240 {
        return Err("checkout path exceeds the probe's OFSTRUCT/fixture path capacity".into());
    }
    let dll = if native {
        // Keep the exact tested image even if another developer rebuilds the DLL.
        let snapshot = work.join("version.dll");
        fs::copy(root.join("target/version-runtime/version.dll"), &snapshot)
            .map_err(|error| format!("snapshot candidate DLL: {error}"))?;
        windows_path(&snapshot)?
    } else {
        "version.dll".into()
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
        "C:\\windows\\system32\\version.dll"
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
#[ignore = "requires MPF_VERSION_RUNTIME_LIVE=1, Wine 11.22, MinGW and Windows Rust std"]
fn native_version_runtime_matches_wine_builtin() -> Result<()> {
    if env::var_os("MPF_VERSION_RUNTIME_LIVE").as_deref() != Some(OsStr::new("1")) {
        return Err("set MPF_VERSION_RUNTIME_LIVE=1 and run with --ignored --nocapture".into());
    }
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
    eprintln!("version runtime oracle artifacts: {}", artifacts.display());
    let wine = tool("MPF_WINE", "/usr/local/bin/wine");
    let server = tool("MPF_WINESERVER", "/usr/bin/wineserver");
    let gcc = tool("MPF_MINGW_GCC", "/usr/bin/x86_64-w64-mingw32-gcc");
    let objdump = tool("MPF_MINGW_OBJDUMP", "/usr/bin/x86_64-w64-mingw32-objdump");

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
    // xtask invokes "cargo" by name: use the same installed toolchain rather
    // than a rustup shim whose default settings live outside the isolated HOME.
    let cargo = Path::new(env!("CARGO"));
    let mut path = vec![cargo
        .parent()
        .expect("Cargo has a parent directory")
        .to_path_buf()];
    path.extend(env::split_paths(&env::var_os("PATH").unwrap_or_default()));
    checked(
        bounded(&root, &artifacts, cargo.as_os_str(), "420s")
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
            ]),
        &artifacts,
        "build",
    )?;

    // Run both, even when one probe fails; each independently kills and waits.
    let builtin = run_probe(&root, &artifacts, &wine, &server, false);
    let candidate = run_probe(&root, &artifacts, &wine, &server, true);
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
    verify_long_curdir_rows(&builtin)
        .map_err(|error| format!("{error}; artifacts: {}", artifacts.display()))?;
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
    eprintln!("all {EXPECTED_OBSERVATIONS} native version.dll observations match Wine builtin; loader paths verified");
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
        73 + rows.len() + w_rows + long_curdir_rows().len()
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
