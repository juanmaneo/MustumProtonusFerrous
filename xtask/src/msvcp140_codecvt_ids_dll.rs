use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::version_dll::{
    check_i686_toolchain, installed_sysroot, parse_runtime_options, run_step, Runtime,
};
pub use crate::version_dll::{BuildOptions, Target};

const RUNTIME: Runtime = Runtime {
    name: "msvcp140_codecvt_ids",
};

pub fn parse_options(args: &[&str]) -> Result<BuildOptions, String> {
    parse_runtime_options(args, "msvcp140_codecvt_ids-dll")
}

// Data exports carry no stdcall decoration, so both architectures share one file.
const DEFINITION: &str = "msvcp140_codecvt_ids.def";

/// Builds a native msvcp140_codecvt_ids.dll offline, without resources or Wine builtin marking.
pub fn build_with_options(
    root: &Path,
    cargo: &str,
    options: BuildOptions,
) -> Result<PathBuf, String> {
    options.validate()?;
    let runtime = root.join("crates/mpf-msvcp140_codecvt_ids-runtime");
    for name in ["Cargo.toml", "src/lib.rs", DEFINITION] {
        let path = runtime.join(name);
        if !path.is_file() {
            return Err(format!(
                "missing msvcp140_codecvt_ids runtime input: {}",
                path.display()
            ));
        }
    }

    let artifacts = RUNTIME.artifacts(root, options.target);
    for directory in ["tmp", "cargo-home", "package"] {
        let path = artifacts.join(directory);
        fs::create_dir_all(&path)
            .map_err(|error| format!("cannot create {}: {error}", path.display()))?;
    }
    let mut query = RUNTIME.bounded(root, options.target, Path::new("rustc"), "10s");
    query
        .env("CARGO_HOME", artifacts.join("cargo-home"))
        .args(["--print", "sysroot"]);
    let sysroot = installed_sysroot(query)?;
    if options.target == Target::I686 {
        check_i686_toolchain(&sysroot, options.build_std)?;
    }
    let manifest = artifacts.join("package/Cargo.toml");
    let contents = RUNTIME.manifest(options.target);
    if fs::read_to_string(&manifest).ok().as_deref() != Some(contents.as_str()) {
        fs::write(&manifest, contents)
            .map_err(|error| format!("cannot write {}: {error}", manifest.display()))?;
    }
    for (name, mut command) in build_steps(root, cargo, &sysroot, options)? {
        println!("== {name}");
        run_step(name, &mut command)?;
    }
    let dll = artifacts.join("msvcp140_codecvt_ids.dll");
    if !dll.is_file() {
        return Err(format!("linker did not produce {}", dll.display()));
    }
    Ok(dll)
}

fn build_steps(
    root: &Path,
    cargo: &str,
    sysroot: &Path,
    options: BuildOptions,
) -> Result<[(&'static str, Command); 2], String> {
    options.validate()?;
    let artifacts = RUNTIME.artifacts(root, options.target);
    let (triple, compiler, entry) = match options.target {
        Target::X86_64 => (
            "x86_64-pc-windows-gnu",
            "x86_64-w64-mingw32-gcc",
            "mpf_msvcp140_codecvt_ids_entry",
        ),
        Target::I686 => (
            "i686-pc-windows-gnu",
            "i686-w64-mingw32-gcc",
            "_mpf_msvcp140_codecvt_ids_entry@12",
        ),
    };
    let rust = RUNTIME.rust_command(root, cargo, sysroot, options)?;
    let mut flags = format!("-Wl,--entry,{entry},--exclude-all-symbols");
    if options.target == Target::I686 {
        flags.push_str(",--disable-stdcall-fixup");
    }
    // Wine's winegcc default image header: CUI subsystem 6.0, OS version 4.0.
    flags.push_str(",--subsystem,console:6.0,--major-os-version,4,--minor-os-version,0");
    flags.push_str(",--no-insert-timestamp");
    let mut linker = RUNTIME.bounded(root, options.target, Path::new(compiler), "60s");
    linker
        .args(["-shared", "-nostdlib", &flags, "-o"])
        .arg(artifacts.join("msvcp140_codecvt_ids.dll"))
        .arg(
            root.join("crates/mpf-msvcp140_codecvt_ids-runtime")
                .join(DEFINITION),
        )
        .arg(artifacts.join(format!(
            "build/{triple}/release/libmpf_msvcp140_codecvt_ids_runtime.a"
        )))
        .arg("-lkernel32");
    Ok([
        ("build Rust msvcp140_codecvt_ids runtime", rust),
        ("link msvcp140_codecvt_ids.dll", linker),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(command: &Command) -> Vec<String> {
        command
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn options_and_architecture_specific_link_commands() {
        assert_eq!(parse_options(&[]).unwrap(), BuildOptions::default());
        assert!(parse_options(&["--build-std"]).is_err());
        assert!(parse_options(&["--target", "aarch64-pc-windows-gnu"]).is_err());
        assert!(parse_options(&[
            "--target",
            "i686-pc-windows-gnu",
            "--target",
            "i686-pc-windows-gnu"
        ])
        .is_err());
        let root = Path::new("/repo with spaces");
        for (target, triple, gcc, entry, def, build_std) in [
            (
                Target::X86_64,
                "x86_64-pc-windows-gnu",
                "x86_64-w64-mingw32-gcc",
                "mpf_msvcp140_codecvt_ids_entry",
                "msvcp140_codecvt_ids.def",
                false,
            ),
            (
                Target::I686,
                "i686-pc-windows-gnu",
                "i686-w64-mingw32-gcc",
                "_mpf_msvcp140_codecvt_ids_entry@12",
                "msvcp140_codecvt_ids.def",
                true,
            ),
        ] {
            let opts = BuildOptions { target, build_std };
            let steps = build_steps(root, "cargo", Path::new("/toolchain"), opts).unwrap();
            let rust = args(&steps[0].1).join(" ");
            assert!(rust.contains("/toolchain/bin/cargo"));
            assert!(rust.contains("--offline"));
            assert!(rust.contains(triple));
            assert_eq!(rust.contains("build-std=core"), build_std);
            let link = args(&steps[1].1).join(" ");
            assert!(link.contains(gcc));
            assert!(link.contains(entry));
            assert!(link.contains(def));
            assert!(link.contains("libmpf_msvcp140_codecvt_ids_runtime.a"));
            assert!(link.contains("--exclude-all-symbols"));
            assert!(link.contains("--no-insert-timestamp"));
            assert!(
                link.contains("--subsystem,console:6.0,--major-os-version,4,--minor-os-version,0")
            );
            assert!(link.ends_with("-lkernel32"));
            assert!(!link.contains("ucrtbase"));
            assert_eq!(
                link.contains("--disable-stdcall-fixup"),
                target == Target::I686
            );
            assert!(!link.contains("windres"));
            assert!(!link.contains("resource"));
            assert!(!link.contains("winebuild"));
        }
    }

    #[test]
    fn missing_inputs_and_invalid_options_fail_before_spawning() {
        let root = Path::new("/nonexistent-msvcp140_codecvt_ids-runtime");
        assert!(build_with_options(root, "cargo", BuildOptions::default())
            .unwrap_err()
            .contains("missing msvcp140_codecvt_ids runtime input"));
        assert!(build_with_options(
            root,
            "cargo",
            BuildOptions {
                target: Target::X86_64,
                build_std: true
            }
        )
        .unwrap_err()
        .contains("--build-std"));
    }
}
