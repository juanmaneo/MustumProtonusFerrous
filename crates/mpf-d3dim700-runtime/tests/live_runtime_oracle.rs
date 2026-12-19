//! Paired Wine 11.22 runtime oracle for the native i686 d3dim700.dll.
//! All Wine commands run in bounded bubblewrap sessions; live tests are opt-in.
#![cfg(target_os = "linux")]

use std::{
    env,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
};

#[allow(dead_code)]
#[path = "data/sandbox.rs"]
mod sandbox;

use sandbox::{Session, bounded, bounded_build, checked, logged, write_new};

type Result<T> = std::result::Result<T, String>;
const EVIDENCE: &str = "d3dim700-live-oracle";
const INSTALLED_DLL: &str = "/usr/lib/wine/i386-windows/d3dim700.dll";
const INSTALLED_SHA256: &str = "e600339886392730824c001506834a9a43d178f417573930ccf61c86b083ba2e";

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

fn compile_probe(root: &Path) -> Result<(PathBuf, PathBuf)> {
    let work = sandbox::fresh_in(root, EVIDENCE, "probe-build")?;
    let source = root.join("crates/mpf-d3dim700-runtime/tests/data/d3dim700-oracle.c");
    let metadata = fs::symlink_metadata(&source).map_err(|error| error.to_string())?;
    if !metadata.file_type().is_file()
        || source.canonicalize().map_err(|e| e.to_string())? != source
    {
        return Err("oracle C source must be a regular in-repository file".into());
    }
    let output = work.join("build-output/d3dim700-oracle.exe");
    let mut command = bounded(
        root,
        &work,
        OsStr::new("/usr/bin/i686-w64-mingw32-gcc"),
        "45s",
    );
    command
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
        .arg(&output);
    checked(&mut command, &work, "compile-probe")?;
    let metadata = fs::symlink_metadata(&output).map_err(|error| error.to_string())?;
    if !metadata.file_type().is_file()
        || output.canonicalize().map_err(|e| e.to_string())? != output
    {
        return Err("oracle executable must be a regular dedicated-output file".into());
    }
    Ok((work, output))
}

fn build_candidate(root: &Path, work: &Path) -> Result<PathBuf> {
    let cargo = PathBuf::from(
        env::var_os("MPF_CARGO").ok_or("MPF_CARGO must name an installed direct cargo binary")?,
    );
    let real_cargo = cargo.canonicalize().map_err(|error| error.to_string())?;
    if !cargo.is_absolute()
        || !real_cargo.is_file()
        || real_cargo.file_name() != Some(OsStr::new("cargo"))
    {
        return Err("MPF_CARGO must name an installed direct cargo binary".into());
    }
    if env::var_os("MPF_D3DIM700_RUNTIME_BUILD_STD").as_deref() != Some(OsStr::new("1")) {
        return Err("i686 paired build requires MPF_D3DIM700_RUNTIME_BUILD_STD=1".into());
    }
    let toolchain = real_cargo
        .parent()
        .ok_or("cargo parent directory missing")?;
    let cargo_cache = root.join("target/version-runtime-live-runner/cargo-home");
    if !cargo_cache.is_dir()
        || cargo_cache.canonicalize().map_err(|e| e.to_string())? != cargo_cache
    {
        return Err("offline Cargo cache must be a canonical repository-local directory".into());
    }
    let mut seed = bounded(root, work, OsStr::new("/usr/bin/cp"), "30s");
    seed.arg("-rL")
        .arg("--")
        .arg(cargo_cache.join("."))
        .arg(work.join("home/cargo"));
    checked(&mut seed, work, "seed-offline-cargo-cache")?;
    copy_pinned_sources(root, work)?;

    let mut command = bounded_build(root, work, real_cargo.as_os_str(), "600s");
    command
        .env(
            "PATH",
            env::join_paths([toolchain, Path::new("/usr/bin"), Path::new("/bin")])
                .map_err(|error| error.to_string())?,
        )
        .env("RUSTC", toolchain.join("rustc"))
        .args([
            "run",
            "--locked",
            "--offline",
            "-j",
            "2",
            "-p",
            "xtask",
            "--",
            "d3dim700-dll",
            "--build-std",
        ]);
    checked(&mut command, work, "build-candidate")?;

    let candidate = work.join("build-output/d3dim700-runtime/i686/d3dim700.dll");
    let metadata = fs::symlink_metadata(&candidate).map_err(|error| error.to_string())?;
    if !metadata.file_type().is_file()
        || candidate.canonicalize().map_err(|e| e.to_string())? != candidate
    {
        return Err("built candidate must be a regular dedicated-output file".into());
    }
    Ok(candidate)
}

fn copy_pinned_sources(root: &Path, work: &Path) -> Result<()> {
    let source_dir = root.join("target/wine/dlls/d3dim700");
    let metadata = fs::symlink_metadata(&source_dir).map_err(|error| error.to_string())?;
    if !metadata.file_type().is_dir()
        || source_dir.canonicalize().map_err(|e| e.to_string())? != source_dir
    {
        return Err("pinned Wine source directory must be a regular target/ directory".into());
    }
    let mut names = fs::read_dir(&source_dir)
        .map_err(|error| error.to_string())?
        .map(|entry| {
            entry
                .map_err(|error| error.to_string())?
                .file_name()
                .into_string()
                .map_err(|_| "non-UTF8 pinned source filename".to_owned())
        })
        .collect::<Result<Vec<_>>>()?;
    names.sort();
    if names != vec!["Makefile.in".to_owned(), "d3dim700.spec".to_owned()] {
        return Err(format!(
            "unexpected pinned Wine source inventory: {names:?}"
        ));
    }

    let output_dir = work.join("build-output/wine/dlls/d3dim700");
    for directory in [
        work.join("build-output/wine"),
        work.join("build-output/wine/dlls"),
        output_dir.clone(),
    ] {
        fs::create_dir(&directory).map_err(|error| error.to_string())?;
        if directory.canonicalize().map_err(|e| e.to_string())? != directory {
            return Err(format!(
                "unsafe build source directory: {}",
                directory.display()
            ));
        }
    }
    for name in names {
        let source = source_dir.join(&name);
        let metadata = fs::symlink_metadata(&source).map_err(|error| error.to_string())?;
        if !metadata.file_type().is_file()
            || source.canonicalize().map_err(|e| e.to_string())? != source
        {
            return Err(format!(
                "unsafe pinned Wine source file: {}",
                source.display()
            ));
        }
        let contents = fs::read(&source).map_err(|error| error.to_string())?;
        write_new(&output_dir.join(name), contents)?;
    }
    Ok(())
}

fn lane(root: &Path, probe: &Path, image: &Path, native: bool, label: &str) -> Result<String> {
    let work = sandbox::fresh_in(root, EVIDENCE, label)?;
    let mut session = Session::named(root, work, "d3dim700");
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
                    "PASS {} module path, 18 name/ordinal exports, exact noncontinuable stub payloads and repeated RaiseException calls, RT_VERSION bytes; wineserver kill and wait completed\n",
                    if native { "native" } else { "builtin" }
                ),
            )?;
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

fn prepare(root: &Path, work: &Path) -> Result<()> {
    let expected = format!("{INSTALLED_SHA256}  {INSTALLED_DLL}\n");
    let mut command = bounded(root, work, OsStr::new("/usr/bin/sha256sum"), "10s");
    command.arg(INSTALLED_DLL);
    checked(&mut command, work, "installed-reference-sha256")?;
    if text(&work.join("installed-reference-sha256.stdout"))? != expected {
        return Err("installed Wine d3dim700.dll differs from the pinned oracle image".into());
    }
    Ok(())
}

fn opt_in() -> Result<()> {
    if env::var_os("MPF_D3DIM700_RUNTIME_LIVE").as_deref() == Some(OsStr::new("1")) {
        Ok(())
    } else {
        Err("set MPF_D3DIM700_RUNTIME_LIVE=1".into())
    }
}

#[test]
#[ignore = "explicit opt-in; installed Wine 11.22 baseline; mandatory sandbox"]
fn builtin_baseline() -> Result<()> {
    opt_in()?;
    let root = root()?;
    let (probe_work, probe) = compile_probe(&root)?;
    prepare(&root, &probe_work)?;
    let trace = lane(
        &root,
        &probe,
        Path::new(INSTALLED_DLL),
        false,
        "builtin-baseline",
    )?;
    if !trace.contains("stub ordinal=18 name=SurfaceFlipNotify") {
        return Err("baseline trace does not cover all 18 exports".into());
    }
    Ok(())
}

#[test]
#[ignore = "explicit opt-in; paired installed-builtin/native oracle; mandatory sandbox"]
fn native_d3dim700_matches_wine() -> Result<()> {
    opt_in()?;
    let root = root()?;
    let (probe_work, probe) = compile_probe(&root)?;
    prepare(&root, &probe_work)?;
    let builtin = lane(
        &root,
        &probe,
        Path::new(INSTALLED_DLL),
        false,
        "builtin-paired",
    )?;
    let candidate = build_candidate(&root, &probe_work)?;
    let native = lane(&root, &probe, &candidate, true, "native-paired")?;
    if builtin != native {
        return Err(format!(
            "paired builtin/native runtime traces differ\nbuiltin:\n{builtin}\nnative:\n{native}"
        ));
    }
    write_new(
        &probe_work.join("paired-summary.txt"),
        format!(
            "PASS paired Wine builtin/native traces: {} exact lines across 18 exports and RT_VERSION\n",
            builtin.lines().count()
        ),
    )
}
