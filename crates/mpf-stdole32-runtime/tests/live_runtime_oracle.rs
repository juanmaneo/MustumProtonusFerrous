//! Opt-in installed Wine 11.22 / freshly generated native stdole32.tlb oracle.
//! No dependency on the runtime implementation or its resources. See data/model.rs.
#![cfg(target_os = "linux")]
use std::{
    env,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    process::Command,
};
#[path = "data/archive.rs"]
mod archive;
#[path = "data/model.rs"]
mod model;
#[path = "data/pe.rs"]
mod pe;
#[allow(dead_code)]
#[path = "../../mpf-vga-runtime/tests/data/sandbox.rs"]
mod sandbox;
use archive::archive_previous;
use sandbox::{bounded, checked, write_new, Session};
type Result<T> = std::result::Result<T, String>;
const EVIDENCE: &str = "stdole32-runtime-live-oracle";
const PIN: &str = "9f8c4ae4d35c7ff4153267aba9618c026f5f5583";
const SOURCES: [(&str, &str); 6] = [
    (
        "dlls/stdole32.tlb/Makefile.in",
        "c296d11cd889e35c120c4bb89ad137469b984cf7be106a4e94fd56564fc533f0",
    ),
    (
        "dlls/stdole32.tlb/std_ole_v1.idl",
        "ea1aa3ae4fd7b921efb310ef264e8024642e6e3744929153842c15b9fe52190f",
    ),
    (
        "tools/widl/write_sltg.c",
        "3060bb3c9645b77bc26ff4a913a34ab34a5d5cc530606a10be33b90082603795",
    ),
    (
        "tools/widl/register.c",
        "5f9a65742cf761c082446b0106b210e5a3f1f2161b6a0903a0055263b818d290",
    ),
    (
        "dlls/oleaut32/typelib.c",
        "10ee530c71218c837582f9d94eaee70ae49dde1d3951dd48398ae5c9bfc80629",
    ),
    (
        "dlls/oleaut32/typelib.h",
        "efca6340f50030d79a8c5024c1b9bc098defe925777325923bf9c16d6a22cf11",
    ),
];
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    X64,
    X86,
}
impl Target {
    fn parse(v: Option<&OsStr>) -> Result<Self> {
        match v.and_then(OsStr::to_str) {
            None if v.is_none() => Ok(Self::X64),
            Some("x86_64-pc-windows-gnu") => Ok(Self::X64),
            Some("i686-pc-windows-gnu") => Ok(Self::X86),
            _ => Err("expected x86_64-pc-windows-gnu or i686-pc-windows-gnu".into()),
        }
    }
    fn options() -> Result<Self> {
        Self::parse(env::var_os("MPF_STDOLE32_RUNTIME_TARGET").as_deref())
    }
    fn triple(self) -> &'static str {
        if self == Self::X64 {
            "x86_64-pc-windows-gnu"
        } else {
            "i686-pc-windows-gnu"
        }
    }
    fn gcc(self) -> &'static str {
        if self == Self::X64 {
            "/usr/bin/x86_64-w64-mingw32-gcc"
        } else {
            "/usr/bin/i686-w64-mingw32-gcc"
        }
    }
    fn objdump(self) -> &'static str {
        if self == Self::X64 {
            "/usr/bin/x86_64-w64-mingw32-objdump"
        } else {
            "/usr/bin/i686-w64-mingw32-objdump"
        }
    }
    fn installed(self) -> &'static str {
        if self == Self::X64 {
            "/usr/lib/wine/x86_64-windows/stdole32.tlb"
        } else {
            "/usr/lib/wine/i386-windows/stdole32.tlb"
        }
    }
    fn prefix(self) -> &'static str {
        if self == Self::X64 {
            "prefix/drive_c/windows/system32/stdole32.tlb"
        } else {
            "prefix/drive_c/windows/syswow64/stdole32.tlb"
        }
    }
    fn builtin(self) -> &'static str {
        if self == Self::X64 {
            "C:\\windows\\system32\\stdole32.tlb"
        } else {
            "C:\\windows\\syswow64\\stdole32.tlb"
        }
    }
    fn candidate(self) -> &'static str {
        if self == Self::X64 {
            "target/stdole32-runtime/stdole32.tlb"
        } else {
            "target/stdole32-runtime/i686/stdole32.tlb"
        }
    }
    fn headers(self) -> (u16, u16) {
        if self == Self::X64 {
            (0x8664, 0x20b)
        } else {
            (0x14c, 0x10b)
        }
    }
    fn pointers(self) -> usize {
        if self == Self::X64 {
            8
        } else {
            4
        }
    }
}
fn root() -> Result<PathBuf> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())
}
fn read(p: &Path) -> Result<Vec<u8>> {
    fs::read(p).map_err(|e| format!("{}: {e}", p.display()))
}
fn text(p: &Path) -> Result<String> {
    String::from_utf8(read(p)?)
        .map(|s| s.replace("\r\n", "\n"))
        .map_err(|e| e.to_string())
}
fn exact(expected: &str, actual: &str) -> Result<()> {
    if expected == actual {
        return Ok(());
    }
    let n = expected
        .lines()
        .zip(actual.lines())
        .position(|(a, b)| a != b)
        .unwrap_or(expected.lines().count().min(actual.lines().count()));
    Err(format!(
        "trace mismatch line {}: expected {:?}, actual {:?}",
        n + 1,
        expected.lines().nth(n),
        actual.lines().nth(n)
    ))
}
fn windows_path(p: &Path) -> Result<String> {
    let s = p.to_str().ok_or("non UTF-8 path")?;
    if !p.is_absolute()
        || !s.is_ascii()
        || s.contains(['\\', '"', '\0', '\r', '\n', '\t', ' '])
        || s.len() + 2 >= 240
    {
        return Err("unsafe Windows path".into());
    }
    Ok(format!("Z:{}", s.replace('/', "\\")))
}
fn expected_main(t: Target, a: &pe::Audit) -> Result<String> {
    let mut s = String::new();
    for round in 0..2 {
        for mode in ["normal", "datafile", "image"] {
            let context = format!("{round}-{mode}");
            if mode == "normal" {
                s.push_str(&format!("pe context={context} machine={:04x} subsystem=3 version=6.0 os=1.0 dll=1 entry=0 code=0 imports=0 exports=0 tls=0\nrepeat context={context} same=1 retained=1\n",t.headers().0));
            } else {
                s.push_str(&format!(
                    "mapping context={context} tagged=1 registered=0\n"
                ));
            }
            s.push_str(&pe::resources(a, &context)?);
            if mode == "normal" {
                s.push_str(&model::com(t.pointers()));
            }
            s.push_str(&format!("unload context={context} gone=1\n"));
        }
    }
    s.push_str("complete normal=2 datafile=2 image=2 leaves=18 com=2\n");
    Ok(s)
}
fn setup(root: &Path, t: Target, label: &str) -> Result<(PathBuf, Vec<u8>, pe::Audit)> {
    let work = sandbox::fresh_in(root, EVIDENCE, label)?;
    eprintln!("stdole32 {} artifacts: {}", t.triple(), work.display());
    checked(
        &mut bounded(root, &work, OsStr::new("/bin/true"), "10s"),
        &work,
        "confinement-check",
    )?;
    for (i, (name, hash)) in SOURCES.iter().enumerate() {
        let p = root.join("target/wine").join(name);
        let label = format!("source-{i}");
        checked(
            bounded(root, &work, OsStr::new("/usr/bin/sha256sum"), "10s").arg(&p),
            &work,
            &label,
        )?;
        exact(
            &format!("{hash}  {}\n", p.display()),
            &text(&work.join(format!("{label}.stdout")))?,
        )?;
    }
    write_new(&work.join("source-pin.txt"), format!("Wine 11.22 {PIN}\n"))?;
    checked(
        bounded(root, &work, OsStr::new(t.gcc()), "30s")
            .args(["-std=c11", "-Wall", "-Wextra", "-Werror"])
            .arg(root.join("crates/mpf-stdole32-runtime/tests/data/stdole32-runtime-oracle.c"))
            .arg("-o")
            .arg(work.join("probe.exe"))
            .args(["-loleaut32", "-lole32"]),
        &work,
        "compile",
    )?;
    checked(
        bounded(root, &work, OsStr::new(t.objdump()), "10s")
            .arg("-p")
            .arg(work.join("probe.exe")),
        &work,
        "probe-pe",
    )?;
    let imports = text(&work.join("probe-pe.stdout"))?;
    if imports
        .lines()
        .filter_map(|l| l.trim().strip_prefix("DLL Name: "))
        .any(|s| s.to_ascii_lowercase().contains("stdole32"))
    {
        return Err("probe imports target".into());
    }
    let image = read(Path::new(t.installed()))?;
    pe::marker(&image, true)?;
    let audit = pe::audit(&image, t)?;
    static_controls(&image, t, &audit)?;
    // Both wrapper architectures carry the same old Win32 typelib (apart from six gaps).
    let other = if t == Target::X64 {
        Target::X86
    } else {
        Target::X64
    };
    let other_image = read(Path::new(other.installed()))?;
    let other_audit = pe::audit(&other_image, other)?;
    if pe::canonical(&audit.leaf("TYPELIB")?.data)?
        != pe::canonical(&other_audit.leaf("TYPELIB")?.data)?
    {
        return Err("installed wrappers disagree on Win32 SLTG".into());
    }
    write_new(&work.join("expected-main.txt"), expected_main(t, &audit)?)?;
    write_new(&work.join("expected-com.txt"), model::com(t.pointers()))?;
    Ok((work, image, audit))
}
fn command(s: &Session<'_>, native: bool) -> Command {
    let mut c = s.command("/usr/bin/wine", "60s");
    c.env(
        "WINEDLLOVERRIDES",
        if native {
            "stdole32.tlb=n"
        } else {
            "stdole32.tlb=b"
        },
    );
    c
}
#[derive(Debug, PartialEq, Eq)]
struct Trace {
    stdout: String,
    stderr: String,
}
fn normalize_loaded(stderr: &str, path: &str, count: usize) -> Result<String> {
    if stderr.lines().count() != count || !stderr.ends_with('\n') {
        return Err(format!("unexpected loaded-path stderr: {stderr:?}"));
    }
    for line in stderr.lines() {
        let actual = line
            .strip_prefix("loaded module: ")
            .ok_or("unexpected stderr diagnostic")?;
        if !actual.eq_ignore_ascii_case(path) {
            return Err(format!("loaded {actual:?}, expected {path:?}"));
        }
    }
    Ok("loaded module: <MODULE>\n".repeat(count))
}
fn raw(
    s: &Session<'_>,
    artifacts: &Path,
    native: bool,
    mode: &str,
    path: &str,
    label: &str,
) -> Result<(Option<i32>, String, String)> {
    let status = sandbox::logged(
        command(s, native)
            .arg(artifacts.join("probe.exe"))
            .args([mode, path]),
        &s.work,
        label,
    )?;
    Ok((
        status.code(),
        text(&s.work.join(format!("{label}.stdout")))?,
        text(&s.work.join(format!("{label}.stderr")))?,
    ))
}
fn probe(
    s: &Session<'_>,
    artifacts: &Path,
    native: bool,
    mode: &str,
    path: &str,
    label: &str,
) -> Result<Trace> {
    let (code, stdout, stderr) = raw(s, artifacts, native, mode, path, label)?;
    if code != Some(0) {
        return Err(format!(
            "{label}: exit {code:?}; {stderr}; {}",
            s.work.display()
        ));
    }
    Ok(Trace {
        stdout,
        stderr: normalize_loaded(&stderr, path, if mode == "--main" { 4 } else { 1 })?,
    })
}
fn unmark(image: &[u8]) -> Result<Vec<u8>> {
    let positions = image
        .windows(16)
        .enumerate()
        .filter_map(|(i, w)| (w == b"Wine builtin DLL").then_some(i))
        .collect::<Vec<_>>();
    if positions.len() != 1 {
        return Err("expected one builtin marker".into());
    }
    let mut image = image.to_vec();
    image[positions[0]..positions[0] + 16].fill(0);
    pe::marker(&image, false)?;
    Ok(image)
}
fn control_file(s: &Session<'_>, name: &str, image: &[u8]) -> Result<String> {
    let dir = s.work.join(name);
    fs::create_dir(&dir).map_err(|e| e.to_string())?;
    let p = dir.join("stdole32.tlb");
    write_new(&p, image)?;
    windows_path(&p)
}
fn rejected(
    s: &Session<'_>,
    artifacts: &Path,
    mode: &str,
    path: &str,
    label: &str,
    reason: &str,
    loaded: bool,
) -> Result<()> {
    let (code, out, err) = raw(s, artifacts, true, mode, path, label)?;
    let prefix = if loaded {
        format!("loaded module: {path}\n")
    } else {
        String::new()
    };
    let diagnostic = err
        .strip_prefix(&prefix)
        .ok_or_else(|| format!("{label}: wrong loaded-path diagnostic {err:?}"))?;
    let number = diagnostic
        .strip_prefix(&format!("probe failure: {reason} error="))
        .and_then(|s| s.strip_suffix('\n'));
    if code != Some(90)
        || !out.is_empty()
        || number.is_none_or(|s| s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(format!(
            "{label}: negative control did not fail as expected: {code:?} {out:?} {err:?}"
        ));
    }
    Ok(())
}
fn controls(
    s: &Session<'_>,
    artifacts: &Path,
    t: Target,
    reference: &[u8],
    audit: &pe::Audit,
    expected: &str,
) -> Result<()> {
    let path = control_file(s, "native-reference", reference)?;
    exact(
        expected,
        &probe(s, artifacts, true, "--main", &path, "native-reference")?.stdout,
    )?;
    rejected(
        s,
        artifacts,
        "--wrong-handle",
        &path,
        "wrong-handle",
        "resource identity",
        true,
    )?;
    let missing = windows_path(&s.work.join("missing/stdole32.tlb"))?;
    rejected(
        s,
        artifacts,
        "--main",
        &missing,
        "missing-native",
        "load/path",
        false,
    )?;
    let mut changed = reference.to_vec();
    let tl = audit.leaf("TYPELIB")?;
    let at = tl.offset + 0xe7;
    if pe::word(&changed, at)? != 19 {
        return Err("VARTYPE control precondition".into());
    }
    changed[at..at + 2].copy_from_slice(&3u16.to_le_bytes());
    let path = control_file(s, "altered-vartype", &changed)?;
    let trace = probe(s, artifacts, true, "--com", &path, "altered-vartype")?;
    let com = model::com(t.pointers());
    let old="var type=0 index=0 name=Data1 memid=40000000 kind=0 offset=0 flags=0 paramflags=1 desc=19\n";
    if !com.contains(old) {
        return Err("VARTYPE expected-model precondition".into());
    }
    let changed_com = com.replacen(old, &old.replace("desc=19", "desc=3"), 1);
    exact(&changed_com, &trace.stdout)?;
    if exact(&com, &trace.stdout).is_ok() {
        return Err("semantic control accepted".into());
    }
    let mut changed = reference.to_vec();
    let reg = audit.leaf("WINE_REGISTRY")?;
    let offset = reg
        .data
        .windows(14)
        .position(|w| w == b"OLE Automation")
        .ok_or("registry mutation precondition")?;
    changed[reg.offset + offset] = b'X';
    let path = control_file(s, "altered-registration", &changed)?;
    let trace = probe(s, artifacts, true, "--main", &path, "altered-registration")?;
    // The entire trace must differ only at the six registration leaf reports.
    let old = reg
        .data
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let mut data = reg.data.clone();
    data[offset] = b'X';
    let new = data.iter().map(|b| format!("{b:02x}")).collect::<String>();
    if expected.matches(&old).count() != 6 {
        return Err("registration trace precondition".into());
    }
    let changed_expected = expected.replace(&old, &new);
    exact(&changed_expected, &trace.stdout)?;
    if trace.stdout == expected {
        return Err("registration control accepted".into());
    }
    let mut changed = reference.to_vec();
    changed[tl.offset] = b'X';
    let path = control_file(s, "corrupt-typelib", &changed)?;
    // --wrong-handle fails too early; --com goes through the real typelib reader.
    let (code, out, err) = raw(s, artifacts, true, "--com", &path, "corrupt-typelib")?;
    let first =
        format!("loaded module: {path}\nHRESULT=80029c4a\nprobe failure: LoadTypeLibEx error=");
    if code != Some(90) || !out.is_empty() || !err.starts_with(&first) || err.lines().count() != 3 {
        return Err(format!("corrupt SLTG control: {code:?} {err:?}"));
    }
    Ok(())
}
fn lane(
    root: &Path,
    artifacts: &Path,
    t: Target,
    baseline: &[u8],
    audit: &pe::Audit,
    candidate: Option<&[u8]>,
) -> Result<Vec<Trace>> {
    let work = artifacts.join(if candidate.is_some() {
        "candidate"
    } else {
        "builtin"
    });
    fs::create_dir(&work).map_err(|e| e.to_string())?;
    sandbox::prepare(&work)?;
    let mut s = Session::named(root, work, "stdole32");
    s.native = candidate.is_some();
    let result = (|| -> Result<Vec<Trace>> {
        checked(command(&s, false).arg("--version"), &s.work, "wine-version")?;
        exact("wine-11.22\n", &text(&s.work.join("wine-version.stdout"))?)?;
        checked(
            command(&s, false).args(["wineboot.exe", "--init"]),
            &s.work,
            "prefix-init",
        )?;
        let prefix = read(&s.work.join(t.prefix()))?;
        if prefix != baseline {
            return Err("prefix is not byte-identical to installed Wine".into());
        }
        pe::marker(&prefix, true)?;
        write_new(
            &s.work.join("installed-proof.txt"),
            format!("prefix byte-identical to {}\n", t.installed()),
        )?;
        let native = candidate.is_some();
        let path = if let Some(image) = candidate {
            pe::marker(image, false)?;
            control_file(&s, "module", image)?
        } else {
            t.builtin().into()
        };
        let expected = expected_main(t, audit)?;
        let mut traces = Vec::new();
        for i in 0..2 {
            let trace = probe(&s, artifacts, native, "--main", &path, &format!("main-{i}"))?;
            exact(&expected, &trace.stdout)?;
            traces.push(trace);
        }
        if traces[0] != traces[1] {
            return Err("repeated full stdout/stderr differ".into());
        }
        let reference = match candidate {
            Some(image) => image.to_vec(),
            None => unmark(baseline)?,
        };
        let reference_audit = pe::audit(&reference, t)?;
        controls(&s, artifacts, t, &reference, &reference_audit, &expected)?;
        if candidate.is_none() {
            // A marked copy with =b may be redirected to the installed module. Alter
            // the actual installed source in a read-only overlay after kill AND wait.
            s.finish()?;
            s.active = true;
            let mut altered = baseline.to_vec();
            let reg = audit.leaf("WINE_REGISTRY")?;
            altered[reg.offset] = b'X';
            let p = s.work.join("installed-overlay.tlb");
            write_new(&p, &altered)?;
            s.overlays.push((p, PathBuf::from(t.installed())));
            let trace = probe(
                &s,
                artifacts,
                false,
                "--main",
                &windows_path(Path::new(t.installed()))?,
                "altered-installed",
            )?;
            let old = reg
                .data
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>();
            let mut data = reg.data.clone();
            data[0] = b'X';
            let new = data.iter().map(|b| format!("{b:02x}")).collect::<String>();
            exact(&expected.replace(&old, &new), &trace.stdout)?;
            if trace.stdout == expected {
                return Err("installed overlay control silently fell back".into());
            }
        }
        write_new(&s.work.join("summary.txt"),"PASS two exact full traces; native-reference, meaningful VARTYPE, registration, corrupted SLTG, wrong-handle and missing-path controls\n")?;
        Ok(traces)
    })();
    let cleanup = s.finish();
    match (result, cleanup) {
        (Ok(t), Ok(())) => Ok(t),
        (a, b) => Err(format!(
            "lane={:?}; cleanup={:?}; {}",
            a.err(),
            b.err(),
            s.work.display()
        )),
    }
}
fn build(root: &Path, work: &Path, t: Target) -> Result<Vec<u8>> {
    let cargo = PathBuf::from(
        env::var_os("MPF_CARGO").ok_or("MPF_CARGO must name the direct installed cargo")?,
    );
    let real = cargo.canonicalize().map_err(|e| e.to_string())?;
    if !cargo.is_absolute() || real.file_name() != Some(OsStr::new("cargo")) {
        return Err("MPF_CARGO is not a direct cargo executable".into());
    }
    let bin = real.parent().ok_or("cargo parent")?;
    let output = archive_previous(root, work, t)?;
    checked(
        sandbox::bounded_build(root, work, real.as_os_str(), "600s")
            .env(
                "PATH",
                env::join_paths([bin, Path::new("/usr/bin"), Path::new("/bin")])
                    .map_err(|e| e.to_string())?,
            )
            .env("RUSTC", bin.join("rustc"))
            .args([
                "run",
                "--locked",
                "--offline",
                "--package",
                "xtask",
                "--",
                "stdole32-tlb",
                "--target",
                t.triple(),
            ]),
        work,
        "build-candidate",
    )?;
    let meta =
        fs::symlink_metadata(&output).map_err(|e| format!("no fresh {}: {e}", output.display()))?;
    if !meta.file_type().is_file() || output.canonicalize().map_err(|e| e.to_string())? != output {
        return Err("unsafe fresh candidate path".into());
    }
    let image = read(&output)?;
    pe::marker(&image, false)?;
    let audit = pe::audit(&image, t)?;
    static_controls(&image, t, &audit)?;
    write_new(&work.join("fresh-candidate.tlb"), &image)?;
    Ok(image)
}
// Exercise the independent auditor before trusting it on either valid image.
fn static_controls(image: &[u8], t: Target, audit: &pe::Audit) -> Result<()> {
    let mut cases = Vec::new();
    for directory in 0..16 {
        if directory != 2 {
            cases.push((audit.directories + directory * 8, 1));
        }
    }
    let p = pe::dword(image, 0x3c)? as usize;
    cases.extend([
        (p + 24 + 16, 1),
        (p + 24 + 68, 1),
        (p + 24 + 40, 4),
        (p + 4, 0),
    ]);
    cases.extend([
        (audit.leaf("WINE_REGISTRY")?.offset, b'X'),
        (audit.leaf("#16")?.offset + 6, b'X'),
        (audit.leaf("TYPELIB")?.offset, b'X'),
    ]);
    for (offset, value) in cases {
        let mut changed = image.to_vec();
        changed[offset] = value;
        if pe::audit(&changed, t).is_ok() {
            return Err(format!(
                "PE/resource auditor accepted mutation at {offset:#x}"
            ));
        }
    }
    Ok(())
}
fn opt_in() -> Result<()> {
    if env::var_os("MPF_STDOLE32_RUNTIME_LIVE").as_deref() == Some(OsStr::new("1")) {
        Ok(())
    } else {
        Err("set MPF_STDOLE32_RUNTIME_LIVE=1".into())
    }
}
#[test]
fn helpers_reject_broad_normalization_and_invalid_targets() {
    assert_eq!(Target::parse(None), Ok(Target::X64));
    assert_eq!(
        Target::parse(Some(OsStr::new("i686-pc-windows-gnu"))),
        Ok(Target::X86)
    );
    assert!(Target::parse(Some(OsStr::new("aarch64-pc-windows-gnu"))).is_err());
    assert_eq!(windows_path(Path::new("/a/b")).unwrap(), "Z:\\a\\b");
    assert!(windows_path(Path::new("/a b")).is_err());
    assert_eq!(
        normalize_loaded("loaded module: Z:\\a\n", "Z:\\a", 1).unwrap(),
        "loaded module: <MODULE>\n"
    );
    for err in [
        "",
        "loaded module: Z:\\other\n",
        "loaded module: Z:\\a\nnoise\n",
        "loaded module: Z:\\a",
    ] {
        assert!(normalize_loaded(err, "Z:\\a", 1).is_err());
    }
    assert!(pe::audit(b"truncated", Target::X64).is_err());
    assert!(pe::canonical(&[0; 4078]).is_err());
    assert_eq!(pe::PADDING, [0xbb3, 0xbb4, 0xc93, 0xc94, 0xeb3, 0xeb4]);
}
#[test]
#[ignore = "explicit opt-in; installed Wine 11.22 baseline; mandatory bwrap"]
fn builtin_baseline() -> Result<()> {
    opt_in()?;
    let root = root()?;
    let t = Target::options()?;
    let (work, image, audit) = setup(&root, t, "baseline")?;
    lane(&root, &work, t, &image, &audit, None).map(|_| ())
}
#[test]
#[ignore = "explicit opt-in; paired installed Wine/fresh native build; mandatory bwrap"]
fn native_stdole32_matches_wine() -> Result<()> {
    opt_in()?;
    let root = root()?;
    let t = Target::options()?;
    let (work, baseline, audit) = setup(&root, t, "paired")?;
    let builtin = lane(&root, &work, t, &baseline, &audit, None)?;
    let image = build(&root, &work, t)?;
    let native = lane(&root, &work, t, &baseline, &audit, Some(&image))?;
    if builtin != native {
        return Err("paired full stdout/stderr differ".into());
    }
    write_new(&work.join("paired-summary.txt"),format!("PASS {}: two repeated full baseline/native stdout and narrowly path-normalized stderr equal; independent six-type/17-variable/11-function/24-parameter model; 18 resource leaves per trace; controls; kill AND wait\n",t.triple()))
}
