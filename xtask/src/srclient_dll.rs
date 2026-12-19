use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use crate::version_dll::{
    check_i686_toolchain, installed_sysroot, parse_runtime_options, run_step, Runtime,
};
pub use crate::version_dll::{BuildOptions, Target};
use crate::vga_dll::{check_file, ensure_directory, write_new, BuildDir};

type Result<T> = std::result::Result<T, String>;
const RUNTIME: Runtime = Runtime { name: "srclient" };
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
const FORWARDERS: [&str; 2] = ["sfc_os.SRSetRestorePointA", "sfc_os.SRSetRestorePointW"];
const SOURCE_FILES: [(&str, &[u8]); 7] = [
    (
        "dlls/srclient/Makefile.in",
        include_bytes!("../../crates/mpf-srclient-runtime/tests/data/Makefile.in"),
    ),
    (
        "dlls/srclient/srclient.spec",
        include_bytes!("../../crates/mpf-srclient-runtime/tests/data/srclient.spec"),
    ),
    (
        "dlls/ntdll/exception.c",
        include_bytes!("../../crates/mpf-srclient-runtime/tests/data/exception.c"),
    ),
    (
        "libs/winecrt0/dll_main.c",
        include_bytes!("../../crates/mpf-srclient-runtime/tests/data/dll_main.c"),
    ),
    (
        "libs/winecrt0/stub.c",
        include_bytes!("../../crates/mpf-srclient-runtime/tests/data/stub.c"),
    ),
    (
        "tools/winebuild/import.c",
        include_bytes!("../../crates/mpf-srclient-runtime/tests/data/import.c"),
    ),
    (
        "tools/winebuild/spec32.c",
        include_bytes!("../../crates/mpf-srclient-runtime/tests/data/spec32.c"),
    ),
];

pub fn parse_options(args: &[&str]) -> Result<BuildOptions> {
    parse_runtime_options(args, "srclient-dll")
}

pub fn build_with_options(root: &Path, cargo: &str, options: BuildOptions) -> Result<PathBuf> {
    options.validate()?;
    let root = root
        .canonicalize()
        .map_err(|error| format!("cannot resolve {}: {error}", root.display()))?;
    check_sources(&root)?;

    let runtime = root.join("crates/mpf-srclient-runtime");
    for name in ["Cargo.toml", "src/lib.rs", "srclient.def"] {
        check_file(&runtime.join(name), false)?;
    }

    ensure_directory(&root.join("target"))?;
    ensure_directory(&root.join("target/srclient-runtime"))?;
    let artifacts = RUNTIME.artifacts(&root, options.target);
    if options.target == Target::I686 {
        ensure_directory(&artifacts)?;
    }
    for directory in ["tmp", "cargo-home", "package", "build", "home", "xdg"] {
        ensure_directory(&artifacts.join(directory))?;
    }
    let destination = artifacts.join("srclient.dll");
    check_file(&destination, true)?;
    let stage = BuildDir::new_named(&artifacts, "srclient")?;

    let mut query = RUNTIME.bounded(&root, options.target, Path::new("rustc"), "10s");
    query
        .env("CARGO_HOME", artifacts.join("cargo-home"))
        .env("RUSTUP_NO_UPDATE_CHECK", "1")
        .stdin(Stdio::null())
        .args(["--print", "sysroot"]);
    let sysroot = installed_sysroot(query)?;
    if options.target == Target::I686 {
        check_i686_toolchain(&sysroot, options.build_std)?;
    }

    let manifest = artifacts.join("package/Cargo.toml");
    check_file(&manifest, true)?;
    let manifest_text = RUNTIME.manifest(options.target);
    if fs::read_to_string(&manifest).ok().as_deref() != Some(manifest_text.as_str()) {
        fs::write(&manifest, manifest_text)
            .map_err(|error| format!("cannot write {}: {error}", manifest.display()))?;
    }

    let (compiler, entry) = match options.target {
        Target::X86_64 => ("x86_64-w64-mingw32-gcc", "mpf_srclient_entry"),
        Target::I686 => ("i686-w64-mingw32-gcc", "_mpf_srclient_entry@12"),
    };
    let mut rust = RUNTIME.rust_command(&root, cargo, &sysroot, options)?;
    let mut flags = format!(
        "-Wl,--entry,{entry},--exclude-all-symbols,--no-insert-timestamp,\
         --section-alignment,4096,--file-alignment,512,--subsystem,console:6.0,\
         --major-os-version,4,--minor-os-version,0"
    );
    if options.target == Target::I686 {
        flags.push_str(",--enable-stdcall-fixup");
    }
    let mut link = RUNTIME.bounded(&root, options.target, Path::new(compiler), "60s");
    let linked = stage.path.join("linked.dll");
    link.args(["-shared", "-nostdlib", &flags, "-o"])
        .arg(&linked)
        .arg(runtime.join("srclient.def"))
        .arg(stage.path.join("libmpf_srclient_runtime.a"))
        .arg("-lkernel32");
    for command in [&mut rust, &mut link] {
        command
            .stdin(Stdio::null())
            .env("HOME", artifacts.join("home"))
            .env("CARGO_HOME", artifacts.join("cargo-home"))
            .env("RUSTUP_NO_UPDATE_CHECK", "1");
        for name in [
            "XDG_CONFIG_HOME",
            "XDG_CACHE_HOME",
            "XDG_DATA_HOME",
            "XDG_STATE_HOME",
            "XDG_RUNTIME_DIR",
        ] {
            command.env(name, artifacts.join("xdg"));
        }
    }

    println!("== build Rust srclient runtime");
    run_step("build Rust srclient runtime", &mut rust)?;
    let triple = match options.target {
        Target::X86_64 => "x86_64-pc-windows-gnu",
        Target::I686 => "i686-pc-windows-gnu",
    };
    let archive = artifacts.join(format!("build/{triple}/release/libmpf_srclient_runtime.a"));
    let archive_type = fs::symlink_metadata(&archive)
        .map_err(|error| format!("cannot inspect {}: {error}", archive.display()))?;
    if !archive_type.file_type().is_file() {
        return Err(format!(
            "not a regular Cargo archive: {}",
            archive.display()
        ));
    }
    let archive_bytes = fs::read(&archive)
        .map_err(|error| format!("cannot read {}: {error}", archive.display()))?;
    write_new(
        &stage.path.join("libmpf_srclient_runtime.a"),
        &archive_bytes,
    )?;

    println!("== link srclient.dll");
    run_step("link srclient.dll", &mut link)?;
    validate_image(&root, &linked, options.target)?;
    check_file(&destination, true)?;
    fs::rename(&linked, &destination)
        .map_err(|error| format!("cannot install {}: {error}", destination.display()))?;
    Ok(destination)
}

fn check_sources(root: &Path) -> Result<()> {
    let wine = root.join("target/wine");
    let dll_dir = wine.join("dlls/srclient");
    if dll_dir.canonicalize().ok().as_deref() != Some(dll_dir.as_path()) {
        return Err("pinned srclient source directory must remain under target/wine".into());
    }
    let mut names = fs::read_dir(&dll_dir)
        .map_err(|error| format!("cannot list {}: {error}", dll_dir.display()))?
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
        return Err(format!(
            "unexpected srclient Wine source inventory: {names:?}"
        ));
    }
    for (relative, expected) in SOURCE_FILES {
        let source = wine.join(relative);
        check_file(&source, false)?;
        if fs::read(&source).map_err(|error| error.to_string())? != expected {
            return Err(format!(
                "{} differs from its pinned Wine source",
                source.display()
            ));
        }
    }
    let version = fs::read_to_string(wine.join("VERSION"))
        .map_err(|error| format!("cannot read pinned Wine version: {error}"))?;
    if !version.contains("11.22") {
        return Err(format!(
            "expected Wine 11.22 source snapshot, got {version:?}"
        ));
    }
    Ok(())
}

fn validate_image(root: &Path, image: &Path, target: Target) -> Result<()> {
    check_file(image, false)?;
    let objdump = match target {
        Target::X86_64 => "x86_64-w64-mingw32-objdump",
        Target::I686 => "i686-w64-mingw32-objdump",
    };
    let mut command = RUNTIME.bounded(root, target, Path::new(objdump), "15s");
    command
        .arg("-p")
        .arg(image)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let output = command
        .output()
        .map_err(|error| format!("cannot inspect {}: {error}", image.display()))?;
    if !output.status.success() {
        return Err(format!(
            "objdump failed for {}: {}",
            image.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let report = String::from_utf8(output.stdout)
        .map_err(|error| format!("invalid objdump output: {error}"))?;
    let report_path = root.join(format!("target/srclient-runtime/objdump-{:?}.txt", target));
    fs::write(&report_path, report.as_bytes())
        .map_err(|error| format!("cannot record {}: {error}", report_path.display()))?;
    let machine = match target {
        Target::X86_64 => "file format pei-x86-64",
        Target::I686 => "file format pei-i386",
    };
    let report_lower = report.to_ascii_lowercase();
    if !report.contains(machine)
        || !report.lines().any(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            fields.first() == Some(&"Name") && fields.last() == Some(&"srclient.dll")
        })
        || !report.lines().any(|line| {
            line.contains("Export Address Table") && line.trim_end().ends_with("0000000d")
        })
        || !report.lines().any(|line| {
            line.contains("[Name Pointer/Ordinal] Table") && line.trim_end().ends_with("0000000d")
        })
        || !report_lower.contains("dll name: kernel32.dll")
        || !report.contains("DisableThreadLibraryCalls")
        || !report.contains("RaiseException")
        || !report.contains("sfc_os.SRSetRestorePointA")
        || !report.contains("sfc_os.SRSetRestorePointW")
        || report.contains("Wine builtin DLL")
    {
        return Err(format!(
            "{} does not match the srclient PE contract",
            image.display()
        ));
    }
    let named = report
        .split("[Ordinal/Name Pointer] Table -- Ordinal Base 1")
        .nth(1)
        .ok_or_else(|| "srclient PE export name table is missing".to_owned())?;
    let named = named.split("\n\n").next().unwrap_or(named);
    let found: BTreeSet<_> = named
        .lines()
        .filter_map(|line| line.split_whitespace().last())
        .filter(|name| EXPORTS.contains(name))
        .collect();
    if found.len() != EXPORTS.len() {
        return Err(format!(
            "srclient PE export names differ: found {found:?}, expected {EXPORTS:?}"
        ));
    }
    for forwarder in FORWARDERS {
        if !report.contains(forwarder) {
            return Err(format!("srclient forwarder is missing: {forwarder}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_allow_both_architectures_and_require_build_std_only_as_opt_in() {
        assert_eq!(parse_options(&[]), Ok(BuildOptions::default()));
        assert_eq!(
            parse_options(&["--target", "i686-pc-windows-gnu"]),
            Ok(BuildOptions {
                target: Target::I686,
                build_std: false,
            })
        );
        assert!(parse_options(&["--target", "bad"]).is_err());
        assert!(parse_options(&["--build-std"]).is_err());
        assert!(parse_options(&["--target", "i686-pc-windows-gnu", "--build-std"]).is_ok());
    }

    #[test]
    fn source_snapshots_match_the_wine_11_22_runtime_contract() {
        assert!(SOURCE_FILES
            .iter()
            .any(|(path, _)| *path == "dlls/srclient/srclient.spec"));
        assert_eq!(EXPORTS.len(), 13);
        assert_eq!(
            FORWARDERS,
            ["sfc_os.SRSetRestorePointA", "sfc_os.SRSetRestorePointW"]
        );
    }
}
