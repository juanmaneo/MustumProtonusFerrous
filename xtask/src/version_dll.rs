use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Target {
    #[default]
    X86_64,
    I686,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BuildOptions {
    pub target: Target,
    pub build_std: bool,
}

impl BuildOptions {
    pub(crate) fn validate(self) -> Result<(), String> {
        if self.build_std && self.target != Target::I686 {
            return Err("--build-std is only supported with --target i686-pc-windows-gnu".into());
        }
        Ok(())
    }
}

pub fn parse_options(args: &[&str]) -> Result<BuildOptions, String> {
    parse_runtime_options(args, "version-dll")
}

pub(crate) fn parse_runtime_options(args: &[&str], command: &str) -> Result<BuildOptions, String> {
    let mut options = BuildOptions::default();
    let mut target_seen = false;
    let mut args = args.iter().copied();
    while let Some(arg) = args.next() {
        match arg {
            "--target" if !target_seen => {
                let target = args.next().ok_or("--target requires a target triple")?;
                options.target = match target {
                    "x86_64-pc-windows-gnu" => Target::X86_64,
                    "i686-pc-windows-gnu" => Target::I686,
                    _ => return Err(format!("unsupported {command} target: {target}")),
                };
                target_seen = true;
            }
            "--build-std" if !options.build_std => options.build_std = true,
            _ => return Err(format!("unknown or repeated {command} option: {arg}")),
        }
    }
    options.validate()?;
    Ok(options)
}

/// Builds the native x64 version.dll without installing tools or fetching dependencies.
pub fn build(root: &Path, cargo: &str) -> Result<PathBuf, String> {
    for name in ["version.def", "kernelbase-imports.def"] {
        let path = root.join("crates/mpf-version-runtime").join(name);
        if !path.is_file() {
            return Err(format!(
                "missing version runtime definition: {}",
                path.display()
            ));
        }
    }
    let artifacts = root.join("target/version-runtime");
    let temporary = artifacts.join("tmp");
    fs::create_dir_all(&temporary)
        .map_err(|error| format!("cannot create {}: {error}", temporary.display()))?;

    for (name, mut command) in build_steps(root, cargo) {
        println!("== {name}");
        run_step(name, &mut command)?;
    }
    let dll = artifacts.join("version.dll");
    if !dll.is_file() {
        return Err(format!("linker did not produce {}", dll.display()));
    }
    Ok(dll)
}

fn bounded(root: &Path, program: &str, duration: &str) -> Command {
    let mut command = Command::new("/usr/bin/timeout");
    command
        .args(["--kill-after=5s", duration, program])
        .current_dir(root)
        .env("TMPDIR", root.join("target/version-runtime/tmp"));
    command
}

fn build_steps(root: &Path, cargo: &str) -> [(&'static str, Command); 3] {
    let runtime = root.join("crates/mpf-version-runtime");
    let artifacts = root.join("target/version-runtime");
    let build = artifacts.join("build");
    let archive = build.join("x86_64-pc-windows-gnu/release/libmpf_version_runtime.a");
    let imports = artifacts.join("libkernelbase.a");

    let mut rust = bounded(root, cargo, "300s");
    rust.args([
        "rustc",
        "--locked",
        "--offline",
        "--lib",
        "-p",
        "mpf-version-runtime",
        "--target",
        "x86_64-pc-windows-gnu",
        "--release",
        "--target-dir",
    ])
    .arg(build)
    .args(["--", "-C", "panic=abort"]);

    let mut dlltool = bounded(root, "x86_64-w64-mingw32-dlltool", "30s");
    dlltool
        .args(["-m", "i386:x86-64", "-D", "kernelbase.dll", "-d"])
        .arg(runtime.join("kernelbase-imports.def"))
        .arg("-l")
        .arg(&imports);

    let mut linker = bounded(root, "x86_64-w64-mingw32-gcc", "60s");
    linker
        .args([
            "-shared",
            "-nostdlib",
            "-Wl,--entry,mpf_version_entry,--exclude-all-symbols",
            "-o",
        ])
        .arg(artifacts.join("version.dll"))
        .arg(runtime.join("version.def"))
        .arg(archive)
        .arg(imports)
        .args(["-lkernel32", "-lucrtbase"]);

    [
        ("build Rust version runtime", rust),
        ("generate kernelbase import library", dlltool),
        ("link version.dll", linker),
    ]
}

/// The optional i686 build uses an isolated package so its installed-source override
/// cannot affect dependency resolution or the lockfile of the main workspace.
pub fn build_with_options(
    root: &Path,
    cargo: &str,
    options: BuildOptions,
) -> Result<PathBuf, String> {
    options.validate()?;
    if options.target == Target::X86_64 {
        return build(root, cargo);
    }

    let runtime = root.join("crates/mpf-version-runtime");
    for name in [
        "version-i686.def",
        "kernelbase-imports-i686.def",
        "kernel32-lz-i686.def",
    ] {
        let path = runtime.join(name);
        if !path.is_file() {
            return Err(format!(
                "missing version runtime definition: {}",
                path.display()
            ));
        }
    }
    let artifacts = root.join("target/version-runtime/i686");
    for directory in ["tmp", "package", "cargo-home"] {
        let path = artifacts.join(directory);
        fs::create_dir_all(&path)
            .map_err(|error| format!("cannot create {}: {error}", path.display()))?;
    }

    let sysroot = rust_sysroot(root)?;
    check_i686_toolchain(&sysroot, options.build_std)?;
    let manifest = artifacts.join("package/Cargo.toml");
    let contents = i686_manifest();
    if fs::read_to_string(&manifest).ok().as_deref() != Some(contents.as_str()) {
        fs::write(&manifest, contents)
            .map_err(|error| format!("cannot write {}: {error}", manifest.display()))?;
    }

    for (name, mut command) in i686_build_steps(root, cargo, &sysroot, options.build_std)? {
        println!("== {name}");
        run_step(name, &mut command)?;
    }
    let dll = artifacts.join("version.dll");
    if !dll.is_file() {
        return Err(format!("linker did not produce {}", dll.display()));
    }
    Ok(dll)
}

fn i686_bounded(root: &Path, program: &Path, duration: &str) -> Command {
    Runtime { name: "version" }.bounded(root, Target::I686, program, duration)
}

fn sysroot_command(root: &Path) -> Command {
    let mut command = i686_bounded(root, Path::new("rustc"), "10s");
    command.args(["--print", "sysroot"]);
    command
}

fn rust_sysroot(root: &Path) -> Result<PathBuf, String> {
    installed_sysroot(sysroot_command(root))
}

pub(crate) fn installed_sysroot(mut command: Command) -> Result<PathBuf, String> {
    let output = command
        .output()
        .map_err(|error| format!("cannot query installed Rust sysroot: {command:?}: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "cannot query installed Rust sysroot: {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let sysroot = String::from_utf8(output.stdout)
        .map_err(|error| format!("invalid Rust sysroot output: {error}"))?;
    let sysroot = PathBuf::from(sysroot.trim());
    if !sysroot.is_absolute() || !sysroot.join("bin/rustc").is_file() {
        return Err(format!(
            "invalid installed Rust sysroot: {}",
            sysroot.display()
        ));
    }
    Ok(sysroot)
}

pub(crate) fn check_i686_toolchain(sysroot: &Path, build_std: bool) -> Result<(), String> {
    if build_std {
        let library = sysroot.join("lib/rustlib/src/rust/library");
        for path in [
            library.clone(),
            library.join("core"),
            library.join("vendor"),
        ] {
            if !path.is_dir() {
                return Err(format!(
                    "--build-std requires installed Rust library/core/vendor sources; missing {} (no downloads or installs are performed)",
                    path.display()
                ));
            }
        }
    } else {
        let library = sysroot.join("lib/rustlib/i686-pc-windows-gnu/lib");
        let has_core = fs::read_dir(&library).is_ok_and(|entries| {
            entries.filter_map(Result::ok).any(|entry| {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                name.starts_with("libcore-") && name.ends_with(".rlib")
            })
        });
        if !has_core {
            return Err(format!(
                "i686-pc-windows-gnu Rust standard library is not installed in {}; use --target i686-pc-windows-gnu --build-std to rebuild core from installed Rust sources offline (no downloads or installs are performed)",
                library.display()
            ));
        }
    }
    Ok(())
}

fn i686_manifest() -> String {
    Runtime { name: "version" }.manifest(Target::I686)
}

fn toml_string(value: &str) -> String {
    format!(
        "\"{}\"",
        value
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
            .replace('\r', "\\r")
            .replace('\t', "\\t")
    )
}

/// Shared mechanics for dependency-free runtime archives; DLL-specific imports and
/// link contracts stay in their respective builders.
#[derive(Clone, Copy)]
pub(crate) struct Runtime {
    pub name: &'static str,
}

impl Runtime {
    pub(crate) fn artifacts(self, root: &Path, target: Target) -> PathBuf {
        let artifacts = root.join(format!("target/{}-runtime", self.name));
        match target {
            Target::X86_64 => artifacts,
            Target::I686 => artifacts.join("i686"),
        }
    }

    pub(crate) fn bounded(
        self,
        root: &Path,
        target: Target,
        program: &Path,
        duration: &str,
    ) -> Command {
        let mut command = Command::new("/usr/bin/timeout");
        let artifacts = self.artifacts(root, target);
        command
            .args(["--kill-after=5s", duration])
            .arg(program)
            .current_dir(root)
            .env("TMPDIR", artifacts.join("tmp"))
            .env("TMP", artifacts.join("tmp"))
            .env("TEMP", artifacts.join("tmp"))
            .env("RUSTUP_AUTO_INSTALL", "0");
        command
    }

    pub(crate) fn manifest(self, target: Target) -> String {
        // Compile live sources without copying them or inheriting the repository
        // workspace; i686 has one extra artifact directory level.
        let name = self.name;
        let parents = match target {
            Target::X86_64 => "../../..",
            Target::I686 => "../../../..",
        };
        format!(
            r#"[package]
name = "mpf-{name}-runtime"
version = "0.1.0"
edition = "2021"
publish = false

[workspace]

[lib]
name = "mpf_{name}_runtime"
path = "{parents}/crates/mpf-{name}-runtime/src/lib.rs"
crate-type = ["staticlib"]

[profile.release]
debug = true
panic = "abort"
"#
        )
    }

    pub(crate) fn rust_command(
        self,
        root: &Path,
        cargo: &str,
        sysroot: &Path,
        options: BuildOptions,
    ) -> Result<Command, String> {
        options.validate()?;
        let artifacts = self.artifacts(root, options.target);
        let triple = match options.target {
            Target::X86_64 => "x86_64-pc-windows-gnu",
            Target::I686 => "i686-pc-windows-gnu",
        };
        let cargo = if cargo == "cargo" {
            sysroot.join("bin/cargo")
        } else {
            PathBuf::from(cargo)
        };
        let mut rust = self.bounded(root, options.target, &cargo, "300s");
        // Match the compiler queried on PATH, bypassing any rustup selection.
        rust.env("RUSTC", sysroot.join("bin/rustc"))
            .env("CARGO_HOME", artifacts.join("cargo-home"))
            .env_remove("RUSTC_BOOTSTRAP");
        if options.build_std {
            let vendor = sysroot.join("lib/rustlib/src/rust/library/vendor");
            let vendor = vendor
                .to_str()
                .ok_or_else(|| format!("Rust vendor path is not UTF-8: {}", vendor.display()))?;
            rust.env("RUSTC_BOOTSTRAP", "1").args([
                "-Z",
                "build-std=core",
                "--config",
                "source.crates-io.replace-with=\"installed-rust-vendor\"",
                "--config",
                &format!(
                    "source.installed-rust-vendor.directory={}",
                    toml_string(vendor)
                ),
            ]);
        }
        // Only the standalone package's lockfile may be created offline.
        rust.args([
            "build",
            "--offline",
            "--release",
            "--lib",
            "--target",
            triple,
            "--manifest-path",
        ])
        .arg(artifacts.join("package/Cargo.toml"))
        .arg("--target-dir")
        .arg(artifacts.join("build"));
        Ok(rust)
    }
}

fn i686_build_steps(
    root: &Path,
    cargo: &str,
    sysroot: &Path,
    build_std: bool,
) -> Result<[(&'static str, Command); 4], String> {
    let runtime = root.join("crates/mpf-version-runtime");
    let artifacts = root.join("target/version-runtime/i686");
    let build = artifacts.join("build");
    let imports = artifacts.join("libkernelbase.a");
    let lz_imports = artifacts.join("libkernel32-lz.a");
    let archive = build.join("i686-pc-windows-gnu/release/libmpf_version_runtime.a");
    let rust = Runtime { name: "version" }.rust_command(
        root,
        cargo,
        sysroot,
        BuildOptions {
            target: Target::I686,
            build_std,
        },
    )?;

    let import_library = |dll: &str, definition: &str, archive: &Path| {
        let mut command = i686_bounded(root, Path::new("i686-w64-mingw32-dlltool"), "30s");
        command
            .args(["-m", "i386", "--kill-at", "-D", dll, "-d"])
            .arg(runtime.join(definition))
            .arg("-l")
            .arg(archive);
        command
    };
    let kernelbase = import_library("kernelbase.dll", "kernelbase-imports-i686.def", &imports);
    let kernel32_lz = import_library("kernel32.dll", "kernel32-lz-i686.def", &lz_imports);
    let mut linker = i686_bounded(root, Path::new("i686-w64-mingw32-gcc"), "60s");
    linker
        .args([
            "-shared",
            "-nostdlib",
            "-Wl,--entry,_mpf_version_entry@12,--exclude-all-symbols,--disable-stdcall-fixup,--no-insert-timestamp",
            "-o",
        ])
        .arg(artifacts.join("version.dll"))
        .arg(runtime.join("version-i686.def"))
        .arg(archive)
        .arg(imports)
        .arg(lz_imports)
        .args(["-lkernel32", "-lucrtbase"]);

    Ok([
        ("build Rust i686 version runtime", rust),
        ("generate i686 kernelbase import library", kernelbase),
        ("generate i686 kernel32 LZ import library", kernel32_lz),
        ("link i686 version.dll", linker),
    ])
}

pub(crate) fn run_step(name: &str, command: &mut Command) -> Result<(), String> {
    let status = command
        .status()
        .map_err(|error| format!("cannot start {name}: {command:?}: {error}"))?;
    if !status.success() {
        return Err(format!("{name} failed with {status}: {command:?}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    fn args(command: &Command) -> Vec<String> {
        command
            .get_args()
            .map(|arg| arg.to_str().unwrap().to_owned())
            .collect()
    }

    #[test]
    fn rust_archive_command_matches_the_runtime_contract() {
        let steps = build_steps(Path::new("/workspace with spaces"), "custom-cargo");
        assert_eq!(
            args(&steps[0].1),
            [
                "--kill-after=5s",
                "300s",
                "custom-cargo",
                "rustc",
                "--locked",
                "--offline",
                "--lib",
                "-p",
                "mpf-version-runtime",
                "--target",
                "x86_64-pc-windows-gnu",
                "--release",
                "--target-dir",
                "/workspace with spaces/target/version-runtime/build",
                "--",
                "-C",
                "panic=abort",
            ]
        );
    }

    #[test]
    fn import_library_and_link_commands_match_the_runtime_contract() {
        let steps = build_steps(Path::new("/workspace with spaces"), "cargo");
        assert_eq!(
            args(&steps[1].1),
            [
                "--kill-after=5s",
                "30s",
                "x86_64-w64-mingw32-dlltool",
                "-m",
                "i386:x86-64",
                "-D",
                "kernelbase.dll",
                "-d",
                "/workspace with spaces/crates/mpf-version-runtime/kernelbase-imports.def",
                "-l",
                "/workspace with spaces/target/version-runtime/libkernelbase.a",
            ]
        );
        assert_eq!(
            args(&steps[2].1),
            [
                "--kill-after=5s",
                "60s",
                "x86_64-w64-mingw32-gcc",
                "-shared",
                "-nostdlib",
                "-Wl,--entry,mpf_version_entry,--exclude-all-symbols",
                "-o",
                "/workspace with spaces/target/version-runtime/version.dll",
                "/workspace with spaces/crates/mpf-version-runtime/version.def",
                "/workspace with spaces/target/version-runtime/build/x86_64-pc-windows-gnu/release/libmpf_version_runtime.a",
                "/workspace with spaces/target/version-runtime/libkernelbase.a",
                "-lkernel32",
                "-lucrtbase",
            ]
        );
    }

    #[test]
    fn every_step_is_bounded_and_keeps_temporary_files_under_target() {
        let root = Path::new("/workspace with spaces");
        let temporary = root.join("target/version-runtime/tmp");
        for (_, command) in build_steps(root, "cargo") {
            assert_eq!(command.get_program(), "/usr/bin/timeout");
            assert_eq!(command.get_current_dir(), Some(root));
            assert_eq!(
                command
                    .get_envs()
                    .find(|(name, _)| *name == OsStr::new("TMPDIR"))
                    .and_then(|(_, value)| value),
                Some(temporary.as_os_str())
            );
        }
    }

    fn env_value<'a>(command: &'a Command, name: &str) -> Option<&'a OsStr> {
        command
            .get_envs()
            .find(|(key, _)| *key == OsStr::new(name))
            .and_then(|(_, value)| value)
    }

    #[test]
    fn version_dll_options_reject_unsupported_targets_and_flag_combinations() {
        assert_eq!(parse_options(&[]).unwrap(), BuildOptions::default());
        for (options, error) in [
            (vec!["--target"], "requires a target triple"),
            (
                vec!["--target", "aarch64-pc-windows-msvc"],
                "unsupported version-dll target",
            ),
            (
                vec!["--build-std"],
                "only supported with --target i686-pc-windows-gnu",
            ),
            (
                vec!["--target", "x86_64-pc-windows-gnu", "--build-std"],
                "only supported",
            ),
            (
                vec![
                    "--target",
                    "i686-pc-windows-gnu",
                    "--target",
                    "i686-pc-windows-gnu",
                ],
                "repeated",
            ),
            (
                vec![
                    "--target",
                    "i686-pc-windows-gnu",
                    "--build-std",
                    "--build-std",
                ],
                "repeated",
            ),
            (vec!["--unknown"], "unknown"),
        ] {
            assert!(
                parse_options(&options).unwrap_err().contains(error),
                "{options:?}"
            );
        }
        let invalid = BuildOptions {
            target: Target::X86_64,
            build_std: true,
        };
        assert!(
            build_with_options(Path::new("/unused"), "cargo", invalid)
                .unwrap_err()
                .contains("only supported")
        );
    }

    #[test]
    fn i686_installed_std_build_is_offline_and_uses_the_matching_direct_compiler() {
        let root = Path::new("/workspace with spaces");
        let sysroot = Path::new("/installed rust");
        let steps = i686_build_steps(root, "cargo", sysroot, false).unwrap();
        assert_eq!(
            args(&steps[0].1),
            [
                "--kill-after=5s",
                "300s",
                "/installed rust/bin/cargo",
                "build",
                "--offline",
                "--release",
                "--lib",
                "--target",
                "i686-pc-windows-gnu",
                "--manifest-path",
                "/workspace with spaces/target/version-runtime/i686/package/Cargo.toml",
                "--target-dir",
                "/workspace with spaces/target/version-runtime/i686/build",
            ]
        );
        assert_eq!(
            env_value(&steps[0].1, "RUSTC"),
            Some(OsStr::new("/installed rust/bin/rustc"))
        );
        assert_eq!(env_value(&steps[0].1, "RUSTC_BOOTSTRAP"), None);
        assert!(
            steps[0]
                .1
                .get_envs()
                .any(|(name, value)| name == "RUSTC_BOOTSTRAP" && value.is_none())
        );
        assert!(
            !args(&steps[0].1)
                .iter()
                .any(|arg| arg.contains("build-std") || arg == "--config")
        );
    }

    #[test]
    fn i686_core_build_scopes_bootstrap_and_vendor_to_its_standalone_package() {
        let root = Path::new("/workspace with spaces");
        let steps =
            i686_build_steps(root, "custom-cargo", Path::new("/installed rust"), true).unwrap();
        let rust_args = args(&steps[0].1);
        assert_eq!(
            &rust_args[..9],
            [
                "--kill-after=5s",
                "300s",
                "custom-cargo",
                "-Z",
                "build-std=core",
                "--config",
                "source.crates-io.replace-with=\"installed-rust-vendor\"",
                "--config",
                "source.installed-rust-vendor.directory=\"/installed rust/lib/rustlib/src/rust/library/vendor\"",
            ]
        );
        assert!(rust_args.iter().any(|arg| arg == "--offline"));
        assert!(!rust_args.iter().any(|arg| arg == "--locked" || arg == "-p"));
        assert_eq!(
            env_value(&steps[0].1, "RUSTC_BOOTSTRAP"),
            Some(OsStr::new("1"))
        );
        assert_eq!(
            env_value(&steps[0].1, "CARGO_HOME"),
            Some(
                root.join("target/version-runtime/i686/cargo-home")
                    .as_os_str()
            )
        );
        for (_, command) in &steps[1..] {
            assert_eq!(env_value(command, "RUSTC_BOOTSTRAP"), None);
            assert!(
                !args(command)
                    .iter()
                    .any(|arg| arg.contains("installed-rust-vendor"))
            );
        }
        assert_eq!(
            toml_string("a\\b\"c\nd\re\tf"),
            "\"a\\\\b\\\"c\\nd\\re\\tf\""
        );
    }

    #[test]
    fn i686_imports_are_undecorated_and_linking_is_strict_and_timestamp_free() {
        let root = Path::new("/workspace with spaces");
        let steps = i686_build_steps(root, "cargo", Path::new("/rust"), false).unwrap();
        assert_eq!(
            args(&steps[1].1),
            [
                "--kill-after=5s",
                "30s",
                "i686-w64-mingw32-dlltool",
                "-m",
                "i386",
                "--kill-at",
                "-D",
                "kernelbase.dll",
                "-d",
                "/workspace with spaces/crates/mpf-version-runtime/kernelbase-imports-i686.def",
                "-l",
                "/workspace with spaces/target/version-runtime/i686/libkernelbase.a",
            ]
        );
        assert_eq!(
            args(&steps[2].1),
            [
                "--kill-after=5s",
                "30s",
                "i686-w64-mingw32-dlltool",
                "-m",
                "i386",
                "--kill-at",
                "-D",
                "kernel32.dll",
                "-d",
                "/workspace with spaces/crates/mpf-version-runtime/kernel32-lz-i686.def",
                "-l",
                "/workspace with spaces/target/version-runtime/i686/libkernel32-lz.a",
            ]
        );
        assert_eq!(
            args(&steps[3].1),
            [
                "--kill-after=5s",
                "60s",
                "i686-w64-mingw32-gcc",
                "-shared",
                "-nostdlib",
                "-Wl,--entry,_mpf_version_entry@12,--exclude-all-symbols,--disable-stdcall-fixup,--no-insert-timestamp",
                "-o",
                "/workspace with spaces/target/version-runtime/i686/version.dll",
                "/workspace with spaces/crates/mpf-version-runtime/version-i686.def",
                "/workspace with spaces/target/version-runtime/i686/build/i686-pc-windows-gnu/release/libmpf_version_runtime.a",
                "/workspace with spaces/target/version-runtime/i686/libkernelbase.a",
                "/workspace with spaces/target/version-runtime/i686/libkernel32-lz.a",
                "-lkernel32",
                "-lucrtbase",
            ]
        );
    }

    #[test]
    fn i686_steps_and_sysroot_probe_are_bounded_and_keep_temporary_files_local() {
        let root = Path::new("/workspace with spaces");
        let probe = sysroot_command(root);
        assert_eq!(
            args(&probe),
            ["--kill-after=5s", "10s", "rustc", "--print", "sysroot"]
        );
        let steps = i686_build_steps(root, "cargo", Path::new("/rust"), true).unwrap();
        for command in std::iter::once(&probe).chain(steps.iter().map(|(_, command)| command)) {
            assert_eq!(command.get_program(), "/usr/bin/timeout");
            assert_eq!(command.get_current_dir(), Some(root));
            assert_eq!(
                env_value(command, "RUSTUP_AUTO_INSTALL"),
                Some(OsStr::new("0"))
            );
            for variable in ["TMPDIR", "TMP", "TEMP"] {
                assert_eq!(
                    env_value(command, variable),
                    Some(root.join("target/version-runtime/i686/tmp").as_os_str())
                );
            }
        }
    }

    #[test]
    fn i686_manifest_references_live_sources_without_workspace_inheritance() {
        let manifest = i686_manifest();
        assert!(manifest.contains("[workspace]"));
        assert!(manifest.contains("edition = \"2021\""));
        assert!(manifest.contains("crate-type = [\"staticlib\"]"));
        assert!(manifest.contains("[profile.release]\ndebug = true\npanic = \"abort\""));
        assert!(!manifest.contains("workspace = true"));
        let source = "../../../../crates/mpf-version-runtime/src/lib.rs";
        assert!(manifest.contains(source));
        let package = crate::project_root().join("target/version-runtime/i686/package");
        fs::create_dir_all(&package).unwrap();
        assert_eq!(
            fs::canonicalize(package.join(source)).unwrap(),
            fs::canonicalize(crate::project_root().join("crates/mpf-version-runtime/src/lib.rs"))
                .unwrap()
        );
    }

    #[test]
    fn i686_prerequisites_never_fall_back_implicitly() {
        let root = crate::project_root().join(format!(
            "target/version-runtime/toolchain-test-{}",
            std::process::id()
        ));
        fs::create_dir_all(&root).unwrap();
        let fixture = crate::testing::TempDir(root);
        let error = check_i686_toolchain(&fixture.0, false).unwrap_err();
        assert!(error.contains("not installed"));
        assert!(error.contains("--build-std"));
        let library = fixture.0.join("lib/rustlib/src/rust/library");
        fs::create_dir_all(library.join("core")).unwrap();
        let error = check_i686_toolchain(&fixture.0, true).unwrap_err();
        assert!(error.contains("library/vendor"));
        fs::create_dir_all(library.join("vendor")).unwrap();
        assert!(check_i686_toolchain(&fixture.0, true).is_ok());
        assert!(check_i686_toolchain(&fixture.0, false).is_err());
        let target = fixture.0.join("lib/rustlib/i686-pc-windows-gnu/lib");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("libcore-example.rlib"), []).unwrap();
        assert!(check_i686_toolchain(&fixture.0, false).is_ok());
    }

    #[test]
    fn successful_subcommands_are_accepted() {
        let root = crate::project_root();
        assert!(run_step("test command", &mut bounded(&root, "true", "5s")).is_ok());
    }

    #[test]
    fn failed_and_missing_tools_name_the_step_and_command() {
        let root = crate::project_root();
        for tool in ["false", "mpf-no-such-version-dll-tool"] {
            let error = run_step("test command", &mut bounded(&root, tool, "5s")).unwrap_err();
            assert!(error.contains("test command failed"), "{error}");
            assert!(error.contains(tool), "{error}");
            assert!(error.contains("exit status"), "{error}");
        }
    }

    #[test]
    fn failure_to_start_the_timeout_wrapper_is_reported() {
        let error = run_step(
            "test command",
            &mut Command::new("mpf-no-such-timeout-wrapper"),
        )
        .unwrap_err();
        assert!(error.contains("cannot start test command"), "{error}");
        assert!(error.contains("mpf-no-such-timeout-wrapper"), "{error}");
    }
}
