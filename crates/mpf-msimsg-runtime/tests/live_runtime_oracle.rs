//! Independent, opt-in Wine 11.22 msimsg oracle. Never imports the old model.
#![cfg(target_os = "linux")]
use std::{
    env,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
};
#[path = "data/host.rs"]
mod host;
#[path = "data/paired.rs"]
mod paired;
#[path = "data/pe.rs"]
mod pe;
#[path = "../../mpf-vga-runtime/tests/data/sandbox.rs"]
mod sandbox;
#[path = "data/trace.rs"]
mod trace;
use sandbox::{bounded, checked, write_new, Session};
type Result<T> = std::result::Result<T, String>;
const EVIDENCE: &str = "msimsg-runtime-live-oracle";
const PIN: &str = "9f8c4ae4d35c7ff4153267aba9618c026f5f5583";
const MAKEFILE: &str =
    "MODULE = msimsg.dll\n\nEXTRADLLFLAGS = -Wl,-noentry\n\nSOURCES = \\\n\tmsimsg.rc\n";
const SOURCES: [(&str, &str); 7] = [
    (
        "dlls/msimsg/Makefile.in",
        "fc6a1254c5cc842b4dc08c206a1d375813f48404b938629dbad46f148e7f0bfa",
    ),
    (
        "dlls/msimsg/msimsg.rc",
        "2c93091e56f4fe77ac06a912c10aeb0e1d7ecb3c103663b2d18e2ccb5ace15c1",
    ),
    (
        "tools/makedep.c",
        "40c2b51c54bf426e458724ba05fb5b6df9950f44e7cb0e4cbf58992e37c8bf50",
    ),
    (
        "tools/winegcc/winegcc.c",
        "3611b4a8ee6df97de8a3e46314827d015b0718294d240f11ec62841451a45e50",
    ),
    (
        "tools/wrc/parser.l",
        "f5636185449fd246d2276fccf2c708f0af8093eb377220ab598f2b70494e5f7b",
    ),
    (
        "tools/wrc/parser.y",
        "c3aeb23756c3b19e75345fe2934274b0850ecc1b59ff19c5d1d7c84cc509ebc9",
    ),
    (
        "include/windef.h",
        "a7bf8e729f740c9bc7365d84fe54f609148d287344c9ffc1324b900d6117e1fe",
    ),
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    X64,
    X86,
}
impl Target {
    fn parse(value: Option<&OsStr>, build_std: Option<&OsStr>) -> Result<Self> {
        if build_std.is_some() {
            return Err("MPF_MSIMSG_RUNTIME_BUILD_STD/--build-std invalid: no code".into());
        }
        match value.and_then(OsStr::to_str) {
            None if value.is_none() => Ok(Self::X64),
            Some("x86_64-pc-windows-gnu") => Ok(Self::X64),
            Some("i686-pc-windows-gnu") => Ok(Self::X86),
            _ => Err("expected x86_64-pc-windows-gnu or i686-pc-windows-gnu".into()),
        }
    }
    fn options() -> Result<Self> {
        Self::parse(
            env::var_os("MPF_MSIMSG_RUNTIME_TARGET").as_deref(),
            env::var_os("MPF_MSIMSG_RUNTIME_BUILD_STD").as_deref(),
        )
    }
    fn headers(self) -> (u16, u16) {
        match self {
            Self::X64 => (0x8664, 0x20b),
            Self::X86 => (0x14c, 0x10b),
        }
    }
    fn triple(self) -> &'static str {
        match self {
            Self::X64 => "x86_64-pc-windows-gnu",
            Self::X86 => "i686-pc-windows-gnu",
        }
    }
    fn gcc(self) -> &'static str {
        match self {
            Self::X64 => "/usr/bin/x86_64-w64-mingw32-gcc",
            Self::X86 => "/usr/bin/i686-w64-mingw32-gcc",
        }
    }
    fn objdump(self) -> &'static str {
        match self {
            Self::X64 => "/usr/bin/x86_64-w64-mingw32-objdump",
            Self::X86 => "/usr/bin/i686-w64-mingw32-objdump",
        }
    }
    fn installed(self) -> &'static str {
        match self {
            Self::X64 => "/usr/lib/wine/x86_64-windows/msimsg.dll",
            Self::X86 => "/usr/lib/wine/i386-windows/msimsg.dll",
        }
    }
    fn prefix_file(self) -> &'static str {
        match self {
            Self::X64 => "prefix/drive_c/windows/system32/msimsg.dll",
            Self::X86 => "prefix/drive_c/windows/syswow64/msimsg.dll",
        }
    }
    fn builtin(self) -> &'static str {
        match self {
            Self::X64 => "C:\\windows\\system32\\msimsg.dll",
            Self::X86 => "C:\\windows\\syswow64\\msimsg.dll",
        }
    }
    fn candidate(self) -> &'static str {
        match self {
            Self::X64 => "target/msimsg-runtime/msimsg.dll",
            Self::X86 => "target/msimsg-runtime/i686/msimsg.dll",
        }
    }
}
fn root() -> Result<PathBuf> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())
}
fn fresh(root: &Path, label: &str) -> Result<PathBuf> {
    sandbox::fresh_in(root, EVIDENCE, label)
}
fn text(p: &Path) -> Result<String> {
    fs::read_to_string(p)
        .map(|s| s.replace("\r\n", "\n"))
        .map_err(|e| format!("{}: {e}", p.display()))
}
fn windows_path(p: &Path) -> Result<String> {
    let s = p.to_str().ok_or("non UTF-8 path")?;
    if !p.is_absolute()
        || !s.is_ascii()
        || s.contains(['\\', '"', '\0', '\r', '\n', '\t'])
        || s.len() + 2 >= 240
    {
        return Err(format!("unsafe Windows path {s:?}"));
    }
    Ok(format!("Z:{}", s.replace('/', "\\")))
}
fn source_audit_at(cache: &Path, root: &Path, work: &Path) -> Result<()> {
    for (i, (name, hash)) in SOURCES.iter().enumerate() {
        let p = cache.join(name);
        fs::metadata(&p).map_err(|e| {
            format!(
                "missing pinned source {}: {e}; obtain individually at Wine 11.22 commit {PIN}",
                p.display()
            )
        })?;
        let label = format!("source-{i}");
        checked(
            bounded(root, work, OsStr::new("/usr/bin/sha256sum"), "10s").arg(&p),
            work,
            &label,
        )?;
        trace::exact(
            &format!("{hash}  {}\n", p.display()),
            &text(&work.join(format!("{label}.stdout")))?,
        )
        .map_err(|e| format!("source {name} differs from Wine 11.22 commit {PIN}: {e}"))?;
    }
    trace::exact(MAKEFILE, &text(&cache.join("dlls/msimsg/Makefile.in"))?)?;
    write_new(&work.join("wine-pin.txt"), format!("Wine 11.22 {PIN}\n"))
}
fn image_audit(
    work: &Path,
    label: &str,
    image: &[u8],
    target: Target,
    builtin: bool,
) -> Result<()> {
    let audit = pe::audit(image, target)?;
    pe::marker(image, builtin)?;
    write_new(&work.join(format!("{label}-audit.txt")), format!("PASS {target:?} bytes={} builtin={builtin} DLL=1 CUI=3/6.0 OS=4.0 entry/code/exports/imported-DLLs/TLS/exceptions/version=absent sole-RCDATA=10/1703/0409 UTF16LE=268 two-NUL-words\n{audit:?}\n", image.len()))
}
fn import_audit(s: &str) -> Result<()> {
    let imports = s
        .lines()
        .filter_map(|l| l.trim().strip_prefix("DLL Name: "))
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>();
    if !imports.iter().any(|n| n == "kernel32.dll")
        || !imports.iter().any(|n| n == "version.dll")
        || imports.iter().any(|n| n == "msimsg.dll")
    {
        return Err(format!("invalid probe imports: {imports:?}"));
    }
    Ok(())
}
fn setup(root: &Path, target: Target, label: &str) -> Result<PathBuf> {
    let work = fresh(root, label)?;
    eprintln!("msimsg {} artifacts: {}", target.triple(), work.display());
    checked(
        &mut bounded(root, &work, OsStr::new("/bin/true"), "10s"),
        &work,
        "confinement-check",
    )?;
    source_audit_at(&root.join("target/wine"), root, &work)?;
    checked(
        bounded(root, &work, OsStr::new(target.gcc()), "30s")
            .args(["-std=c11", "-Wall", "-Wextra", "-Werror"])
            .arg(root.join("crates/mpf-msimsg-runtime/tests/data/msimsg-runtime-oracle.c"))
            .args(["-lversion", "-o"])
            .arg(work.join("probe.exe")),
        &work,
        "compile",
    )?;
    checked(
        bounded(root, &work, OsStr::new(target.objdump()), "10s")
            .arg("-p")
            .arg(work.join("probe.exe")),
        &work,
        "probe-pe",
    )?;
    import_audit(&text(&work.join("probe-pe.stdout"))?)?;
    Ok(work)
}
fn run_probe(
    s: &Session<'_>,
    artifacts: &Path,
    mode: &str,
    path: &str,
    label: &str,
) -> Result<String> {
    let mut command = s.command("/usr/bin/wine", "45s");
    let c_mode = match mode {
        "--load-reject-builtin" | "--load-native-reference" => "--load",
        _ => mode,
    };
    if matches!(
        mode,
        "--load-reject-builtin" | "--load-native-reference" | "--missing"
    ) {
        command.env("WINEDLLOVERRIDES", "msimsg=n");
    }
    checked(
        command
            .arg(artifacts.join("probe.exe"))
            .args([c_mode, path]),
        &s.work,
        label,
    )?;
    trace::exact(
        &trace::stderr(path, mode)?,
        &text(&s.work.join(format!("{label}.stderr")))?,
    )?;
    text(&s.work.join(format!("{label}.stdout")))
}
fn lane(
    root: &Path,
    artifacts: &Path,
    target: Target,
    candidate: Option<&[u8]>,
) -> Result<Vec<String>> {
    let work = artifacts.join(if candidate.is_some() {
        "candidate"
    } else {
        "builtin"
    });
    fs::create_dir(&work).map_err(|e| e.to_string())?;
    sandbox::prepare(&work)?;
    let mut s = Session::named(root, work, "msimsg");
    s.native = candidate.is_some();
    let result = (|| -> Result<Vec<String>> {
        checked(
            s.command("/usr/bin/wine", "10s").arg("--version"),
            &s.work,
            "wine-version",
        )?;
        trace::exact("wine-11.22\n", &text(&s.work.join("wine-version.stdout"))?)?;
        checked(
            s.command("/usr/bin/wine", "100s")
                .env("WINEDLLOVERRIDES", "msimsg=b")
                .args(["wineboot.exe", "--init"]),
            &s.work,
            "prefix-init",
        )?;
        let prefix = fs::read(s.work.join(target.prefix_file())).map_err(|e| e.to_string())?;
        image_audit(&s.work, "builtin", &prefix, target, true)?;
        if prefix != fs::read(target.installed()).map_err(|e| e.to_string())? {
            return Err("prefix builtin differs from installed bytes".into());
        }
        write_new(
            &s.work.join("builtin-image-proof.txt"),
            format!(
                "byte-identical to {}\nbuiltin marker present\n",
                target.installed()
            ),
        )?;
        let path = if let Some(image) = candidate {
            image_audit(&s.work, "candidate", image, target, false)?;
            let p = s.work.join("msimsg.dll");
            write_new(&p, image)?;
            windows_path(&p)?
        } else {
            target.builtin().into()
        };
        let mut traces = Vec::new();
        for i in 0..2 {
            for (mode, label, expected) in [
                ("--load", format!("load-{i}"), trace::loads(target)),
                (
                    "--resources-ordinary",
                    format!("ordinary-resources-{i}"),
                    trace::resources(target, trace::Kind::Positive, true),
                ),
                (
                    "--resources",
                    format!("resources-{i}"),
                    trace::resources(target, trace::Kind::Positive, false),
                ),
            ] {
                let actual = run_probe(&s, artifacts, mode, &path, &label)?;
                trace::validate(&s.work, &label, &expected, &actual)?;
                traces.push(actual);
            }
        }
        if candidate.is_none() {
            let actual = run_probe(
                &s,
                artifacts,
                "--load-reject-builtin",
                &path,
                "native-only-builtin-control",
            )?;
            trace::validate(
                &s.work,
                "native-only-builtin-control",
                &trace::reject_builtin(target),
                &actual,
            )?;
            // Independent native load baseline, without waiting for the builder.
            let mut unmarked = prefix.clone();
            let at = unmarked
                .windows(16)
                .position(|w| w == b"Wine builtin DLL")
                .ok_or("missing builtin marker")?;
            unmarked[at..at + 16].fill(0);
            image_audit(&s.work, "unmarked", &unmarked, target, false)?;
            fs::create_dir(s.work.join("native-reference")).map_err(|e| e.to_string())?;
            let p = s.work.join("native-reference/msimsg.dll");
            write_new(&p, unmarked)?;
            let actual = run_probe(
                &s,
                artifacts,
                "--load-native-reference",
                &windows_path(&p)?,
                "native-reference-control",
            )?;
            trace::validate(
                &s.work,
                "native-reference-control",
                &trace::loads(target),
                &actual,
            )?;
        }
        let substitution_path = if candidate.is_none() {
            windows_path(&s.work.join("native-reference/msimsg.dll"))?
        } else {
            path.clone()
        };
        let control_reference = candidate.unwrap_or(&prefix);
        let audit = pe::audit(control_reference, target)?;
        for kind in [trace::Kind::Absent, trace::Kind::Altered] {
            let mut control = control_reference.to_vec();
            if let Some(at) = control.windows(16).position(|w| w == b"Wine builtin DLL") {
                control[at..at + 16].fill(0);
            }
            let label = if kind == trace::Kind::Absent {
                "resource-less"
            } else {
                "altered-resource"
            };
            if kind == trace::Kind::Absent {
                control[audit.directory_offset + 16..audit.directory_offset + 24].fill(0);
            } else {
                control[audit.payload_offset] = b'X';
            }
            if pe::audit(&control, target).is_ok() {
                return Err(format!("PE audit accepted {label}"));
            }
            let p = s.work.join(format!("{label}.dll"));
            write_new(&p, control)?;
            let actual = run_probe(&s, artifacts, "--resources", &windows_path(&p)?, label)?;
            trace::validate(
                &s.work,
                label,
                &trace::resources(target, kind, false),
                &actual,
            )?;
            if trace::exact(
                &trace::resources(target, trace::Kind::Positive, false),
                &actual,
            )
            .is_ok()
            {
                return Err(format!("positive oracle accepted {label}"));
            }
            if kind == trace::Kind::Altered {
                for ordinary in [true, false] {
                    for stage in ["repeat", "reload"] {
                        let mode = if ordinary { "ordinary" } else { "datafile" };
                        let label = format!("substitute-{mode}-{stage}");
                        let status = sandbox::logged(
                            s.command("/usr/bin/wine", "45s")
                                .env("WINEDLLOVERRIDES", "msimsg=n")
                                .arg(artifacts.join("probe.exe"))
                                .args([
                                    format!("--{label}"),
                                    substitution_path.clone(),
                                    windows_path(&p)?,
                                ]),
                            &s.work,
                            &label,
                        )?;

                        if status.code() != Some(90) {
                            return Err(format!(
                                "{label}: expected deliberate rejection 90, got {status}"
                            ));
                        }
                        trace::validate(
                            &s.work,
                            &label,
                            &trace::substituted(target, ordinary, stage)?,
                            &text(&s.work.join(format!("{label}.stdout")))?,
                        )?;
                        let count = if stage == "repeat" { 1 } else { 3 };
                        let prefix = if ordinary {
                            "loaded module"
                        } else {
                            "datafile source"
                        };
                        let why = if ordinary {
                            "loaded absolute path mismatch"
                        } else {
                            "datafile byte identity"
                        };
                        trace::exact(
                            &format!(
                                "{}probe failure: {why} error=0\n",
                                format!("{prefix}: {substitution_path}\n").repeat(count)
                            ),
                            &text(&s.work.join(format!("{label}.stderr")))?,
                        )?;
                    }
                }
            }
        }
        let mut localized = control_reference.to_vec();
        localized[audit.language_offset..audit.language_offset + 4]
            .copy_from_slice(&0x0410u32.to_le_bytes());
        if pe::audit(&localized, target).is_ok() {
            return Err("localized resource passed English inventory audit".into());
        }
        let p = s.work.join("localized-control.dll");
        write_new(&p, localized)?;
        let actual = run_probe(
            &s,
            artifacts,
            "--language-control",
            &windows_path(&p)?,
            "language-control",
        )?;
        trace::validate(
            &s.work,
            "language-control",
            &trace::language_control(target),
            &actual,
        )?;
        fs::create_dir(s.work.join("missing")).map_err(|e| e.to_string())?;
        let p = s.work.join("missing/msimsg.dll");
        if p.try_exists().map_err(|e| e.to_string())? {
            return Err("missing control exists".into());
        }
        let actual = run_probe(&s, artifacts, "--missing", &windows_path(&p)?, "missing")?;
        trace::validate(&s.work, "missing", &trace::missing(), &actual)?;
        write_new(&s.work.join("observations.txt"), "6 positive processes; 4 load lifecycles; 20 identity-checked positive handles (16 lifecycle payloads plus 4 inventories); 2 absent/altered resource controls; 4 wrong-handle substitutions; 1 localized control; 1 missing-file control\n")?;
        Ok(traces)
    })();
    let cleanup = s.finish();
    match (result, cleanup) {
        (Ok(v), Ok(())) => Ok(v),
        (a, b) => Err(format!(
            "probe={:?}; cleanup={:?}; artifacts={}",
            a.err(),
            b.err(),
            s.work.display()
        )),
    }
}
fn opt_in() -> Result<()> {
    if env::var_os("MPF_MSIMSG_RUNTIME_LIVE").as_deref() == Some(OsStr::new("1")) {
        Ok(())
    } else {
        Err("set MPF_MSIMSG_RUNTIME_LIVE=1".into())
    }
}
#[test]
#[ignore = "explicit opt-in; mandatory bwrap, pinned sources, Wine 11.22 and MinGW; no builder needed"]
fn builtin_baseline() -> Result<()> {
    opt_in()?;
    let root = root()?;
    let target = Target::options()?;
    let work = setup(&root, target, "baseline")?;
    lane(&root, &work, target, None)?;
    Ok(())
}
