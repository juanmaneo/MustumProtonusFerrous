//! Builds Wine 11.22's data-only `apisetschema.dll`: one `.apiset` section
//! generated from the source-owned `apisetschema.spec` in
//! `crates/mpf-apisetschema-runtime`, linked by lld-link and validated
//! before Wine's header flags and checksum are applied. There is no code.

use std::fs;
use std::path::{Path, PathBuf};

use crate::data_only_dll::{
    apply_wine_flags, image_error, link_command, validate_checksum, validate_header, Layout,
};
use crate::version_dll::{parse_runtime_options, run_step, Runtime};
pub use crate::version_dll::{BuildOptions, Target};
use crate::vga_dll::{check_file, ensure_directory, prepare_stage, u32_at, write_new, BuildDir};

type Result<T> = std::result::Result<T, String>;
const NAME: &str = "apisetschema";

pub fn parse_options(args: &[&str]) -> Result<BuildOptions> {
    let options = parse_runtime_options(args, "apisetschema-dll")?;
    validate_options(options)?;
    Ok(options)
}

fn validate_options(options: BuildOptions) -> Result<()> {
    if options.build_std {
        return Err("apisetschema-dll has no Rust DLL code; --build-std is not applicable".into());
    }
    Ok(())
}

fn machine(target: Target) -> u16 {
    match target {
        Target::X86_64 => mpf_apisetschema_runtime::MACHINE_AMD64,
        Target::I686 => mpf_apisetschema_runtime::MACHINE_I386,
    }
}

pub fn build_with_options(root: &Path, options: BuildOptions) -> Result<PathBuf> {
    validate_options(options)?;
    let root = root
        .canonicalize()
        .map_err(|error| format!("cannot resolve {}: {error}", root.display()))?;
    let krate = root.join("crates/mpf-apisetschema-runtime");
    for directory in [root.join("crates"), krate.clone()] {
        if !fs::symlink_metadata(&directory)
            .map_err(|error| format!("cannot inspect {}: {error}", directory.display()))?
            .file_type()
            .is_dir()
        {
            return Err(format!(
                "not a real input directory: {}",
                directory.display()
            ));
        }
    }
    let spec = krate.join("apisetschema.spec");
    check_file(&spec, false)?;
    if fs::read(&spec).map_err(|error| format!("cannot read {}: {error}", spec.display()))?
        != mpf_apisetschema_runtime::SPEC
    {
        return Err("apisetschema.spec changed since xtask was built; rebuild xtask".into());
    }
    let expected = mpf_apisetschema_runtime::section()?;
    let object = mpf_apisetschema_runtime::coff_object(machine(options.target))?;
    ensure_directory(&root.join("target"))?;
    ensure_directory(&root.join("target/apisetschema-runtime"))?;
    let artifacts = Runtime { name: NAME }.artifacts(&root, options.target);
    if options.target == Target::I686 {
        ensure_directory(&artifacts)?;
    }
    let dll = artifacts.join("apisetschema.dll");
    check_file(&dll, true)?;
    let stage = BuildDir::new_named(&artifacts, NAME)?;
    prepare_stage(&stage.path)?;
    write_new(&stage.path.join("apisetschema.obj"), &object)?;
    let mut link = link_command(&root, options.target, &stage.path, NAME, "apisetschema.obj");
    let step = "link apisetschema data-only .apiset DLL";
    println!("== {step}");
    run_step(step, &mut link)?;
    let linked = stage.path.join("linked.dll");
    check_file(&linked, false)?;
    let mut image =
        fs::read(&linked).map_err(|error| format!("cannot read {}: {error}", linked.display()))?;
    normalize_image(&mut image, options.target, &expected)?;
    let pending = stage.path.join("apisetschema.dll");
    write_new(&pending, &image)?;
    check_file(&dll, true)?;
    fs::rename(&pending, &dll)
        .map_err(|error| format!("cannot install {}: {error}", dll.display()))?;
    Ok(dll)
}

/// Header contract, no data directory at all, and exactly one section: the
/// `.apiset` data whose bytes, virtual size and characteristics ntdll reads.
fn validate_image(bytes: &[u8], target: Target, expected: &[u8], linked: bool) -> Result<usize> {
    let (l, dirs): (Layout, usize) = validate_header(bytes, target, linked)?;
    for i in 0..16 {
        if u32_at(bytes, dirs + 8 * i) != Some(0) || u32_at(bytes, dirs + 8 * i + 4) != Some(0) {
            return Err(image_error("unexpected data directory"));
        }
    }
    let [(_, vsize, raw, characteristics)] = l.sections[..] else {
        return Err(image_error("section count"));
    };
    let name = bytes
        .get(l.table..l.table + 8)
        .ok_or_else(|| image_error("section name"))?;
    let raw_size = u32_at(bytes, l.table + 16).ok_or_else(|| image_error("section header"))?;
    if name != mpf_apisetschema_runtime::SECTION_NAME
        || characteristics != mpf_apisetschema_runtime::SECTION_CHARACTERISTICS
        || vsize as usize != expected.len()
        || (raw_size as usize) < expected.len()
    {
        return Err(image_error(".apiset section header"));
    }
    let at = raw as usize;
    let data = bytes
        .get(at..at + raw_size as usize)
        .ok_or_else(|| image_error("truncated .apiset section"))?;
    if &data[..expected.len()] != expected || data[expected.len()..].iter().any(|&b| b != 0) {
        return Err(image_error(".apiset bytes"));
    }
    validate_checksum(bytes, l.opt, linked)?;
    Ok(l.opt)
}

fn normalize_image(bytes: &mut [u8], target: Target, expected: &[u8]) -> Result<()> {
    let opt = validate_image(bytes, target, expected, true)?;
    apply_wine_flags(bytes, opt)?;
    validate_image(bytes, target, expected, false)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vga_dll::u16_at;

    #[test]
    fn options_accept_two_targets_and_reject_build_std() {
        assert_eq!(parse_options(&[]).unwrap().target, Target::X86_64);
        assert_eq!(
            parse_options(&["--target", "i686-pc-windows-gnu"])
                .unwrap()
                .target,
            Target::I686
        );
        assert!(parse_options(&["--build-std"]).is_err());
        assert!(parse_options(&["--target", "aarch64-pc-windows-gnu"]).is_err());
    }

    /// A minimal linked image with one section, built independently of lld.
    fn image(target: Target, name: &[u8; 8], data: &[u8], characteristics: u32) -> Vec<u8> {
        let (machine, magic, opt_size, dirs, flags, dll) = match target {
            Target::X86_64 => (0x8664u16, 0x20bu16, 240usize, 112usize, 0x2022u16, 0x160u16),
            Target::I686 => (0x14c, 0x10b, 224, 96, 0x2102, 0x140),
        };
        let mut b = vec![0u8; 0x200];
        let w16 = |b: &mut Vec<u8>, o: usize, v: u16| b[o..o + 2].copy_from_slice(&v.to_le_bytes());
        let w32 = |b: &mut Vec<u8>, o: usize, v: u32| b[o..o + 4].copy_from_slice(&v.to_le_bytes());
        b[..2].copy_from_slice(b"MZ");
        w32(&mut b, 60, 0x40);
        b[0x40..0x44].copy_from_slice(b"PE\0\0");
        w16(&mut b, 0x44, machine);
        w16(&mut b, 0x46, 1);
        w16(&mut b, 0x54, opt_size as u16);
        w16(&mut b, 0x56, flags);
        let opt = 0x58;
        w16(&mut b, opt, magic);
        w32(&mut b, opt + 32, 0x1000);
        w32(&mut b, opt + 36, 0x200);
        w32(&mut b, opt + 60, 0x200);
        w16(&mut b, opt + 40, 1);
        w16(&mut b, opt + 48, 6);
        w16(&mut b, opt + 68, 3);
        w16(&mut b, opt + 70, dll);
        w32(&mut b, opt + dirs - 4, 16);
        let raw = data.len().next_multiple_of(0x200);
        w32(
            &mut b,
            opt + 56,
            (0x1000 + raw).next_multiple_of(0x1000) as u32,
        );
        let s = opt + opt_size;
        b[s..s + 8].copy_from_slice(name);
        w32(&mut b, s + 8, data.len() as u32);
        w32(&mut b, s + 12, 0x1000);
        w32(&mut b, s + 16, raw as u32);
        w32(&mut b, s + 20, 0x200);
        w32(&mut b, s + 36, characteristics);
        b.extend_from_slice(data);
        b.resize(0x200 + raw, 0);
        b
    }

    #[test]
    fn normalization_sets_wine_flags_and_checksum_and_checks_the_section() {
        let data = mpf_apisetschema_runtime::section().unwrap();
        for target in [Target::X86_64, Target::I686] {
            let mut b = image(target, b".apiset\0", &data, 0x4000_0040);
            normalize_image(&mut b, target, &data).unwrap();
            assert_eq!(u16_at(&b, 0x56).unwrap() & 0x000c, 0x000c);
            assert_ne!(u32_at(&b, 0x58 + 64), Some(0));
            assert!(normalize_image(&mut b, target, &data).is_err());
            let other = match target {
                Target::X86_64 => Target::I686,
                Target::I686 => Target::X86_64,
            };
            let mut wrong = image(target, b".apiset\0", &data, 0x4000_0040);
            assert!(normalize_image(&mut wrong, other, &data).is_err());
        }
    }

    #[test]
    fn invalid_mapping_geometry_is_rejected_before_normalization() {
        let data = mpf_apisetschema_runtime::section().unwrap();
        for target in [Target::X86_64, Target::I686] {
            let good = image(target, b".apiset\0", &data, 0x4000_0040);
            let (l, _) = validate_header(&good, target, true).unwrap();
            for (offset, value) in [
                (l.opt + 32, 0u32),
                (l.opt + 36, 0),
                (l.opt + 56, 0),
                (l.opt + 56, 0x1000),
                (l.opt + 60, 0),
                (l.opt + 60, 0x400),
                (l.table + 12, 0),
                (l.table + 12, 0x1001),
                (l.table + 12, 0xffff_f000),
                (l.table + 20, 0x201),
            ] {
                let mut bad = good.clone();
                bad[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
                let unchanged = bad.clone();
                assert!(
                    normalize_image(&mut bad, target, &data).is_err(),
                    "{target:?} offset={offset:#x} value={value:#x}"
                );
                assert_eq!(bad, unchanged, "invalid images must not be normalized");
            }
        }
    }

    #[test]
    fn wrong_names_characteristics_bytes_and_directories_fail_closed() {
        let data = mpf_apisetschema_runtime::section().unwrap();
        let t = Target::X86_64;
        let good = image(t, b".apiset\0", &data, 0x4000_0040);
        assert!(validate_image(&good, t, &data, true).is_ok());
        assert!(
            validate_image(&image(t, b".apisex\0", &data, 0x4000_0040), t, &data, true).is_err()
        );
        assert!(
            validate_image(&image(t, b".apiset\0", &data, 0xc000_0040), t, &data, true).is_err()
        );
        assert!(
            validate_image(&image(t, b".apiset\0", &data, 0x4200_0040), t, &data, true).is_err()
        );
        assert!(validate_image(
            &image(t, b".apiset\0", &data[..data.len() - 8], 0x4000_0040),
            t,
            &data,
            true
        )
        .is_err());
        let mut bad = good.clone();
        bad[0x200 + 100] ^= 1;
        assert!(validate_image(&bad, t, &data, true).is_err());
        let mut padded = good.clone();
        let last = padded.len() - 1;
        padded[last] = 1;
        assert!(validate_image(&padded, t, &data, true).is_err());
        let mut dir = good.clone();
        dir[0x58 + 112 + 16..0x58 + 112 + 20].copy_from_slice(&0x1000u32.to_le_bytes());
        assert!(validate_image(&dir, t, &data, true).is_err());
        for cut in [0x30, 0x100, good.len() - 4] {
            assert!(validate_image(&good[..cut], t, &data, true).is_err());
        }
    }

    #[test]
    fn link_uses_the_object_and_data_only_flags() {
        let c = link_command(
            Path::new("/r"),
            Target::I686,
            Path::new("/r/target/s"),
            NAME,
            "apisetschema.obj",
        );
        let args: Vec<String> = c
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        for want in ["/noentry", "/osversion:1.0", "/machine:x86", "/safeseh:no"] {
            assert!(args.iter().any(|a| a == want), "{want}");
        }
        assert!(args.last().unwrap().ends_with("apisetschema.obj"));
    }
}
