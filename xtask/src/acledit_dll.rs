use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::version_dll::{
    check_i686_toolchain, installed_sysroot, parse_runtime_options, run_step, Runtime,
};
pub use crate::version_dll::{BuildOptions, Target};

const RUNTIME: Runtime = Runtime { name: "acledit" };

pub fn parse_options(args: &[&str]) -> Result<BuildOptions, String> {
    parse_runtime_options(args, "acledit-dll")
}

fn definition(target: Target) -> &'static str {
    match target {
        Target::X86_64 => "acledit.def",
        Target::I686 => "acledit-i686.def",
    }
}

/// Builds acledit.dll offline, without installing tools or modifying Rust sources.
pub fn build_with_options(
    root: &Path,
    cargo: &str,
    options: BuildOptions,
) -> Result<PathBuf, String> {
    options.validate()?;
    let runtime = root.join("crates/mpf-acledit-runtime");
    for name in ["Cargo.toml", "src/lib.rs", definition(options.target)] {
        let path = runtime.join(name);
        if !path.is_file() {
            return Err(format!("missing acledit runtime input: {}", path.display()));
        }
    }

    let artifacts = RUNTIME.artifacts(root, options.target);
    for directory in ["tmp", "cargo-home"] {
        let path = artifacts.join(directory);
        fs::create_dir_all(&path)
            .map_err(|error| format!("cannot create {}: {error}", path.display()))?;
    }
    let sysroot = installed_sysroot(sysroot_command(root, options.target))?;
    if options.target == Target::I686 {
        check_i686_toolchain(&sysroot, options.build_std)?;
    }
    let package = artifacts.join("package");
    fs::create_dir_all(&package)
        .map_err(|error| format!("cannot create {}: {error}", package.display()))?;
    let manifest = package.join("Cargo.toml");
    let contents = RUNTIME.manifest(options.target);
    if fs::read_to_string(&manifest).ok().as_deref() != Some(contents.as_str()) {
        fs::write(&manifest, contents)
            .map_err(|error| format!("cannot write {}: {error}", manifest.display()))?;
    }

    for (name, mut command) in build_steps(root, cargo, &sysroot, options)? {
        println!("== {name}");
        run_step(name, &mut command)?;
    }
    let dll = artifacts.join("acledit.dll");
    if !dll.is_file() {
        return Err(format!("linker did not produce {}", dll.display()));
    }
    Ok(dll)
}

fn sysroot_command(root: &Path, target: Target) -> Command {
    let mut command = RUNTIME.bounded(root, target, Path::new("rustc"), "10s");
    command
        .env(
            "CARGO_HOME",
            RUNTIME.artifacts(root, target).join("cargo-home"),
        )
        .args(["--print", "sysroot"]);
    command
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
            "mpf_acledit_entry",
        ),
        Target::I686 => (
            "i686-pc-windows-gnu",
            "i686-w64-mingw32-gcc",
            "_mpf_acledit_entry@12",
        ),
    };
    let rust = RUNTIME.rust_command(root, cargo, sysroot, options)?;

    let mut flags = format!("-Wl,--entry,{entry},--exclude-all-symbols");
    if options.target == Target::I686 {
        flags.push_str(",--disable-stdcall-fixup");
    }
    flags.push_str(",--no-insert-timestamp");
    let mut linker = RUNTIME.bounded(root, options.target, Path::new(compiler), "60s");
    linker
        .args(["-shared", "-nostdlib", &flags, "-o"])
        .arg(artifacts.join("acledit.dll"))
        .arg(
            root.join("crates/mpf-acledit-runtime")
                .join(definition(options.target)),
        )
        .arg(artifacts.join(format!("build/{triple}/release/libmpf_acledit_runtime.a")))
        .args(["-lkernel32", "-lucrtbase"]);
    Ok([
        ("build Rust acledit runtime", rust),
        ("link acledit.dll", linker),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;
    use std::ffi::OsStr;

    fn args(command: &Command) -> Vec<String> {
        command
            .get_args()
            .map(|arg| arg.to_str().unwrap().to_owned())
            .collect()
    }

    fn env_value<'a>(command: &'a Command, name: &str) -> Option<&'a OsStr> {
        command
            .get_envs()
            .find(|(key, _)| *key == OsStr::new(name))
            .and_then(|(_, value)| value)
    }

    #[test]
    fn parses_targets_and_requires_explicit_i686_for_core_rebuild() {
        assert_eq!(parse_options(&[]).unwrap(), BuildOptions::default());
        assert_eq!(
            parse_options(&["--target", "x86_64-pc-windows-gnu"]).unwrap(),
            BuildOptions::default()
        );
        for options in [
            vec!["--target", "i686-pc-windows-gnu", "--build-std"],
            vec!["--build-std", "--target", "i686-pc-windows-gnu"],
        ] {
            assert_eq!(
                parse_options(&options).unwrap(),
                BuildOptions {
                    target: Target::I686,
                    build_std: true
                }
            );
        }
        assert_eq!(
            parse_options(&["--target", "i686-pc-windows-gnu"]).unwrap(),
            BuildOptions {
                target: Target::I686,
                build_std: false
            }
        );
        for options in [
            vec!["--build-std"],
            vec!["--target", "x86_64-pc-windows-gnu", "--build-std"],
            vec!["--target"],
            vec!["--target", "aarch64-pc-windows-msvc"],
            vec![
                "--target",
                "i686-pc-windows-gnu",
                "--target",
                "i686-pc-windows-gnu",
            ],
            vec![
                "--target",
                "i686-pc-windows-gnu",
                "--build-std",
                "--build-std",
            ],
            vec!["--help"],
            vec!["extra"],
        ] {
            assert!(parse_options(&options).is_err(), "{options:?}");
        }
        assert!(parse_options(&["--target", "unsupported"])
            .unwrap_err()
            .contains("unsupported acledit-dll target"));
        assert!(parse_options(&["--unknown"])
            .unwrap_err()
            .contains("acledit-dll option"));
    }

    #[test]
    fn x64_archive_is_isolated_offline_and_uses_direct_installed_tools() {
        let root = Path::new("/workspace with spaces");
        let steps = build_steps(
            root,
            "cargo",
            Path::new("/installed rust"),
            BuildOptions::default(),
        )
        .unwrap();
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
                "x86_64-pc-windows-gnu",
                "--manifest-path",
                "/workspace with spaces/target/acledit-runtime/package/Cargo.toml",
                "--target-dir",
                "/workspace with spaces/target/acledit-runtime/build",
            ]
        );
        assert_eq!(
            env_value(&steps[0].1, "RUSTC"),
            Some(OsStr::new("/installed rust/bin/rustc"))
        );
        assert!(steps[0]
            .1
            .get_envs()
            .any(|(key, value)| key == "RUSTC_BOOTSTRAP" && value.is_none()));
        let custom = build_steps(
            root,
            "custom-cargo",
            Path::new("/rust"),
            BuildOptions::default(),
        )
        .unwrap();
        assert_eq!(args(&custom[0].1)[2], "custom-cargo");
    }

    #[test]
    fn native_links_use_only_runtime_defs_kernel32_and_ucrt() {
        let root = Path::new("/workspace with spaces");
        for (target, suffix, compiler, flags, def, triple) in [
            (
                Target::X86_64,
                "",
                "x86_64-w64-mingw32-gcc",
                "-Wl,--entry,mpf_acledit_entry,--exclude-all-symbols,--no-insert-timestamp",
                "acledit.def",
                "x86_64-pc-windows-gnu",
            ),
            (
                Target::I686,
                "/i686",
                "i686-w64-mingw32-gcc",
                "-Wl,--entry,_mpf_acledit_entry@12,--exclude-all-symbols,--disable-stdcall-fixup,--no-insert-timestamp",
                "acledit-i686.def",
                "i686-pc-windows-gnu",
            ),
        ] {
            let steps = build_steps(
                root,
                "cargo",
                Path::new("/rust"),
                BuildOptions {
                    target,
                    build_std: false,
                },
            )
            .unwrap();
            let artifacts = format!("/workspace with spaces/target/acledit-runtime{suffix}");
            assert_eq!(
                args(&steps[1].1),
                [
                    "--kill-after=5s".into(),
                    "60s".into(),
                    compiler.into(),
                    "-shared".into(),
                    "-nostdlib".into(),
                    flags.into(),
                    "-o".into(),
                    format!("{artifacts}/acledit.dll"),
                    format!("/workspace with spaces/crates/mpf-acledit-runtime/{def}"),
                    format!("{artifacts}/build/{triple}/release/libmpf_acledit_runtime.a"),
                    "-lkernel32".into(),
                    "-lucrtbase".into(),
                ]
            );
            assert!(
                !steps
                    .iter()
                    .flat_map(|(_, command)| args(command))
                    .any(|arg| arg.contains("kernelbase")
                        || arg.contains("lz")
                        || arg.contains("dlltool"))
            );
        }
    }

    #[test]
    fn i686_archive_lanes_share_the_isolated_offline_core_builder() {
        let root = Path::new("/workspace with spaces");
        for build_std in [false, true] {
            let steps = build_steps(
                root,
                "cargo",
                Path::new("/installed rust"),
                BuildOptions {
                    target: Target::I686,
                    build_std,
                },
            )
            .unwrap();
            let rust = &steps[0].1;
            let arguments = args(rust);
            assert_eq!(arguments[2], "/installed rust/bin/cargo");
            let build_index = arguments.iter().position(|arg| arg == "build").unwrap();
            assert_eq!(
                &arguments[build_index..],
                [
                    "build",
                    "--offline",
                    "--release",
                    "--lib",
                    "--target",
                    "i686-pc-windows-gnu",
                    "--manifest-path",
                    "/workspace with spaces/target/acledit-runtime/i686/package/Cargo.toml",
                    "--target-dir",
                    "/workspace with spaces/target/acledit-runtime/i686/build",
                ]
            );
            assert_eq!(
                env_value(rust, "RUSTC"),
                Some(OsStr::new("/installed rust/bin/rustc"))
            );
            assert_eq!(
                env_value(rust, "RUSTC_BOOTSTRAP"),
                build_std.then_some(OsStr::new("1"))
            );
            assert_eq!(
                arguments.iter().any(|arg| arg == "build-std=core"),
                build_std
            );
            assert_eq!(arguments.iter().any(|arg| arg == "source.installed-rust-vendor.directory=\"/installed rust/lib/rustlib/src/rust/library/vendor\""), build_std);
            assert!(!arguments.iter().any(|arg| arg == "--locked" || arg == "-p"));
            assert_eq!(env_value(&steps[1].1, "RUSTC_BOOTSTRAP"), None);
        }
    }

    #[test]
    fn all_processes_are_bounded_with_local_temporaries_and_cargo_home() {
        let root = Path::new("/workspace with spaces");
        for options in [
            BuildOptions::default(),
            BuildOptions {
                target: Target::I686,
                build_std: false,
            },
            BuildOptions {
                target: Target::I686,
                build_std: true,
            },
        ] {
            let artifacts = RUNTIME.artifacts(root, options.target);
            let probe = sysroot_command(root, options.target);
            assert_eq!(
                args(&probe),
                ["--kill-after=5s", "10s", "rustc", "--print", "sysroot"]
            );
            let steps = build_steps(root, "cargo", Path::new("/rust"), options).unwrap();
            for command in std::iter::once(&probe).chain(steps.iter().map(|(_, command)| command)) {
                assert_eq!(command.get_program(), "/usr/bin/timeout");
                assert_eq!(command.get_current_dir(), Some(root));
                assert_eq!(args(command)[0], "--kill-after=5s");
                assert_eq!(
                    env_value(command, "RUSTUP_AUTO_INSTALL"),
                    Some(OsStr::new("0"))
                );
                for variable in ["TMPDIR", "TMP", "TEMP"] {
                    assert_eq!(
                        env_value(command, variable),
                        Some(artifacts.join("tmp").as_os_str())
                    );
                }
            }
            for command in [&probe, &steps[0].1] {
                assert_eq!(
                    env_value(command, "CARGO_HOME"),
                    Some(artifacts.join("cargo-home").as_os_str())
                );
            }
            assert_eq!(args(&steps[0].1)[1], "300s");
            assert_eq!(args(&steps[1].1)[1], "60s");
        }
    }

    #[test]
    fn standalone_manifests_point_to_real_source_without_copying_or_inheritance() {
        let tmp = TempDir::new();
        let runtime = tmp.0.join("crates/mpf-acledit-runtime/src");
        fs::create_dir_all(&runtime).unwrap();
        fs::write(runtime.join("lib.rs"), "#![no_std]").unwrap();
        for (target, source) in [
            (
                Target::X86_64,
                "../../../crates/mpf-acledit-runtime/src/lib.rs",
            ),
            (
                Target::I686,
                "../../../../crates/mpf-acledit-runtime/src/lib.rs",
            ),
        ] {
            let manifest = RUNTIME.manifest(target);
            assert!(manifest.contains("[workspace]"));
            assert!(manifest.contains("name = \"mpf-acledit-runtime\""));
            assert!(manifest.contains("name = \"mpf_acledit_runtime\""));
            assert!(manifest.contains("edition = \"2021\""));
            assert!(manifest.contains("crate-type = [\"staticlib\"]"));
            assert!(manifest.contains("[profile.release]\ndebug = true\npanic = \"abort\""));
            assert!(!manifest.contains("workspace = true"));
            assert!(manifest.contains(source));
            let package = RUNTIME.artifacts(&tmp.0, target).join("package");
            fs::create_dir_all(&package).unwrap();
            assert_eq!(
                fs::canonicalize(package.join(source)).unwrap(),
                fs::canonicalize(runtime.join("lib.rs")).unwrap()
            );
            assert!(!package.join("src").exists());
        }
    }

    #[test]
    fn invalid_options_and_missing_runtime_inputs_fail_before_spawning() {
        let tmp = TempDir::new();
        let invalid = BuildOptions {
            target: Target::X86_64,
            build_std: true,
        };
        assert!(build_with_options(&tmp.0, "must-not-run", invalid)
            .unwrap_err()
            .contains("only supported"));
        assert!(build_steps(&tmp.0, "must-not-run", Path::new("/unused"), invalid).is_err());
        let runtime = tmp.0.join("crates/mpf-acledit-runtime");
        fs::create_dir_all(runtime.join("src")).unwrap();
        for name in ["Cargo.toml", "src/lib.rs", "acledit.def"] {
            let error =
                build_with_options(&tmp.0, "must-not-run", BuildOptions::default()).unwrap_err();
            assert!(error.contains("missing acledit runtime input"), "{error}");
            assert!(error.contains(name), "{error}");
            fs::write(runtime.join(name), "").unwrap();
        }
        let error = build_with_options(
            &tmp.0,
            "must-not-run",
            BuildOptions {
                target: Target::I686,
                build_std: false,
            },
        )
        .unwrap_err();
        assert!(error.contains("acledit-i686.def"));
        assert!(!tmp.0.join("target").exists());
    }
}
