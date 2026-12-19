//! Real system-directory competition, separate from forced b/n API parity.
//! Expectations follow pinned unix/loadorder.c and unix/loader.c, not observations.
use super::{
    exact, fs, marker, pe, sandbox, text, unmark, word, write_new, Path, PathBuf, Result, Session,
    Target,
};

const ORDERS: [&str; 6] = ["default", "n", "n,b", "b", "b,n", "disabled"];
const NATIVE_TAG: &[u8; 16] = b"MPF-D3DIM-NAT001";
const BUILTIN_TAG: &[u8; 16] = b"MPF-D3DIM-BLT001";

pub fn require_prefer(image: &[u8], expected: bool) -> Result<()> {
    if (word(image, pe(image)? + 0x5e)? & 0x10 != 0) != expected {
        return Err(format!("prefer-native bit must be {expected}"));
    }
    Ok(())
}
fn with_prefer(image: &[u8], enabled: bool) -> Result<Vec<u8>> {
    let at = pe(image)? + 0x5e;
    let flags = word(image, at)?;
    let mut out = image.to_vec();
    out[at..at + 2]
        .copy_from_slice(&((flags & !0x10) | if enabled { 0x10 } else { 0 }).to_le_bytes());
    require_prefer(&out, enabled)?;
    Ok(out)
}
fn tagged(image: &[u8], builtin: bool) -> Result<Vec<u8>> {
    pe(image)?;
    marker(image, builtin)?;
    if image.get(40..56) != Some(&[0u8; 16])
        || (builtin && image.get(64..80) != Some(b"Wine builtin DLL"))
    {
        return Err(
            "policy requires unused DOS reserved fields and standard marker position".into(),
        );
    }
    let mut out = image.to_vec();
    out[40..56].copy_from_slice(if builtin { BUILTIN_TAG } else { NATIVE_TAG });
    Ok(out)
}
fn fingerprint(image: &[u8]) -> Result<u64> {
    let header = image.get(..64).ok_or("short fingerprint header")?;
    Ok(header.iter().fold(14695981039346656037u64, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(1099511628211)
    }))
}
// The builtin's bit gates the LO_DEFAULT preference. The native's own bit is
// deliberately irrelevant to selection, but remains part of the observed header.
fn winner(order: &str, builtin_prefer: bool) -> Result<Option<bool>> {
    match order {
        "default" => Ok(Some(!builtin_prefer)),
        "n" | "n,b" => Ok(Some(false)),
        "b" | "b,n" => Ok(Some(true)),
        "disabled" => Ok(None),
        _ => Err("unknown policy order".into()),
    }
}
fn expected(
    target: Target,
    order: &str,
    builtin_prefer: bool,
    native_prefer: bool,
    builtin_fp: u64,
    native_fp: u64,
) -> Result<String> {
    Ok(match winner(order, builtin_prefer)? {
        None => "policy loaded=0 error=126\n".into(),
        Some(builtin) => {
            let class = if builtin { "builtin" } else { "native" };
            let prefer = u8::from(if builtin {
                builtin_prefer
            } else {
                native_prefer
            });
            let fp = if builtin { builtin_fp } else { native_fp };
            let characteristics = target.characteristics() | if prefer != 0 { 0x10 } else { 0 };
            format!("{}policy loaded=1 marker={} classification={class} prefer_native={prefer} characteristics={characteristics:04x} fingerprint={fp:016x} loader=1 unload=1 absent=1\n", super::resources::row("policy", "loaded", false), u8::from(builtin))
        }
    })
}
fn canonical_dir(path: &Path) -> Result<()> {
    if !path.is_absolute()
        || !path.is_dir()
        || path.canonicalize().map_err(|e| e.to_string())? != path
    {
        return Err(format!("noncanonical policy directory {}", path.display()));
    }
    Ok(())
}
// The fresh prefix can initially contain an installed-file symlink or hardlink.
// Unlink that directory entry; NEVER open/truncate it or follow it for writes.
fn install(root: &Path, work: &Path, target: Target, image: &[u8]) -> Result<PathBuf> {
    if target != Target::X86 {
        return Err("policy installation requires i686".into());
    }
    canonical_dir(root)?;
    canonical_dir(&root.join("target"))?;
    canonical_dir(work)?;
    if !work.starts_with(root.join("target")) {
        return Err("policy work escapes target".into());
    }
    let mut directory = work.to_path_buf();
    for part in ["prefix", "drive_c", "windows", "syswow64"] {
        directory.push(part);
        canonical_dir(&directory)?;
    }
    let path = directory.join("d3dim.dll");
    match fs::symlink_metadata(&path) {
        Ok(meta) if meta.file_type().is_symlink() || meta.file_type().is_file() => {
            fs::remove_file(&path).map_err(|e| e.to_string())?
        }
        Ok(_) => return Err("policy prefix DLL is not regular/symlink".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.to_string()),
    }
    write_new(&path, image)?;
    if path.canonicalize().map_err(|e| e.to_string())? != path
        || !fs::symlink_metadata(&path)
            .map_err(|e| e.to_string())?
            .file_type()
            .is_file()
    {
        return Err("policy DLL must be a regular in-prefix file".into());
    }
    if fs::read(&path).map_err(|e| e.to_string())? != image {
        return Err("policy installed bytes differ".into());
    }
    Ok(path)
}
fn no_registry_override(work: &Path) -> Result<()> {
    for name in ["user.reg", "system.reg", "userdef.reg"] {
        let data = text(&work.join("prefix").join(name))?.to_ascii_lowercase();
        if data
            .lines()
            .any(|l| l.starts_with("\"d3dim\"=") || l.starts_with("\"*d3dim\"="))
        {
            return Err(format!(
                "applicable registry override in fresh prefix {name}"
            ));
        }
    }
    write_new(&work.join("registry-audit.txt"), "PASS fresh prefix: no d3dim/*d3dim registry overrides; no registry writes; default environment override absent\n")
}

pub fn run(root: &Path, artifacts: &Path, target: Target, candidate: Option<&[u8]>) -> Result<()> {
    let work = artifacts.join(if candidate.is_some() {
        "policy-native"
    } else {
        "policy-reference"
    });
    fs::create_dir(&work).map_err(|e| e.to_string())?;
    sandbox::prepare(&work)?;
    let mut session = Session::named(root, work, "d3dim");
    let result = (|| -> Result<()> {
        super::require_free_space(root, &session.work, "disk-before-prefix")?;
        sandbox::checked(
            session
                .command("/usr/bin/wine", "100s")
                .args(["wineboot.exe", "--init"]),
            &session.work,
            "prefix-init",
        )?;
        session.finish()?;
        exact("", &text(&session.work.join("prefix-init.stdout"))?)?;
        exact("", &text(&session.work.join("prefix-init.stderr"))?)?;
        no_registry_override(&session.work)?;
        let reference = fs::read(target.installed()).map_err(|e| e.to_string())?;
        marker(&reference, true)?;
        require_prefer(&reference, false)?;
        super::resources::audit(&reference)?;
        let native = match candidate {
            Some(b) => b.to_vec(),
            None => unmark(&reference)?,
        };
        marker(&native, false)?;
        require_prefer(&native, false)?;
        super::resources::audit(&native)?;
        let native = tagged(&native, false)?;
        let builtin = tagged(&reference, true)?;
        let native_fp = fingerprint(&native)?;
        let builtin_fp = fingerprint(&builtin)?;
        if native_fp == builtin_fp {
            return Err("policy competitor fingerprints collide".into());
        }
        write_new(&session.work.join("fingerprints.txt"), format!("native={native_fp:016x}\nbuiltin={builtin_fp:016x}\nalgorithm=FNV1a64 over actual 64-byte DOS header, per-competitor reserved-field tag; no ASLR/IAT bytes\n"))?;
        let mut observed = String::new();
        let mut model = String::new();
        for builtin_prefer in [true, false] {
            for native_prefer in [true, false] {
                let native = with_prefer(&native, native_prefer)?;
                let builtin = with_prefer(&builtin, builtin_prefer)?;
                let prefix_path = install(root, &session.work, target, &native)?;
                let overlay = session.work.join(format!(
                    "builtin-b{}-n{}.dll",
                    u8::from(builtin_prefer),
                    u8::from(native_prefer)
                ));
                write_new(&overlay, &builtin)?;
                session.overlays = vec![
                    (overlay, PathBuf::from(target.installed())),
                    // The prefix directory is writable for Wine state, but the
                    // competitor image itself remains a read-only test input.
                    (prefix_path.clone(), prefix_path.clone()),
                ];
                for order in ORDERS {
                    // Previous probe has been killed AND waited before changing
                    // either file/overlay, or launching the next fresh process.
                    session.active = true;
                    let label = format!(
                        "case-b{}-n{}-{}",
                        u8::from(builtin_prefer),
                        u8::from(native_prefer),
                        order.replace(',', "_")
                    );
                    let mut command = session.command("/usr/bin/wine", "60s");
                    if order == "default" {
                        command.env_remove("WINEDLLOVERRIDES");
                    } else {
                        command.env(
                            "WINEDLLOVERRIDES",
                            format!("d3dim={}", if order == "disabled" { "" } else { order }),
                        );
                    }
                    command
                        .arg(artifacts.join("probe.exe"))
                        .args(["--policy", order]);
                    let status = sandbox::logged(&mut command, &session.work, &label)?;
                    // Stop before interpreting outputs: failure also cannot leak
                    // a mapping/server into the following case.
                    session.finish()?;
                    if !status.success() {
                        return Err(format!("{label}: {status}; {}", session.work.display()));
                    }
                    let out = text(&session.work.join(format!("{label}.stdout")))?;
                    let err = text(&session.work.join(format!("{label}.stderr")))?;
                    let expected = expected(
                        target,
                        order,
                        builtin_prefer,
                        native_prefer,
                        builtin_fp,
                        native_fp,
                    )?;
                    write_new(&session.work.join(format!("{label}.expected")), &expected)?;
                    exact(&expected, &out).map_err(|e| format!("{label}: {e}"))?;
                    exact(
                        if order == "disabled" {
                            ""
                        } else {
                            "C:\\windows\\syswow64\\d3dim.dll\n"
                        },
                        &err,
                    )
                    .map_err(|e| format!("{label} stderr: {e}"))?;
                    if fs::read(&prefix_path).map_err(|e| e.to_string())? != native {
                        return Err("Wine changed native competition bytes".into());
                    }
                    let context = format!(
                        "builtin_prefer={} native_prefer={} override={order} ",
                        u8::from(builtin_prefer),
                        u8::from(native_prefer)
                    );
                    observed.push_str(&context);
                    observed.push_str(&out);
                    model.push_str(&context);
                    model.push_str(&expected);
                }
            }
        }
        exact(&model, &observed)?;
        write_new(&session.work.join("policy-expected.txt"), model)?;
        write_new(&session.work.join("policy-observed.txt"), observed)?;
        write_new(&session.work.join("policy-summary.txt"), format!("PASS {}: 24 real system-directory competition cases; default/n/n,b/b/b,n/disabled x builtin bit set/clear x native bit set/clear; mapped marker + unique raw fingerprint + exact characteristics + loader/unload; all stderr retained; kill AND wait every case\n", target.triple()))
    })();
    // finish is deliberately unconditional, including failed init/logging/checks.
    let cleanup = session.finish();
    match (result, cleanup) {
        (Ok(()), Ok(())) => Ok(()),
        (a, b) => Err(format!(
            "policy={:?}; cleanup={:?}; {}",
            a.err(),
            b.err(),
            session.work.display()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{root, EVIDENCE};
    use std::os::unix::fs::symlink;

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            Self(sandbox::fresh_in(&root().unwrap(), EVIDENCE, "policy-install").unwrap())
        }
        fn parts(target: Target) -> [&'static str; 4] {
            assert_eq!(target, Target::X86);
            ["prefix", "drive_c", "windows", "syswow64"]
        }
        fn directory(&self, target: Target) -> PathBuf {
            Self::parts(target)
                .iter()
                .fold(self.0.clone(), |p, s| p.join(s))
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn prefix_install_unlinks_leaf_without_following_symlink_or_hardlink() {
        let target = Target::X86;
        {
            for kind in ["symlink", "dangling", "hardlink", "regular", "directory"] {
                let fixture = Fixture::new();
                let directory = fixture.directory(target);
                fs::create_dir_all(&directory).unwrap();
                let path = directory.join("d3dim.dll");
                let sentinel = fixture.0.join("sentinel");
                let missing = fixture.0.join("missing");
                write_new(&sentinel, b"never truncate a linked installed file").unwrap();
                match kind {
                    "symlink" => symlink(&sentinel, &path).unwrap(),
                    "dangling" => symlink(&missing, &path).unwrap(),
                    "hardlink" => fs::hard_link(&sentinel, &path).unwrap(),
                    "regular" => write_new(&path, b"prefix copy").unwrap(),
                    "directory" => {
                        fs::create_dir(&path).unwrap();
                        write_new(&path.join("child"), b"preserved").unwrap();
                    }
                    _ => unreachable!(),
                }
                let result = install(&root().unwrap(), &fixture.0, target, b"new native bytes");
                if kind == "directory" {
                    assert!(result.is_err());
                    assert_eq!(fs::read(path.join("child")).unwrap(), b"preserved");
                } else {
                    assert_eq!(result.unwrap(), path);
                    assert!(fs::symlink_metadata(&path).unwrap().file_type().is_file());
                    assert_eq!(fs::read(&path).unwrap(), b"new native bytes");
                }
                assert_eq!(
                    fs::read(&sentinel).unwrap(),
                    b"never truncate a linked installed file"
                );
                assert!(fs::symlink_metadata(&missing).is_err());
            }
        }
    }
    #[test]
    fn prefix_install_rejects_every_aliased_directory_before_touching_files() {
        let target = Target::X86;
        {
            for depth in 0..4 {
                let fixture = Fixture::new();
                // fresh_in prepares a real prefix for live lanes; replace it with
                // the alias under test before constructing each directory depth.
                fs::remove_dir_all(fixture.0.join("prefix")).unwrap();
                let escape = fixture.0.join("outside-prefix");
                fs::create_dir(&escape).unwrap();
                write_new(&escape.join("d3dim.dll"), b"untouched").unwrap();
                let link = Fixture::parts(target)[..=depth]
                    .iter()
                    .fold(fixture.0.clone(), |p, s| p.join(s));
                fs::create_dir_all(link.parent().unwrap()).unwrap();
                symlink(&escape, &link).unwrap();
                assert!(install(&root().unwrap(), &fixture.0, target, b"new bytes").is_err());
                assert_eq!(fs::read_link(&link).unwrap(), escape);
                assert_eq!(fs::read(escape.join("d3dim.dll")).unwrap(), b"untouched");
                assert_eq!(fs::read_dir(&escape).unwrap().count(), 1);
            }
        }
    }
    #[test]
    fn ordinary_bit_clear_source_case_selects_builtin() {
        assert_eq!(expected(Target::X86, "default", false, false, 0x111, 0x222).unwrap(), format!("{}policy loaded=1 marker=1 classification=builtin prefer_native=0 characteristics=0140 fingerprint=0000000000000111 loader=1 unload=1 absent=1\n", super::super::resources::row("policy", "loaded", false)));
    }
    #[test]
    fn default_depends_only_on_builtin_bit_and_all_orders_are_explicit() {
        assert_eq!(ORDERS.len() * 2 * 2, 24);
        for b in [false, true] {
            for n in [false, true] {
                assert_eq!(winner("default", b).unwrap(), Some(!b));
                for order in ["n", "n,b"] {
                    assert_eq!(winner(order, b).unwrap(), Some(false));
                }
                for order in ["b", "b,n"] {
                    assert_eq!(winner(order, b).unwrap(), Some(true));
                }
                assert_eq!(winner("disabled", b).unwrap(), None);
                assert!(expected(Target::X86, "default", b, n, 0x111, 0x222)
                    .unwrap()
                    .contains(if b {
                        "classification=native"
                    } else {
                        "classification=builtin"
                    }));
            }
        }
        for invalid in ["", "d3dim=default", "default,b", "disabled,n"] {
            assert!(winner(invalid, true).is_err());
        }
    }
    #[test]
    fn bit_changes_only_dll_characteristics_and_tag_hash_is_independent() {
        let mut image = vec![0; 512];
        image[..2].copy_from_slice(b"MZ");
        image[60..64].copy_from_slice(&128u32.to_le_bytes());
        image[64..80].copy_from_slice(b"Wine builtin DLL");
        image[128..132].copy_from_slice(b"PE\0\0");
        image[128 + 0x5e..128 + 0x60].copy_from_slice(&0x0140u16.to_le_bytes());
        let builtin = tagged(&image, true).unwrap();
        let native = tagged(&unmark(&image).unwrap(), false).unwrap();
        assert_ne!(
            fingerprint(&native).unwrap(),
            fingerprint(&builtin).unwrap()
        );
        for base in [builtin, native] {
            for enabled in [false, true] {
                let modified = with_prefer(&base, enabled).unwrap();
                require_prefer(&modified, enabled).unwrap();
                assert!(require_prefer(&modified, !enabled).is_err());
                assert_eq!(fingerprint(&base), fingerprint(&modified));
                for (at, (a, b)) in base.iter().zip(&modified).enumerate() {
                    if a != b {
                        assert_eq!(at, 128 + 0x5e);
                        assert_eq!(*a ^ *b, 0x10);
                    }
                }
            }
        }
        assert!(require_prefer(b"short", true).is_err());
        assert!(fingerprint(b"short").is_err());
        assert!(tagged(b"short", false).is_err());
    }
}
