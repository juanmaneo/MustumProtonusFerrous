//! Opt-in Wine 11.22 oracle for native x86/x64 `srclient.dll`.
#![cfg(target_os = "linux")]

use std::{
    env,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
};

#[allow(dead_code)]
#[path = "../../mpf-vga-runtime/tests/data/sandbox.rs"]
mod sandbox;

use sandbox::{bounded, bounded_build, checked, fresh_in, logged, write_new, Session};

type Result<T> = std::result::Result<T, String>;
const EVIDENCE: &str = "srclient-runtime-live-oracle";
const SOURCE_PINS: [(&str, &str, &str); 7] = [
    (
        "dlls/srclient/Makefile.in",
        "Makefile.in",
        "40941db2f68f6e864c5a5371f7f93883f0cb31e304a3f8a74963b3be58b6e26a",
    ),
    (
        "dlls/srclient/srclient.spec",
        "srclient.spec",
        "c1bdabef22f166cac1e3190157676c3825306ded616b25108d7c187ced5f565f",
    ),
    (
        "dlls/ntdll/exception.c",
        "exception.c",
        "8482b84eb5cfb69ec0d574f8ca8448100a299dddd030f19b735cb2c0ac67ea8b",
    ),
    (
        "libs/winecrt0/dll_main.c",
        "dll_main.c",
        "19a371c2dad3b98b8fd3b1a570192be1a308d92b261794a3f52e948b09504ea9",
    ),
    (
        "libs/winecrt0/stub.c",
        "stub.c",
        "0fe6b8e30bb1a3108e65d0b9662f390e4a4f7c706b80c1c201a567451a6a68ac",
    ),
    (
        "tools/winebuild/import.c",
        "import.c",
        "f9b6d64955238c98477ebd60036463deba3ed2c2c9b84c7fbc4c53f12b162195",
    ),
    (
        "tools/winebuild/spec32.c",
        "spec32.c",
        "63cc882f997f09a4969ba3c0e149b69dcc98b4a79fae6b1e62ad098235b30e84",
    ),
];
const EXPORTS: [&str; 13] = [
    "SysprepCleanup",
    "SysprepGeneralize",
    "DisableSR",
    "DisableSRInternal",
    "EnableSR",
    "EnableSREx",
    "EnableSRInternal",
    "SRNewSystemId",
    "SRRemoveRestorePoint",
    "SRSetRestorePointA",
    "SRSetRestorePointInternal",
    "SRSetRestorePointW",
    "SetSRStateAfterSetup",
];
const STUBS: [(u32, &str); 11] = [
    (1, "SysprepCleanup"),
    (2, "SysprepGeneralize"),
    (3, "DisableSR"),
    (4, "DisableSRInternal"),
    (5, "EnableSR"),
    (6, "EnableSREx"),
    (7, "EnableSRInternal"),
    (8, "SRNewSystemId"),
    (9, "SRRemoveRestorePoint"),
    (11, "SRSetRestorePointInternal"),
    (13, "SetSRStateAfterSetup"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    X64,
    X86,
}

impl Target {
    fn options() -> Result<Self> {
        match env::var_os("MPF_SRCLIENT_RUNTIME_TARGET") {
            None => Ok(Self::X64),
            Some(value) if value == "x86_64-pc-windows-gnu" => Ok(Self::X64),
            Some(value) if value == "i686-pc-windows-gnu" => {
                if env::var_os("MPF_SRCLIENT_RUNTIME_BUILD_STD").as_deref() != Some(OsStr::new("1"))
                {
                    return Err("i686 requires MPF_SRCLIENT_RUNTIME_BUILD_STD=1".into());
                }
                Ok(Self::X86)
            }
            Some(value) => Err(format!(
                "unsupported MPF_SRCLIENT_RUNTIME_TARGET: {}",
                value.to_string_lossy()
            )),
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

    fn installed_srclient(self) -> &'static str {
        match self {
            Self::X64 => "/usr/lib/wine/x86_64-windows/srclient.dll",
            Self::X86 => "/usr/lib/wine/i386-windows/srclient.dll",
        }
    }

    fn installed_sfc(self) -> &'static str {
        match self {
            Self::X64 => "/usr/lib/wine/x86_64-windows/sfc_os.dll",
            Self::X86 => "/usr/lib/wine/i386-windows/sfc_os.dll",
        }
    }

    fn srclient_sha256(self) -> &'static str {
        match self {
            Self::X64 => "c510757db38fac59a4b7b0f5a3a8aff318d00dd86b228499a8d50e0d29eced7a",
            Self::X86 => "825b5fb5f8fb5ac6f1651ebc7dd9b0e677fe4067409d2406643f8e7efb420194",
        }
    }

    fn sfc_sha256(self) -> &'static str {
        match self {
            Self::X64 => "73cc7f3e4fcf48b25caeaa834c50a5be987d3630f300a56ada0c9377cad9344e",
            Self::X86 => "40cf0c9dfa585ff6520fe88fcc3b09453fc849d8432a461770bf98568cc1e1b8",
        }
    }

    fn candidate(self, root: &Path) -> PathBuf {
        match self {
            Self::X64 => root.join("target/srclient-runtime/srclient.dll"),
            Self::X86 => root.join("target/srclient-runtime/i686/srclient.dll"),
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
    if !metadata.file_type().is_file() || path.canonicalize().map_err(|e| e.to_string())? != path {
        return Err(format!(
            "{description} must be a regular non-symlink file: {}",
            path.display()
        ));
    }
    Ok(())
}

fn checked_hash(root: &Path, work: &Path, path: &str, expected: &str, label: &str) -> Result<()> {
    let file = Path::new(path);
    regular_file(file, label)?;
    checked(
        bounded(root, work, OsStr::new("/usr/bin/sha256sum"), "10s").arg(file),
        work,
        label,
    )?;
    let actual = text(&work.join(format!("{label}.stdout")))?;
    let mut fields = actual.split_whitespace();
    if fields.next() != Some(expected) || fields.next() != Some(path) || fields.next().is_some() {
        return Err(format!("{label} differs from the pinned Wine 11.22 image"));
    }
    Ok(())
}

fn source_audit(root: &Path, work: &Path) -> Result<()> {
    let wine = root.join("target/wine");
    let source_dir = wine.join("dlls/srclient");
    if source_dir.canonicalize().ok().as_deref() != Some(source_dir.as_path()) {
        return Err("pinned srclient source directory must remain under target/wine".into());
    }
    let mut names = fs::read_dir(&source_dir)
        .map_err(|error| error.to_string())?
        .map(|entry| {
            entry
                .map_err(|error| error.to_string())?
                .file_name()
                .into_string()
                .map_err(|_| "non-UTF8 srclient source filename".to_owned())
        })
        .collect::<Result<Vec<_>>>()?;
    names.sort();
    if names != ["Makefile.in", "srclient.spec"] {
        return Err(format!("unexpected pinned srclient sources: {names:?}"));
    }
    let snapshots = root.join("crates/mpf-srclient-runtime/tests/data");
    let mut audit = String::from("Wine 11.22 srclient source audit\n");
    for (index, (wine_path, snapshot_name, expected_hash)) in SOURCE_PINS.iter().enumerate() {
        let source = wine.join(wine_path);
        let snapshot = snapshots.join(snapshot_name);
        regular_file(&source, "pinned Wine source")?;
        regular_file(&snapshot, "source snapshot")?;
        if fs::read(&source).map_err(|error| error.to_string())?
            != fs::read(&snapshot).map_err(|error| error.to_string())?
        {
            return Err(format!("source snapshot differs: {wine_path}"));
        }
        checked_hash(
            root,
            work,
            source.to_str().ok_or("non-UTF8 Wine path")?,
            expected_hash,
            &format!("source-{index}"),
        )?;
        audit.push_str(&format!("{expected_hash}  {wine_path}\n"));
    }
    if !text(&wine.join("VERSION"))?.contains("11.22") {
        return Err("target/wine is not the pinned Wine 11.22 source tree".into());
    }
    write_new(&work.join("source-audit.txt"), audit)
}

fn compile_probe(root: &Path, work: &Path, target: Target) -> Result<PathBuf> {
    let source = root.join("crates/mpf-srclient-runtime/tests/data/oracle.c");
    regular_file(&source, "srclient oracle C source")?;
    let output = work.join("srclient-oracle.exe");
    checked(
        bounded_build(root, work, OsStr::new(target.gcc()), "45s")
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
    if !text(&work.join("compile-probe.stderr"))?.is_empty() {
        return Err("oracle compiler wrote to stderr".into());
    }
    Ok(output)
}

fn setup(root: &Path, target: Target) -> Result<(PathBuf, PathBuf)> {
    let work = fresh_in(root, EVIDENCE, "setup")?;
    let mut confinement = bounded(root, &work, OsStr::new("/bin/true"), "10s");
    checked(&mut confinement, &work, "confinement-check")
        .map_err(|error| format!("mandatory bwrap unavailable: {error}"))?;
    source_audit(root, &work)?;
    checked_hash(
        root,
        &work,
        target.installed_srclient(),
        target.srclient_sha256(),
        "srclient-reference-sha256",
    )?;
    checked_hash(
        root,
        &work,
        target.installed_sfc(),
        target.sfc_sha256(),
        "sfc-os-reference-sha256",
    )?;
    Ok((work.clone(), compile_probe(root, &work, target)?))
}

fn windows_path(path: &Path) -> Result<String> {
    let value = path.to_str().ok_or("non-UTF8 oracle path")?;
    if !path.is_absolute()
        || !value.is_ascii()
        || value.contains(['\\', '"', '\0', '\r', '\n', '\t', ' '])
    {
        return Err(format!("unsafe Windows path {value:?}"));
    }
    Ok(format!("Z:{}", value.replace('/', "\\")))
}

fn expected_trace() -> String {
    let mut trace = String::from("loaded-path=match\n");
    for (index, name) in EXPORTS.iter().enumerate() {
        trace.push_str(&format!(
            "export ordinal={} name={name} address=match\n",
            index + 1
        ));
    }
    trace.push_str("forwarder ordinal=10 name=SRSetRestorePointA target=sfc_os.SRSetRestorePointA owner=match\n");
    trace.push_str("forwarder ordinal=12 name=SRSetRestorePointW target=sfc_os.SRSetRestorePointW owner=match\n");
    for (ordinal, name) in STUBS {
        trace.push_str(&format!(
            "stub ordinal={ordinal} name={name} code=80000100 flags=00000001 count=2 module=srclient.dll function={name} repeat=1\n"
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

fn lane(
    root: &Path,
    probe: &Path,
    image: &Path,
    native: bool,
    label: &str,
) -> Result<(String, PathBuf)> {
    let work = fresh_in(root, EVIDENCE, label)?;
    let mut session = Session::named(root, work, "srclient");
    session.native = native;
    let result = (|| -> Result<String> {
        let version = logged(
            session.command("/usr/bin/wine", "15s").arg("--version"),
            &session.work,
            "wine-version",
        )?;
        if !version.success()
            || text(&session.work.join("wine-version.stdout"))?.trim() != "wine-11.22"
        {
            return Err(format!("expected Wine 11.22, got {version}"));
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
                    "PASS {} Wine 11.22; 13 name/ordinal exports; 11 repeated Wine stub records; 2 sfc_os forwarders; default DllMain reasons 0..4; wineserver cleanup completed\n",
                    if native { "native" } else { "builtin" }
                ),
            )?;
            if !text(&session.work.join("runtime-probe.stderr"))?.is_empty() {
                return Err("oracle probe wrote to stderr".into());
            }
            Ok((trace, session.work.clone()))
        }
        (result, cleanup) => Err(format!(
            "lane={:?}; cleanup={:?}; artifacts={}",
            result.err(),
            cleanup.err(),
            session.work.display()
        )),
    }
}

fn require_expected_trace(trace: &str, label: &str) -> Result<()> {
    let expected = expected_trace();
    if trace == expected {
        Ok(())
    } else {
        Err(format!(
            "{label} trace differs from Wine's pinned behavior\nexpected:\n{expected}\nactual:\n{trace}"
        ))
    }
}

fn opt_in() -> Result<()> {
    if env::var_os("MPF_SRCLIENT_RUNTIME_LIVE").as_deref() == Some(OsStr::new("1")) {
        Ok(())
    } else {
        Err("set MPF_SRCLIENT_RUNTIME_LIVE=1".into())
    }
}

fn direct_cargo() -> Result<(PathBuf, PathBuf)> {
    let cargo = PathBuf::from(
        env::var_os("MPF_CARGO")
            .ok_or("MPF_CARGO must be an absolute direct installed cargo binary")?,
    );
    let canonical = cargo.canonicalize().map_err(|error| error.to_string())?;
    if !cargo.is_absolute()
        || !canonical.is_file()
        || canonical.file_name() != Some(OsStr::new("cargo"))
    {
        return Err("MPF_CARGO must be a direct Cargo binary, not a rustup shim".into());
    }
    let toolchain = canonical
        .parent()
        .ok_or("Cargo toolchain directory missing")?
        .to_path_buf();
    regular_file(&toolchain.join("rustc"), "installed toolchain rustc")?;
    Ok((canonical, toolchain))
}

fn build_candidate(root: &Path, work: &Path, target: Target) -> Result<PathBuf> {
    let (cargo, toolchain) = direct_cargo()?;
    let cargo_home = root.join("target/version-runtime-live-runner/cargo-home");
    let target_dir = work.join("cargo-target");
    regular_file(
        &cargo_home.join(".package-cache"),
        "offline Cargo cache marker",
    )?;
    fs::create_dir(&target_dir).map_err(|error| error.to_string())?;
    let path = env::join_paths([
        toolchain.as_path(),
        Path::new("/usr/bin"),
        Path::new("/bin"),
    ])
    .map_err(|error| error.to_string())?;
    let mut command = bounded_build(root, work, cargo.as_os_str(), "600s");
    command
        .env("PATH", path)
        .env("RUSTC", toolchain.join("rustc"))
        .env("CARGO_HOME", cargo_home)
        .env("CARGO_TARGET_DIR", target_dir)
        .env("RUSTUP_NO_UPDATE_CHECK", "1")
        .args([
            "run",
            "--locked",
            "--offline",
            "-j2",
            "-p",
            "xtask",
            "--",
            "srclient-dll",
            "--target",
            target.triple(),
        ]);
    if target == Target::X86 {
        command.arg("--build-std");
    }
    checked(&mut command, work, "build-candidate")?;
    let candidate = target.candidate(root);
    regular_file(&candidate, "freshly built srclient candidate")?;
    Ok(candidate)
}

#[test]
#[ignore = "requires pinned Wine 11.22 runtime; set MPF_SRCLIENT_RUNTIME_LIVE=1"]
fn builtin_baseline_matches_source_contract() -> Result<()> {
    opt_in()?;
    let target = Target::options()?;
    let root = root()?;
    let (setup_work, probe) = setup(&root, target)?;
    let (trace, lane_work) = lane(
        &root,
        &probe,
        Path::new(target.installed_srclient()),
        false,
        "builtin",
    )?;
    require_expected_trace(&trace, "builtin")?;
    println!("Wine builtin trace: {trace}");
    println!(
        "Artifacts: {}, {}",
        setup_work.display(),
        lane_work.display()
    );
    Ok(())
}

#[test]
#[ignore = "requires pinned Wine 11.22 runtime; set MPF_SRCLIENT_RUNTIME_LIVE=1"]
fn native_srclient_matches_wine_builtin() -> Result<()> {
    opt_in()?;
    let target = Target::options()?;
    let root = root()?;
    let (setup_work, probe) = setup(&root, target)?;
    let candidate = build_candidate(&root, &setup_work, target)?;
    let (builtin, builtin_work) = lane(
        &root,
        &probe,
        Path::new(target.installed_srclient()),
        false,
        "builtin",
    )?;
    let (native, native_work) = lane(&root, &probe, &candidate, true, "native")?;
    require_expected_trace(&builtin, "builtin")?;
    require_expected_trace(&native, "native")?;
    if builtin != native {
        return Err(format!(
            "Wine builtin/native traces differ: {builtin:?} != {native:?}"
        ));
    }
    println!("Wine builtin trace: {builtin}");
    println!("Wine native trace: {native}");
    println!(
        "Artifacts: {}, {}, {}",
        setup_work.display(),
        builtin_work.display(),
        native_work.display()
    );
    Ok(())
}
