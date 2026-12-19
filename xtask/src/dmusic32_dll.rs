use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::version_dll::{
    check_i686_toolchain, installed_sysroot, parse_runtime_options, run_step, Runtime,
};
pub use crate::version_dll::{BuildOptions, Target};

const RUNTIME: Runtime = Runtime { name: "dmusic32" };

pub fn parse_options(args: &[&str]) -> Result<BuildOptions, String> {
    parse_runtime_options(args, "dmusic32-dll")
}

fn definition(target: Target) -> &'static str {
    match target {
        Target::X86_64 => "dmusic32.def",
        Target::I686 => "dmusic32-i686.def",
    }
}

/// Builds dmusic32.dll offline, without installing tools or modifying Rust sources.
pub fn build_with_options(
    root: &Path,
    cargo: &str,
    options: BuildOptions,
) -> Result<PathBuf, String> {
    options.validate()?;
    let runtime = root.join("crates/mpf-dmusic32-runtime");
    for name in [
        "Cargo.toml",
        "src/lib.rs",
        definition(options.target),
        "dmusic32.rc",
    ] {
        let path = runtime.join(name);
        if !path.is_file() {
            return Err(format!(
                "missing dmusic32 runtime input: {}",
                path.display()
            ));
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

    for (index, (name, mut command)) in build_steps(root, cargo, &sysroot, options)?
        .into_iter()
        .enumerate()
    {
        println!("== {name}");
        run_step(name, &mut command)?;
        if index == 1 {
            let input = artifacts.join("dmusic32-resource.o");
            let mut bytes = fs::read(&input)
                .map_err(|error| format!("cannot read {}: {error}", input.display()))?;
            normalize_resource(&mut bytes)?;
            fs::write(&input, bytes)
                .map_err(|error| format!("cannot write {}: {error}", input.display()))?;
        }
    }
    let dll = artifacts.join("dmusic32.dll");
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

// windres emits type 1 for the three valueless containers; Wine's wrc emits 0.
// Validate the single neutral RT_VERSION resource before changing only those fields.
fn normalize_resource(bytes: &mut [u8]) -> Result<(), String> {
    let invalid = || "unexpected dmusic32 resource object layout".to_owned();
    let u32_at = |data: &[u8], offset: usize| -> Option<u32> {
        Some(u32::from_le_bytes(
            data.get(offset..offset + 4)?.try_into().ok()?,
        ))
    };
    // windres emits one .rsrc COFF section, with one neutral RT_VERSION/1 leaf.
    if !matches!(bytes.get(0..2), Some([0x4c, 0x01] | [0x64, 0x86]))
        || bytes.get(2..4) != Some(&[1, 0])
        || bytes.get(16..18) != Some(&[0, 0])
        || bytes.get(20..28) != Some(b".rsrc\0\0\0")
    {
        return Err(invalid());
    }
    let section_size = u32_at(bytes, 36).ok_or_else(invalid)? as usize;
    let section_offset = u32_at(bytes, 40).ok_or_else(invalid)? as usize;
    let section_end = section_offset
        .checked_add(section_size)
        .ok_or_else(invalid)?;
    let section = bytes
        .get_mut(section_offset..section_end)
        .ok_or_else(invalid)?;
    const TABLE: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0];
    if section.get(0..16) != Some(&TABLE)
        || section.get(16..24) != Some(&[16, 0, 0, 0, 24, 0, 0, 0x80])
        || section.get(24..40) != Some(&TABLE)
        || section.get(40..48) != Some(&[1, 0, 0, 0, 48, 0, 0, 0x80])
        || section.get(48..64) != Some(&TABLE)
        || section.get(64..72) != Some(&[0, 0, 0, 0, 72, 0, 0, 0])
        || u32_at(section, 72) != Some(88)
        || section.get(80..88) != Some(&[0; 8])
    {
        return Err(invalid());
    }
    let size = u32_at(section, 76).ok_or_else(invalid)? as usize;
    if !(6..=u16::MAX as usize).contains(&size)
        || section.get(88..90) != Some(&(size as u16).to_le_bytes())
    {
        return Err(invalid());
    }
    let data = section
        .get_mut(88..88usize.checked_add(size).ok_or_else(invalid)?)
        .ok_or_else(invalid)?;
    for key in ["StringFileInfo", "040904B0", "VarFileInfo"] {
        let needle: Vec<u8> = key
            .encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect();
        let matches: Vec<usize> = data
            .windows(needle.len())
            .enumerate()
            .filter_map(|(index, window)| (window == needle).then_some(index))
            .collect();
        let [index] = matches.as_slice() else {
            return Err(invalid());
        };
        let start = index.checked_sub(6).ok_or_else(invalid)?;
        let header = data.get(start..*index).ok_or_else(invalid)?;
        let length = u16::from_le_bytes([header[0], header[1]]) as usize;
        if length < 6 + needle.len() || start + length > data.len() || header[2..6] != [0, 0, 1, 0]
        {
            return Err(invalid());
        }
        data[start + 4..start + 6].copy_from_slice(&[0, 0]);
    }
    Ok(())
}

fn build_steps(
    root: &Path,
    cargo: &str,
    sysroot: &Path,
    options: BuildOptions,
) -> Result<[(&'static str, Command); 3], String> {
    options.validate()?;
    let artifacts = RUNTIME.artifacts(root, options.target);
    let (triple, compiler, windres, entry) = match options.target {
        Target::X86_64 => (
            "x86_64-pc-windows-gnu",
            "x86_64-w64-mingw32-gcc",
            "x86_64-w64-mingw32-windres",
            "mpf_dmusic32_entry",
        ),
        Target::I686 => (
            "i686-pc-windows-gnu",
            "i686-w64-mingw32-gcc",
            "i686-w64-mingw32-windres",
            "_mpf_dmusic32_entry@12",
        ),
    };
    let rust = RUNTIME.rust_command(root, cargo, sysroot, options)?;
    let mut resource = RUNTIME.bounded(root, options.target, Path::new(windres), "60s");
    resource
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", artifacts.join("tmp"))
        .env("TMPDIR", artifacts.join("tmp"))
        .env("TMP", artifacts.join("tmp"))
        .env("TEMP", artifacts.join("tmp"))
        .env("LC_ALL", "C")
        .env("RUSTUP_AUTO_INSTALL", "0");
    resource
        .args(["--input-format=rc", "--output-format=coff", "-i"])
        .arg(root.join("crates/mpf-dmusic32-runtime/dmusic32.rc"))
        .arg("-o")
        .arg(artifacts.join("dmusic32-resource.o"));

    let mut flags = format!("-Wl,--entry,{entry},--exclude-all-symbols");
    if options.target == Target::I686 {
        flags.push_str(",--disable-stdcall-fixup");
    }
    flags.push_str(",--no-insert-timestamp");
    let mut linker = RUNTIME.bounded(root, options.target, Path::new(compiler), "60s");
    linker
        .args(["-shared", "-nostdlib", &flags, "-o"])
        .arg(artifacts.join("dmusic32.dll"))
        .arg(
            root.join("crates/mpf-dmusic32-runtime")
                .join(definition(options.target)),
        )
        .arg(artifacts.join("dmusic32-resource.o"))
        .arg(artifacts.join(format!("build/{triple}/release/libmpf_dmusic32_runtime.a")))
        .args(["-lkernel32", "-lucrtbase"]);
    Ok([
        ("build Rust dmusic32 runtime", rust),
        ("compile dmusic32 version resource", resource),
        ("link dmusic32.dll", linker),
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
            .contains("unsupported dmusic32-dll target"));
        assert!(parse_options(&["--unknown"])
            .unwrap_err()
            .contains("dmusic32-dll option"));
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
                "/workspace with spaces/target/dmusic32-runtime/package/Cargo.toml",
                "--target-dir",
                "/workspace with spaces/target/dmusic32-runtime/build",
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
    fn resource_and_native_link_commands_use_the_correct_target_inputs() {
        let root = Path::new("/workspace with spaces");
        for (target, suffix, compiler, flags, def, triple) in [
            (
                Target::X86_64,
                "",
                "x86_64-w64-mingw32-gcc",
                "-Wl,--entry,mpf_dmusic32_entry,--exclude-all-symbols,--no-insert-timestamp",
                "dmusic32.def",
                "x86_64-pc-windows-gnu",
            ),
            (
                Target::I686,
                "/i686",
                "i686-w64-mingw32-gcc",
                "-Wl,--entry,_mpf_dmusic32_entry@12,--exclude-all-symbols,--disable-stdcall-fixup,--no-insert-timestamp",
                "dmusic32-i686.def",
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
            let artifacts = format!("/workspace with spaces/target/dmusic32-runtime{suffix}");
            let windres = match target {
                Target::X86_64 => "x86_64-w64-mingw32-windres",
                Target::I686 => "i686-w64-mingw32-windres",
            };
            assert_eq!(
                args(&steps[1].1),
                [
                    "--kill-after=5s".to_owned(),
                    "60s".into(),
                    windres.into(),
                    "--input-format=rc".into(),
                    "--output-format=coff".into(),
                    "-i".into(),
                    "/workspace with spaces/crates/mpf-dmusic32-runtime/dmusic32.rc".into(),
                    "-o".into(),
                    format!("{artifacts}/dmusic32-resource.o"),
                ]
            );
            assert_eq!(
                env_value(&steps[1].1, "PATH"),
                Some(OsStr::new("/usr/bin:/bin"))
            );
            assert_eq!(
                args(&steps[2].1),
                [
                    "--kill-after=5s".into(),
                    "60s".into(),
                    compiler.into(),
                    "-shared".into(),
                    "-nostdlib".into(),
                    flags.into(),
                    "-o".into(),
                    format!("{artifacts}/dmusic32.dll"),
                    format!("/workspace with spaces/crates/mpf-dmusic32-runtime/{def}"),
                    format!("{artifacts}/dmusic32-resource.o"),
                    format!("{artifacts}/build/{triple}/release/libmpf_dmusic32_runtime.a"),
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
                    "/workspace with spaces/target/dmusic32-runtime/i686/package/Cargo.toml",
                    "--target-dir",
                    "/workspace with spaces/target/dmusic32-runtime/i686/build",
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
            assert_eq!(env_value(&steps[2].1, "RUSTC_BOOTSTRAP"), None);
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
            for (_, command) in &steps[1..] {
                assert_eq!(args(command)[1], "60s");
            }
        }
    }

    #[test]
    fn standalone_manifests_point_to_real_source_without_copying_or_inheritance() {
        let tmp = TempDir::new();
        let runtime = tmp.0.join("crates/mpf-dmusic32-runtime/src");
        fs::create_dir_all(&runtime).unwrap();
        fs::write(runtime.join("lib.rs"), "#![no_std]").unwrap();
        for (target, source) in [
            (
                Target::X86_64,
                "../../../crates/mpf-dmusic32-runtime/src/lib.rs",
            ),
            (
                Target::I686,
                "../../../../crates/mpf-dmusic32-runtime/src/lib.rs",
            ),
        ] {
            let manifest = RUNTIME.manifest(target);
            assert!(manifest.contains("[workspace]"));
            assert!(manifest.contains("name = \"mpf-dmusic32-runtime\""));
            assert!(manifest.contains("name = \"mpf_dmusic32_runtime\""));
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
    fn normalization_changes_only_windres_container_types_and_rejects_bad_layouts() {
        const SECTION: usize = 60;
        const DATA: usize = SECTION + 88;
        let mut bytes = vec![0u8; DATA + 6];
        bytes[0..4].copy_from_slice(&[0x64, 0x86, 1, 0]);
        bytes[20..28].copy_from_slice(b".rsrc\0\0\0");
        bytes[40..44].copy_from_slice(&(SECTION as u32).to_le_bytes());
        for offset in [14, 38, 62] {
            bytes[SECTION + offset] = 1;
        }
        bytes[SECTION + 16..SECTION + 24].copy_from_slice(&[16, 0, 0, 0, 24, 0, 0, 0x80]);
        bytes[SECTION + 40..SECTION + 48].copy_from_slice(&[1, 0, 0, 0, 48, 0, 0, 0x80]);
        bytes[SECTION + 64..SECTION + 72].copy_from_slice(&[0, 0, 0, 0, 72, 0, 0, 0]);
        bytes[SECTION + 72..SECTION + 76].copy_from_slice(&88u32.to_le_bytes());
        let mut offsets = Vec::new();
        for key in ["StringFileInfo", "040904B0", "VarFileInfo"] {
            let encoded: Vec<u8> = key
                .encode_utf16()
                .chain([0])
                .flat_map(u16::to_le_bytes)
                .collect();
            bytes.extend_from_slice(&((6 + encoded.len()) as u16).to_le_bytes());
            bytes.extend_from_slice(&[0, 0, 1, 0]);
            offsets.push(bytes.len() - 2);
            bytes.extend_from_slice(&encoded);
        }
        let size = bytes.len() - DATA;
        let section_size = bytes.len() - SECTION;
        bytes[36..40].copy_from_slice(&(section_size as u32).to_le_bytes());
        bytes[SECTION + 76..SECTION + 80].copy_from_slice(&(size as u32).to_le_bytes());
        bytes[DATA..DATA + 2].copy_from_slice(&(size as u16).to_le_bytes());
        let mut expected = bytes.clone();
        for offset in offsets {
            expected[offset..offset + 2].copy_from_slice(&[0, 0]);
        }
        normalize_resource(&mut bytes).unwrap();
        assert_eq!(bytes, expected);
        assert!(normalize_resource(&mut bytes).is_err());
        assert!(normalize_resource(&mut []).is_err());
        assert!(normalize_resource(&mut [0; 64]).is_err());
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
        let runtime = tmp.0.join("crates/mpf-dmusic32-runtime");
        fs::create_dir_all(runtime.join("src")).unwrap();
        for name in ["Cargo.toml", "src/lib.rs", "dmusic32.def", "dmusic32.rc"] {
            let error =
                build_with_options(&tmp.0, "must-not-run", BuildOptions::default()).unwrap_err();
            assert!(error.contains("missing dmusic32 runtime input"), "{error}");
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
        assert!(error.contains("dmusic32-i686.def"));
        assert!(!tmp.0.join("target").exists());
    }
}
