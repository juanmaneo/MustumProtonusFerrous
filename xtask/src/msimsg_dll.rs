use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::version_dll::{parse_runtime_options, run_step, Runtime};
pub use crate::version_dll::{BuildOptions, Target};
use crate::vga_dll::{
    bounded, check_file, ensure_directory, option_path, pe_checksum, prepare_stage, u16_at, u32_at,
    write_new, BuildDir,
};

type Result<T> = std::result::Result<T, String>;
const RUNTIME: Runtime = Runtime { name: "msimsg" };
const PROMPT: &str = "You must simulate a Windows reboot to complete the installation of [2]. Click Yes to do this now or No if you want to restart later.";
const PAYLOAD_SIZE: usize = 268;
// lld aligns the resource leaf to 16 bytes and the directory size to 8 bytes.
const RESOURCE_DATA: usize = 96;
const RESOURCE_SIZE: usize = (RESOURCE_DATA + PAYLOAD_SIZE + 7) & !7;

pub fn parse_options(args: &[&str]) -> Result<BuildOptions> {
    let options = parse_runtime_options(args, "msimsg-dll")?;
    validate_options(options)?;
    Ok(options)
}

fn validate_options(options: BuildOptions) -> Result<()> {
    if options.build_std {
        return Err("msimsg-dll has no Rust DLL code; --build-std is not applicable".into());
    }
    Ok(())
}

/// Builds a source-owned resource DLL without CRT or Windows Rust libraries.
/// The shared VGA sandbox bounds every tool and permits writes only in target/.
pub fn build_with_options(root: &Path, options: BuildOptions) -> Result<PathBuf> {
    validate_options(options)?;
    let root = root
        .canonicalize()
        .map_err(|error| format!("cannot resolve {}: {error}", root.display()))?;
    check_input(&root)?;
    let artifacts = prepare_lane(&root, options.target)?;
    let dll = artifacts.join("msimsg.dll");
    check_file(&dll, true)?;
    let stage = BuildDir::new_named(&artifacts, "msimsg")?;
    prepare_stage(&stage.path)?;
    let [(resource_name, mut resource), (link_name, mut link)] =
        build_steps(&root, options.target, &stage.path);
    println!("== {resource_name}");
    run_step(resource_name, &mut resource)?;
    let res = read_output(&stage.path.join("msimsg.res"))?;
    validate_resource(&res)?;
    println!("== {link_name}");
    run_step(link_name, &mut link)?;
    let mut image = read_output(&stage.path.join("linked.dll"))?;
    normalize_image(&mut image, options.target)?;
    let pending = stage.path.join("msimsg.dll");
    write_new(&pending, &image)?;
    check_file(&pending, false)?;
    check_file(&dll, true)?;
    fs::rename(&pending, &dll)
        .map_err(|error| format!("cannot install {}: {error}", dll.display()))?;
    Ok(dll)
}

fn check_input(root: &Path) -> Result<()> {
    for directory in [root.join("crates"), root.join("crates/mpf-msimsg-runtime")] {
        if !fs::symlink_metadata(&directory)
            .map_err(|error| format!("cannot inspect {}: {error}", directory.display()))?
            .file_type()
            .is_dir()
        {
            return Err(format!(
                "not a real input directory (symlinks are forbidden): {}",
                directory.display()
            ));
        }
    }
    check_file(&root.join("crates/mpf-msimsg-runtime/msimsg.rc"), false)
}

fn prepare_lane(root: &Path, target: Target) -> Result<PathBuf> {
    ensure_directory(&root.join("target"))?;
    ensure_directory(&root.join("target/msimsg-runtime"))?;
    let lane = RUNTIME.artifacts(root, target);
    if target == Target::I686 {
        ensure_directory(&lane)?;
    }
    Ok(lane)
}

fn read_output(path: &Path) -> Result<Vec<u8>> {
    check_file(path, false)?;
    if fs::metadata(path)
        .map_err(|error| format!("cannot stat {}: {error}", path.display()))?
        .len()
        > 1024 * 1024
    {
        return Err(format!(
            "unexpectedly large msimsg output: {}",
            path.display()
        ));
    }
    fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))
}

fn payload() -> Vec<u8> {
    PROMPT
        .encode_utf16()
        .chain([0, 0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

fn resource_error() -> String {
    "unexpected msimsg resource layout (expected sole UTF-16LE 10/1703/0409 leaf, 268 bytes)".into()
}

// A .res null header followed by exactly one ordinal-named RCDATA resource.
// Validate every header field, including padding, before allowing the linker to read it.
fn validate_resource(bytes: &[u8]) -> Result<()> {
    const NULL_HEADER: [u8; 32] = [
        0, 0, 0, 0, 32, 0, 0, 0, 0xff, 0xff, 0, 0, 0xff, 0xff, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0,
    ];
    if bytes.len() != 64 + PAYLOAD_SIZE
        || bytes.get(..32) != Some(&NULL_HEADER)
        || u32_at(bytes, 32) != Some(PAYLOAD_SIZE as u32)
        || u32_at(bytes, 36) != Some(32)
        || bytes.get(40..48) != Some(&[0xff, 0xff, 10, 0, 0xff, 0xff, 0xa7, 6])
        || u32_at(bytes, 48) != Some(0)
        || !matches!(u16_at(bytes, 52), Some(0x30 | 0x1030))
        || u16_at(bytes, 54) != Some(0x0409)
        || u32_at(bytes, 56) != Some(0)
        || u32_at(bytes, 60) != Some(0)
        || bytes.get(64..) != Some(payload().as_slice())
    {
        return Err(resource_error());
    }
    Ok(())
}

fn image_error() -> String {
    "unexpected msimsg PE no-entry DLL/CUI resource image layout".into()
}

// Accept only our single read-only .rsrc section, not an arbitrary PE image.
// The resource tree is checked structurally and the leaf independently against source text.
fn validate_image(bytes: &[u8], target: Target, linked: bool) -> Result<usize> {
    let pe = u32_at(bytes, 60).ok_or_else(image_error)? as usize;
    let opt = pe.checked_add(24).ok_or_else(image_error)?;
    let (machine, magic, opt_size, dirs_offset, flags) = match target {
        Target::X86_64 => (0x8664, 0x20b, 240, 112, 0x2022),
        Target::I686 => (0x14c, 0x10b, 224, 96, 0x2102),
    };
    let dirs = opt.checked_add(dirs_offset).ok_or_else(image_error)?;
    let section = opt.checked_add(opt_size).ok_or_else(image_error)?;
    let header_end = section.checked_add(40).ok_or_else(image_error)?;
    if bytes.len() != 8192
        || header_end > 4096
        || bytes.get(..2) != Some(b"MZ")
        || bytes.get(pe..pe + 4) != Some(b"PE\0\0")
        || u16_at(bytes, pe + 4) != Some(machine)
        || u16_at(bytes, pe + 6) != Some(1)
        || u32_at(bytes, pe + 8) != Some(0)
        || u32_at(bytes, pe + 12) != Some(0)
        || u32_at(bytes, pe + 16) != Some(0)
        || u16_at(bytes, pe + 20) != Some(opt_size as u16)
        || u16_at(bytes, pe + 22) != Some(flags)
        || u16_at(bytes, opt) != Some(magic)
        || u32_at(bytes, opt + 4) != Some(0)
        || u32_at(bytes, opt + 8) != Some(4096)
        || u32_at(bytes, opt + 12) != Some(0)
        || u32_at(bytes, opt + 16) != Some(0)
        || u32_at(bytes, opt + 20) != Some(0)
        || (target == Target::I686 && u32_at(bytes, opt + 24) != Some(0))
        || u32_at(bytes, opt + 32) != Some(4096)
        || u32_at(bytes, opt + 36) != Some(4096)
        || u16_at(bytes, opt + 40) != Some(4)
        || u16_at(bytes, opt + 42) != Some(0)
        || u16_at(bytes, opt + 44) != Some(0)
        || u16_at(bytes, opt + 46) != Some(0)
        || u16_at(bytes, opt + 48) != Some(6)
        || u16_at(bytes, opt + 50) != Some(0)
        || u32_at(bytes, opt + 52) != Some(0)
        || u32_at(bytes, opt + 56) != Some(8192)
        || u32_at(bytes, opt + 60) != Some(4096)
        || u16_at(bytes, opt + 68) != Some(3)
        || u32_at(bytes, dirs - 4) != Some(16)
        || bytes.get(section..section + 8) != Some(b".rsrc\0\0\0")
        || u32_at(bytes, section + 8) != Some(RESOURCE_SIZE as u32)
        || u32_at(bytes, section + 12) != Some(4096)
        || u32_at(bytes, section + 16) != Some(4096)
        || u32_at(bytes, section + 20) != Some(4096)
        || bytes[section + 24..section + 36].iter().any(|b| *b != 0)
        || u32_at(bytes, section + 36) != Some(0x40000040)
        || bytes[header_end..4096].iter().any(|b| *b != 0)
    {
        return Err(image_error());
    }
    for index in 0..16 {
        let expected = if index == 2 {
            (4096, RESOURCE_SIZE as u32)
        } else {
            (0, 0)
        };
        if u32_at(bytes, dirs + index * 8) != Some(expected.0)
            || u32_at(bytes, dirs + index * 8 + 4) != Some(expected.1)
        {
            return Err(image_error());
        }
    }
    let data = &bytes[4096..];
    const TABLE: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0];
    if data[..16] != TABLE
        || data[24..40] != TABLE
        || data[48..64] != TABLE
        || data[16..24] != [10, 0, 0, 0, 24, 0, 0, 0x80]
        || data[40..48] != [0xa7, 6, 0, 0, 48, 0, 0, 0x80]
        || data[64..72] != [9, 4, 0, 0, 72, 0, 0, 0]
        || u32_at(data, 72) != Some((4096 + RESOURCE_DATA) as u32)
        || u32_at(data, 76) != Some(PAYLOAD_SIZE as u32)
        || data[80..RESOURCE_DATA].iter().any(|b| *b != 0)
        || data[RESOURCE_DATA..RESOURCE_DATA + PAYLOAD_SIZE] != payload()
        || data[RESOURCE_DATA + PAYLOAD_SIZE..].iter().any(|b| *b != 0)
    {
        return Err(image_error());
    }
    let expected = if linked {
        0
    } else {
        pe_checksum(bytes, opt + 64)
    };
    if u32_at(bytes, opt + 64) != Some(expected) {
        return Err(image_error());
    }
    Ok(opt)
}

fn normalize_image(bytes: &mut [u8], target: Target) -> Result<()> {
    let opt = validate_image(bytes, target, true)?;
    let checksum = pe_checksum(bytes, opt + 64);
    bytes[opt + 64..opt + 68].copy_from_slice(&checksum.to_le_bytes());
    validate_image(bytes, target, false)?;
    Ok(())
}

fn build_steps(root: &Path, target: Target, stage: &Path) -> [(&'static str, Command); 2] {
    let (windres, machine) = match target {
        Target::X86_64 => ("x86_64-w64-mingw32-windres", "/machine:x64"),
        Target::I686 => ("i686-w64-mingw32-windres", "/machine:x86"),
    };
    let mut resource = bounded(root, stage, windres);
    resource
        .args(["--input-format=rc", "--output-format=res", "-i"])
        .arg(root.join("crates/mpf-msimsg-runtime/msimsg.rc"))
        .arg("-o")
        .arg(stage.join("msimsg.res"));
    let mut link = bounded(root, stage, "lld-link");
    link.args([
        "/dll",
        "/noentry",
        "/nodefaultlib",
        "/lldignoreenv",
        "/timestamp:0",
        "/manifest:no",
        "/subsystem:console,6.0",
        "/osversion:4.0",
        "/filealign:4096",
        machine,
    ]);
    if target == Target::I686 {
        link.arg("/safeseh:no");
    }
    link.arg(option_path("/out:", &stage.join("linked.dll")))
        .arg(option_path("/implib:", &stage.join("msimsg.lib")))
        .arg(stage.join("msimsg.res"));
    [
        ("compile msimsg Unicode raw resource", resource),
        ("link msimsg no-entry resource DLL", link),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;
    #[cfg(unix)]
    use std::os::unix::fs::{symlink, PermissionsExt};

    fn put16(bytes: &mut [u8], offset: usize, value: u16) {
        bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    }
    fn put32(bytes: &mut [u8], offset: usize, value: u32) {
        bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    fn res() -> Vec<u8> {
        let mut bytes = vec![0; 64];
        put32(&mut bytes, 4, 32);
        bytes[8..16].copy_from_slice(&[0xff, 0xff, 0, 0, 0xff, 0xff, 0, 0]);
        put32(&mut bytes, 32, PAYLOAD_SIZE as u32);
        put32(&mut bytes, 36, 32);
        bytes[40..48].copy_from_slice(&[0xff, 0xff, 10, 0, 0xff, 0xff, 0xa7, 6]);
        put16(&mut bytes, 52, 0x1030);
        put16(&mut bytes, 54, 0x0409);
        bytes.extend(payload());
        bytes
    }
    fn image(target: Target) -> Vec<u8> {
        let mut bytes = vec![0; 8192];
        bytes[..2].copy_from_slice(b"MZ");
        put32(&mut bytes, 60, 0x80);
        bytes[0x80..0x84].copy_from_slice(b"PE\0\0");
        let (machine, magic, opt_size, dirs_offset, flags) = match target {
            Target::X86_64 => (0x8664, 0x20b, 240, 112, 0x2022),
            Target::I686 => (0x14c, 0x10b, 224, 96, 0x2102),
        };
        put16(&mut bytes, 0x84, machine);
        put16(&mut bytes, 0x86, 1);
        put16(&mut bytes, 0x94, opt_size as u16);
        put16(&mut bytes, 0x96, flags);
        let opt = 0x98;
        put16(&mut bytes, opt, magic);
        for (offset, value) in [(8, 4096), (32, 4096), (36, 4096), (56, 8192), (60, 4096)] {
            put32(&mut bytes, opt + offset, value);
        }
        put16(&mut bytes, opt + 40, 4);
        put16(&mut bytes, opt + 48, 6);
        put16(&mut bytes, opt + 68, 3);
        let dirs = opt + dirs_offset;
        put32(&mut bytes, dirs - 4, 16);
        put32(&mut bytes, dirs + 16, 4096);
        put32(&mut bytes, dirs + 20, RESOURCE_SIZE as u32);
        let section = opt + opt_size;
        bytes[section..section + 8].copy_from_slice(b".rsrc\0\0\0");
        for (offset, value) in [
            (8, RESOURCE_SIZE as u32),
            (12, 4096),
            (16, 4096),
            (20, 4096),
            (36, 0x40000040),
        ] {
            put32(&mut bytes, section + offset, value);
        }
        for offset in [4096, 4120, 4144] {
            put16(&mut bytes, offset + 14, 1);
        }
        bytes[4112..4120].copy_from_slice(&[10, 0, 0, 0, 24, 0, 0, 0x80]);
        bytes[4136..4144].copy_from_slice(&[0xa7, 6, 0, 0, 48, 0, 0, 0x80]);
        bytes[4160..4168].copy_from_slice(&[9, 4, 0, 0, 72, 0, 0, 0]);
        put32(&mut bytes, 4168, (4096 + RESOURCE_DATA) as u32);
        put32(&mut bytes, 4172, PAYLOAD_SIZE as u32);
        bytes[4096 + RESOURCE_DATA..4096 + RESOURCE_DATA + PAYLOAD_SIZE]
            .copy_from_slice(&payload());
        bytes
    }

    #[test]
    fn options_accept_only_two_targets_and_no_build_std() {
        assert_eq!(parse_options(&[]).unwrap(), BuildOptions::default());
        for (triple, target) in [
            ("x86_64-pc-windows-gnu", Target::X86_64),
            ("i686-pc-windows-gnu", Target::I686),
        ] {
            assert_eq!(
                parse_options(&["--target", triple]).unwrap(),
                BuildOptions {
                    target,
                    build_std: false
                }
            );
            assert!(parse_options(&["--target", triple, "--build-std"]).is_err());
            assert!(validate_options(BuildOptions {
                target,
                build_std: true
            })
            .is_err());
        }
        for args in [
            vec!["--build-std"],
            vec!["--target"],
            vec!["--target", "bad"],
            vec!["extra"],
            vec![
                "--target",
                "i686-pc-windows-gnu",
                "--target",
                "i686-pc-windows-gnu",
            ],
        ] {
            assert!(parse_options(&args).is_err(), "{args:?}");
        }
    }

    #[test]
    fn resource_is_utf16_with_two_nul_words_not_the_old_ansi_model() {
        let expected = payload();
        assert_eq!(expected.len(), PAYLOAD_SIZE);
        assert_eq!(&expected[..8], b"Y\0o\0u\0 \0");
        assert_eq!(&expected[PAYLOAD_SIZE - 6..], b".\0\0\0\0\0");
        assert_eq!(PROMPT.find("[2]"), Some(67));
        validate_resource(&res()).unwrap();
        let mut narrow = res()[..64].to_vec();
        narrow.extend(PROMPT.as_bytes());
        narrow.extend([0, 0]);
        put32(&mut narrow, 32, 134);
        assert!(validate_resource(&narrow).is_err());
    }

    #[test]
    fn corrupt_res_headers_payloads_lengths_and_extra_entries_are_rejected() {
        let valid = res();
        for length in 0..valid.len() {
            assert!(
                validate_resource(&valid[..length]).is_err(),
                "length {length}"
            );
        }
        for offset in 0..valid.len() {
            let mut bytes = valid.clone();
            bytes[offset] ^= 0x80;
            assert!(validate_resource(&bytes).is_err(), "offset {offset}");
        }
        let mut extra = valid.clone();
        extra.extend(&valid[32..]);
        assert!(validate_resource(&extra).is_err());
        let mut alternate = valid;
        put16(&mut alternate, 52, 0x30);
        validate_resource(&alternate).unwrap();
    }

    #[test]
    fn image_normalization_changes_only_checksum_and_keeps_dll_cui_os_versions() {
        for target in [Target::X86_64, Target::I686] {
            let before = image(target);
            let mut bytes = before.clone();
            let opt = validate_image(&bytes, target, true).unwrap();
            normalize_image(&mut bytes, target).unwrap();
            validate_image(&bytes, target, false).unwrap();
            assert_ne!(u32_at(&bytes, opt + 64), Some(0));
            let checksum = pe_checksum(&bytes, opt + 64);
            assert_eq!(u32_at(&bytes, opt + 64), Some(checksum));
            bytes[opt + 64..opt + 68].fill(0);
            assert_eq!(bytes, before);
            assert_ne!(u16_at(&bytes, opt - 2).unwrap() & 0x2000, 0);
            assert_eq!(
                (
                    u16_at(&bytes, opt + 40),
                    u16_at(&bytes, opt + 48),
                    u16_at(&bytes, opt + 68)
                ),
                (Some(4), Some(6), Some(3))
            );
        }
    }

    #[test]
    fn image_corruption_fails_before_rewrite_in_both_architectures() {
        for target in [Target::X86_64, Target::I686] {
            let valid = image(target);
            let opt = 0x98;
            let dirs = opt + if target == Target::X86_64 { 112 } else { 96 };
            let section = opt + if target == Target::X86_64 { 240 } else { 224 };
            let offsets = [
                0,
                60,
                63,
                0x80,
                0x84,
                0x86,
                0x88,
                0x8c,
                0x90,
                0x94,
                0x96,
                opt,
                opt + 4,
                opt + 8,
                opt + 12,
                opt + 16,
                opt + 20,
                opt + 32,
                opt + 36,
                opt + 40,
                opt + 42,
                opt + 44,
                opt + 46,
                opt + 48,
                opt + 50,
                opt + 52,
                opt + 56,
                opt + 60,
                opt + 64,
                opt + 68,
                dirs - 4,
                section,
                section + 8,
                section + 12,
                section + 16,
                section + 20,
                section + 24,
                section + 36,
                section + 39,
                section + 40,
                8191,
            ];
            for offset in offsets
                .into_iter()
                .chain(dirs..dirs + 128)
                .chain(4096..4096 + RESOURCE_SIZE)
            {
                let mut bytes = valid.clone();
                bytes[offset] ^= 0x80;
                let before = bytes.clone();
                assert!(
                    normalize_image(&mut bytes, target).is_err(),
                    "{target:?} offset {offset}"
                );
                assert_eq!(bytes, before);
            }
            for length in 0..valid.len() {
                assert!(
                    validate_image(&valid[..length], target, true).is_err(),
                    "length {length}"
                );
            }
            let mut bytes = valid.clone();
            put32(&mut bytes, 60, u32::MAX);
            assert!(normalize_image(&mut bytes, target).is_err());
            let mut bytes = valid;
            normalize_image(&mut bytes, target).unwrap();
            for offset in [0x96, opt + 40, opt + 42, opt + 48, opt + 50, opt + 68] {
                let mut changed = bytes.clone();
                changed[offset] ^= 1;
                let checksum = pe_checksum(&changed, opt + 64);
                put32(&mut changed, opt + 64, checksum);
                assert!(validate_image(&changed, target, false).is_err());
            }
        }
    }

    #[test]
    fn tool_arguments_are_confined_bounded_resource_only_and_space_safe() {
        let root = Path::new("/workspace with spaces");
        let stage = root.join("target/msimsg-runtime/.fresh-build");
        for (target, machine, windres) in [
            (Target::X86_64, "/machine:x64", "x86_64-w64-mingw32-windres"),
            (Target::I686, "/machine:x86", "i686-w64-mingw32-windres"),
        ] {
            let steps = build_steps(root, target, &stage);
            for (_, command) in &steps {
                assert_eq!(command.get_program(), "/usr/bin/timeout");
                assert_eq!(command.get_current_dir(), Some(root));
                let args: Vec<_> = command.get_args().collect();
                for required in [
                    "--kill-after=5s",
                    "60s",
                    "/usr/bin/bwrap",
                    "--die-with-parent",
                    "--new-session",
                    "--unshare-user",
                    "--disable-userns",
                    "--unshare-pid",
                    "--unshare-net",
                    "--unshare-ipc",
                    "--unshare-uts",
                    "--cap-drop",
                    "ALL",
                ] {
                    assert!(args.contains(&OsStr::new(required)), "{required}");
                }
                assert!(args.windows(3).any(|a| a == ["--ro-bind", "/", "/"]));
                assert!(args.windows(3).any(|a| a[0] == "--bind"
                    && a[1] == root.join("target")
                    && a[2] == root.join("target")));
                assert!(args
                    .windows(3)
                    .any(|a| a[0] == "--ro-bind" && a[1] == stage.join("dev") && a[2] == "/dev"));
                assert!(args
                    .windows(3)
                    .any(|a| a == ["--dev-bind", "/dev/null", "/dev/null"]));
                assert!(!args.windows(3).any(|a| a == ["--ro-bind", "/dev", "/dev"]));
                for (child, mount) in [("tmp", "/tmp"), ("shm", "/dev/shm")] {
                    assert!(args
                        .windows(3)
                        .any(|a| a[0] == "--bind" && a[1] == stage.join(child) && a[2] == mount));
                }
                let env: std::collections::BTreeMap<_, _> = command.get_envs().collect();
                assert_eq!(env.len(), 11);
                assert_eq!(
                    env[OsStr::new("HOME")],
                    Some(stage.join("home").as_os_str())
                );
                assert_eq!(
                    env[OsStr::new("TMPDIR")],
                    Some(stage.join("tmp").as_os_str())
                );
                assert_eq!(env[OsStr::new("LC_ALL")], Some(OsStr::new("C")));
            }
            let resource: Vec<_> = steps[0].1.get_args().collect();
            assert!(resource.contains(&OsStr::new(windres)));
            assert!(
                resource.contains(&root.join("crates/mpf-msimsg-runtime/msimsg.rc").as_os_str())
            );
            let link: Vec<_> = steps[1].1.get_args().collect();
            for required in [
                "/dll",
                "/noentry",
                "/nodefaultlib",
                "/lldignoreenv",
                "/timestamp:0",
                "/manifest:no",
                "/subsystem:console,6.0",
                "/osversion:4.0",
                "/filealign:4096",
                machine,
            ] {
                assert!(link.contains(&OsStr::new(required)), "{required}");
            }
            assert_eq!(
                link.contains(&OsStr::new("/safeseh:no")),
                target == Target::I686
            );
            assert!(link.contains(&option_path("/out:", &stage.join("linked.dll")).as_os_str()));
            assert!(link.contains(&stage.join("msimsg.res").as_os_str()));
            assert!(!link.iter().any(|a| a.to_string_lossy().ends_with(".def")));
        }
    }

    struct TestRoot(BuildDir);
    impl TestRoot {
        fn new() -> Self {
            let target = Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .unwrap()
                .join("target");
            ensure_directory(&target).unwrap();
            let root = Self(BuildDir::new_named(&target, "msimsg-test").unwrap());
            let resource = root.path().join("crates/mpf-msimsg-runtime");
            fs::create_dir_all(&resource).unwrap();
            fs::write(resource.join("msimsg.rc"), "fixture").unwrap();
            root
        }
        fn path(&self) -> &Path {
            &self.0.path
        }
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinks_in_every_destination_and_input_ancestor() {
        for component in [
            "target",
            "target/msimsg-runtime",
            "target/msimsg-runtime/i686",
            "crates",
            "crates/mpf-msimsg-runtime",
        ] {
            let fixture = TestRoot::new();
            let root = fixture.path();
            let outside = root.join("outside");
            fs::create_dir(&outside).unwrap();
            let link = root.join(component);
            if link.exists() {
                fs::remove_dir_all(&link).unwrap();
            }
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
    fn rejects_symlink_hardlink_and_nonregular_files_without_touching_sentinels() {
        for target in [Target::X86_64, Target::I686] {
            for input in [false, true] {
                for kind in ["symlink", "hardlink", "directory"] {
                    let fixture = TestRoot::new();
                    let lane = prepare_lane(fixture.path(), target).unwrap();
                    let sentinel = fixture.path().join("sentinel");
                    fs::write(&sentinel, b"unchanged").unwrap();
                    let file = if input {
                        fixture.path().join("crates/mpf-msimsg-runtime/msimsg.rc")
                    } else {
                        lane.join("msimsg.dll")
                    };
                    if input {
                        fs::remove_file(&file).unwrap();
                    }
                    match kind {
                        "symlink" => symlink(&sentinel, &file).unwrap(),
                        "hardlink" => fs::hard_link(&sentinel, &file).unwrap(),
                        _ => fs::create_dir(&file).unwrap(),
                    }
                    let error = build_with_options(
                        fixture.path(),
                        BuildOptions {
                            target,
                            build_std: false,
                        },
                    )
                    .unwrap_err();
                    assert!(
                        error.contains(if kind == "hardlink" {
                            "hard-linked"
                        } else {
                            "symlinks are forbidden"
                        }),
                        "{error}"
                    );
                    assert_eq!(fs::read(&sentinel).unwrap(), b"unchanged");
                }
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn stages_are_private_fresh_cleaned_and_outputs_are_create_new_and_bounded() {
        let fixture = TestRoot::new();
        let lane = prepare_lane(fixture.path(), Target::X86_64).unwrap();
        let first = BuildDir::new_named(&lane, "msimsg").unwrap();
        let second = BuildDir::new_named(&lane, "msimsg").unwrap();
        assert_ne!(first.path, second.path);
        assert_eq!(
            fs::metadata(&first.path).unwrap().permissions().mode() & 0o777,
            0o700
        );
        prepare_stage(&first.path).unwrap();
        for name in ["home", "tmp", "xdg", "shm", "run", "dev", "dev/shm"] {
            assert_eq!(
                fs::metadata(first.path.join(name))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o700
            );
        }
        let sentinel = fixture.path().join("sentinel");
        fs::write(&sentinel, b"unchanged").unwrap();
        let output = first.path.join("linked.dll");
        symlink(&sentinel, &output).unwrap();
        assert!(write_new(&output, b"bad").is_err());
        assert!(read_output(&output).is_err());
        assert_eq!(fs::read(&sentinel).unwrap(), b"unchanged");
        let large = second.path.join("large");
        fs::File::create(&large)
            .unwrap()
            .set_len(1024 * 1024 + 1)
            .unwrap();
        assert!(read_output(&large)
            .unwrap_err()
            .contains("unexpectedly large"));
        let path = second.path.clone();
        drop(second);
        assert!(!path.exists());
    }

    #[test]
    fn missing_input_and_build_std_fail_before_creating_artifacts() {
        let fixture = TestRoot::new();
        fs::remove_file(fixture.path().join("crates/mpf-msimsg-runtime/msimsg.rc")).unwrap();
        assert!(build_with_options(fixture.path(), BuildOptions::default()).is_err());
        assert!(build_with_options(
            fixture.path(),
            BuildOptions {
                target: Target::I686,
                build_std: true
            }
        )
        .unwrap_err()
        .contains("no Rust DLL code"));
        assert!(!fixture.path().join("target").exists());
    }
}
