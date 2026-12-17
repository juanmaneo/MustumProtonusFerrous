//! Independent, opt-in Wine 11.22 mferror oracle. Never imports the runtime
//! crate: the expected trace comes from `data/wine_sources.rs`, which derives
//! every message table from the pinned `target/wine` sources. Builtin (`=b`)
//! and freshly built native (`=n`) images must produce identical main and
//! fallback traces; the main trace must also equal the derived one.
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

const MODULE: &str = "mferror";
const EVIDENCE: &str = "mferror-runtime-live-oracle";
const PIN: &str = "9f8c4ae4d35c7ff4153267aba9618c026f5f5583";
const SOURCES: [(&str, &str); 8] = [
    (
        "dlls/mferror/Makefile.in",
        "2976a4c80ecd245e71ca298ed02a493f4a11cb0e4e6a2d791fdba51b09d2d440",
    ),
    (
        "dlls/mferror/mferror.mc",
        "450b966554de8ad1f3999cd09cd508d1807c43371af0653e7265673b2942f517",
    ),
    (
        "tools/wmc/po.c",
        "da6c63f3d9672b295301c8f6c2cf6905214a1fed4891e68e40cb03715d4717bb",
    ),
    (
        "tools/wmc/write.c",
        "e6a738c36e841d6dcb3495c1613505200e6a8a63ac52f7ebcb773ba32ce1fa8d",
    ),
    (
        "tools/wmc/mcl.c",
        "2c889dd6da28501fef14be53dc9dbd319ca1964ed512ec25f27ed2598a48f7ba",
    ),
    (
        "tools/makedep.c",
        "40c2b51c54bf426e458724ba05fb5b6df9950f44e7cb0e4cbf58992e37c8bf50",
    ),
    (
        "dlls/kernelbase/locale.c",
        "547a5cbde7d54135883ff36e27a4ba0f41339209eb83bdf947e61157f3ff7b28",
    ),
    (
        "dlls/ntdll/rtlstr.c",
        "e1769830ebbe03ad8fc0c78caa2af9b16da1afef5577af82584650327d3ddbb7",
    ),
];
const PO_SHA256: &str = include_str!("data/po.sha256");
const FNV_BASIS: u32 = 2_166_136_261;
/// German `MF_E_BUFFERTOOSMALL` text: the content control alters one character.
const CONTROL_TEXT: &str = "Puffer zu klein.\n";
const CONTROL_LANGUAGE: u16 = 0x0007;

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
        Self::parse(env::var_os("MPF_MFERROR_RUNTIME_TARGET").as_deref())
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
            Self::X64 => "/usr/lib/wine/x86_64-windows/mferror.dll",
            Self::X86 => "/usr/lib/wine/i386-windows/mferror.dll",
        }
    }
    fn prefix_file(self) -> &'static str {
        match self {
            Self::X64 => "prefix/drive_c/windows/system32/mferror.dll",
            Self::X86 => "prefix/drive_c/windows/syswow64/mferror.dll",
        }
    }
    fn builtin(self) -> &'static str {
        match self {
            Self::X64 => "C:\\windows\\system32\\mferror.dll",
            Self::X86 => "C:\\windows\\syswow64\\mferror.dll",
        }
    }
    fn candidate(self) -> &'static str {
        match self {
            Self::X64 => "target/mferror-runtime/mferror.dll",
            Self::X86 => "target/mferror-runtime/i686/mferror.dll",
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
fn utf16z(s: &str) -> Vec<u8> {
    s.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

/// `RtlFormatMessageEx` with width 0 and ignored inserts, as `FormatMessageW`
/// calls it here: CR, LF and CRLF become CRLF, `%n` CRLF, `%r` CR, `%t` TAB,
/// `%0` ends the output, other `%x` pairs are kept; a trailing `%` fails.
fn format_message(text: &str) -> Option<String> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut out: Vec<u16> = Vec::new();
    let mut i = 0;
    while i < units.len() {
        match units[i] {
            0x0d | 0x0a => {
                if units[i] == 0x0d && units.get(i + 1) == Some(&0x0a) {
                    i += 1;
                }
                out.extend([0x0d, 0x0a]);
            }
            0x25 => {
                i += 1;
                match *units.get(i)? {
                    0x74 => out.push(0x09),
                    0x6e => out.extend([0x0d, 0x0a]),
                    0x72 => out.push(0x0d),
                    0x30 => break,
                    c => out.extend([0x25, c]),
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf16(&out).ok()
}

/// (blocks, entries) of an `output_bin_data` table.
fn shape(table: &[u8]) -> (u32, u32) {
    let word = |at: usize| u32::from_le_bytes(table[at..at + 4].try_into().unwrap());
    let blocks = word(0);
    let entries = (0..blocks as usize)
        .map(|b| word(8 + 12 * b) - word(4 + 12 * b) + 1)
        .sum();
    (blocks, entries)
}

/// Resource rows of one lifecycle phase, from the derived tables. Every
/// message formats to its exact text (LF line ends, NUL included in the hash).
fn expected_resources(d: &wine_sources::Derived, verbose: bool) -> Result<String> {
    let mut tables = d.tables.clone();
    tables.sort_by_key(|t| t.0);
    let mut s = format!(
        "{} 11:1 types=1 count=1 languages={}\n",
        if verbose { "names" } else { "names-again" },
        tables.len()
    );
    if verbose {
        s.push_str("languages");
        for (language, _) in &tables {
            s.push_str(&format!(" {language:04x}"));
        }
        s.push('\n');
    }
    let mut all = FNV_BASIS;
    for (language, table) in &tables {
        let translated = d.translations.iter().find(|t| t.1 == *language);
        let mut text = FNV_BASIS;
        for (id, english) in &d.english {
            let message = translated.and_then(|t| t.2.get(id)).unwrap_or(english);
            let formatted = format_message(message)
                .ok_or_else(|| format!("{language:04x} {id:08x} does not format"))?;
            text = fnv(text, &utf16z(&formatted));
        }
        let (blocks, entries) = shape(table);
        if entries as usize != d.english.len() {
            return Err(format!("table {language:04x} has {entries} entries"));
        }
        if verbose {
            s.push_str(&format!(
                "leaf {language:04x} size={} fnv={:08x} blocks={blocks} entries={entries} unicode=1 format-found={entries} format-fnv={text:08x}\n",
                table.len(),
                fnv(FNV_BASIS, table)
            ));
        }
        all = fnv(all, table);
        all = fnv(all, &text.to_le_bytes());
    }
    s.push_str(&format!("summary fnv={all:08x}\n"));
    Ok(s)
}

/// The main trace derived from Makefile.in (no entry), wmc and the po files.
fn expected_main(target: Target, d: &wine_sources::Derived) -> Result<String> {
    let (machine, characteristics, image, dll_characteristics) = match target {
        Target::X64 => ("8664", "2026", "0.0", "0160"),
        Target::X86 => ("014c", "2106", "1.0", "0140"),
    };
    let mut s = format!(
        "header machine={machine} characteristics={characteristics} subsystem=3 subsystem-version=6.0 os-version=4.0 image-version={image} dll-characteristics={dll_characteristics} entry=0\n\
         directories export=0 imported-dlls=0 tls=0 exception=0 resource-in-rsrc=1 executable-sections=0 writable-sections=0\n\
         ldr attach entry-null=1 image-dll=1\n"
    );
    s.push_str(&expected_resources(d, true)?);
    s.push_str("repeat same-handle=1\nunload gone=1\n");
    s.push_str(&expected_resources(d, false)?);
    s.push_str("final gone=1\ndatafile tagged=1 registered=0 module-handle=0\n");
    s.push_str(&expected_resources(d, false)?);
    s.push_str("datafile freed=1\n");
    Ok(s)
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
        "MODULE    = mferror.dll\n\nEXTRADLLFLAGS = -Wl,-noentry\n\nSOURCES = \\\n\tmferror.mc\n",
        &text(&cache.join("dlls/mferror/Makefile.in"))?,
    )?;
    write_new(&work.join("wine-pin.txt"), format!("Wine 11.22 {PIN}\n"))?;
    wine_sources::derive(&cache)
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
            .arg(root.join("crates/mpf-mferror-runtime/tests/data/mferror-runtime-oracle.c"))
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
        expected_main(target, &derived)?,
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
    let fallback = probe(
        s,
        artifacts,
        &["--fallback".into(), path.into()],
        path,
        "fallback",
    )?;
    Ok(Traces { main, fallback })
}

fn verify(expected: &str, t: &Traces) -> Result<()> {
    for trace in &t.main {
        exact(expected, trace)?;
    }
    let f = &t.fallback;
    if !f.contains("\nmissing-id n=0 error=317\n")
        || !f.ends_with("absent name=2 rcdata=1 version=1\n")
        || f.lines().count() != 33
    {
        return Err(format!("unexpected fallback trace {f:?}"));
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
                let p = s.work.join("mferror.dll");
                write_new(&p, image)?;
                windows_path(&p)?
            }
            None => target.builtin().into(),
        };
        let traces = run_traces(&s, artifacts, &path)?;
        verify(expected, &traces)?;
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
                let p = s.work.join("native-reference/mferror.dll");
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
        let altered = s.work.join("altered/mferror.dll");
        write_new(&altered, altered_text(&reference)?)?;
        let (code, out) = native_main("altered-text", &windows_path(&altered)?)?;
        let line = first_difference(expected, &out);
        if code != Some(0)
            || out == expected
            || !out
                .lines()
                .nth(line)
                .is_some_and(|l| l.starts_with(&format!("leaf {CONTROL_LANGUAGE:04x} ")))
        {
            return Err(format!(
                "altered-text: expected a {CONTROL_LANGUAGE:04x} leaf difference, got exit {code:?} at line {}",
                line + 1
            ));
        }
        let missing = windows_path(&s.work.join("missing/mferror.dll"))?;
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
        write_new(
            &s.work.join("lane-summary.txt"),
            format!(
                "PASS {}: 2 main traces of {} lines equal the source-derived trace; fallback trace recorded; altered-text and missing-native controls rejected\n",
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
            fs::rename(&output, work.join("pre-build-mferror.dll")).map_err(|e| e.to_string())?;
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
        "mferror-dll",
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
    if env::var_os("MPF_MFERROR_RUNTIME_LIVE").as_deref() == Some(OsStr::new("1")) {
        Ok(())
    } else {
        Err("set MPF_MFERROR_RUNTIME_LIVE=1".into())
    }
}

#[test]
fn trace_helpers_follow_the_probe_contract() {
    assert_eq!(fnv(FNV_BASIS, b""), FNV_BASIS);
    assert_eq!(fnv(FNV_BASIS, b"a"), 0xe40c_292c);
    assert_eq!(utf16z("A\n"), [0x41, 0, 0x0a, 0, 0, 0]);
    assert_eq!(
        format_message("a\nb\r\nc\rd%n%r%t%1%%\te").as_deref(),
        Some("a\r\nb\r\nc\r\nd\r\n\r\t%1%%\te")
    );
    assert_eq!(format_message("x%0y\n").as_deref(), Some("x"));
    assert_eq!(format_message("x%"), None);
    let table = wine_sources::table(&[(3, "x"), (4, "y"), (9, "z")]);
    assert_eq!(shape(&table), (2, 3));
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
    let expected = expected_main(target, &derived)?;
    lane(&root, &work, target, &expected, None).map(|_| ())
}

#[test]
#[ignore = "explicit opt-in; builtin baseline, fresh native build, paired comparison; mandatory bwrap"]
fn native_mferror_matches_wine() -> Result<()> {
    opt_in()?;
    let root = root()?;
    let target = Target::options()?;
    let (work, derived) = setup(&root, target, "paired")?;
    let expected = expected_main(target, &derived)?;
    let builtin = lane(&root, &work, target, &expected, None)?;
    let image = build(&root, &work, target)?;
    let native = lane(&root, &work, target, &expected, Some(&image))?;
    if builtin != native {
        return Err(format!(
            "builtin and native traces differ: {}",
            exact(&builtin.fallback, &native.fallback)
                .err()
                .unwrap_or_else(|| "main traces".into())
        ));
    }
    write_new(
        &work.join("paired-summary.txt"),
        format!(
            "PASS {}: builtin and fresh native traces identical (2x{} main lines, {} fallback lines each); native-reference, altered-text and missing-native controls; mandatory kill/wait cleanup\n",
            target.triple(),
            expected.lines().count(),
            builtin.fallback.lines().count()
        ),
    )
}
