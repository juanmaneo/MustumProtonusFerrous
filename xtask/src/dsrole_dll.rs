use std::fs;
use std::path::{Path, PathBuf};

pub use crate::version_dll::BuildOptions;
use crate::version_dll::Target;
use crate::version_dll::{
    check_i686_toolchain, installed_sysroot, parse_runtime_options, run_step, Runtime,
};

const RUNTIME: Runtime = Runtime { name: "dsrole" };

pub fn parse_options(args: &[&str]) -> Result<BuildOptions, String> {
    parse_runtime_options(args, "dsrole-dll")
}

pub fn build_with_options(
    root: &Path,
    cargo: &str,
    options: BuildOptions,
) -> Result<PathBuf, String> {
    options.validate()?;
    let runtime = root.join("crates/mpf-dsrole-runtime");
    let (triple, compiler, entry, definition) = match options.target {
        Target::X86_64 => (
            "x86_64-pc-windows-gnu",
            "x86_64-w64-mingw32-gcc",
            "mpf_dsrole_entry",
            "dsrole.def",
        ),
        Target::I686 => (
            "i686-pc-windows-gnu",
            "i686-w64-mingw32-gcc",
            "_mpf_dsrole_entry@12",
            "dsrole-i686.def",
        ),
    };
    for name in [
        "Cargo.toml",
        "src/lib.rs",
        "src/debug.rs",
        "src/debug_x86.S",
        "src/debug_x86_64.S",
        definition,
    ] {
        let path = runtime.join(name);
        if !path.is_file() {
            return Err(format!("missing dsrole runtime input: {}", path.display()));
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
    let mut rust = RUNTIME.rust_command(root, cargo, &sysroot, options)?;
    println!("== build Rust dsrole runtime");
    run_step("build Rust dsrole runtime", &mut rust)?;
    let mut flags = format!("-Wl,--entry,{entry},--exclude-all-symbols");
    if options.target == Target::I686 {
        flags.push_str(",--disable-stdcall-fixup");
    }
    flags.push_str(",--no-insert-timestamp");
    let dll = artifacts.join("dsrole.dll");
    let mut linker = RUNTIME.bounded(root, options.target, Path::new(compiler), "60s");
    linker
        .args(["-shared", "-nostdlib", &flags, "-o"])
        .arg(&dll)
        .arg(runtime.join(definition))
        .arg(artifacts.join(format!("build/{triple}/release/libmpf_dsrole_runtime.a")))
        .args(["-ladvapi32", "-lkernel32", "-lucrtbase"]);
    println!("== link dsrole.dll");
    run_step("link dsrole.dll", &mut linker)?;
    if !dll.is_file() {
        return Err(format!("linker did not produce {}", dll.display()));
    }
    println!(
        "dsrole diagnostics require Wine ntdll __wine_dbg_header/__wine_dbg_output; native Windows fallback disables diagnostics"
    );
    Ok(dll)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{parse, Action, USAGE};

    #[test]
    fn registration_and_options() {
        assert_eq!(parse_options(&[]).unwrap(), BuildOptions::default());
        assert_eq!(
            parse_options(&["--target", "i686-pc-windows-gnu", "--build-std"]).unwrap(),
            BuildOptions {
                target: Target::I686,
                build_std: true
            }
        );
        assert!(parse_options(&["--build-std"]).is_err());
        assert!(parse_options(&["--target", "aarch64-pc-windows-gnu"]).is_err());
        assert!(parse_options(&[
            "--target",
            "i686-pc-windows-gnu",
            "--target",
            "i686-pc-windows-gnu"
        ])
        .is_err());
        assert_eq!(
            parse(&["dsrole-dll".into()]),
            Action::DsroleDll(BuildOptions::default())
        );
        assert!(USAGE.contains("dsrole-dll"));
    }
}
