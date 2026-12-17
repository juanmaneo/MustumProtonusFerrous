//! Independent, opt-in Wine 11.22 shdoclc oracle. Never imports the runtime
//! crate: the expected trace comes from `data/wine_sources.rs`, which derives
//! every resource leaf from the pinned `target/wine` sources. Builtin (`=b`)
//! and freshly built native (`=n`) images must produce identical main,
//! fallback and menu traces; the main trace must also equal the derived one.
#![cfg(target_os = "linux")]
use std::{
    env,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
};
// Shared hardened sandbox; VGA-specific defaults (`fresh`, `Session::new`) are unused here.
#[allow(dead_code)]
#[path = "../../mpf-vga-runtime/tests/data/sandbox.rs"]
mod sandbox;
#[allow(dead_code)]
#[path = "data/wine_sources.rs"]
mod wine_sources;
use sandbox::{bounded, checked, write_new, Session};
type Result<T> = std::result::Result<T, String>;

const MODULE: &str = "shdoclc";
const EVIDENCE: &str = "shdoclc-runtime-live-oracle";
const PIN: &str = "9f8c4ae4d35c7ff4153267aba9618c026f5f5583";
const SOURCES: [(&str, &str); 15] = [
    (
        "dlls/shdoclc/Makefile.in",
        "b3b7cd507cf3af242dc8ffd27621e626621363f7badf8b2b78e16a92d6062ab3",
    ),
    (
        "dlls/shdoclc/shdoclc.rc",
        "92491359787ee2d400979b80fe7818fbc87bc377880d3c0570b8772caf2821df",
    ),
    (
        "dlls/shdoclc/shdoclc.h",
        "be1906226595578dcd283c1d70deac574f19a5b24dc58898a52b6931ff5a6fd1",
    ),
    (
        "dlls/shdoclc/ERROR.HTM",
        "e0f804cf6da295c5ab8047e19493cfbe0d29dd4e72845b4c53849a3031804bf1",
    ),
    (
        "include/mshtmcid.h",
        "8eda7502bfb704cddf9db22957ca6b3b3a6dde89ccdc0b2fa6bea4220af520a1",
    ),
    (
        "tools/wrc/po.c",
        "9eddee910e5415ad30b940c3f8ee52d5229d1a0f26eb63c320b87d88029bf703",
    ),
    (
        "tools/wrc/genres.c",
        "cd347870e341ebdd27a8142b4e21fd91e83ed85f59c1532df3d9b283c12c4666",
    ),
    (
        "tools/wrc/parser.y",
        "c3aeb23756c3b19e75345fe2934274b0850ecc1b59ff19c5d1d7c84cc509ebc9",
    ),
    (
        "tools/wrc/parser.l",
        "f5636185449fd246d2276fccf2c708f0af8093eb377220ab598f2b70494e5f7b",
    ),
    (
        "tools/wrc/wrc.c",
        "6868bd1b4b94e16a693ecf132b629f95c49946e4f4f4176b0ca4261a8e4d87f8",
    ),
    (
        "tools/wrc/newstruc.c",
        "39bdd9954f0f082872070dba43e7823a581284678fe037d10932fbf01678113f",
    ),
    (
        "tools/wrc/utils.c",
        "2a85a6c4207cbaa3483790738a95affa485323e57648b75026a2c624db7163cc",
    ),
    (
        "tools/wrc/wrctypes.h",
        "fd3201481c9c2cbdeba1118185afab2fb10825fed419414e02a7493e36b6bcd7",
    ),
    (
        "tools/winebuild/res32.c",
        "5a7b470f9f03ecf23ba814b265b4f22ededfc8b2522963257c878b9fa68e3de3",
    ),
    (
        "tools/makedep.c",
        "40c2b51c54bf426e458724ba05fb5b6df9950f44e7cb0e4cbf58992e37c8bf50",
    ),
];
const PO_SHA256: &str = include_str!("data/po.sha256");
const FNV_BASIS: u32 = 2_166_136_261;
/// German menu text (`Memory Monitor`): the content control alters one character.
const CONTROL_TEXT: &str = "Speichermonitor";
const CONTROL_LEAF: &str = "leaf 4:24641 0007 ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    X64,
    X86,
}
impl Target {
    fn parse(value: Option<&OsStr>) -> Result<Self> {
        match value.map(|v| v.to_str()) {
            None | Some(Some("x86_64-pc-windows-gnu")) => Ok(Self::X64),
            Some(Some("i686-pc-windows-gnu")) => Ok(Self::X86),
            _ => Err("expected x86_64-pc-windows-gnu or i686-pc-windows-gnu".into()),
        }
    }
    fn options() -> Result<Self> {
        Self::parse(env::var_os("MPF_SHDOCLC_RUNTIME_TARGET").as_deref())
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
            Self::X64 => "/usr/lib/wine/x86_64-windows/shdoclc.dll",
            Self::X86 => "/usr/lib/wine/i386-windows/shdoclc.dll",
        }
    }
    fn prefix_file(self) -> &'static str {
        match self {
            Self::X64 => "prefix/drive_c/windows/system32/shdoclc.dll",
            Self::X86 => "prefix/drive_c/windows/syswow64/shdoclc.dll",
        }
    }
    fn builtin(self) -> &'static str {
        match self {
            Self::X64 => "C:\\windows\\system32\\shdoclc.dll",
            Self::X86 => "C:\\windows\\syswow64\\shdoclc.dll",
        }
    }
    fn candidate(self) -> &'static str {
        match self {
            Self::X64 => "target/shdoclc-runtime/shdoclc.dll",
            Self::X86 => "target/shdoclc-runtime/i686/shdoclc.dll",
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
fn exact(expected: &str, actual: &str) -> Result<()> {
    if expected == actual {
        return Ok(());
    }
    let line = first_difference(expected, actual);
    Err(format!(
        "trace mismatch at line {}: expected {:?}, actual {:?}",
        line + 1,
        expected.lines().nth(line),
        actual.lines().nth(line)
    ))
}
fn first_difference(a: &str, b: &str) -> usize {
    a.lines()
        .zip(b.lines())
        .position(|(x, y)| x != y)
        .unwrap_or(a.lines().count().min(b.lines().count()))
}
fn windows_path(p: &Path) -> Result<String> {
    let s = p.to_str().ok_or("non UTF-8 path")?;
    if !p.is_absolute()
        || !s.is_ascii()
        || s.contains(['\\', '"', '\0', '\r', '\n', '\t', ' '])
        || s.len() + 2 >= 240
    {
        return Err(format!("unsafe Windows path {s:?}"));
    }
    Ok(format!("Z:{}", s.replace('/', "\\")))
}

fn fnv(mut h: u32, data: &[u8]) -> u32 {
    for b in data {
        h ^= u32::from(*b);
        h = h.wrapping_mul(16_777_619);
    }
    h
}

/// `T:N` as the probe prints a resource name (`#N` ids lose the hash).
fn probe_name(kind: u16, name: &str) -> String {
    format!("{kind}:{}", name.strip_prefix('#').unwrap_or(name))
}

/// Resource rows of one lifecycle phase, from the derived leaves (PE order).
fn expected_resources(leaves: &[wine_sources::Leaf], verbose: bool) -> String {
    let mut names: Vec<String> = Vec::new();
    for (kind, name, _, _) in leaves {
        let n = probe_name(*kind, name);
        if names.last() != Some(&n) {
            names.push(n);
        }
    }
    let types = {
        let mut t: Vec<u16> = leaves.iter().map(|l| l.0).collect();
        t.dedup();
        t.len()
    };
    let mut s = format!(
        "{} {} types={types} names={} leaves={}\n",
        if verbose { "names" } else { "names-again" },
        names.join(" "),
        names.len(),
        leaves.len()
    );
    let mut all = FNV_BASIS;
    for (kind, name, language, data) in leaves {
        if verbose {
            s.push_str(&format!(
                "leaf {} {language:04x} size={} fnv={:08x}\n",
                probe_name(*kind, name),
                data.len(),
                fnv(FNV_BASIS, data)
            ));
        }
        all = fnv(all, data);
    }
    s.push_str(&format!("summary fnv={all:08x}\n"));
    s
}

/// The main trace derived from Makefile.in (`--data-only`), wrc and the po files.
fn expected_main(target: Target, d: &wine_sources::Derived) -> String {
    let (machine, characteristics, dll_characteristics) = match target {
        Target::X64 => ("8664", "202e", "0160"),
        Target::X86 => ("014c", "210e", "0140"),
    };
    let mut s = format!(
        "header machine={machine} characteristics={characteristics} subsystem=3 subsystem-version=6.0 os-version=1.0 image-version=0.0 dll-characteristics={dll_characteristics} entry=0\n\
         directories export=0 imported-dlls=0 tls=0 exception=0 resource-in-rsrc=1 executable-sections=0 writable-sections=0\n\
         ldr attach entry-null=1 image-dll=1\n"
    );
    s.push_str(&expected_resources(&d.leaves, true));
    s.push_str("repeat same-handle=1\nunload gone=1\n");
    s.push_str(&expected_resources(&d.leaves, false));
    s.push_str("final gone=1\ndatafile tagged=1 registered=0 module-handle=0\n");
    s.push_str(&expected_resources(&d.leaves, false));
    s.push_str("datafile freed=1\n");
    s
}

fn source_audit(root: &Path, work: &Path) -> Result<wine_sources::Derived> {
    let cache = root.join("target/wine");
    for (i, (name, hash)) in SOURCES.iter().enumerate() {
        let p = cache.join(name);
        fs::metadata(&p).map_err(|e| {
            format!(
                "missing pinned source {}: {e}; fetch individually at Wine 11.22 commit {PIN}",
                p.display()
            )
        })?;
        let label = format!("source-{i}");
        checked(
            bounded(root, work, OsStr::new("/usr/bin/sha256sum"), "10s").arg(&p),
            work,
            &label,
        )?;
        exact(
            &format!("{hash}  {}\n", p.display()),
            &text(&work.join(format!("{label}.stdout")))?,
        )
        .map_err(|e| format!("source {name} differs from Wine 11.22 commit {PIN}: {e}"))?;
    }
    // makedep builds LINGUAS from every po/*.po: the directory must hold exactly the audited set.
    let listed: Vec<&str> = PO_SHA256
        .lines()
        .map(|l| l.split_once("  ").map_or("", |p| p.1))
        .collect();
    let mut present: Vec<String> = fs::read_dir(cache.join("po"))
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with(".po"))
        .map(|n| format!("po/{n}"))
        .collect();
    present.sort();
    if present != listed {
        return Err(format!(
            "po/*.po set differs from the audited {} files",
            listed.len()
        ));
    }
    checked(
        bounded(root, work, OsStr::new("/usr/bin/sha256sum"), "20s")
            .args(listed.iter().map(|n| cache.join(n))),
        work,
        "source-po",
    )?;
    let prefix = format!("  {}/", cache.display());
    exact(
        PO_SHA256,
        &text(&work.join("source-po.stdout"))?.replace(&prefix, "  "),
    )
    .map_err(|e| format!("po files differ from Wine 11.22 commit {PIN}: {e}"))?;
    exact(
        "MODULE    = shdoclc.dll\n\nEXTRADLLFLAGS = -Wb,--data-only\n\nSOURCES = \\\n\tshdoclc.rc\n",
        &text(&cache.join("dlls/shdoclc/Makefile.in"))?,
    )?;
    write_new(&work.join("wine-pin.txt"), format!("Wine 11.22 {PIN}\n"))?;
    let derived = wine_sources::derive(&cache)?;
    if derived.leaves.len() != 118 {
        return Err(format!("derived {} leaves", derived.leaves.len()));
    }
    Ok(derived)
}

fn marker(image: &[u8], builtin: bool) -> Result<()> {
    if image.windows(16).any(|w| w == b"Wine builtin DLL") == builtin {
        Ok(())
    } else {
        Err(format!("builtin marker presence must be {builtin}"))
    }
}

fn setup(root: &Path, target: Target, label: &str) -> Result<(PathBuf, wine_sources::Derived)> {
    let work = sandbox::fresh_in(root, EVIDENCE, label)?;
    eprintln!("{MODULE} {} artifacts: {}", target.triple(), work.display());
    checked(
        &mut bounded(root, &work, OsStr::new("/bin/true"), "10s"),
        &work,
        "confinement-check",
    )?;
    let derived = source_audit(root, &work)?;
    checked(
        bounded(root, &work, OsStr::new(target.gcc()), "30s")
            .args(["-std=c11", "-Wall", "-Wextra", "-Werror"])
            .arg(root.join("crates/mpf-shdoclc-runtime/tests/data/shdoclc-runtime-oracle.c"))
            .arg("-o")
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
    let imports: Vec<String> = text(&work.join("probe-pe.stdout"))?
        .lines()
        .filter_map(|l| l.trim().strip_prefix("DLL Name: "))
        .map(str::to_ascii_lowercase)
        .collect();
    if imports.iter().any(|n| n.contains(MODULE)) || !imports.iter().any(|n| n == "kernel32.dll") {
        return Err("probe must not import the module under test".into());
    }
    write_new(
        &work.join("expected-main.txt"),
        expected_main(target, &derived),
    )?;
    Ok((work, derived))
}

/// Runs one probe mode; returns (exit code, stdout). stderr may carry only the
/// loaded-module path.
fn probe_status(
    s: &Session<'_>,
    artifacts: &Path,
    args: &[String],
    path: &str,
    label: &str,
) -> Result<(i32, String)> {
    let status = sandbox::logged(
        s.command("/usr/bin/wine", "60s")
            .arg(artifacts.join("probe.exe"))
            .args(args),
        &s.work,
        label,
    )?;
    let stderr = text(&s.work.join(format!("{label}.stderr")))?;
    for line in stderr.lines() {
        let loaded = line
            .strip_prefix("loaded module: ")
            .ok_or_else(|| format!("{label}: unexpected stderr {line:?}"))?;
        if !loaded.eq_ignore_ascii_case(path) {
            return Err(format!("{label}: loaded {loaded:?}, expected {path:?}"));
        }
    }
    if stderr.is_empty() {
        return Err(format!("{label}: no loaded module reported"));
    }
    let code = status
        .code()
        .ok_or_else(|| format!("{label}: killed by signal: {status}"))?;
    Ok((code, text(&s.work.join(format!("{label}.stdout")))?))
}

fn probe(
    s: &Session<'_>,
    artifacts: &Path,
    args: &[String],
    path: &str,
    label: &str,
) -> Result<String> {
    match probe_status(s, artifacts, args, path, label)? {
        (0, out) => Ok(out),
        (code, _) => Err(format!(
            "{label}: exit {code}; logs in {}",
            s.work.display()
        )),
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Traces {
    main: Vec<String>,
    fallback: String,
    menus: String,
}

fn run_traces(s: &Session<'_>, artifacts: &Path, path: &str) -> Result<Traces> {
    let mut main = Vec::new();
    for i in 0..2 {
        main.push(probe(
            s,
            artifacts,
            &["--main".into(), path.into()],
            path,
            &format!("main-{i}"),
        )?);
    }
    let mode = |m: &str| probe(s, artifacts, &[format!("--{m}"), path.into()], path, m);
    Ok(Traces {
        main,
        fallback: mode("fallback")?,
        menus: mode("menus")?,
    })
}

fn verify(expected: &str, d: &wine_sources::Derived, t: &Traces) -> Result<()> {
    for trace in &t.main {
        exact(expected, trace)?;
    }
    let names = expected.lines().nth(3).ok_or("short expected trace")?;
    let f = &t.fallback;
    if !f.starts_with(&format!("{names}\n"))
        || !f.contains("\nstring 2212 n=0 ")
        || !f.ends_with("absent menu=24640 string=140 version=1 html=OTHER.HTM\n")
        || f.lines().count() != 18
    {
        return Err(format!("unexpected fallback trace {f:?}"));
    }
    let menus = d.leaves.iter().filter(|l| l.0 == 4).count();
    let m = &t.menus;
    if !m.starts_with(&format!("{names}\n"))
        || m.lines().count() != 1 + menus
        || !m.lines().skip(1).all(|l| l.contains(" popups=12 "))
    {
        return Err(format!("unexpected menu trace {m:?}"));
    }
    Ok(())
}

/// Change one UTF-16 unit of the only German control text in the image.
fn altered_text(image: &[u8]) -> Result<Vec<u8>> {
    let needle: Vec<u8> = CONTROL_TEXT
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    let hits: Vec<usize> = image
        .windows(needle.len())
        .enumerate()
        .filter_map(|(i, w)| (w == needle).then_some(i))
        .collect();
    let [at] = hits[..] else {
        return Err(format!("expected one control text, found {}", hits.len()));
    };
    let mut altered = image.to_vec();
    altered[at] = b'Q';
    Ok(altered)
}

fn lane(
    root: &Path,
    artifacts: &Path,
    target: Target,
    expected: &str,
    derived: &wine_sources::Derived,
    candidate: Option<&[u8]>,
) -> Result<Traces> {
    let work = artifacts.join(if candidate.is_some() {
        "candidate"
    } else {
        "builtin"
    });
    fs::create_dir(&work).map_err(|e| e.to_string())?;
    sandbox::prepare(&work)?;
    let mut s = Session::named(root, work, MODULE);
    s.native = candidate.is_some();
    let result = (|| -> Result<Traces> {
        checked(
            s.command("/usr/bin/wine", "10s").arg("--version"),
            &s.work,
            "wine-version",
        )?;
        exact("wine-11.22\n", &text(&s.work.join("wine-version.stdout"))?)?;
        checked(
            s.command("/usr/bin/wine", "100s")
                .env("WINEDLLOVERRIDES", format!("{MODULE}=b"))
                .args(["wineboot.exe", "--init"]),
            &s.work,
            "prefix-init",
        )?;
        let prefix = fs::read(s.work.join(target.prefix_file())).map_err(|e| e.to_string())?;
        marker(&prefix, true)?;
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
        let path = match candidate {
            Some(image) => {
                marker(image, false)?;
                let p = s.work.join("shdoclc.dll");
                write_new(&p, image)?;
                windows_path(&p)?
            }
            None => target.builtin().into(),
        };
        let traces = run_traces(&s, artifacts, &path)?;
        verify(expected, derived, &traces)?;
        let native_main = |label: &str, path: &str| -> Result<(Option<i32>, String)> {
            let mut command = s.command("/usr/bin/wine", "60s");
            command.env("WINEDLLOVERRIDES", format!("{MODULE}=n"));
            let status = sandbox::logged(
                command
                    .arg(artifacts.join("probe.exe"))
                    .args(["--main", path]),
                &s.work,
                label,
            )?;
            Ok((
                status.code(),
                text(&s.work.join(format!("{label}.stdout")))?,
            ))
        };
        let reference = match candidate {
            Some(image) => image.to_vec(),
            None => {
                // Independent native baseline: the builtin bytes, unmarked, loaded as =n.
                let mut unmarked = prefix.clone();
                let at = unmarked
                    .windows(16)
                    .position(|w| w == b"Wine builtin DLL")
                    .ok_or("missing builtin marker")?;
                unmarked[at..at + 16].fill(0);
                marker(&unmarked, false)?;
                fs::create_dir(s.work.join("native-reference")).map_err(|e| e.to_string())?;
                let p = s.work.join("native-reference/shdoclc.dll");
                write_new(&p, &unmarked)?;
                let (code, out) = native_main("native-reference-main", &windows_path(&p)?)?;
                if code != Some(0) {
                    return Err(format!("native-reference-main: exit {code:?}"));
                }
                exact(expected, &out)?;
                unmarked
            }
        };
        // Content control: one altered German character must change exactly that leaf first.
        fs::create_dir(s.work.join("altered")).map_err(|e| e.to_string())?;
        let altered = s.work.join("altered/shdoclc.dll");
        write_new(&altered, altered_text(&reference)?)?;
        let (code, out) = native_main("altered-text", &windows_path(&altered)?)?;
        let line = first_difference(expected, &out);
        if code != Some(0)
            || out == expected
            || !out
                .lines()
                .nth(line)
                .is_some_and(|l| l.starts_with(CONTROL_LEAF))
        {
            return Err(format!(
                "altered-text: expected a {CONTROL_LEAF:?} difference, got exit {code:?} at line {}",
                line + 1
            ));
        }
        let missing = windows_path(&s.work.join("missing/shdoclc.dll"))?;
        let (code, _) = native_main("missing-native", &missing)?;
        let stderr = text(&s.work.join("missing-native.stderr"))?;
        if code != Some(90)
            || !stderr
                .lines()
                .any(|l| l.starts_with("probe failure: load/path"))
        {
            return Err(format!(
                "missing-native: expected rejection 90, got {code:?} {stderr:?}"
            ));
        }
        write_new(&s.work.join("fallback.txt"), &traces.fallback)?;
        write_new(&s.work.join("menus.txt"), &traces.menus)?;
        write_new(
            &s.work.join("lane-summary.txt"),
            format!(
                "PASS {}: 2 main traces of {} lines equal the source-derived trace; fallback and menu traces recorded; altered-text and missing-native controls rejected\n",
                target.triple(),
                expected.lines().count()
            ),
        )?;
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

fn installed_cargo() -> Result<PathBuf> {
    let cargo = PathBuf::from(
        env::var_os("MPF_CARGO")
            .ok_or("set MPF_CARGO to a direct installed stable cargo, not a rustup shim")?,
    );
    let real = cargo
        .canonicalize()
        .map_err(|e| format!("MPF_CARGO: {e}"))?;
    if !cargo.is_absolute() || !real.is_file() || real.file_name() != Some(OsStr::new("cargo")) {
        return Err("MPF_CARGO must be a direct installed cargo, not a rustup shim".into());
    }
    Ok(real)
}

fn build(root: &Path, work: &Path, target: Target) -> Result<Vec<u8>> {
    let cargo = installed_cargo()?;
    let bin = cargo.parent().ok_or("cargo parent")?;
    let output = root.join(target.candidate());
    match fs::symlink_metadata(&output) {
        Ok(meta) if meta.file_type().is_file() => {
            fs::rename(&output, work.join("pre-build-shdoclc.dll")).map_err(|e| e.to_string())?;
        }
        Ok(_) => return Err("candidate is not a regular file".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.to_string()),
    }
    let mut c = sandbox::bounded_build(root, work, cargo.as_os_str(), "600s");
    c.env(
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
        "shdoclc-dll",
        "--target",
        target.triple(),
    ]);
    checked(&mut c, work, "build-candidate")?;
    let meta = fs::symlink_metadata(&output)
        .map_err(|e| format!("builder produced no fresh {}: {e}", output.display()))?;
    if !meta.file_type().is_file() || output.canonicalize().map_err(|e| e.to_string())? != output {
        return Err("fresh output is not an in-target regular file".into());
    }
    let image = fs::read(&output).map_err(|e| e.to_string())?;
    marker(&image, false)?;
    write_new(&work.join("fresh-candidate.dll"), &image)?;
    Ok(image)
}

fn opt_in() -> Result<()> {
    if env::var_os("MPF_SHDOCLC_RUNTIME_LIVE").as_deref() == Some(OsStr::new("1")) {
        Ok(())
    } else {
        Err("set MPF_SHDOCLC_RUNTIME_LIVE=1".into())
    }
}

#[test]
fn trace_helpers_follow_the_probe_contract() {
    assert_eq!(fnv(FNV_BASIS, b""), FNV_BASIS);
    assert_eq!(fnv(FNV_BASIS, b"a"), 0xe40c_292c);
    assert_eq!(probe_name(4, "#24641"), "4:24641");
    assert_eq!(probe_name(23, "ERROR.HTM"), "23:ERROR.HTM");
    let leaves: Vec<wine_sources::Leaf> = vec![
        (4, "#7".into(), 1, vec![1]),
        (4, "#7".into(), 7, vec![2]),
        (23, "A.HTM".into(), 0x409, vec![3]),
    ];
    let rows = expected_resources(&leaves, true);
    assert!(rows.starts_with("names 4:7 23:A.HTM types=2 names=2 leaves=3\nleaf 4:7 0001 size=1 "));
    assert_eq!(rows.lines().count(), 5);
    assert_eq!(expected_resources(&leaves, false).lines().count(), 2);
    assert_eq!(first_difference("a\nb\nc\n", "a\nx\nc\n"), 1);
    assert_eq!(first_difference("a\n", "a\nb\n"), 1);
    let mut image = b"..".to_vec();
    image.extend(CONTROL_TEXT.encode_utf16().flat_map(u16::to_le_bytes));
    let altered = altered_text(&image).unwrap();
    assert_eq!(
        altered.iter().zip(&image).filter(|(a, b)| a != b).count(),
        1
    );
    assert!(altered_text(b"none").is_err());
    let mut twice = image.clone();
    twice.extend_from_slice(&image);
    assert!(altered_text(&twice).is_err());
    assert_eq!(PO_SHA256.lines().count(), 49);
    assert_eq!(
        Target::parse(Some(OsStr::new("i686-pc-windows-gnu"))),
        Ok(Target::X86)
    );
    assert_eq!(Target::parse(None), Ok(Target::X64));
    assert!(Target::parse(Some(OsStr::new("aarch64-pc-windows-gnu"))).is_err());
    assert!(windows_path(Path::new("/a b")).is_err());
    assert_eq!(windows_path(Path::new("/a/b")).unwrap(), "Z:\\a\\b");
}

#[test]
#[ignore = "explicit opt-in; Wine 11.22 builtin baseline only; mandatory bwrap"]
fn builtin_baseline() -> Result<()> {
    opt_in()?;
    let root = root()?;
    let target = Target::options()?;
    let (work, derived) = setup(&root, target, "baseline")?;
    let expected = expected_main(target, &derived);
    lane(&root, &work, target, &expected, &derived, None).map(|_| ())
}

#[test]
#[ignore = "explicit opt-in; builtin baseline, fresh native build, paired comparison; mandatory bwrap"]
fn native_shdoclc_matches_wine() -> Result<()> {
    opt_in()?;
    let root = root()?;
    let target = Target::options()?;
    let (work, derived) = setup(&root, target, "paired")?;
    let expected = expected_main(target, &derived);
    let builtin = lane(&root, &work, target, &expected, &derived, None)?;
    let image = build(&root, &work, target)?;
    let native = lane(&root, &work, target, &expected, &derived, Some(&image))?;
    if builtin != native {
        let detail = exact(&builtin.fallback, &native.fallback)
            .and_then(|()| exact(&builtin.menus, &native.menus))
            .err()
            .unwrap_or_else(|| "main traces".into());
        return Err(format!("builtin and native traces differ: {detail}"));
    }
    write_new(
        &work.join("paired-summary.txt"),
        format!(
            "PASS {}: builtin and fresh native traces identical (2x{} main lines, {} fallback and {} menu lines each); native-reference, altered-text and missing-native controls; mandatory kill/wait cleanup\n",
            target.triple(),
            expected.lines().count(),
            builtin.fallback.lines().count(),
            builtin.menus.lines().count()
        ),
    )
}
