//! Linux-only tracked live Wine 11.22 oracle. The image is NOT a PE DLL.
//! Host checks: cargo test -p mpf-vga-runtime --test live_runtime_oracle
//! Baseline: MPF_VGA_RUNTIME_LIVE=1 cargo test -p mpf-vga-runtime --test live_runtime_oracle builtin_baseline -- --ignored --nocapture
//! Paired: same opt-in, native_vga_matches_wine; set MPF_CARGO to a direct installed cargo binary, not a rustup shim.
//! MPF_VGA_RUNTIME_TARGET selects x86_64-pc-windows-gnu (default) or i686-pc-windows-gnu. --build-std is invalid.
//! Every subprocess is bounded and sandboxed; caches/logs/prefixes are under target/. No unconfined fallback.
#![cfg(target_os = "linux")]
use std::{
    env,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
};
#[cfg(test)]
#[path = "data/host.rs"]
mod host;
#[path = "data/paired.rs"]
mod paired;
#[path = "data/pe.rs"]
mod pe;
#[path = "data/sandbox.rs"]
mod sandbox;
#[path = "data/trace.rs"]
mod trace;
#[path = "../../mpf-dsrole-runtime/tests/data/version_resource.rs"]
mod version_resource;
use sandbox::{bounded, checked, fresh, write_new, Session};
type Result<T> = std::result::Result<T, String>;
const PIN: &str = "9f8c4ae4d35c7ff4153267aba9618c026f5f5583";
const MAKEFILE: &str = "MODULE    = vga.dll\nEXTRADLLFLAGS = -Wb,--data-only -Wl,--subsystem,native\n\nVER_PRODUCTVERSION = 6,1,7600,16385\n";
const SOURCES: [(&str, &str); 5] = [
    (
        "dlls/vga/Makefile.in",
        "0f4b3fd54daca36dfea5b5ae5af02ed7f6819d24646d8937fd957e8ff6a134f3",
    ),
    (
        "include/common.ver",
        "912c1754132eea6ecdb669fe7365331a939bebb4abc3cfc695e50b5b63ac9ce0",
    ),
    (
        "tools/makedep.c",
        "40c2b51c54bf426e458724ba05fb5b6df9950f44e7cb0e4cbf58992e37c8bf50",
    ),
    (
        "tools/winebuild/main.c",
        "c5d0f2863c00c090ae82f417a5670b5c898d71f4e3b78bfbe1d68cee4357c01c",
    ),
    (
        "tools/winebuild/spec32.c",
        "63cc882f997f09a4969ba3c0e149b69dcc98b4a79fae6b1e62ad098235b30e84",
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
            return Err("MPF_VGA_RUNTIME_BUILD_STD/--build-std is invalid: vga has no code".into());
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
            env::var_os("MPF_VGA_RUNTIME_TARGET").as_deref(),
            env::var_os("MPF_VGA_RUNTIME_BUILD_STD").as_deref(),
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
            Self::X64 => "/usr/lib/wine/x86_64-windows/vga.dll",
            Self::X86 => "/usr/lib/wine/i386-windows/vga.dll",
        }
    }
    fn prefix_file(self) -> &'static str {
        match self {
            Self::X64 => "prefix/drive_c/windows/system32/vga.dll",
            Self::X86 => "prefix/drive_c/windows/syswow64/vga.dll",
        }
    }
    fn builtin(self) -> &'static str {
        match self {
            Self::X64 => "C:\\windows\\system32\\vga.dll",
            Self::X86 => "C:\\windows\\syswow64\\vga.dll",
        }
    }
    fn candidate(self) -> &'static str {
        match self {
            Self::X64 => "target/vga-runtime/vga.dll",
            Self::X86 => "target/vga-runtime/i686/vga.dll",
        }
    }
}
fn root() -> Result<PathBuf> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())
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
fn image_audit(
    work: &Path,
    label: &str,
    image: &[u8],
    target: Target,
    builtin: bool,
) -> Result<()> {
    let audit = pe::audit(image, target)?;
    pe::marker(image, builtin)?;
    let opt = pe::dword(image, 0x3c)? as usize + 24;
    write_new(
        &work.join(format!("{label}-audit.txt")),
        format!(
            "PASS {target:?} bytes={} builtin={builtin} OS={}.{} DLL-bit=clear native-subsystem=1 entry/code/exports/imports/TLS/exceptions/forwarders=absent full-RT_VERSION=868\n{audit:?}\n",
            image.len(),
            pe::word(image, opt + 40)?,
            pe::word(image, opt + 42)?
        ),
    )
}
fn source_audit(root: &Path, work: &Path) -> Result<()> {
    source_audit_at(&root.join("target/wine"), root, work)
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
        let actual = text(&work.join(format!("{label}.stdout")))?;
        if actual != format!("{hash}  {}\n", p.display()) {
            return Err(format!(
                "source {name} differs from Wine 11.22 commit {PIN}"
            ));
        }
    }
    if fs::read_to_string(cache.join("dlls/vga/Makefile.in")).map_err(|e| e.to_string())?
        != MAKEFILE
    {
        return Err("vga Makefile mismatch".into());
    }
    write_new(&work.join("wine-pin.txt"), format!("Wine 11.22 {PIN}\n"))
}
fn import_audit(s: &str) -> Result<()> {
    let imports = s
        .lines()
        .filter_map(|line| line.trim().strip_prefix("DLL Name: "))
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>();
    if !imports.iter().any(|n| n == "kernel32.dll")
        || !imports.iter().any(|n| n == "version.dll")
        || imports.iter().any(|n| n == "vga.dll")
    {
        return Err(format!("probe import inventory invalid: {imports:?}"));
    }
    Ok(())
}
fn setup(root: &Path, target: Target, label: &str) -> Result<PathBuf> {
    let work = fresh(root, label)?;
    eprintln!("vga {} artifacts: {}", target.triple(), work.display());
    checked(
        &mut bounded(root, &work, OsStr::new("/bin/true"), "10s"),
        &work,
        "confinement-check",
    )
    .map_err(|e| format!("mandatory bwrap unavailable: {e}"))?;
    source_audit(root, &work)?;
    checked(
        bounded(root, &work, OsStr::new(target.gcc()), "30s")
            .args(["-std=c11", "-Wall", "-Wextra", "-Werror"])
            .arg(root.join("crates/mpf-vga-runtime/tests/data/vga-runtime-oracle.c"))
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
        command.env("WINEDLLOVERRIDES", "vga=n");
    }
    checked(
        command
            .arg(artifacts.join("probe.exe"))
            .args([c_mode, path]),
        &s.work,
        label,
    )?;
    trace::stderr(&text(&s.work.join(format!("{label}.stderr")))?, path, mode)?;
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
    let mut s = Session::new(root, work);
    s.native = candidate.is_some();
    let result = (|| -> Result<Vec<String>> {
        checked(
            s.command("/usr/bin/wine", "10s").arg("--version"),
            &s.work,
            "wine-version",
        )?;
        if text(&s.work.join("wine-version.stdout"))? != "wine-11.22\n" {
            return Err("installed Wine must be exactly 11.22".into());
        }
        checked(
            s.command("/usr/bin/wine", "100s")
                .env("WINEDLLOVERRIDES", "vga=b")
                .args(["wineboot.exe", "--init"]),
            &s.work,
            "prefix-init",
        )?;
        let prefix = fs::read(s.work.join(target.prefix_file())).map_err(|e| e.to_string())?;
        image_audit(&s.work, "builtin", &prefix, target, true)?;
        if prefix != fs::read(target.installed()).map_err(|e| e.to_string())? {
            return Err("prefix builtin is not byte-identical to installed image".into());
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
            let p = s.work.join("vga.dll");
            write_new(&p, image)?;
            windows_path(&p)?
        } else {
            target.builtin().into()
        };
        let reference = version_resource::parse_trace(&trace::version_rows(trace::Kind::Positive))?;
        let mut traces = Vec::new();
        for i in 0..2 {
            for (mode, label, expected) in [
                ("--load", format!("load-{i}"), trace::loads(target)),
                (
                    "--resources-ordinary",
                    format!("ordinary-resources-{i}"),
                    trace::ordinary_resources(target),
                ),
                (
                    "--resources",
                    format!("resources-{i}"),
                    trace::resources(target, trace::Kind::Positive),
                ),
            ] {
                let actual = run_probe(&s, artifacts, mode, &path, &label)?;
                trace::validate(&s.work, &label, &expected, &actual)?;
                if mode != "--load" {
                    let versions = trace::versions(&actual)?;
                    version_resource::compare(&reference, &versions)?;
                    write_new(
                        &s.work.join(format!("{label}-semantics.txt")),
                        versions.describe(),
                    )?;
                }
                traces.push(actual);
            }
        }
        if candidate.is_none() {
            let rejected = run_probe(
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
                &rejected,
            )?;
            // Establish native-only non-DLL loading independently of the builder:
            // remove only the builtin marker from an audited installed snapshot.
            let mut unmarked = prefix.clone();
            let at = unmarked
                .windows(16)
                .position(|w| w == b"Wine builtin DLL")
                .ok_or("builtin marker missing")?;
            unmarked[at..at + 16].fill(0);
            pe::audit(&unmarked, target)?;
            pe::marker(&unmarked, false)?;
            fs::create_dir(s.work.join("native-reference")).map_err(|e| e.to_string())?;
            let native_path = s.work.join("native-reference/vga.dll");
            write_new(&native_path, unmarked)?;
            let actual = run_probe(
                &s,
                artifacts,
                "--load-native-reference",
                &windows_path(&native_path)?,
                "native-reference-control",
            )?;
            trace::validate(
                &s.work,
                "native-reference-control",
                &trace::loads(target),
                &actual,
            )?;
        }
        // Keep each lane's primary headers: substitution must reach the changed
        // resource bytes, not fail merely because installed/native layouts differ.
        let control_reference = candidate.unwrap_or(&prefix);
        let audit = pe::audit(control_reference, target)?;
        for kind in [trace::Kind::Absent, trace::Kind::Altered] {
            let mut control = control_reference.to_vec();
            let label = if kind == trace::Kind::Absent {
                "resource-less"
            } else {
                "altered-resource"
            };
            if kind == trace::Kind::Absent {
                control[audit.directory_offset + 16..audit.directory_offset + 24].fill(0);
            } else {
                control[audit.version_offset..audit.version_offset + 868]
                    .copy_from_slice(&trace::version_bytes(kind));
            }
            if pe::audit(&control, target).is_ok() {
                return Err(format!("host audit accepted {label} control"));
            }
            let p = s.work.join(format!("{label}.dll"));
            write_new(&p, control)?;
            let actual = run_probe(&s, artifacts, "--resources", &windows_path(&p)?, label)?;
            trace::validate(&s.work, label, &trace::resources(target, kind), &actual)?;
            let versions = trace::versions(&actual)?;
            if version_resource::compare(&reference, &versions).is_ok()
                || trace::exact(&trace::resources(target, trace::Kind::Positive), &actual).is_ok()
            {
                return Err(format!("live oracle accepted {label} control"));
            }
            if kind == trace::Kind::Altered {
                for stage in ["repeat", "reload"] {
                    let label = format!("substitute-{stage}");
                    let status = sandbox::logged(
                        s.command("/usr/bin/wine", "45s")
                            .arg(artifacts.join("probe.exe"))
                            .args([
                                format!("--substitute-{stage}"),
                                path.clone(),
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
                        &trace::substituted(target, stage)?,
                        &text(&s.work.join(format!("{label}.stdout")))?,
                    )?;
                    let identities = if stage == "repeat" { 1 } else { 3 };
                    let expected_error = format!(
                        "{}probe failure: datafile byte identity error=0\n",
                        format!("datafile source: {path}\n").repeat(identities)
                    );
                    trace::exact(
                        &expected_error,
                        &text(&s.work.join(format!("{label}.stderr")))?,
                    )?;
                }
            }
        }
        // A neutral resource legitimately satisfies an unlisted language. Remove
        // that fallback in a separate control to test genuine language-not-found.
        let mut localized = control_reference.to_vec();
        let r = audit.resource_offset;
        let type_dir = (pe::dword(&localized, r + 20)? & 0x7fffffff) as usize;
        let name_dir = (pe::dword(&localized, r + type_dir + 20)? & 0x7fffffff) as usize;
        localized[r + name_dir + 16..r + name_dir + 20].copy_from_slice(&0x0410u32.to_le_bytes());
        if pe::audit(&localized, target).is_ok() {
            return Err("localized control passed neutral inventory audit".into());
        }
        let localized_path = s.work.join("localized-control.dll");
        write_new(&localized_path, localized)?;
        let localized_trace = run_probe(
            &s,
            artifacts,
            "--language-control",
            &windows_path(&localized_path)?,
            "language-control",
        )?;
        trace::validate(
            &s.work,
            "language-control",
            &trace::language_control(target),
            &localized_trace,
        )?;
        if version_resource::compare(&reference, &trace::versions(&localized_trace)?).is_ok() {
            return Err("localized inventory accepted as neutral parity".into());
        }
        fs::create_dir(s.work.join("missing")).map_err(|e| e.to_string())?;
        let absent = s.work.join("missing/vga.dll");
        if absent.exists() {
            return Err("missing control exists".into());
        }
        let missing = run_probe(
            &s,
            artifacts,
            "--missing",
            &windows_path(&absent)?,
            "missing",
        )?;
        trace::validate(&s.work, "missing", &trace::missing(), &missing)?;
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
#[test]
#[ignore = "explicit opt-in; mandatory bwrap, pinned sources, installed Wine 11.22 and MinGW; no candidate needed"]
fn builtin_baseline() -> Result<()> {
    if env::var_os("MPF_VGA_RUNTIME_LIVE").as_deref() != Some(OsStr::new("1")) {
        return Err("set MPF_VGA_RUNTIME_LIVE=1".into());
    }
    let root = root()?;
    let target = Target::options()?;
    let work = setup(&root, target, "baseline")?;
    lane(&root, &work, target, None)?;
    Ok(())
}
