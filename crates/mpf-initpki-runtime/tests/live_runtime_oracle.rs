//! Opt-in Wine 11.22 runtime oracle for initpki.dll; all external work is bounded and sandboxed.
#![cfg(target_os = "linux")]

use std::{
    env,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

#[allow(dead_code)]
#[path = "../../mpf-vga-runtime/tests/data/sandbox.rs"]
mod sandbox;

use sandbox::{bounded, bounded_build, checked, fresh_in, logged, write_new, Session};

type Result<T> = std::result::Result<T, String>;
const EVIDENCE: &str = "initpki-runtime-live-oracle";
const CARGO_CACHE: &str = "target/version-runtime-live-runner/cargo-home";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    X64,
    X86,
}

impl Target {
    fn options() -> Result<Self> {
        let target = match env::var_os("MPF_INITPKI_RUNTIME_TARGET") {
            None => Self::X64,
            Some(value) if value == "x86_64-pc-windows-gnu" => Self::X64,
            Some(value) if value == "i686-pc-windows-gnu" => Self::X86,
            Some(value) => {
                return Err(format!(
                    "unsupported MPF_INITPKI_RUNTIME_TARGET: {}",
                    value.to_string_lossy()
                ));
            }
        };
        let build_std = env::var_os("MPF_INITPKI_RUNTIME_BUILD_STD");
        match target {
            Self::X64 if build_std.is_some() => {
                Err("MPF_INITPKI_RUNTIME_BUILD_STD is only valid for i686 and must equal 1".into())
            }
            Self::X86 if build_std.as_deref() != Some(OsStr::new("1")) => {
                Err("i686 requires MPF_INITPKI_RUNTIME_BUILD_STD=1".into())
            }
            _ => Ok(target),
        }
    }

    fn triple(self) -> &'static str {
        match self {
            Self::X64 => "x86_64-pc-windows-gnu",
            Self::X86 => "i686-pc-windows-gnu",
        }
    }

    fn gcc(self) -> &'static str {
        match self {
            Self::X64 => "/usr/bin/x86_64-w64-mingw32-gcc",
            Self::X86 => "/usr/bin/i686-w64-mingw32-gcc",
        }
    }

    fn installed(self) -> &'static str {
        match self {
            Self::X64 => "/usr/lib/wine/x86_64-windows/initpki.dll",
            Self::X86 => "/usr/lib/wine/i386-windows/initpki.dll",
        }
    }

    fn installed_sha256(self) -> &'static str {
        match self {
            Self::X64 => "f31602cc01694ec5dcba6b1fc2ce6a1a397b89dff2052df0ab4964da11748593",
            Self::X86 => "0fd10782204f2555b0fa331aac4d544877c163b34bc6a198a673516094b0ee93",
        }
    }

    fn candidate(self, root: &Path) -> PathBuf {
        match self {
            Self::X64 => root.join("target/initpki-runtime/initpki.dll"),
            Self::X86 => root.join("target/initpki-runtime/i686/initpki.dll"),
        }
    }
}

fn root() -> Result<PathBuf> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|error| error.to_string())
}

fn text(path: &Path) -> Result<String> {
    fs::read_to_string(path)
        .map(|value| value.replace("\r\n", "\n"))
        .map_err(|error| format!("{}: {error}", path.display()))
}

fn regular_file(path: &Path, description: &str) -> Result<()> {
    let metadata =
        fs::symlink_metadata(path).map_err(|error| format!("{}: {error}", path.display()))?;
    if !metadata.file_type().is_file()
        || path.canonicalize().map_err(|error| error.to_string())? != path
    {
        return Err(format!(
            "{description} must be a regular non-symlink file: {}",
            path.display()
        ));
    }
    Ok(())
}

fn windows_path(path: &Path) -> Result<String> {
    let value = path.to_str().ok_or("non-UTF8 DLL/probe path")?;
    if !path.is_absolute()
        || !value.is_ascii()
        || value.contains(['\\', '"', '\0', '\r', '\n', '\t', ' '])
        || value.len() + 2 >= 240
    {
        return Err(format!("unsafe Windows path {value:?}"));
    }
    Ok(format!("Z:{}", value.replace('/', "\\")))
}

fn clean_stderr(work: &Path, label: &str) -> Result<()> {
    let stderr = text(&work.join(format!("{label}.stderr")))?;
    if stderr.is_empty() {
        Ok(())
    } else {
        Err(format!("{label} wrote to stderr: {stderr:?}"))
    }
}

fn source_audit(root: &Path, work: &Path) -> Result<()> {
    const SOURCES: [(&str, &str, &str); 6] = [
        (
            "dlls/initpki/Makefile.in",
            "Makefile.in",
            "24ffcd31959593a03ceed5f71e337252d08710145168af681a5faf41ab150710",
        ),
        (
            "dlls/initpki/initpki.spec",
            "initpki.spec",
            "646cf2e374e162112a64169c91130a92d39ce4a5852d8d2ce56e284771a86e34",
        ),
        (
            "libs/winecrt0/dll_main.c",
            "dll_main.c",
            "19a371c2dad3b98b8fd3b1a570192be1a308d92b261794a3f52e948b09504ea9",
        ),
        (
            "libs/winecrt0/dll_register.c",
            "dll_register.c",
            "4bf4ad9ab75389c90a7967b59bfecc9b680de3f8bfcd23b736ac81e29c130e4a",
        ),
        (
            "libs/winecrt0/register.c",
            "register.c",
            "25e671a69be803c1f144ebae644e4370f0784a68dd6eb51ba73117cc69169935",
        ),
        (
            "libs/winecrt0/stub.c",
            "stub.c",
            "0fe6b8e30bb1a3108e65d0b9662f390e4a4f7c706b80c1c201a567451a6a68ac",
        ),
    ];
    let dll_dir = root.join("target/wine/dlls/initpki");
    let metadata = fs::symlink_metadata(&dll_dir).map_err(|error| error.to_string())?;
    if !metadata.file_type().is_dir()
        || dll_dir.canonicalize().map_err(|error| error.to_string())? != dll_dir
    {
        return Err(
            "pinned initpki Wine source directory must be a regular target/ directory".into(),
        );
    }
    let mut names = fs::read_dir(&dll_dir)
        .map_err(|error| error.to_string())?
        .map(|entry| {
            entry
                .map_err(|error| error.to_string())?
                .file_name()
                .into_string()
                .map_err(|_| "non-UTF8 initpki source filename".to_owned())
        })
        .collect::<Result<Vec<_>>>()?;
    names.sort();
    if names != ["Makefile.in", "initpki.spec"] {
        return Err(format!(
            "unexpected pinned initpki source inventory: {names:?}"
        ));
    }

    let snapshot_dir = root.join("crates/mpf-initpki-runtime/tests/data");
    let mut audit = String::from("Wine 11.22 source snapshots and target/wine originals\n");
    for (index, (wine_path, snapshot_name, expected_hash)) in SOURCES.iter().enumerate() {
        let original = root.join("target/wine").join(wine_path);
        let snapshot = snapshot_dir.join(snapshot_name);
        regular_file(&original, "pinned Wine source")?;
        regular_file(&snapshot, "source snapshot")?;
        let source_bytes = fs::read(&original).map_err(|error| error.to_string())?;
        let snapshot_bytes = fs::read(&snapshot).map_err(|error| error.to_string())?;
        if source_bytes != snapshot_bytes {
            return Err(format!(
                "source snapshot {snapshot_name} differs from {}",
                original.display()
            ));
        }
        let label = format!("source-hash-{index}");
        checked(
            bounded(root, work, OsStr::new("/usr/bin/sha256sum"), "10s").arg(&original),
            work,
            &label,
        )?;
        let actual = text(&work.join(format!("{label}.stdout")))?;
        let expected = format!("{expected_hash}  {}\n", original.display());
        if actual != expected {
            return Err(format!(
                "{wine_path} differs from the Wine 11.22 source pin"
            ));
        }
        audit.push_str(&format!("{expected_hash}  {wine_path}\n"));
    }
    write_new(&work.join("source-audit.txt"), audit)
}

fn compile_probe(root: &Path, work: &Path, target: Target) -> Result<PathBuf> {
    let source = root.join("crates/mpf-initpki-runtime/tests/data/initpki-oracle.c");
    regular_file(&source, "initpki oracle source")?;
    let output = work.join("initpki-oracle.exe");
    checked(
        bounded(root, work, OsStr::new(target.gcc()), "45s")
            .args([
                "-std=c11",
                "-O2",
                "-Wall",
                "-Wextra",
                "-Werror",
                "-Wshadow",
                "-Wstrict-prototypes",
                "-Wl,--fatal-warnings",
                "-Wl,--no-insert-timestamp",
            ])
            .arg(&source)
            .arg("-o")
            .arg(&output),
        work,
        "compile-probe",
    )?;
    regular_file(&output, "compiled oracle executable")?;
    clean_stderr(work, "compile-probe")?;
    Ok(output)
}

fn setup(root: &Path, target: Target, label: &str) -> Result<(PathBuf, PathBuf)> {
    let work = fresh_in(root, EVIDENCE, label)?;
    eprintln!("initpki {} artifacts: {}", target.triple(), work.display());
    checked(
        &mut bounded(root, &work, OsStr::new("/bin/true"), "10s"),
        &work,
        "confinement-check",
    )
    .map_err(|error| format!("mandatory bwrap unavailable: {error}"))?;
    source_audit(root, &work)?;

    let installed = Path::new(target.installed());
    regular_file(installed, "installed Wine initpki.dll")?;
    let label = "installed-reference-sha256";
    checked(
        bounded(root, &work, OsStr::new("/usr/bin/sha256sum"), "10s").arg(installed),
        &work,
        label,
    )?;
    let expected = format!("{}  {}\n", target.installed_sha256(), installed.display());
    if text(&work.join(format!("{label}.stdout")))? != expected {
        return Err("installed Wine initpki.dll differs from the pinned Wine 11.22 image".into());
    }
    Ok((work.clone(), compile_probe(root, &work, target)?))
}

fn expected_trace() -> String {
    let mut trace = String::from("loaded-path=match\n");
    for (ordinal, name) in [
        "DllInstall",
        "DllRegisterServer",
        "DllUnregisterServer",
        "InitializePKI",
    ]
    .iter()
    .enumerate()
    {
        trace.push_str(&format!(
            "export ordinal={} name={name} address=match\n",
            ordinal + 1
        ));
    }
    for (ordinal, name) in [(1, "DllInstall"), (4, "InitializePKI")] {
        trace.push_str(&format!(
            "stub ordinal={ordinal} name={name} code=80000100 flags=00000001 count=2 module=initpki.dll function={name} repeat=1\n"
        ));
    }
    for name in ["DllRegisterServer", "DllUnregisterServer"] {
        trace.push_str(&format!(
            "register name={name} result=00000000 enum_calls=1 module=match type=WINE_REGISTRY\n"
        ));
    }
    for reason in 0..=4 {
        let (calls, module) = if reason == 1 {
            (1, "match")
        } else {
            (0, "none")
        };
        trace.push_str(&format!(
            "entry reason={reason} result=1 disable_thread_calls={calls} module={module}\n"
        ));
    }
    trace
}

fn lane(root: &Path, probe: &Path, image: &Path, native: bool, label: &str) -> Result<String> {
    let work = fresh_in(root, EVIDENCE, label)?;
    let mut session = Session::named(root, work, "initpki");
    session.native = native;
    let result = (|| -> Result<String> {
        let status = logged(
            session.command("/usr/bin/wine", "15s").arg("--version"),
            &session.work,
            "wine-version",
        )?;
        if !status.success()
            || text(&session.work.join("wine-version.stdout"))?.trim() != "wine-11.22"
        {
            return Err(format!("expected Wine 11.22, got {status}"));
        }
        checked(
            session
                .command("/usr/bin/wine", "120s")
                .args(["wineboot.exe", "--init"]),
            &session.work,
            "prefix-init",
        )?;
        let status = logged(
            session
                .command("/usr/bin/wine", "60s")
                .arg(windows_path(probe)?)
                .arg(windows_path(image)?),
            &session.work,
            "runtime-probe",
        )?;
        let stdout = text(&session.work.join("runtime-probe.stdout"))?;
        let stderr = text(&session.work.join("runtime-probe.stderr"))?;
        if !status.success() || !stderr.is_empty() {
            return Err(format!(
                "runtime probe failed: {status}; stdout={stdout:?}; stderr={stderr:?}"
            ));
        }
        Ok(stdout)
    })();
    let cleanup = session.finish();
    match (result, cleanup) {
        (Ok(trace), Ok(())) => {
            write_new(
                &session.work.join("lane-summary.txt"),
                format!(
                    "PASS {} Wine 11.22; 4 name/ordinal exports; persistent stub exception payloads; WINE_REGISTRY registration calls; manual PE entry reasons 0..4; wineserver kill and wait completed\n",
                    if native { "native" } else { "builtin" }
                ),
            )?;
            clean_stderr(&session.work, "runtime-probe")?;
            Ok(trace)
        }
        (result, cleanup) => Err(format!(
            "lane={:?}; cleanup={:?}; artifacts={}",
            result.err(),
            cleanup.err(),
            session.work.display()
        )),
    }
}

fn require_expected_trace(trace: &str, lane: &str) -> Result<()> {
    let expected = expected_trace();
    if trace == expected {
        Ok(())
    } else {
        Err(format!(
            "{lane} trace differs from the expected complete oracle\nexpected:\n{expected}\nactual:\n{trace}"
        ))
    }
}

fn opt_in() -> Result<()> {
    if env::var_os("MPF_INITPKI_RUNTIME_LIVE").as_deref() == Some(OsStr::new("1")) {
        Ok(())
    } else {
        Err("set MPF_INITPKI_RUNTIME_LIVE=1".into())
    }
}

fn build_candidate(root: &Path, work: &Path, target: Target) -> Result<PathBuf> {
    let cargo = PathBuf::from(
        env::var_os("MPF_CARGO")
            .ok_or("MPF_CARGO must be an absolute direct installed cargo binary")?,
    );
    let real_cargo = cargo.canonicalize().map_err(|error| error.to_string())?;
    if !cargo.is_absolute()
        || !real_cargo.is_file()
        || real_cargo.file_name() != Some(OsStr::new("cargo"))
    {
        return Err(
            "MPF_CARGO must be an absolute direct installed cargo binary, not a rustup shim".into(),
        );
    }
    let toolchain = real_cargo
        .parent()
        .ok_or("MPF_CARGO parent directory missing")?;
    let rustc = toolchain.join("rustc");
    regular_file(&rustc, "installed toolchain rustc")?;

    let cache = root.join(CARGO_CACHE);
    let cache_metadata = fs::symlink_metadata(&cache).map_err(|error| error.to_string())?;
    if !cache_metadata.file_type().is_dir()
        || cache.canonicalize().map_err(|error| error.to_string())? != cache
    {
        return Err("offline Cargo cache must be a canonical repository-local directory".into());
    }
    let cargo_home = work.join("home/cargo");
    fs::create_dir(&cargo_home).map_err(|error| error.to_string())?;
    checked(
        bounded(root, work, OsStr::new("/usr/bin/cp"), "30s")
            .args(["-rL", "--"])
            .arg(cache.join("."))
            .arg(&cargo_home),
        work,
        "seed-offline-cargo-cache",
    )?;

    let build_output = work.join("build-output");
    fs::create_dir(&build_output).map_err(|error| error.to_string())?;
    let cargo_target = build_output.join("cargo-target");
    fs::create_dir(&cargo_target).map_err(|error| error.to_string())?;
    let cargo_path = env::join_paths([toolchain, Path::new("/usr/bin"), Path::new("/bin")])
        .map_err(|error| error.to_string())?;
    let candidate = target.candidate(root);
    if candidate.exists() {
        let metadata = fs::symlink_metadata(&candidate).map_err(|error| error.to_string())?;
        if !metadata.file_type().is_file()
            || candidate
                .canonicalize()
                .map_err(|error| error.to_string())?
                != candidate
        {
            return Err(format!(
                "unsafe pre-existing candidate path: {}",
                candidate.display()
            ));
        }
    }
    let build_started = SystemTime::now();
    let mut command = bounded_build(root, work, real_cargo.as_os_str(), "600s");
    command
        .env("PATH", cargo_path)
        .env("RUSTC", rustc)
        .env("CARGO_HOME", &cargo_home)
        .env("CARGO_TARGET_DIR", &cargo_target)
        .args([
            "run",
            "--locked",
            "--offline",
            "-j",
            "2",
            "-p",
            "xtask",
            "--",
            "initpki-dll",
            "--target",
            target.triple(),
        ]);
    if target == Target::X86 {
        command.arg("--build-std");
    }
    checked(&mut command, work, "build-candidate")?;

    regular_file(&candidate, "freshly built initpki candidate")?;
    let modified = fs::metadata(&candidate)
        .and_then(|metadata| metadata.modified())
        .map_err(|error| error.to_string())?;
    if modified < build_started {
        return Err(format!(
            "candidate predates this build invocation: {}",
            candidate.display()
        ));
    }
    Ok(candidate)
}

#[test]
#[ignore = "explicit opt-in; installed Wine 11.22 baseline; mandatory sandbox"]
fn builtin_baseline() -> Result<()> {
    opt_in()?;
    let target = Target::options()?;
    let root = root()?;
    let (work, probe) = setup(&root, target, "builtin-baseline")?;
    let trace = lane(
        &root,
        &probe,
        Path::new(target.installed()),
        false,
        "builtin-baseline-lane",
    )?;
    require_expected_trace(&trace, "builtin")?;
    write_new(
        &work.join("baseline-summary.txt"),
        format!("PASS {} builtin baseline complete trace\n", target.triple()),
    )
}

#[test]
#[ignore = "explicit opt-in; paired installed-builtin/native oracle; MPF_CARGO and mandatory sandbox required"]
fn native_initpki_matches_wine() -> Result<()> {
    opt_in()?;
    let target = Target::options()?;
    let root = root()?;
    let (work, probe) = setup(&root, target, "paired")?;
    let builtin = lane(
        &root,
        &probe,
        Path::new(target.installed()),
        false,
        "builtin-paired-lane",
    )?;
    require_expected_trace(&builtin, "builtin")?;

    let candidate = build_candidate(&root, &work, target)?;
    let native = lane(&root, &probe, &candidate, true, "native-paired-lane")?;
    require_expected_trace(&native, "native")?;
    if builtin != native {
        return Err(format!(
            "paired builtin/native runtime traces differ\nbuiltin:\n{builtin}\nnative:\n{native}"
        ));
    }
    write_new(
        &work.join("paired-summary.txt"),
        format!(
            "PASS paired {} Wine builtin/native traces: {} exact lines across all exports, registration calls, and entry reasons\n",
            target.triple(),
            builtin.lines().count()
        ),
    )
}
