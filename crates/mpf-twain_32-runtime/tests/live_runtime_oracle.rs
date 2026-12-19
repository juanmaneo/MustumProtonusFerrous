//! Opt-in Wine 11.22 oracle for the i386 `twain_32.dll` forwarder.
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
const EVIDENCE: &str = "twain-32-live-oracle";
const INSTALLED_TWAIN_32: &str = "/usr/lib/wine/i386-windows/twain_32.dll";
const INSTALLED_TWAINDSM: &str = "/usr/lib/wine/i386-windows/twaindsm.dll";
const TWAIN_32_SHA256: &str = "01e8c784780d2dac3383fa9f3a6aa5a2752dd8ee4602f329b57d0b70ec0b1255";
const TWAINDSM_SHA256: &str = "5165f7c41b12a0feb6fb59573afe20257e1ca67aaec2bae7a70f90a5df890430";

fn root() -> Result<PathBuf> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|error| error.to_string())
}

fn text(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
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
    let digest = fields.next();
    let reported_path = fields.next();
    if digest != Some(expected) || reported_path != Some(path) || fields.next().is_some() {
        return Err(format!(
            "{label} is not pinned: digest={digest:?} expected={expected:?}, path={reported_path:?} expected_path={path:?}"
        ));
    }
    Ok(())
}

fn setup(root: &Path) -> Result<(PathBuf, PathBuf)> {
    let work = fresh_in(root, EVIDENCE, "setup")?;
    checked_hash(
        root,
        &work,
        INSTALLED_TWAIN_32,
        TWAIN_32_SHA256,
        "twain32-reference-sha256",
    )?;
    checked_hash(
        root,
        &work,
        INSTALLED_TWAINDSM,
        TWAINDSM_SHA256,
        "twaindsm-reference-sha256",
    )?;

    let source = root.join("crates/mpf-twain_32-runtime/tests/data/oracle.c");
    regular_file(&source, "TWAIN forwarder oracle source")?;
    let probe = work.join("twain_32-oracle.exe");
    checked(
        bounded_build(
            root,
            &work,
            OsStr::new("/usr/bin/i686-w64-mingw32-gcc"),
            "45s",
        )
        .args([
            "-std=c11",
            "-O2",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-Wl,--fatal-warnings",
            "-Wl,--no-insert-timestamp",
        ])
        .arg(&source)
        .arg("-o")
        .arg(&probe),
        &work,
        "compile-probe",
    )?;
    regular_file(&probe, "compiled TWAIN forwarder probe")?;
    if !text(&work.join("compile-probe.stderr"))?.is_empty() {
        return Err("oracle compiler wrote to stderr".into());
    }
    Ok((work, probe))
}

fn windows_path(path: &Path) -> Result<String> {
    let value = path.to_str().ok_or("non-UTF8 probe path")?;
    if !path.is_absolute()
        || !value.is_ascii()
        || value.contains(['\\', '"', '\0', '\r', '\n', '\t', ' '])
    {
        return Err(format!("unsafe Windows path {value:?}"));
    }
    Ok(format!("Z:{}", value.replace('/', "\\")))
}

fn lane(
    root: &Path,
    probe: &Path,
    candidate: Option<&Path>,
    native: bool,
    label: &str,
) -> Result<(String, PathBuf)> {
    let work = fresh_in(root, EVIDENCE, label)?;
    let app = work.join("twain_32-oracle.exe");
    fs::copy(probe, &app).map_err(|error| error.to_string())?;
    if let Some(candidate) = candidate {
        regular_file(candidate, "built native twain_32.dll")?;
        fs::copy(candidate, work.join("twain_32.dll")).map_err(|error| error.to_string())?;
    }

    let mut session = Session::named(root, work, "twain_32");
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
                .command("/usr/bin/wine", "45s")
                .arg(windows_path(&app)?),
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
                format!("PASS {} Wine 11.22; name/ordinal forwarder resolution and target identity; wineserver cleanup completed\n", if native { "native" } else { "builtin" }),
            )?;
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

#[test]
#[ignore = "requires the pinned Wine 11.22 i386 runtime; set MPF_TWAIN_32_RUNTIME_LIVE=1"]
fn native_forwarder_matches_wine_builtin() -> Result<()> {
    if env::var_os("MPF_TWAIN_32_RUNTIME_LIVE").as_deref() != Some(OsStr::new("1")) {
        return Err("set MPF_TWAIN_32_RUNTIME_LIVE=1".into());
    }
    let root = root()?;
    let candidate = root.join("target/twain_32-runtime/i686/twain_32.dll");
    regular_file(&candidate, "built native twain_32.dll")?;
    let (setup_work, probe) = setup(&root)?;
    let (builtin, builtin_work) = lane(&root, &probe, None, false, "builtin")?;
    let (native, native_work) = lane(&root, &probe, Some(&candidate), true, "native")?;

    let builtin_contract = builtin.lines().next().ok_or("builtin trace is empty")?;
    let native_contract = native.lines().next().ok_or("native trace is empty")?;
    if builtin_contract != "forwarder=ok named=1 ordinal=1 unknown=0 owner=twaindsm.dll"
        || native_contract != builtin_contract
    {
        return Err(format!(
            "Wine/native forwarder traces differ: builtin={builtin:?}, native={native:?}"
        ));
    }
    let wrapper = native
        .lines()
        .nth(1)
        .ok_or("native wrapper path is missing")?;
    let expected = format!(
        "wrapper=Z:{}\\twain_32.dll",
        native_work.to_string_lossy().replace('/', "\\")
    );
    if !wrapper.eq_ignore_ascii_case(&expected) {
        return Err(format!(
            "native candidate path mismatch: expected {expected:?}, got {wrapper:?}"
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
