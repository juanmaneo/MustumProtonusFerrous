//! Independent, opt-in Wine 11.22 apisetschema oracle. Never imports the
//! runtime crate: expectations come from `data/wine_sources.rs`, which
//! derives the `.apiset` section from the pinned `target/wine` sources. The
//! builtin (`=b`) and a freshly built native (`=n`) image must produce
//! identical module traces, and ntdll must publish identical `ApiSetMap`s
//! when the candidate replaces the installed file for the probe process.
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

const MODULE: &str = "apisetschema";
const EVIDENCE: &str = "apisetschema-runtime-live-oracle";
const PIN: &str = "9f8c4ae4d35c7ff4153267aba9618c026f5f5583";
const SOURCES: [(&str, &str); 8] = [
    (
        "dlls/apisetschema/Makefile.in",
        "32c3d612d1aa032866ab959c2a1b03820292bd7075addc3a09b6a4be8c15ba48",
    ),
    (
        "dlls/apisetschema/apisetschema.spec",
        "752e14179afb3eaf66bf6ca1c4e9a0bad69f59a32b6a19d76144c605ae5f50bf",
    ),
    (
        "tools/winebuild/parser.c",
        "61f3a140ddb5c6363f64a482f7018879fd07df4b5ae870b0415063a04f4da90a",
    ),
    (
        "tools/winebuild/spec32.c",
        "63cc882f997f09a4969ba3c0e149b69dcc98b4a79fae6b1e62ad098235b30e84",
    ),
    (
        "tools/winebuild/build.h",
        "0ae9d72655678a624e1805b29f6a10f221a891a0f8a8215052659ff156e3975f",
    ),
    (
        "dlls/ntdll/unix/loader.c",
        "59c0f22ef472f53ec194c5130d442892d9c1ba0c3969c50b4f77f3cc1401e38b",
    ),
    (
        "dlls/ntdll/loader.c",
        "597bbf150609bfd8449b9ff662d4975fa2b76655d780c5832dfbca270a7f488f",
    ),
    (
        "tools/makedep.c",
        "40c2b51c54bf426e458724ba05fb5b6df9950f44e7cb0e4cbf58992e37c8bf50",
    ),
];
const FNV_BASIS: u32 = 2_166_136_261;
/// ntdll's `load_apiset_dll` reads only the native-machine file, also under WoW64.
const NTDLL_APISET: &str = "/usr/lib/wine/x86_64-windows/apisetschema.dll";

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
        Self::parse(env::var_os("MPF_APISETSCHEMA_RUNTIME_TARGET").as_deref())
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
            Self::X64 => "/usr/lib/wine/x86_64-windows/apisetschema.dll",
            Self::X86 => "/usr/lib/wine/i386-windows/apisetschema.dll",
        }
    }
    fn prefix_file(self) -> &'static str {
        match self {
            Self::X64 => "prefix/drive_c/windows/system32/apisetschema.dll",
            Self::X86 => "prefix/drive_c/windows/syswow64/apisetschema.dll",
        }
    }
    fn builtin(self) -> &'static str {
        match self {
            Self::X64 => "C:\\windows\\system32\\apisetschema.dll",
            Self::X86 => "C:\\windows\\syswow64\\apisetschema.dll",
        }
    }
    fn candidate(self) -> &'static str {
        match self {
            Self::X64 => "target/apisetschema-runtime/apisetschema.dll",
            Self::X86 => "target/apisetschema-runtime/i686/apisetschema.dll",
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
fn dword(b: &[u8], at: usize) -> Result<u32> {
    b.get(at..at + 4)
        .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
        .ok_or_else(|| format!("short read at {at:#x}"))
}

/// (raw offset, virtual size) of the `.apiset` section of a PE file.
fn apiset_raw(image: &[u8]) -> Result<(usize, usize)> {
    let pe = dword(image, 60)? as usize;
    if image.get(pe..pe + 4) != Some(b"PE\0\0") {
        return Err("not a PE file".into());
    }
    let count = u16::from_le_bytes([image[pe + 6], image[pe + 7]]) as usize;
    let opt = u16::from_le_bytes([image[pe + 20], image[pe + 21]]) as usize;
    let table = pe + 24 + opt;
    let found: Vec<(usize, usize)> = (0..count)
        .filter(|i| image.get(table + 40 * i..table + 40 * i + 8) == Some(b".apiset\0"))
        .map(|i| -> Result<(usize, usize)> {
            let s = table + 40 * i;
            Ok((
                dword(image, s + 20)? as usize,
                dword(image, s + 8)? as usize,
            ))
        })
        .collect::<Result<_>>()?;
    match found[..] {
        [(raw, size)] if raw + size <= image.len() => Ok((raw, size)),
        _ => Err("expected one in-file .apiset section".into()),
    }
}

fn namespace_line(label: &str, section: &[u8]) -> Result<String> {
    let d = |i: usize| dword(section, 4 * i);
    Ok(format!(
        "{label} version={} size={:x} flags={} count={} entry={:x} hash={:x} factor={} fnv={:08x}\n",
        d(0)?,
        d(1)?,
        d(2)?,
        d(3)?,
        d(4)?,
        d(5)?,
        d(6)?,
        fnv(FNV_BASIS, section)
    ))
}

fn section_lines(section: &[u8]) -> String {
    format!(
        "section .apiset characteristics=40000040 virtual-size={:x}\nsections apiset=1 executable=0 writable=0\n",
        section.len()
    )
}

/// The `--main` trace derived from Makefile.in (`--data-only`) and winebuild.
fn expected_main(target: Target, d: &wine_sources::Derived) -> Result<String> {
    let (machine, characteristics, dll_characteristics) = match target {
        Target::X64 => ("8664", "202e", "0160"),
        Target::X86 => ("014c", "210e", "0140"),
    };
    let section = |label: &str| -> Result<String> {
        Ok(section_lines(&d.section) + &namespace_line(label, &d.section)?)
    };
    Ok(format!(
        "header machine={machine} characteristics={characteristics} subsystem=3 subsystem-version=6.0 os-version=1.0 image-version=0.0 dll-characteristics={dll_characteristics} entry=0\n\
         directories used=0\n\
         ldr attach entry-null=1 image-dll=1\n\
         {}\
         repeat same-handle=1\n\
         unload gone=1\n\
         {}\
         final gone=1\n\
         datafile tag=1 registered=0 module-handle=0\n\
         {}\
         image-resource tag=2 registered=0 module-handle=0\n\
         {}\
         mappings freed=1\n",
        section("namespace")?,
        section("namespace-again")?,
        section("namespace-datafile")?,
        section("namespace-image-resource")?,
    ))
}

/// The derived head of the `--map` trace: where the map lives, its bytes and
/// every entry with ntdll's presence answers.
fn expected_map(d: &wine_sources::Derived) -> Result<String> {
    let s = &d.section;
    let mut out = section_lines(s);
    out.push_str("map type-mapped=1 read-only=1 at-raw-section=1\n");
    out.push_str(&namespace_line("map", s)?);
    let hash_pos = dword(s, 20)? as usize;
    out.push_str(&format!(
        "hash-table fnv={:08x}\n",
        fnv(FNV_BASIS, &s[hash_pos..])
    ));
    for e in &d.entries {
        let hashed = e.name.rfind('-').ok_or("entry without '-'")?;
        out.push_str(&format!(
            "entry {} flags=1 hashed={hashed} values={}",
            e.name,
            e.values.len().max(1)
        ));
        if e.values.is_empty() {
            out.push_str(" []");
        }
        for (host, value) in &e.values {
            match host {
                Some(h) => out.push_str(&format!(" [{h}:{value}]")),
                None => out.push_str(&format!(" [{value}]")),
            }
        }
        let p = u8::from(d.present(&e.name));
        out.push_str(&format!(" presence=00000000/{p} ex=00000000/1/{p}\n"));
    }
    Ok(out)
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
    exact(
        "MODULE    = apisetschema.dll\n\nEXTRADLLFLAGS = -Wb,--data-only\n\nSOURCES = \\\n\tapisetschema.spec\n",
        &text(&cache.join("dlls/apisetschema/Makefile.in"))?,
    )?;
    write_new(&work.join("wine-pin.txt"), format!("Wine 11.22 {PIN}\n"))?;
    let derived = wine_sources::derive(&cache)?;
    if derived.entries.len() != 672 || derived.section.len() != 0x14450 {
        return Err(format!(
            "derived {} entries, {:#x} bytes",
            derived.entries.len(),
            derived.section.len()
        ));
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
    // Both installed builtins carry exactly the derived section bytes.
    for installed in [Target::X64.installed(), Target::X86.installed()] {
        let image = fs::read(installed).map_err(|e| format!("{installed}: {e}"))?;
        let (raw, size) = apiset_raw(&image)?;
        if image[raw..raw + size] != derived.section[..] {
            return Err(format!(
                "{installed}: .apiset differs from the derived section"
            ));
        }
    }
    checked(
        bounded(root, &work, OsStr::new(target.gcc()), "30s")
            .args(["-std=c11", "-Wall", "-Wextra", "-Werror"])
            .arg(
                root.join(
                    "crates/mpf-apisetschema-runtime/tests/data/apisetschema-runtime-oracle.c",
                ),
            )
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
    // MinGW's UCRT imports are api-ms-win-crt-* sets, resolved through the map.
    if imports.iter().any(|n| n.contains(MODULE)) || !imports.iter().any(|n| n == "kernel32.dll") {
        return Err("probe must not import the module under test".into());
    }
    write_new(
        &work.join("expected-main.txt"),
        expected_main(target, &derived)?,
    )?;
    write_new(&work.join("expected-map-head.txt"), expected_map(&derived)?)?;
    Ok((work, derived))
}

/// Runs one probe mode; returns (exit code, stdout). stderr may carry only the
/// loaded-module path (`--main`) or nothing (`--map`).
fn probe_status(
    s: &Session<'_>,
    artifacts: &Path,
    args: &[String],
    path: Option<&str>,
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
    match path {
        Some(path) => {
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
        }
        None if !stderr.is_empty() => {
            return Err(format!("{label}: unexpected stderr {stderr:?}"));
        }
        None => (),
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
    path: Option<&str>,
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
    map: Vec<String>,
}

/// One altered UTF-16 unit in the first entry name of the section.
fn altered_name(image: &[u8]) -> Result<Vec<u8>> {
    let (raw, _) = apiset_raw(image)?;
    let name = raw + dword(image, raw + 0x1c + 4)? as usize;
    if image.get(name..name + 8) != Some(b"a\0p\0i\0-\0") {
        return Err("first entry name is not an api- name".into());
    }
    let mut altered = image.to_vec();
    altered[name + 8] = b'Q';
    Ok(altered)
}

/// The namespace with an unsupported version, which `load_apiset_dll` rejects.
fn bad_version(image: &[u8]) -> Result<Vec<u8>> {
    let (raw, _) = apiset_raw(image)?;
    let mut altered = image.to_vec();
    altered[raw..raw + 4].copy_from_slice(&5u32.to_le_bytes());
    Ok(altered)
}

#[allow(clippy::too_many_lines)]
fn lane(
    root: &Path,
    artifacts: &Path,
    target: Target,
    expected_main: &str,
    expected_map: &str,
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
                let p = s.work.join("apisetschema.dll");
                write_new(&p, image)?;
                windows_path(&p)?
            }
            None => target.builtin().into(),
        };
        let mut main = Vec::new();
        for i in 0..2 {
            let out = probe(
                &s,
                artifacts,
                &["--main".into(), path.clone()],
                Some(&path),
                &format!("main-{i}"),
            )?;
            exact(expected_main, &out)?;
            main.push(out);
        }
        let reference = match candidate {
            Some(image) => image.to_vec(),
            None => {
                let mut unmarked = prefix.clone();
                let at = unmarked
                    .windows(16)
                    .position(|w| w == b"Wine builtin DLL")
                    .ok_or("missing builtin marker")?;
                unmarked[at..at + 16].fill(0);
                marker(&unmarked, false)?;
                unmarked
            }
        };
        // ntdll publishes the map from the installed file, which the
        // wineserver opens: stop it (kill, then wait) so that the next
        // command starts a fresh server with the file bound read-only.
        let overlay = |s: &mut Session<'_>, name: &str, image: Option<&[u8]>| -> Result<()> {
            s.finish()?;
            s.active = true;
            s.overlays.clear();
            if let Some(image) = image {
                let dir = s.work.join(name);
                fs::create_dir(&dir).map_err(|e| e.to_string())?;
                let p = dir.join("apisetschema.dll");
                write_new(&p, image)?;
                s.overlays = vec![(p, PathBuf::from(NTDLL_APISET))];
            }
            Ok(())
        };
        let mut map = Vec::new();
        if candidate.is_some() {
            overlay(&mut s, "ntdll-apiset", Some(&reference))?;
        }
        for i in 0..2 {
            let out = probe(&s, artifacts, &["--map".into()], None, &format!("map-{i}"))?;
            if !out.starts_with(expected_map) {
                let line = first_difference(expected_map, &out);
                return Err(format!(
                    "map-{i}: derived head differs at line {}: {:?}",
                    line + 1,
                    out.lines().nth(line)
                ));
            }
            map.push(out);
        }
        if map[0] != map[1] {
            return Err("map traces differ between runs".into());
        }
        let native_main =
            |s: &Session<'_>, label: &str, path: &str| -> Result<(Option<i32>, String)> {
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
        if candidate.is_none() {
            // Independent native baseline: the builtin bytes, unmarked, loaded as =n.
            fs::create_dir(s.work.join("native-reference")).map_err(|e| e.to_string())?;
            let p = s.work.join("native-reference/apisetschema.dll");
            write_new(&p, &reference)?;
            let (code, out) = native_main(&s, "native-reference-main", &windows_path(&p)?)?;
            if code != Some(0) {
                return Err(format!("native-reference-main: exit {code:?}"));
            }
            exact(expected_main, &out)?;
        }
        // Content control: one altered name unit changes the namespace hash first.
        let altered = altered_name(&reference)?;
        fs::create_dir(s.work.join("altered")).map_err(|e| e.to_string())?;
        let altered_path = s.work.join("altered/apisetschema.dll");
        write_new(&altered_path, &altered)?;
        let (code, out) = native_main(&s, "altered-main", &windows_path(&altered_path)?)?;
        let line = first_difference(expected_main, &out);
        if code != Some(0)
            || !out
                .lines()
                .nth(line)
                .is_some_and(|l| l.starts_with("namespace version=6 "))
        {
            return Err(format!(
                "altered-main: expected a namespace difference, got exit {code:?} at line {}",
                line + 1
            ));
        }
        overlay(&mut s, "altered-map", Some(&altered))?;
        let (code, out) = probe_status(&s, artifacts, &["--map".into()], None, "altered-map")?;
        let line = first_difference(&map[0], &out);
        if code != 0
            || !out
                .lines()
                .nth(line)
                .is_some_and(|l| l.starts_with("map version=6 "))
        {
            return Err(format!(
                "altered-map: expected a map difference, got exit {code} at line {}",
                line + 1
            ));
        }
        overlay(&mut s, "bad-version", Some(&bad_version(&reference)?))?;
        let status = sandbox::logged(
            s.command("/usr/bin/wine", "60s")
                .arg(artifacts.join("probe.exe"))
                .arg("--map"),
            &s.work,
            "bad-version-map",
        )?;
        let stdout = text(&s.work.join("bad-version-map.stdout"))?;
        let stderr = text(&s.work.join("bad-version-map.stderr"))?;
        // Rejected namespaces leave ApiSetMap unset. The UCRT api-set imports
        // then fail before the probe entry point (STATUS_DLL_NOT_FOUND, low byte).
        if status.code() != Some(0x35) || !stdout.is_empty() || !stderr.is_empty() {
            return Err(format!(
                "bad-version-map: expected loader exit 53 and no probe output, got {:?} stdout={stdout:?} stderr={stderr:?}",
                status.code()
            ));
        }
        overlay(&mut s, "", None)?;
        let missing = windows_path(&s.work.join("missing/apisetschema.dll"))?;
        let (code, _) = native_main(&s, "missing-native", &missing)?;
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
        write_new(
            &s.work.join("lane-summary.txt"),
            format!(
                "PASS {}: 2 main traces of {} lines equal the derived trace; 2 map traces of {} lines start with the {}-line derived head; altered-name, bad-version and missing-native controls rejected\n",
                target.triple(),
                expected_main.lines().count(),
                map[0].lines().count(),
                expected_map.lines().count()
            ),
        )?;
        Ok(Traces { main, map })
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

// Check ancestors before archival: checking only the final DLL would follow
// an output-directory symlink and could rename a file from outside target/.
fn archive_previous(root: &Path, work: &Path, target: Target) -> Result<PathBuf> {
    let output = root.join(target.candidate());
    let mut parent = root.join("target");
    if parent.canonicalize().map_err(|e| e.to_string())? != parent
        || !work.starts_with(&parent)
        || work.canonicalize().map_err(|e| e.to_string())? != work
    {
        return Err("unsafe target or archive directory".into());
    }
    for component in output
        .parent()
        .ok_or("candidate parent")?
        .strip_prefix(&parent)
        .map_err(|e| e.to_string())?
        .components()
    {
        parent.push(component);
        match fs::create_dir(&parent) {
            Ok(()) => (),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
            Err(e) => return Err(e.to_string()),
        }
        if parent.canonicalize().map_err(|e| e.to_string())? != parent || !parent.is_dir() {
            return Err("candidate parent escapes target".into());
        }
    }
    let archive = work.join("pre-build-apisetschema.dll");
    match fs::symlink_metadata(&archive) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.to_string()),
        Ok(_) => return Err("pre-build archive already exists".into()),
    }
    match fs::symlink_metadata(&output) {
        Ok(meta) if meta.file_type().is_file() => {
            fs::rename(&output, archive).map_err(|e| e.to_string())?;
        }
        Ok(_) => return Err("candidate is not a regular file".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.to_string()),
    }
    Ok(output)
}

fn build(root: &Path, work: &Path, target: Target) -> Result<Vec<u8>> {
    let cargo = installed_cargo()?;
    let bin = cargo.parent().ok_or("cargo parent")?;
    let output = archive_previous(root, work, target)?;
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
        "apisetschema-dll",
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
    if env::var_os("MPF_APISETSCHEMA_RUNTIME_LIVE").as_deref() == Some(OsStr::new("1")) {
        Ok(())
    } else {
        Err("set MPF_APISETSCHEMA_RUNTIME_LIVE=1".into())
    }
}

#[test]
fn trace_helpers_follow_the_probe_contract() {
    assert_eq!(fnv(FNV_BASIS, b""), FNV_BASIS);
    assert_eq!(fnv(FNV_BASIS, b"a"), 0xe40c_292c);
    let section: Vec<u8> = [6u32, 0x30, 0, 1, 0x1c, 0x28, 31]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let line = namespace_line("map", &section).unwrap();
    assert!(
        line.starts_with("map version=6 size=30 flags=0 count=1 entry=1c hash=28 factor=31 fnv=")
    );
    assert_eq!(first_difference("a\nb\nc\n", "a\nx\nc\n"), 1);
    assert_eq!(first_difference("a\n", "a\nb\n"), 1);
    // A minimal PE with one .apiset section.
    let mut image = vec![0u8; 0x200];
    image[60..64].copy_from_slice(&0x40u32.to_le_bytes());
    image[0x40..0x44].copy_from_slice(b"PE\0\0");
    image[0x46] = 1;
    image[0x54] = 0xe0;
    let s = 0x58 + 0xe0;
    image[s..s + 8].copy_from_slice(b".apiset\0");
    image[s + 8..s + 12].copy_from_slice(&0x40u32.to_le_bytes());
    image[s + 20..s + 24].copy_from_slice(&0x180u32.to_le_bytes());
    image[0x180 + 0x1c + 4..0x180 + 0x1c + 8].copy_from_slice(&0x30u32.to_le_bytes());
    image[0x1b0..0x1b8].copy_from_slice(b"a\0p\0i\0-\0");
    assert_eq!(apiset_raw(&image).unwrap(), (0x180, 0x40));
    let altered = altered_name(&image).unwrap();
    assert_eq!(
        altered.iter().zip(&image).filter(|(a, b)| a != b).count(),
        1
    );
    assert_eq!(dword(&bad_version(&image).unwrap(), 0x180).unwrap(), 5);
    image[s] = b'x';
    assert!(apiset_raw(&image).is_err());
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
fn archival_rejects_symlinks_and_preserves_previous_outputs() -> Result<()> {
    use std::os::unix::fs::symlink;
    let root = root()?;
    for target in [Target::X64, Target::X86] {
        for case in ["parent", "file", "regular"] {
            let work = sandbox::fresh_in(&root, EVIDENCE, "archive-fixture")?;
            let fixture = work.join("repo");
            let artifacts = fixture.join("target/artifacts");
            fs::create_dir_all(&artifacts).map_err(|e| e.to_string())?;
            let output = fixture.join(target.candidate());
            let parent = output.parent().ok_or("candidate parent")?;
            let outside = work.join("outside-fixture-repo");
            fs::create_dir(&outside).map_err(|e| e.to_string())?;
            let sentinel = outside.join("apisetschema.dll");
            write_new(&sentinel, b"untouched")?;
            if case == "parent" {
                fs::create_dir_all(parent.parent().ok_or("candidate grandparent")?)
                    .map_err(|e| e.to_string())?;
                symlink(&outside, parent).map_err(|e| e.to_string())?;
            } else {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                if case == "file" {
                    symlink(&sentinel, &output).map_err(|e| e.to_string())?;
                }
            }
            let archive = artifacts.join("pre-build-apisetschema.dll");
            if case == "regular" {
                assert_eq!(archive_previous(&fixture, &artifacts, target)?, output);
                assert!(!archive.exists());
                write_new(&output, b"previous")?;
                assert_eq!(archive_previous(&fixture, &artifacts, target)?, output);
                assert!(!output.exists());
                assert_eq!(fs::read(&archive).map_err(|e| e.to_string())?, b"previous");
                assert!(archive_previous(&fixture, &artifacts, target).is_err());
            } else {
                assert!(archive_previous(&fixture, &artifacts, target).is_err());
                assert!(!archive.exists());
                assert!(output.exists());
            }
            assert_eq!(
                fs::read(&sentinel).map_err(|e| e.to_string())?,
                b"untouched"
            );
        }
    }
    Ok(())
}

#[test]
#[ignore = "explicit opt-in; Wine 11.22 builtin baseline only; mandatory bwrap"]
fn builtin_baseline() -> Result<()> {
    opt_in()?;
    let root = root()?;
    let target = Target::options()?;
    let (work, derived) = setup(&root, target, "baseline")?;
    lane(
        &root,
        &work,
        target,
        &expected_main(target, &derived)?,
        &expected_map(&derived)?,
        None,
    )
    .map(|_| ())
}

#[test]
#[ignore = "explicit opt-in; builtin baseline, fresh native build, paired comparison; mandatory bwrap"]
fn native_apisetschema_matches_wine() -> Result<()> {
    opt_in()?;
    let root = root()?;
    let target = Target::options()?;
    let (work, derived) = setup(&root, target, "paired")?;
    let main = expected_main(target, &derived)?;
    let map = expected_map(&derived)?;
    let builtin = lane(&root, &work, target, &main, &map, None)?;
    let image = build(&root, &work, target)?;
    let native = lane(&root, &work, target, &main, &map, Some(&image))?;
    if builtin != native {
        let detail = exact(&builtin.map[0], &native.map[0])
            .err()
            .unwrap_or_else(|| "main traces".into());
        return Err(format!("builtin and native traces differ: {detail}"));
    }
    write_new(
        &work.join("paired-summary.txt"),
        format!(
            "PASS {}: builtin and fresh native traces identical (2x{} main lines, 2x{} ApiSetMap lines); native-reference, altered-name, bad-version and missing-native controls; mandatory kill/wait cleanup\n",
            target.triple(),
            main.lines().count(),
            builtin.map[0].lines().count()
        ),
    )
}
