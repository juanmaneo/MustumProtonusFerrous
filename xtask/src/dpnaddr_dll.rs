use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, MetadataExt};

use crate::version_dll::{parse_runtime_options, run_step, Runtime};
pub use crate::version_dll::{BuildOptions, Target};

const RUNTIME: Runtime = Runtime { name: "dpnaddr" };
const TOOL_PATH: &str = "/usr/local/bin:/usr/bin:/bin";
static NEXT_BUILD: AtomicU64 = AtomicU64::new(0);

pub fn parse_options(args: &[&str]) -> Result<BuildOptions, String> {
    let options = parse_runtime_options(args, "dpnaddr-dll")?;
    validate(options)?;
    Ok(options)
}

fn validate(options: BuildOptions) -> Result<(), String> {
    if options.build_std {
        return Err("dpnaddr-dll has no Rust DLL code; --build-std is not applicable".into());
    }
    Ok(())
}

/// Builds the data-only forwarder offline, without a compiler runtime or imports.
pub fn build_with_options(root: &Path, options: BuildOptions) -> Result<PathBuf, String> {
    validate(options)?;
    let runtime = root.join("crates/mpf-dpnaddr-runtime");
    for name in ["dpnaddr.def", "dpnaddr.rc"] {
        let path = runtime.join(name);
        if !path.is_file() {
            return Err(format!("missing dpnaddr runtime input: {}", path.display()));
        }
    }
    let artifacts = prepare_lane(root, options.target)?;
    let dll = artifacts.join("dpnaddr.dll");
    check_file(&dll, true)?;
    let stage = BuildDir::new(&artifacts)?;
    for directory in ["home", "tmp", "xdg"] {
        create_private_dir(&stage.path.join(directory)).map_err(|error| {
            format!(
                "cannot create {directory} in {}: {error}",
                stage.path.display()
            )
        })?;
    }

    let [(resource_name, mut resource), (link_name, mut link)] =
        build_steps(root, options.target, &stage.path);
    println!("== {resource_name}");
    run_step(resource_name, &mut resource)?;
    let res = stage.path.join("dpnaddr.res");
    check_file(&res, false)?;
    let mut bytes =
        fs::read(&res).map_err(|error| format!("cannot read {}: {error}", res.display()))?;
    normalize_resource(&mut bytes)?;
    let normalized = stage.path.join("normalized.res");
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&normalized)
        .map_err(|error| format!("cannot create {}: {error}", normalized.display()))?;
    file.write_all(&bytes)
        .map_err(|error| format!("cannot write {}: {error}", normalized.display()))?;
    drop(file);
    println!("== {link_name}");
    run_step(link_name, &mut link)?;

    let pending = stage.path.join("dpnaddr.dll");
    check_file(&pending, false)?;
    // Reject unsafe destinations even though rename itself does not follow a final symlink.
    check_file(&dll, true)?;
    fs::rename(&pending, &dll).map_err(|error| {
        format!(
            "cannot install {} as {}: {error}",
            pending.display(),
            dll.display()
        )
    })?;
    Ok(dll)
}

fn ensure_directory(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => match fs::create_dir(path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(format!("cannot create {}: {error}", path.display())),
        },
        Err(error) => return Err(format!("cannot inspect {}: {error}", path.display())),
        Ok(_) => {}
    }
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("cannot inspect {}: {error}", path.display()))?;
    if !metadata.file_type().is_dir() {
        return Err(format!(
            "not a real directory (symlinks are forbidden): {}",
            path.display()
        ));
    }
    Ok(())
}

fn prepare_lane(root: &Path, target: Target) -> Result<PathBuf, String> {
    ensure_directory(&root.join("target"))?;
    ensure_directory(&root.join("target/dpnaddr-runtime"))?;
    let artifacts = RUNTIME.artifacts(root, target);
    if target == Target::I686 {
        ensure_directory(&artifacts)?;
    }
    Ok(artifacts)
}

fn check_file(path: &Path, allow_missing: bool) -> Result<(), String> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if allow_missing && error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("cannot inspect {}: {error}", path.display())),
    };
    if !metadata.file_type().is_file() {
        return Err(format!(
            "not a regular file (symlinks are forbidden): {}",
            path.display()
        ));
    }
    #[cfg(unix)]
    if metadata.nlink() != 1 {
        return Err(format!("hard-linked file is forbidden: {}", path.display()));
    }
    #[cfg(not(unix))]
    return Err("dpnaddr-dll requires Unix hard-link checks".into());
    #[cfg(unix)]
    Ok(())
}

fn create_private_dir(path: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    builder.mode(0o700);
    builder.create(path)
}

struct BuildDir {
    path: PathBuf,
}

impl BuildDir {
    fn new(artifacts: &Path) -> Result<Self, String> {
        for _ in 0..128 {
            let id = NEXT_BUILD.fetch_add(1, Ordering::Relaxed);
            let path = artifacts.join(format!(".dpnaddr-build-{}-{id}", std::process::id()));
            match create_private_dir(&path) {
                Ok(()) => return Ok(Self { path }),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(format!("cannot create {}: {error}", path.display())),
            }
        }
        Err(format!(
            "cannot allocate a fresh build directory in {}",
            artifacts.display()
        ))
    }
}

impl Drop for BuildDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

// windres uses wType=1 for the three value-less version container blocks;
// Wine's wrc uses 0. Match the Wine resource without changing any string data.
fn normalize_resource(bytes: &mut [u8]) -> Result<(), String> {
    let invalid = || "unexpected dpnaddr.res version resource layout".to_owned();
    let u32_at = |offset: usize| -> Option<u32> {
        Some(u32::from_le_bytes(
            bytes.get(offset..offset + 4)?.try_into().ok()?,
        ))
    };
    let size = u32_at(32).ok_or_else(invalid)? as usize;
    if u32_at(0) != Some(0)
        || u32_at(4) != Some(32)
        || u32_at(36) != Some(32)
        || bytes.get(40..48) != Some(&[0xff, 0xff, 16, 0, 0xff, 0xff, 1, 0])
        || bytes.get(54..56) != Some(&[0, 0])
        || !(6..=u16::MAX as usize).contains(&size)
        || 64usize.checked_add(size) != Some(bytes.len())
        || bytes.get(64..66) != Some(&(size as u16).to_le_bytes())
    {
        return Err(invalid());
    }
    let data = &mut bytes[64..];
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

fn option_path(prefix: &str, path: &Path) -> OsString {
    let mut option = OsString::from(prefix);
    option.push(path);
    option
}

fn bounded(root: &Path, stage: &Path, program: &str) -> Command {
    let mut command = Command::new("/usr/bin/timeout");
    command
        .env_clear()
        .args(["--kill-after=5s", "60s", program])
        .current_dir(root)
        .env("PATH", TOOL_PATH)
        .env("HOME", stage.join("home"))
        .env("TMPDIR", stage.join("tmp"))
        .env("TMP", stage.join("tmp"))
        .env("TEMP", stage.join("tmp"))
        .env("XDG_CONFIG_HOME", stage.join("xdg"))
        .env("XDG_CACHE_HOME", stage.join("xdg"))
        .env("XDG_DATA_HOME", stage.join("xdg"))
        .env("XDG_STATE_HOME", stage.join("xdg"))
        .env("XDG_RUNTIME_DIR", stage.join("xdg"))
        .env("LC_ALL", "C");
    command
}

fn build_steps(root: &Path, target: Target, stage: &Path) -> [(&'static str, Command); 2] {
    let runtime = root.join("crates/mpf-dpnaddr-runtime");
    let (windres, machine) = match target {
        Target::X86_64 => ("x86_64-w64-mingw32-windres", "/machine:x64"),
        Target::I686 => ("i686-w64-mingw32-windres", "/machine:x86"),
    };
    let mut resource = bounded(root, stage, windres);
    resource
        .args(["--input-format=rc", "--output-format=res", "-i"])
        .arg(runtime.join("dpnaddr.rc"))
        .arg("-o")
        .arg(stage.join("dpnaddr.res"));
    let mut link = bounded(root, stage, "lld-link");
    link.args([
        "/dll",
        "/noentry",
        "/nodefaultlib",
        "/lldignoreenv",
        "/timestamp:0",
        "/subsystem:console",
        machine,
    ]);
    if target == Target::I686 {
        link.arg("/safeseh:no");
    }
    link.arg(option_path("/out:", &stage.join("dpnaddr.dll")))
        .arg(option_path("/implib:", &stage.join("dpnaddr.lib")))
        .arg(option_path("/def:", &runtime.join("dpnaddr.def")))
        .arg(stage.join("normalized.res"));
    [
        ("compile dpnaddr version resource", resource),
        ("link dpnaddr.dll", link),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    use std::os::unix::fs::symlink;

    struct TestRoot(BuildDir);

    impl TestRoot {
        fn new() -> Self {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
            let target = root.join("target");
            ensure_directory(&target).unwrap();
            let fixture = Self(BuildDir::new(&target).unwrap());
            let runtime = fixture.path().join("crates/mpf-dpnaddr-runtime");
            fs::create_dir_all(&runtime).unwrap();
            for file in ["dpnaddr.def", "dpnaddr.rc"] {
                fs::write(runtime.join(file), "fixture").unwrap();
            }
            fixture
        }

        fn path(&self) -> &Path {
            &self.0.path
        }
    }

    #[test]
    fn target_options_exclude_unnecessary_rust_builds() {
        assert_eq!(parse_options(&[]).unwrap(), BuildOptions::default());
        assert_eq!(
            parse_options(&["--target", "i686-pc-windows-gnu"])
                .unwrap()
                .target,
            Target::I686
        );
        assert!(parse_options(&["--target", "i686-pc-windows-gnu", "--build-std"]).is_err());
        assert!(parse_options(&["--target", "unknown"]).is_err());
        assert!(parse_options(&[
            "--target",
            "i686-pc-windows-gnu",
            "--target",
            "i686-pc-windows-gnu"
        ])
        .is_err());
    }

    #[test]
    fn both_lanes_link_only_the_definition_and_resource() {
        let root = Path::new("/workspace with spaces");
        let stage = Path::new("/workspace with spaces/target/dpnaddr-runtime/.fresh-build");
        for (target, machine) in [
            (Target::X86_64, "/machine:x64"),
            (Target::I686, "/machine:x86"),
        ] {
            let steps = build_steps(root, target, stage);
            let link = &steps[1].1;
            let args: Vec<_> = link
                .get_args()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect();
            assert_eq!(&args[..3], ["--kill-after=5s", "60s", "lld-link"]);
            for expected in [
                "/dll",
                "/noentry",
                "/nodefaultlib",
                "/lldignoreenv",
                machine,
            ] {
                assert!(args.iter().any(|arg| arg == expected));
            }
            assert!(args.contains(
                &"/out:/workspace with spaces/target/dpnaddr-runtime/.fresh-build/dpnaddr.dll"
                    .into()
            ));
            assert!(args.contains(
                &"/def:/workspace with spaces/crates/mpf-dpnaddr-runtime/dpnaddr.def".into()
            ));
            assert!(args.contains(
                &"/workspace with spaces/target/dpnaddr-runtime/.fresh-build/normalized.res".into()
            ));
            assert_eq!(args.contains(&"/safeseh:no".into()), target == Target::I686);
            assert_eq!(link.get_current_dir(), Some(root));
        }
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinks_in_each_lane_ancestor() {
        for component in [
            "target",
            "target/dpnaddr-runtime",
            "target/dpnaddr-runtime/i686",
        ] {
            let fixture = TestRoot::new();
            let root = fixture.path();
            let outside = root.join("outside");
            fs::create_dir(&outside).unwrap();
            let link = root.join(component);
            fs::create_dir_all(link.parent().unwrap()).unwrap();
            symlink(&outside, &link).unwrap();
            let error = build_with_options(
                root,
                BuildOptions {
                    target: Target::I686,
                    build_std: false,
                },
            )
            .unwrap_err();
            assert!(error.contains("symlinks are forbidden"), "{error}");
            assert!(fs::read_dir(&outside).unwrap().next().is_none());
        }
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_and_hardlink_destinations_without_touching_them() {
        for target in [Target::X86_64, Target::I686] {
            for hardlink in [false, true] {
                let fixture = TestRoot::new();
                let root = fixture.path();
                let lane = prepare_lane(root, target).unwrap();
                let sentinel = root.join("sentinel");
                fs::write(&sentinel, b"unchanged").unwrap();
                let destination = lane.join("dpnaddr.dll");
                if hardlink {
                    fs::hard_link(&sentinel, &destination).unwrap();
                } else {
                    symlink(&sentinel, &destination).unwrap();
                }
                let error = build_with_options(
                    root,
                    BuildOptions {
                        target,
                        build_std: false,
                    },
                )
                .unwrap_err();
                assert!(
                    error.contains(if hardlink {
                        "hard-linked"
                    } else {
                        "symlinks are forbidden"
                    }),
                    "{error}"
                );
                assert_eq!(fs::read(&sentinel).unwrap(), b"unchanged");
                assert!(fs::symlink_metadata(&destination).is_ok());
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn fresh_stages_do_not_use_poisoned_legacy_intermediates() {
        let fixture = TestRoot::new();
        let lane = prepare_lane(fixture.path(), Target::X86_64).unwrap();
        let sentinel = fixture.path().join("sentinel");
        fs::write(&sentinel, b"unchanged").unwrap();
        fs::hard_link(&sentinel, lane.join("dpnaddr.res")).unwrap();
        symlink(fixture.path(), lane.join("pending")).unwrap();
        let first = BuildDir::new(&lane).unwrap();
        let second = BuildDir::new(&lane).unwrap();
        assert_ne!(first.path, second.path);
        let steps = build_steps(fixture.path(), Target::X86_64, &first.path);
        for (_, command) in &steps {
            for arg in command.get_args() {
                assert_ne!(arg, lane.join("dpnaddr.res").as_os_str());
                assert_ne!(arg, lane.join("pending").as_os_str());
            }
        }
        assert_eq!(fs::read(&sentinel).unwrap(), b"unchanged");
    }

    #[cfg(unix)]
    #[test]
    fn subprocess_environment_is_isolated() {
        const MARKER: &str = "DPNA_ENV_TEST_CHILD";
        if std::env::var_os(MARKER).is_some() {
            let fixture = TestRoot::new();
            let stage = fixture.path();
            let output = bounded(stage, stage, "/usr/bin/env").output().unwrap();
            assert!(output.status.success());
            let actual = String::from_utf8(output.stdout).unwrap();
            let mut vars = std::collections::BTreeMap::new();
            for line in actual.lines() {
                let (name, value) = line.split_once('=').unwrap();
                vars.insert(name.to_owned(), value.to_owned());
            }
            let mut expected = std::collections::BTreeMap::new();
            expected.insert("PATH".to_owned(), TOOL_PATH.to_owned());
            expected.insert("LC_ALL".to_owned(), "C".to_owned());
            for (name, dir) in [
                ("HOME", "home"),
                ("TMPDIR", "tmp"),
                ("TMP", "tmp"),
                ("TEMP", "tmp"),
                ("XDG_CONFIG_HOME", "xdg"),
                ("XDG_CACHE_HOME", "xdg"),
                ("XDG_DATA_HOME", "xdg"),
                ("XDG_STATE_HOME", "xdg"),
                ("XDG_RUNTIME_DIR", "xdg"),
            ] {
                expected.insert(
                    name.to_owned(),
                    stage.join(dir).to_str().unwrap().to_owned(),
                );
            }
            assert_eq!(vars, expected);
        } else {
            let mut child = Command::new(std::env::current_exe().unwrap());
            child
                .args([
                    "--exact",
                    "dpnaddr_dll::tests::subprocess_environment_is_isolated",
                    "--nocapture",
                ])
                .env(MARKER, "1");
            for variable in [
                "PATH",
                "HOME",
                "TMPDIR",
                "XDG_CONFIG_HOME",
                "GCC_EXEC_PREFIX",
                "COMPILER_PATH",
                "CPATH",
                "C_INCLUDE_PATH",
                "LIBRARY_PATH",
                "LD_LIBRARY_PATH",
                "LD_PRELOAD",
                "RUSTFLAGS",
            ] {
                child.env(variable, "/poisoned-environment");
            }
            let output = child.output().unwrap();
            assert!(
                output.status.success(),
                "child failed: {}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }

    #[test]
    fn normalizes_only_version_container_types() {
        let mut bytes = vec![0u8; 64];
        bytes[4..8].copy_from_slice(&32u32.to_le_bytes());
        bytes[36..40].copy_from_slice(&32u32.to_le_bytes());
        bytes[40..48].copy_from_slice(&[0xff, 0xff, 16, 0, 0xff, 0xff, 1, 0]);
        let mut offsets = Vec::new();
        bytes.extend_from_slice(&[0; 6]);
        for key in ["StringFileInfo", "040904B0", "VarFileInfo"] {
            let encoded: Vec<u8> = key
                .encode_utf16()
                .chain([0])
                .flat_map(u16::to_le_bytes)
                .collect();
            let length = (6 + encoded.len()) as u16;
            bytes.extend_from_slice(&length.to_le_bytes());
            bytes.extend_from_slice(&[0, 0, 1, 0]);
            offsets.push(bytes.len() - 2);
            bytes.extend_from_slice(&encoded);
        }
        let size = bytes.len() - 64;
        bytes[32..36].copy_from_slice(&(size as u32).to_le_bytes());
        bytes[64..66].copy_from_slice(&(size as u16).to_le_bytes());
        let mut expected = bytes.clone();
        for offset in offsets {
            expected[offset..offset + 2].copy_from_slice(&[0, 0]);
        }
        normalize_resource(&mut bytes).unwrap();
        assert_eq!(bytes, expected);
    }

    #[test]
    fn rejects_unexpected_resource_layout() {
        assert!(normalize_resource(&mut []).is_err());
        assert!(normalize_resource(&mut [0; 64]).is_err());
    }
}
