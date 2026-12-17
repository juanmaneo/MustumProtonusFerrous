//! Independent Wine 11.22 wmilib.sys oracle; no runtime/model crate imports.
//! All Wine commands use the shared mandatory, bounded target-only sandbox.
#![cfg(target_os = "linux")]
use std::{
    env,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    process::Command,
};
#[allow(dead_code)]
#[path = "../../mpf-vga-runtime/tests/data/sandbox.rs"]
mod sandbox;
use sandbox::{bounded, checked, write_new, Session};
type Result<T> = std::result::Result<T, String>;

const EVIDENCE: &str = "wmilib-runtime-live-oracle";
const PIN: &str = "9f8c4ae4d35c7ff4153267aba9618c026f5f5583";
const EXPORTS: [&str; 5] = [
    "DllInitialize",
    "DllUnload",
    "WmiCompleteRequest",
    "WmiFireEvent",
    "WmiSystemControl",
];
const SOURCES: [(&str, &str); 6] = [
    (
        "dlls/wmilib.sys/main.c",
        "79d71672549312de76dc6d79f7ca07eb602116548404d593cf66c3d0be4278c2",
    ),
    (
        "dlls/wmilib.sys/Makefile.in",
        "4b6172e98cfe92acdf1a480b904eb3fc6f53bda3913ba075ec234e7a51316d53",
    ),
    (
        "dlls/wmilib.sys/wmilib.sys.spec",
        "0da05b5810dc508745bfdcdf326d3f4933fd3798542b206685eda50cdf91ca84",
    ),
    (
        "libs/winecrt0/stub.c",
        "0fe6b8e30bb1a3108e65d0b9662f390e4a4f7c706b80c1c201a567451a6a68ac",
    ),
    (
        "tools/winebuild/import.c",
        "f9b6d64955238c98477ebd60036463deba3ed2c2c9b84c7fbc4c53f12b162195",
    ),
    (
        "dlls/ntdll/loader.c",
        "597bbf150609bfd8449b9ff662d4975fa2b76655d780c5832dfbca270a7f488f",
    ),
];
const HANDLER_DEF: &str = "LIBRARY msvcrt.dll\nEXPORTS\n    _except_handler3\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    X64,
    X86,
}
impl Target {
    fn parse(value: Option<&OsStr>) -> Result<Self> {
        match value.map(OsStr::to_str) {
            None | Some(Some("x86_64-pc-windows-gnu")) => Ok(Self::X64),
            Some(Some("i686-pc-windows-gnu")) => Ok(Self::X86),
            _ => Err("expected x86_64-pc-windows-gnu or i686-pc-windows-gnu".into()),
        }
    }
    fn options() -> Result<Self> {
        Self::parse(env::var_os("MPF_WMILIB_RUNTIME_TARGET").as_deref())
    }
    fn triple(self) -> &'static str {
        match self {
            Self::X64 => "x86_64-pc-windows-gnu",
            Self::X86 => "i686-pc-windows-gnu",
        }
    }
    fn tool(self, suffix: &str) -> String {
        format!(
            "/usr/bin/{}-w64-mingw32-{suffix}",
            if self == Self::X64 { "x86_64" } else { "i686" }
        )
    }
    fn installed(self) -> &'static str {
        match self {
            Self::X64 => "/usr/lib/wine/x86_64-windows/wmilib.sys",
            Self::X86 => "/usr/lib/wine/i386-windows/wmilib.sys",
        }
    }
    fn candidate(self) -> &'static str {
        match self {
            Self::X64 => "target/wmilib-runtime/wmilib.sys",
            Self::X86 => "target/wmilib-runtime/i686/wmilib.sys",
        }
    }
}
fn root() -> Result<PathBuf> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())
}
fn text(path: &Path) -> Result<String> {
    fs::read_to_string(path)
        .map(|s| s.replace("\r\n", "\n"))
        .map_err(|e| format!("{}: {e}", path.display()))
}
fn exact(expected: &str, actual: &str) -> Result<()> {
    if expected == actual {
        return Ok(());
    }
    let line = expected
        .lines()
        .zip(actual.lines())
        .position(|(a, b)| a != b)
        .unwrap_or(expected.lines().count().min(actual.lines().count()));
    Err(format!(
        "line {}: expected {:?}, got {:?}",
        line + 1,
        expected.lines().nth(line),
        actual.lines().nth(line)
    ))
}
fn windows_path(path: &Path) -> Result<String> {
    let s = path.to_str().ok_or("non UTF-8 Windows path")?;
    if !path.is_absolute()
        || !s.is_ascii()
        || s.contains(['\\', '"', '\0', '\r', '\n', '\t', ' '])
        || s.len() + 2 >= 240
    {
        return Err(format!("unsafe Windows path {s:?}"));
    }
    Ok(format!("Z:{}", s.replace('/', "\\")))
}
fn word(b: &[u8], offset: usize) -> Result<u16> {
    b.get(offset..offset + 2)
        .map(|s| u16::from_le_bytes(s.try_into().unwrap()))
        .ok_or("short WORD".into())
}
fn dword(b: &[u8], offset: usize) -> Result<u32> {
    b.get(offset..offset + 4)
        .map(|s| u32::from_le_bytes(s.try_into().unwrap()))
        .ok_or("short DWORD".into())
}
fn pe(b: &[u8]) -> Result<usize> {
    let pe = dword(b, 60)? as usize;
    if b.get(..2) != Some(b"MZ") || b.get(pe..pe + 4) != Some(b"PE\0\0") {
        return Err("invalid PE signature".into());
    }
    Ok(pe)
}
fn raw_offset(b: &[u8], rva: u32) -> Result<usize> {
    let pe = pe(b)?;
    let table = pe + 24 + word(b, pe + 20)? as usize;
    for i in 0..word(b, pe + 6)? as usize {
        let s = table + i * 40;
        let start = dword(b, s + 12)?;
        let len = dword(b, s + 16)?;
        if rva >= start && rva - start < len {
            let at = dword(b, s + 20)? as usize + (rva - start) as usize;
            if at < b.len() {
                return Ok(at);
            }
        }
    }
    Err("RVA outside file sections".into())
}
fn marker(b: &[u8], builtin: bool) -> Result<()> {
    if b.windows(16).any(|s| s == b"Wine builtin DLL") == builtin {
        Ok(())
    } else {
        Err(format!("builtin marker must be {builtin}"))
    }
}
fn unmark(b: &[u8]) -> Result<Vec<u8>> {
    let mut out = b.to_vec();
    let at = out
        .windows(16)
        .position(|s| s == b"Wine builtin DLL")
        .ok_or("missing builtin marker")?;
    out[at..at + 16].fill(0);
    Ok(out)
}
fn altered_entry(b: &[u8]) -> Result<Vec<u8>> {
    let mut at = raw_offset(b, dword(b, pe(b)? + 24 + 16)?)?;
    // The i686 Rust leaf keeps a conventional frame pointer; Wine's entry and
    // the x64 leaf start directly with the zero-return instruction.
    if b.get(at..at + 3) == Some(b"\x55\x89\xe5") {
        at += 3;
    }
    if ![b"\x31\xc0".as_slice(), b"\x33\xc0".as_slice()]
        .contains(&b.get(at..at + 2).ok_or("short entry")?)
    {
        return Err("expected xor eax,eax entry".into());
    }
    let mut out = b.to_vec();
    out[at..at + 2].copy_from_slice(b"\xb0\x01"); // AL=1, so NTSTATUS cannot be zero.
    Ok(out)
}
fn altered_export(b: &[u8]) -> Result<Vec<u8>> {
    let opt = pe(b)? + 24;
    let dirs = opt + if word(b, opt)? == 0x20b { 112 } else { 96 };
    let table = raw_offset(b, dword(b, dirs)?)?;
    let names = raw_offset(b, dword(b, table + 32)?)?;
    let at = raw_offset(b, dword(b, names)?)?;
    if b.get(at..at + 14) != Some(b"DllInitialize\0") {
        return Err("wrong first export".into());
    }
    let mut out = b.to_vec();
    out[at] = b'X';
    Ok(out)
}
fn altered_payload(b: &[u8]) -> Result<Vec<u8>> {
    let pe = pe(b)?;
    let table = pe + 24 + word(b, pe + 20)? as usize;
    for i in 0..word(b, pe + 6)? as usize {
        let s = table + i * 40;
        if b.get(s..s + 8) != Some(b".rdata\0\0") {
            continue;
        }
        let at = dword(b, s + 20)? as usize;
        let len = dword(b, s + 16)? as usize;
        let data = b.get(at..at + len).ok_or("short .rdata")?;
        let matches: Vec<_> = data
            .windows(11)
            .enumerate()
            .filter_map(|(i, s)| (s == b"wmilib.sys\0").then_some(i))
            .collect();
        let [offset] = matches[..] else {
            return Err("expected one payload module string in .rdata".into());
        };
        let mut out = b.to_vec();
        out[at + offset] = b'X';
        return Ok(out);
    }
    Err("no .rdata payload".into())
}

fn expected_trace(target: Target) -> String {
    let version = if target == Target::X64 { "5.2" } else { "4.0" };
    let mut out = format!(
        "pe subsystem=native version={version} os=4.0 dll=1 entry=code resources=0 tls=0\nexports base=1 functions=5 names=5 code=5 forwarders=0 entry_exported=0\n"
    );
    for (i, name) in EXPORTS.iter().enumerate() {
        out.push_str(&format!(
            "export ordinal={} name={name} named=1 ordinal_present=1 same=1\n",
            i + 1
        ));
    }
    out.push_str("missing names=9 ordinals=3 absent=1\nimports dll=kernel32.dll functions=1 name=RaiseException resolved=1\n");
    for (round, phase) in ["initial", "reload1", "reload2"].into_iter().enumerate() {
        out.push_str(&format!(
            "loader phase={phase} registered=1 driver=1 entry_null=1 image_dll=0 resolved=1\n"
        ));
        for driver in ["null", "invalid", "fullwidth", "highbit", "buffer"] {
            for path in ["null", "invalid", "fullwidth", "highbit", "buffer"] {
                out.push_str(&format!("entry phase={phase} driver={driver} path={path} status=00000000 writes=0 stack=1 guards=1\n"));
            }
        }
        if round == 0 {
            out.push_str("unwind control=local phase=initial caught=1 finally=1 abnormal=1 continued=1 stack=1 persistent=1 usable=1\n");
        }
        for (i, name) in EXPORTS.iter().enumerate() {
            let modes: &[&str] = match round {
                0 => &["name", "ordinal"],
                1 => &["name"],
                _ => &["ordinal"],
            };
            for mode in modes {
                for &retry in if round == 0 { &[0, 2][..] } else { &[0][..] } {
                    let calls = if retry == 0 { 0 } else { 3 };
                    out.push_str(&format!("unwind phase={phase} ordinal={} via={mode} retry={retry} hook_calls={calls} code=80000100 flags=00000001 parameters=2 module=wmilib.sys function={name} caught=1 finally=1 abnormal=1 continued=1 stack=1 persistent=1 usable=1\n", i+1));
                }
            }
        }
        let (catches, stubs, retry, controls) = if round == 0 {
            (21, 20, 10, 1)
        } else {
            (5, 5, 0, 0)
        };
        out.push_str(&format!("unwind complete phase={phase} catches={catches} stubs={stubs} retry={retry} controls={controls} persisted={catches} usable={catches}\n"));
        out.push_str(&format!("lifecycle phase={phase} repeat=1 same=1 release=1 retained=1 startup=0\nlifecycle phase={phase} thread=1 joined=1 startup=0 driver=1\nlifecycle phase={phase} unload=1 absent=1 startup=0\n"));
    }
    out.push_str("complete loads=6 unloads=6 reloads=2 entry_cases=75 catches=31 stubs=30 retry=10 controls=1\n");
    out
}

fn compile(root: &Path, work: &Path, target: Target) -> Result<()> {
    let source = root.join("crates/mpf-wmilib-runtime/tests/data/wmilib-runtime-oracle.c");
    let flags = [
        "-fms-extensions",
        "-std=c11",
        "-O1",
        "-Wall",
        "-Wextra",
        "-Werror",
        "-Wshadow",
        "-Wstrict-prototypes",
        "-Wmissing-prototypes",
    ];
    if target == Target::X86 {
        checked(
            bounded(root, work, OsStr::new("/usr/bin/clang"), "30s")
                .arg("--target=i686-w64-windows-gnu")
                .args(flags)
                .arg("-E")
                .arg(&source)
                .arg("-o")
                .arg(work.join("probe.i")),
            work,
            "preprocess",
        )?;
        checked(
            bounded(root, work, OsStr::new("/usr/bin/clang"), "30s")
                .arg("--target=i686-pc-windows-msvc")
                .args(flags)
                .arg("-c")
                .arg(work.join("probe.i"))
                .arg("-o")
                .arg(work.join("probe-msvc.o")),
            work,
            "compile",
        )?;
        checked(
            bounded(root, work, OsStr::new(&target.tool("objcopy")), "30s")
                .arg("--remove-section=.sxdata")
                .arg(work.join("probe-msvc.o"))
                .arg(work.join("probe.o")),
            work,
            "objcopy",
        )?;
        write_new(&work.join("handler.def"), HANDLER_DEF)?;
        checked(
            bounded(root, work, OsStr::new(&target.tool("dlltool")), "30s")
                .arg("--temp-prefix")
                .arg(work.join("handler-temp"))
                .arg("-d")
                .arg(work.join("handler.def"))
                .arg("-l")
                .arg(work.join("libhandler.a")),
            work,
            "dlltool",
        )?;
    } else {
        checked(
            bounded(root, work, OsStr::new("/usr/bin/clang"), "30s")
                .arg("--target=x86_64-w64-windows-gnu")
                .args(flags)
                .arg("-c")
                .arg(&source)
                .arg("-o")
                .arg(work.join("probe.o")),
            work,
            "compile",
        )?;
    }
    let mut link = bounded(root, work, OsStr::new(&target.tool("gcc")), "30s");
    link.arg("-Wl,--fatal-warnings").arg(work.join("probe.o"));
    if target == Target::X86 {
        link.arg(work.join("libhandler.a"));
    }
    checked(link.arg("-o").arg(work.join("probe.exe")), work, "link")?;
    checked(
        bounded(root, work, OsStr::new(&target.tool("objdump")), "10s")
            .arg("-p")
            .arg(work.join("probe.exe")),
        work,
        "probe-pe",
    )?;
    let imports: Vec<_> = text(&work.join("probe-pe.stdout"))?
        .lines()
        .filter_map(|l| {
            l.trim()
                .strip_prefix("DLL Name: ")
                .map(str::to_ascii_lowercase)
        })
        .collect();
    if imports.iter().any(|s| s == "wmilib.sys") || !imports.iter().any(|s| s == "kernel32.dll") {
        return Err("probe import audit failed".into());
    }
    Ok(())
}
fn setup(root: &Path, target: Target, label: &str) -> Result<PathBuf> {
    let work = sandbox::fresh_in(root, EVIDENCE, label)?;
    eprintln!("wmilib {} artifacts: {}", target.triple(), work.display());
    for (i, (name, hash)) in SOURCES.iter().enumerate() {
        let path = root.join("target/wine").join(name);
        checked(
            bounded(root, &work, OsStr::new("/usr/bin/sha256sum"), "10s").arg(&path),
            &work,
            &format!("source-{i}"),
        )?;
        exact(
            &format!("{hash}  {}\n", path.display()),
            &text(&work.join(format!("source-{i}.stdout")))?,
        )?;
    }
    let spec = EXPORTS
        .iter()
        .map(|n| format!("@ stub {n}\n"))
        .collect::<String>();
    exact(
        &spec,
        &text(&root.join("target/wine/dlls/wmilib.sys/wmilib.sys.spec"))?,
    )?;
    exact(
        "MODULE    = wmilib.sys\nIMPORTS   = hal ntoskrnl\n\nEXTRADLLFLAGS = -Wl,--subsystem,native\n\nSOURCES = \\\n\tmain.c \\\n\twmilib.sys.spec\n",
        &text(&root.join("target/wine/dlls/wmilib.sys/Makefile.in"))?,
    )?;
    write_new(&work.join("wine-pin.txt"), format!("Wine 11.22 {PIN}\n"))?;
    write_new(&work.join("expected.txt"), expected_trace(target))?;
    let builtin =
        fs::read(target.installed()).map_err(|e| format!("{}: {e}", target.installed()))?;
    marker(&builtin, true)?;
    write_new(&work.join("installed-reference.sys"), &builtin)?;
    compile(root, &work, target)?;
    Ok(work)
}
fn wine(s: &Session<'_>, native: bool, duration: &str) -> Command {
    let mut c = s.command("/usr/bin/wine", duration);
    c.env(
        "WINEDLLOVERRIDES",
        if native {
            "wmilib.sys=n"
        } else {
            "wmilib.sys=b"
        },
    );
    c
}
fn run_probe(
    s: &Session<'_>,
    artifacts: &Path,
    native: bool,
    path: &str,
    label: &str,
) -> Result<(i32, String, String)> {
    let status = sandbox::logged(
        wine(s, native, "60s")
            .arg(artifacts.join("probe.exe"))
            .arg(path),
        &s.work,
        label,
    )?;
    Ok((
        status.code().ok_or("probe killed by signal")?,
        text(&s.work.join(format!("{label}.stdout")))?,
        text(&s.work.join(format!("{label}.stderr")))?,
    ))
}
/// Keep every Wine stub diagnostic, normalizing only the ASLR-dependent PC.
/// Offsets and message text remain part of the paired comparison.
fn normalize_stderr(target: Target, path: &str, stderr: &str) -> Result<String> {
    let rest = stderr
        .strip_prefix(&format!("{path}\n"))
        .ok_or("wrong loaded module path")?;
    let expected = expected_trace(target);
    let functions: Vec<_> = expected
        .lines()
        .filter_map(|line| {
            if line.starts_with("unwind control=local ") {
                Some("positive-control")
            } else if line.starts_with("unwind phase=") {
                line.split(" function=")
                    .nth(1)
                    .and_then(|s| s.split_once(' '))
                    .map(|s| s.0)
            } else {
                None
            }
        })
        .collect();
    // The installed WoW64 dispatcher logs the 64-bit transition before the
    // 32-bit caller dispatch. Keep and check both diagnostics, not just one.
    let functions: Vec<_> = functions
        .into_iter()
        .flat_map(|name| match target {
            Target::X64 => vec![(name, 16)],
            Target::X86 => vec![(name, 16), (name, 8)],
        })
        .collect();
    let lines: Vec<_> = rest.lines().collect();
    if lines.len() != functions.len() {
        return Err(format!(
            "expected {} stub diagnostics, got {}",
            functions.len(),
            lines.len()
        ));
    }
    let mut out = String::new();
    let mut origin = None;
    for (line, (name, width)) in lines.iter().zip(functions) {
        let line = line
            .strip_prefix("wine: Call from ")
            .ok_or("unexpected stderr line")?;
        let (pc, tail) = line.split_once(' ').ok_or("missing caller address")?;
        if pc.len() != width || !pc.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("invalid diagnostic PC".into());
        }
        let address = u64::from_str_radix(pc, 16).map_err(|e| e.to_string())?;
        if address == 0 || (target == Target::X86 && address > u32::MAX.into()) {
            return Err("diagnostic PC outside caller address space".into());
        }
        let (location, message) = tail
            .split_once(" to ")
            .ok_or("missing diagnostic message")?;
        let offset = location
            .strip_prefix("(kernelbase.dll+")
            .and_then(|s| s.strip_suffix(')'))
            .ok_or("unexpected diagnostic caller module")?;
        if offset.len() != 8
            || !offset.bytes().all(|b| b.is_ascii_hexdigit())
            || origin.is_some_and(|previous| previous != (address, location))
        {
            return Err("inconsistent diagnostic caller".into());
        }
        origin = Some((address, location));
        exact(
            &format!("unimplemented function wmilib.sys.{name}, aborting"),
            message,
        )?;
        out.push_str(&format!("wine: Call from <PC> {location} to {message}\n"));
    }
    Ok(out)
}
#[derive(Debug, PartialEq, Eq)]
struct Traces {
    stdout: Vec<String>,
    stderr: Vec<String>,
}
fn lane(root: &Path, artifacts: &Path, target: Target, candidate: Option<&[u8]>) -> Result<Traces> {
    let work = artifacts.join(if candidate.is_some() {
        "native"
    } else {
        "builtin"
    });
    fs::create_dir(&work).map_err(|e| e.to_string())?;
    sandbox::prepare(&work)?;
    let mut s = Session::named(root, work, "wmilib");
    let result = (|| -> Result<Traces> {
        checked(
            wine(&s, false, "10s").arg("--version"),
            &s.work,
            "wine-version",
        )?;
        exact("wine-11.22\n", &text(&s.work.join("wine-version.stdout"))?)?;
        checked(
            wine(&s, false, "100s").args(["wineboot.exe", "--init"]),
            &s.work,
            "prefix-init",
        )?;
        let path = if let Some(image) = candidate {
            marker(image, false)?;
            write_new(&s.work.join("wmilib.sys"), image)?;
            windows_path(&s.work.join("wmilib.sys"))?
        } else {
            windows_path(Path::new(target.installed()))?
        };
        let mut traces = Vec::new();
        let mut diagnostics = Vec::new();
        for i in 0..2 {
            let (code, out, err) = run_probe(
                &s,
                artifacts,
                candidate.is_some(),
                &path,
                &format!("main-{i}"),
            )?;
            if code != 0 {
                return Err(format!("main-{i}: exit {code}, stderr={err:?}"));
            }
            let normalized = normalize_stderr(target, &path, &err)?;
            write_new(
                &s.work.join(format!("main-{i}-normalized.stderr")),
                &normalized,
            )?;
            diagnostics.push(normalized);
            exact(&expected_trace(target), &out)?;
            traces.push(out);
        }
        let reference = match candidate {
            Some(image) => image.to_vec(),
            None => fs::read(target.installed()).map_err(|e| e.to_string())?,
        };
        for (name, image, diagnostic) in [
            (
                "altered-entry",
                altered_entry(&reference)?,
                "DriverEntry status, stack cleanup or guards",
            ),
            (
                "altered-export",
                altered_export(&reference)?,
                "wrong export name or ordinal",
            ),
            (
                "altered-payload",
                altered_payload(&reference)?,
                "incorrect exception code/flags/parameters/string pointers",
            ),
        ] {
            let dir = s.work.join(name);
            fs::create_dir(&dir).map_err(|e| e.to_string())?;
            let p = dir.join("wmilib.sys");
            write_new(&p, image)?;
            // =b searches the installed builtin, even for a marked explicit
            // copy. Bind controls over that real source before its server starts;
            // a reported module pathname alone is not proof of consumed bytes.
            let control_path = if candidate.is_none() {
                s.finish()?;
                s.active = true;
                s.overlays = vec![(p, PathBuf::from(target.installed()))];
                windows_path(Path::new(target.installed()))?
            } else {
                windows_path(&p)?
            };
            let (code, _, err) =
                run_probe(&s, artifacts, candidate.is_some(), &control_path, name)?;
            if code != 91 || !err.contains(diagnostic) {
                return Err(format!(
                    "{name}: expected rejection 91 / {diagnostic:?}, got {code} {err:?}"
                ));
            }
        }
        if candidate.is_none() {
            s.finish()?;
            s.active = true;
            s.overlays.clear();
            let p = s.work.join("unmarked-reference.sys");
            write_new(&p, unmark(&reference)?)?;
            let (code, _, err) = run_probe(
                &s,
                artifacts,
                true,
                &windows_path(&p)?,
                "unmarked-reference",
            )?;
            if code != 91 || !err.contains("ordinary LoadLibraryA") {
                return Err(format!(
                    "unmarked-reference: expected loader rejection, got {code} {err:?}"
                ));
            }
        }
        let missing = windows_path(&s.work.join("missing/wmilib.sys"))?;
        let (code, _, err) = run_probe(&s, artifacts, true, &missing, "missing-native")?;
        if code != 91 || !err.contains("ordinary LoadLibraryA") {
            return Err(format!(
                "missing-native: expected no fallback, got {code} {err:?}"
            ));
        }
        write_new(
            &s.work.join("lane-summary.txt"),
            format!(
                "PASS {}: 2x{} source-derived lines, all entry/stub/SEH/lifecycle cases; altered-entry/export/payload and missing-native controls\n",
                target.triple(),
                traces[0].lines().count()
            ),
        )?;
        if traces[0] != traces[1] || diagnostics[0] != diagnostics[1] {
            return Err("repeated traces or diagnostics differ".into());
        }
        Ok(Traces {
            stdout: traces,
            stderr: diagnostics,
        })
    })();
    let cleanup = s.finish();
    match (result, cleanup) {
        (Ok(traces), Ok(())) => Ok(traces),
        (a, b) => Err(format!(
            "lane={:?}; cleanup={:?}; {}",
            a.err(),
            b.err(),
            s.work.display()
        )),
    }
}
fn archive_previous(root: &Path, work: &Path, target: Target) -> Result<PathBuf> {
    let mut parent = root.join("target");
    if parent.canonicalize().map_err(|e| e.to_string())? != parent
        || !work.starts_with(&parent)
        || work.canonicalize().map_err(|e| e.to_string())? != work
    {
        return Err("unsafe target/archive path".into());
    }
    let output = root.join(target.candidate());
    for component in output
        .parent()
        .ok_or("output parent")?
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
            return Err("candidate directory escapes target".into());
        }
    }
    let archive = work.join("pre-build-wmilib.sys");
    match fs::symlink_metadata(&archive) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.to_string()),
        Ok(_) => return Err("archive exists".into()),
    }
    match fs::symlink_metadata(&output) {
        Ok(m) if m.file_type().is_file() => {
            fs::rename(&output, archive).map_err(|e| e.to_string())?
        }
        Ok(_) => return Err("output is not a regular file".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.to_string()),
    }
    Ok(output)
}
fn build(root: &Path, work: &Path, target: Target) -> Result<Vec<u8>> {
    let cargo = PathBuf::from(
        env::var_os("MPF_CARGO").ok_or("MPF_CARGO must name direct installed stable cargo")?,
    );
    let real = cargo.canonicalize().map_err(|e| e.to_string())?;
    if !cargo.is_absolute() || !real.is_file() || real.file_name() != Some(OsStr::new("cargo")) {
        return Err("MPF_CARGO must be a direct installed cargo".into());
    }
    let bin = real.parent().ok_or("cargo parent")?;
    let output = archive_previous(root, work, target)?;
    let build_std = env::var_os("MPF_WMILIB_RUNTIME_BUILD_STD").as_deref() == Some(OsStr::new("1"));
    if build_std && target != Target::X86 {
        return Err("BUILD_STD requires i686 target".into());
    }
    let mut command = sandbox::bounded_build(root, work, real.as_os_str(), "600s");
    command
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
            "-p",
            "xtask",
            "--",
            "wmilib-sys",
            "--target",
            target.triple(),
        ]);
    if build_std {
        command.arg("--build-std");
    }
    checked(&mut command, work, "build-candidate")?;
    let meta =
        fs::symlink_metadata(&output).map_err(|e| format!("missing fresh candidate: {e}"))?;
    if !meta.file_type().is_file() || output.canonicalize().map_err(|e| e.to_string())? != output {
        return Err("candidate must be a regular in-target file".into());
    }
    let image = fs::read(output).map_err(|e| e.to_string())?;
    marker(&image, false)?;
    write_new(&work.join("fresh-candidate.sys"), &image)?;
    Ok(image)
}
fn opt_in() -> Result<()> {
    if env::var_os("MPF_WMILIB_RUNTIME_LIVE").as_deref() == Some(OsStr::new("1")) {
        Ok(())
    } else {
        Err("set MPF_WMILIB_RUNTIME_LIVE=1".into())
    }
}
#[test]
fn source_derived_trace_and_mutation_helpers() {
    for target in [Target::X64, Target::X86] {
        let trace = expected_trace(target);
        assert_eq!(trace.lines().count(), 131);
        assert_eq!(
            trace
                .lines()
                .filter(|l| l.starts_with("entry phase="))
                .count(),
            75
        );
        assert_eq!(
            trace
                .lines()
                .filter(|l| l.starts_with("unwind phase="))
                .count(),
            30
        );
        assert_eq!(
            trace.lines().filter(|l| l.contains("hook_calls=3")).count(),
            10
        );
        assert_eq!(
            trace
                .lines()
                .filter(|l| l.starts_with("lifecycle phase="))
                .count(),
            9
        );
        assert_eq!(Target::parse(Some(OsStr::new(target.triple()))), Ok(target));
    }
    assert!(Target::parse(Some(OsStr::new("aarch64-pc-windows-gnu"))).is_err());
    assert_eq!(windows_path(Path::new("/a/b")).unwrap(), "Z:\\a\\b");
    assert!(windows_path(Path::new("/a b")).is_err());
    assert!(pe(&[]).is_err());
    assert!(altered_entry(&[]).is_err());
    assert!(altered_export(&[]).is_err());
    assert!(altered_payload(&[]).is_err());
    assert!(unmark(b"no marker").is_err());
    assert!(marker(&unmark(b"xWine builtin DLLx").unwrap(), false).is_ok());
}
mod helper_tests {
    use super::*;
    use std::os::unix::{fs::symlink, net::UnixListener};

    const LOADED_PATH: &str = r"Z:\fixture\wmilib.sys";
    const OFFSET: &str = "00018a2b";

    fn diagnostics(target: Target, pc: u64, offset: &str) -> (String, String) {
        let trace = expected_trace(target);
        let names: Vec<_> = trace
            .lines()
            .filter(|line| {
                line.starts_with("unwind control=local ") || line.starts_with("unwind phase=")
            })
            .map(|line| {
                if line.starts_with("unwind control=local ") {
                    "positive-control"
                } else {
                    line.split_whitespace()
                        .find_map(|field| field.strip_prefix("function="))
                        .unwrap()
                }
            })
            .collect();
        assert_eq!(names.len(), 31);
        assert_eq!(names[0], "positive-control");
        for name in EXPORTS {
            assert_eq!(names.iter().filter(|&&n| n == name).count(), 6);
        }
        let widths: &[usize] = match target {
            Target::X64 => &[16],
            Target::X86 => &[16, 8],
        };
        let mut stderr = format!("{LOADED_PATH}\n");
        let mut normalized = String::new();
        for name in names {
            for &width in widths {
                let tail = format!(
                    " (kernelbase.dll+{offset}) to unimplemented function wmilib.sys.{name}, aborting\n"
                );
                stderr.push_str(&format!("wine: Call from {pc:0width$x}{tail}"));
                normalized.push_str(&format!("wine: Call from <PC>{tail}"));
            }
        }
        assert_eq!(normalized.lines().count(), 31 * widths.len());
        (stderr, normalized)
    }

    fn caller_pc(target: Target) -> u64 {
        match target {
            Target::X64 => 0x0000_7fff_7b00_1234,
            Target::X86 => 0x7b00_1234,
        }
    }

    fn reject_diagnostics(target: Target, stderr: &str, case: &str, error: &str) {
        let actual = normalize_stderr(target, LOADED_PATH, stderr).unwrap_err();
        assert!(actual.contains(error), "{target:?} {case}: {actual}");
    }

    #[test]
    fn stderr_accepts_source_derived_counts_and_normalizes_only_aslr() {
        for target in [Target::X64, Target::X86] {
            let pc = caller_pc(target);
            let (stderr, expected) = diagnostics(target, pc, OFFSET);
            assert_eq!(
                normalize_stderr(target, LOADED_PATH, &stderr),
                Ok(expected.clone())
            );
            let (relocated, _) = diagnostics(target, pc + 0x10000, OFFSET);
            assert_ne!(stderr, relocated);
            assert_eq!(
                normalize_stderr(target, LOADED_PATH, &relocated),
                Ok(expected.clone())
            );
            let (different_offset, different_expected) = diagnostics(target, pc, "00018a2c");
            assert_ne!(expected, different_expected);
            assert_eq!(
                normalize_stderr(target, LOADED_PATH, &different_offset),
                Ok(different_expected)
            );
            let upper = stderr.replacen(&format!("{pc:016x}"), &format!("{pc:016X}"), 1);
            assert_eq!(normalize_stderr(target, LOADED_PATH, &upper), Ok(expected));
        }
    }

    #[test]
    fn stderr_rejects_wrong_paths_and_diagnostic_counts() {
        for target in [Target::X64, Target::X86] {
            let (stderr, _) = diagnostics(target, caller_pc(target), OFFSET);
            let lines: Vec<_> = stderr.lines().collect();
            for (case, bad) in [
                (
                    "wrong loaded path",
                    stderr.replacen(LOADED_PATH, r"Z:\other\wmilib.sys", 1),
                ),
                (
                    "missing loaded path",
                    format!("{}\n", lines[1..].join("\n")),
                ),
                (
                    "path suffix",
                    stderr.replacen(LOADED_PATH, &format!("{LOADED_PATH}.bak"), 1),
                ),
            ] {
                reject_diagnostics(target, &bad, case, "wrong loaded module path");
            }
            for (case, bad) in [
                ("no diagnostics", format!("{LOADED_PATH}\n")),
                (
                    "missing diagnostic",
                    format!("{}\n", lines[..lines.len() - 1].join("\n")),
                ),
                ("duplicate diagnostic", format!("{stderr}{}\n", lines[1])),
                ("unexpected output", format!("{stderr}extra\n")),
                ("blank diagnostic", stderr.replacen('\n', "\n\n", 1)),
            ] {
                reject_diagnostics(target, &bad, case, "stub diagnostics");
            }
            if target == Target::X86 {
                let single_dispatch = std::iter::once(lines[0])
                    .chain(lines[1..].iter().step_by(2).copied())
                    .collect::<Vec<_>>()
                    .join("\n");
                reject_diagnostics(
                    target,
                    &single_dispatch,
                    "missing WoW64 dispatches",
                    "stub diagnostics",
                );
            }
        }
    }

    #[test]
    fn stderr_rejects_wrong_order_names_modules_and_message_text() {
        for target in [Target::X64, Target::X86] {
            let (stderr, _) = diagnostics(target, caller_pc(target), OFFSET);
            let stride = if target == Target::X64 { 1 } else { 2 };
            let mut reordered: Vec<_> = stderr.lines().collect();
            for i in 0..stride {
                reordered.swap(1 + i, 1 + stride + i);
            }
            reject_diagnostics(target, &reordered.join("\n"), "function order", "line 1:");
            for (from, to, error) in [
                ("positive-control", "DllInitialize", "line 1:"),
                (
                    "wmilib.sys.DllInitialize",
                    "wmilib.sys.DllUnload",
                    "expected",
                ),
                (
                    "wmilib.sys.DllInitialize",
                    "wmilib.sys.dllinitialize",
                    "expected",
                ),
                ("wmilib.sys.", "other.sys.", "expected"),
                ("aborting", "returning", "expected"),
                (
                    "kernelbase.dll",
                    "kernel32.dll",
                    "unexpected diagnostic caller module",
                ),
                (
                    "wine: Call from ",
                    "wine: Other from ",
                    "unexpected stderr line",
                ),
                (
                    " to unimplemented",
                    " unimplemented",
                    "missing diagnostic message",
                ),
            ] {
                reject_diagnostics(target, &stderr.replacen(from, to, 1), from, error);
            }
            let mut extra_text: Vec<_> = stderr.lines().map(str::to_owned).collect();
            extra_text[1].push(' ');
            reject_diagnostics(target, &extra_text.join("\n"), "message suffix", "expected");
        }
    }

    #[test]
    fn stderr_rejects_invalid_pcs_and_inconsistent_origins() {
        for target in [Target::X64, Target::X86] {
            let pc = caller_pc(target);
            let (stderr, _) = diagnostics(target, pc, OFFSET);
            let original_pc = format!("{pc:016x}");
            for bad_pc in [
                "",
                "0",
                "000000000000000",
                "00000000000000000",
                "0000000000000000",
                "000000007b00123g",
                "+00000007b001234",
                "0x0000007b001234",
            ] {
                reject_diagnostics(
                    target,
                    &stderr.replacen(&original_pc, bad_pc, 1),
                    bad_pc,
                    "diagnostic PC",
                );
            }
            let mut inconsistent: Vec<_> = stderr.lines().map(str::to_owned).collect();
            let last = inconsistent.last_mut().unwrap();
            let width = if target == Target::X64 { 16 } else { 8 };
            *last = last.replacen(
                &format!("{pc:0width$x}"),
                &format!("{:0width$x}", pc + 1),
                1,
            );
            reject_diagnostics(
                target,
                &inconsistent.join("\n"),
                "changed final PC",
                "inconsistent diagnostic caller",
            );
            let mut missing_pc: Vec<_> = stderr.lines().map(str::to_owned).collect();
            missing_pc[1] = "wine: Call from 000000007b001234".into();
            reject_diagnostics(
                target,
                &missing_pc.join("\n"),
                "missing address delimiter",
                "missing caller address",
            );
            if target == Target::X86 {
                reject_diagnostics(
                    target,
                    &stderr.replacen(&original_pc, "0000000100000000", 1),
                    "WoW64 PC above u32",
                    "outside caller address space",
                );
                let mut reversed: Vec<_> = stderr.lines().collect();
                reversed.swap(1, 2);
                reject_diagnostics(
                    target,
                    &reversed.join("\n"),
                    "WoW64 PC width order",
                    "invalid diagnostic PC",
                );
                reject_diagnostics(
                    target,
                    &stderr.replacen(&format!("from {pc:08x} "), "from 00000000 ", 1),
                    "zero 32-bit PC",
                    "outside caller address space",
                );
            }
        }
    }

    #[test]
    fn stderr_rejects_malformed_and_inconsistent_offsets() {
        for target in [Target::X64, Target::X86] {
            let (stderr, _) = diagnostics(target, caller_pc(target), OFFSET);
            for offset in [
                "",
                "0018a2b",
                "000018a2b",
                "00018a2g",
                "+0018a2b",
                "0x018a2b",
            ] {
                reject_diagnostics(
                    target,
                    &stderr.replace(OFFSET, offset),
                    offset,
                    "inconsistent diagnostic caller",
                );
            }
            let mut inconsistent: Vec<_> = stderr.lines().map(str::to_owned).collect();
            let last = inconsistent.last_mut().unwrap();
            *last = last.replace(OFFSET, "00018a2c");
            reject_diagnostics(
                target,
                &inconsistent.join("\n"),
                "changed final offset",
                "inconsistent diagnostic caller",
            );
            reject_diagnostics(
                target,
                &stderr.replacen("dll+", "dll-", 1),
                "offset separator",
                "unexpected diagnostic caller module",
            );
        }
    }

    // Mirror the apisetschema archival fixture, but clean up even on assertion failure.
    // The fake repository and all escape sentinels stay below the real repository target.
    struct TestRoot(PathBuf);
    impl TestRoot {
        fn new() -> Self {
            Self(sandbox::fresh_in(&root().unwrap(), EVIDENCE, "helper-fixture").unwrap())
        }
        fn repo(&self) -> PathBuf {
            self.0.join("repo")
        }
        fn work(&self) -> PathBuf {
            let work = self.repo().join("target/artifacts");
            fs::create_dir_all(&work).unwrap();
            work
        }
    }
    impl Drop for TestRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn assert_absent(path: &Path) {
        assert_eq!(
            fs::symlink_metadata(path).unwrap_err().kind(),
            std::io::ErrorKind::NotFound,
            "{}",
            path.display()
        );
    }

    #[test]
    fn archival_accepts_absent_and_regular_outputs_and_preserves_bytes() {
        for target in [Target::X64, Target::X86] {
            for bytes in [
                b"".as_slice(),
                b"\0previous\r\n\xff\x80wmilib.sys\0".as_slice(),
            ] {
                let fixture = TestRoot::new();
                let work = fixture.work();
                let output = fixture.repo().join(target.candidate());
                let archive = work.join("pre-build-wmilib.sys");
                assert_eq!(
                    archive_previous(&fixture.repo(), &work, target),
                    Ok(output.clone())
                );
                assert!(output.parent().unwrap().is_dir());
                assert_absent(&output);
                assert_absent(&archive);
                // Absence does not reserve an archive name.
                assert_eq!(
                    archive_previous(&fixture.repo(), &work, target),
                    Ok(output.clone())
                );
                write_new(&output, bytes).unwrap();
                assert_eq!(
                    archive_previous(&fixture.repo(), &work, target),
                    Ok(output.clone())
                );
                assert_absent(&output);
                assert_eq!(fs::read(&archive).unwrap(), bytes);
                assert!(fs::symlink_metadata(&archive)
                    .unwrap()
                    .file_type()
                    .is_file());
                write_new(&output, b"fresh candidate").unwrap();
                assert_eq!(fs::read(&archive).unwrap(), bytes);
                assert_eq!(fs::read(&output).unwrap(), b"fresh candidate");
            }
        }
    }

    #[test]
    fn archival_rejects_each_candidate_ancestor_symlink_without_side_effects() {
        for target in [Target::X64, Target::X86] {
            let ancestors = if target == Target::X64 { 1 } else { 2 };
            for depth in 0..ancestors {
                let fixture = TestRoot::new();
                let work = fixture.work();
                let outside = fixture.0.join("outside-fixture-repo");
                fs::create_dir(&outside).unwrap();
                let sentinel = outside.join("wmilib.sys");
                write_new(&sentinel, b"untouched\0\xff").unwrap();
                let mut link = fixture.repo().join("target/wmilib-runtime");
                if depth == 1 {
                    fs::create_dir(&link).unwrap();
                    link.push("i686");
                }
                symlink(&outside, &link).unwrap();
                assert_eq!(
                    archive_previous(&fixture.repo(), &work, target).unwrap_err(),
                    "candidate directory escapes target"
                );
                assert_eq!(fs::read_link(&link).unwrap(), outside);
                assert_eq!(fs::read(&sentinel).unwrap(), b"untouched\0\xff");
                assert_eq!(fs::read_dir(&outside).unwrap().count(), 1);
                assert_absent(&work.join("pre-build-wmilib.sys"));
            }
        }
    }

    #[test]
    fn archival_rejects_output_symlinks_and_nonregular_files() {
        for target in [Target::X64, Target::X86] {
            for kind in ["symlink", "dangling", "directory", "socket"] {
                let fixture = TestRoot::new();
                let work = fixture.work();
                let output = fixture.repo().join(target.candidate());
                fs::create_dir_all(output.parent().unwrap()).unwrap();
                let sentinel = fixture.0.join("sentinel");
                write_new(&sentinel, b"do not move or overwrite").unwrap();
                let missing = fixture.0.join("missing");
                let _socket = match kind {
                    "symlink" => {
                        symlink(&sentinel, &output).unwrap();
                        None
                    }
                    "dangling" => {
                        symlink(&missing, &output).unwrap();
                        None
                    }
                    "directory" => {
                        fs::create_dir(&output).unwrap();
                        write_new(&output.join("child"), b"retained").unwrap();
                        None
                    }
                    "socket" => {
                        // Bind at a short in-target path to respect sockaddr_un's limit.
                        let socket = fixture.0.join("s");
                        let listener = UnixListener::bind(&socket).unwrap();
                        fs::rename(&socket, &output).unwrap();
                        Some(listener)
                    }
                    _ => unreachable!(),
                };
                assert_eq!(
                    archive_previous(&fixture.repo(), &work, target).unwrap_err(),
                    "output is not a regular file",
                    "{target:?} {kind}"
                );
                assert!(fs::symlink_metadata(&output).is_ok());
                assert_eq!(fs::read(&sentinel).unwrap(), b"do not move or overwrite");
                assert_absent(&work.join("pre-build-wmilib.sys"));
                assert_absent(&missing);
                match kind {
                    "symlink" => assert_eq!(fs::read_link(&output).unwrap(), sentinel),
                    "dangling" => assert_eq!(fs::read_link(&output).unwrap(), missing),
                    "directory" => assert_eq!(fs::read(output.join("child")).unwrap(), b"retained"),
                    _ => (),
                }
            }
        }
    }

    #[test]
    fn archival_rejects_all_archive_collisions_even_without_an_output() {
        for target in [Target::X64, Target::X86] {
            for kind in ["file", "directory", "symlink", "dangling"] {
                for previous in [false, true] {
                    let fixture = TestRoot::new();
                    let work = fixture.work();
                    let output = archive_previous(&fixture.repo(), &work, target).unwrap();
                    if previous {
                        write_new(&output, b"previous candidate\0\xff").unwrap();
                    }
                    let archive = work.join("pre-build-wmilib.sys");
                    let sentinel = fixture.0.join("sentinel");
                    write_new(&sentinel, b"archive sentinel").unwrap();
                    let missing = fixture.0.join("missing");
                    match kind {
                        "file" => write_new(&archive, b"older archive\0\xff").unwrap(),
                        "directory" => fs::create_dir(&archive).unwrap(),
                        "symlink" => symlink(&sentinel, &archive).unwrap(),
                        "dangling" => symlink(&missing, &archive).unwrap(),
                        _ => unreachable!(),
                    }
                    assert_eq!(
                        archive_previous(&fixture.repo(), &work, target).unwrap_err(),
                        "archive exists",
                        "{target:?} {kind} previous={previous}"
                    );
                    if previous {
                        assert_eq!(fs::read(&output).unwrap(), b"previous candidate\0\xff");
                    } else {
                        assert_absent(&output);
                    }
                    assert_eq!(fs::read(&sentinel).unwrap(), b"archive sentinel");
                    match kind {
                        "file" => assert_eq!(fs::read(&archive).unwrap(), b"older archive\0\xff"),
                        "directory" => assert!(archive.is_dir()),
                        "symlink" => assert_eq!(fs::read_link(&archive).unwrap(), sentinel),
                        "dangling" => assert_eq!(fs::read_link(&archive).unwrap(), missing),
                        _ => unreachable!(),
                    }
                    assert_absent(&missing);
                }
            }
        }
    }

    #[test]
    fn archival_rejects_unsafe_work_paths_without_moving_output() {
        for target in [Target::X64, Target::X86] {
            let fixture = TestRoot::new();
            let work = fixture.work();
            let output = archive_previous(&fixture.repo(), &work, target).unwrap();
            write_new(&output, b"previous candidate").unwrap();
            let outside = fixture.0.join("outside-fixture-repo");
            let sibling = fixture.repo().join("target-sibling");
            let link = fixture.repo().join("target/linked-work");
            let in_target_link = fixture.repo().join("target/aliased-work");
            let regular = fixture.repo().join("target/work-file");
            fs::create_dir(&outside).unwrap();
            fs::create_dir(&sibling).unwrap();
            symlink(&outside, &link).unwrap();
            symlink(&work, &in_target_link).unwrap();
            write_new(&regular, b"not a directory").unwrap();
            for bad in [
                outside.clone(),
                sibling.clone(),
                fixture.repo(),
                fixture.repo().join("target/missing"),
                regular.clone(),
                link.clone(),
                link.join("missing"),
                in_target_link,
                work.join("../artifacts"),
                fixture.repo().join("target/../target-sibling"),
                work.strip_prefix(root().unwrap()).unwrap().to_path_buf(),
            ] {
                assert!(
                    archive_previous(&fixture.repo(), &bad, target).is_err(),
                    "accepted unsafe work {}",
                    bad.display()
                );
                assert_eq!(fs::read(&output).unwrap(), b"previous candidate");
                assert_absent(&work.join("pre-build-wmilib.sys"));
            }
            assert_eq!(fs::read(&regular).unwrap(), b"not a directory");
            assert_eq!(fs::read_link(&link).unwrap(), outside);
            assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
            assert_eq!(fs::read_dir(&sibling).unwrap().count(), 0);
        }
    }

    #[test]
    fn archival_rejects_symlinked_target_before_creating_candidate_directories() {
        for target in [Target::X64, Target::X86] {
            let fixture = TestRoot::new();
            fs::create_dir(fixture.repo()).unwrap();
            let outside = fixture.0.join("outside-fixture-repo");
            let work = outside.join("artifacts");
            fs::create_dir_all(&work).unwrap();
            let link = fixture.repo().join("target");
            symlink(&outside, &link).unwrap();
            assert_eq!(
                archive_previous(&fixture.repo(), &link.join("artifacts"), target).unwrap_err(),
                "unsafe target/archive path"
            );
            assert_eq!(fs::read_link(&link).unwrap(), outside);
            assert_eq!(fs::read_dir(&outside).unwrap().count(), 1);
            assert_eq!(fs::read_dir(&work).unwrap().count(), 0);
        }
    }

    const PE: usize = 0x80;
    const OPT: usize = PE + 24;
    const ENTRY: usize = 0x200;
    const EXPORT: usize = 0x400;
    const NAMES: usize = 0x440;
    const NAME: usize = 0x460;
    const PAYLOAD: usize = 0x480;

    fn put_dword(image: &mut [u8], at: usize, value: u32) {
        image[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn synthetic_pe(target: Target) -> Vec<u8> {
        let mut image = vec![0u8; 0x600];
        image[..2].copy_from_slice(b"MZ");
        put_dword(&mut image, 60, PE as u32);
        image[PE..PE + 4].copy_from_slice(b"PE\0\0");
        let (machine, magic, optional_size, directories): (u16, u16, u16, usize) = match target {
            Target::X64 => (0x8664, 0x20b, 0xf0, 112),
            Target::X86 => (0x14c, 0x10b, 0xe0, 96),
        };
        image[PE + 4..PE + 6].copy_from_slice(&machine.to_le_bytes());
        image[PE + 6..PE + 8].copy_from_slice(&2u16.to_le_bytes());
        image[PE + 20..PE + 22].copy_from_slice(&optional_size.to_le_bytes());
        image[OPT..OPT + 2].copy_from_slice(&magic.to_le_bytes());
        put_dword(&mut image, OPT + 16, 0x1000);
        put_dword(&mut image, OPT + directories, 0x2000);
        let table = OPT + optional_size as usize;
        for (s, name, rva, raw) in [
            (table, b".text\0\0\0", 0x1000, ENTRY),
            (table + 40, b".rdata\0\0", 0x2000, EXPORT),
        ] {
            image[s..s + 8].copy_from_slice(name);
            put_dword(&mut image, s + 8, 0x200);
            put_dword(&mut image, s + 12, rva);
            put_dword(&mut image, s + 16, 0x200);
            put_dword(&mut image, s + 20, raw as u32);
        }
        image[ENTRY..ENTRY + 3].copy_from_slice(b"\x31\xc0\xc3");
        put_dword(&mut image, EXPORT + 32, 0x2040);
        put_dword(&mut image, NAMES, 0x2060);
        image[NAME..NAME + 14].copy_from_slice(b"DllInitialize\0");
        image[PAYLOAD..PAYLOAD + 11].copy_from_slice(b"wmilib.sys\0");
        image
    }

    fn assert_only_patch(before: &[u8], after: &[u8], at: usize, patch: &[u8]) {
        let mut expected = before.to_vec();
        expected[at..at + patch.len()].copy_from_slice(patch);
        assert_eq!(after, expected);
        assert_ne!(after, before);
    }

    #[test]
    fn entry_mutation_accepts_both_xor_encodings_and_optional_x86_prologue() {
        for target in [Target::X64, Target::X86] {
            for xor in [b"\x31\xc0", b"\x33\xc0"] {
                let prologues: &[&[u8]] = if target == Target::X86 {
                    &[b"", b"\x55\x89\xe5"]
                } else {
                    &[b""]
                };
                for prologue in prologues {
                    let mut image = synthetic_pe(target);
                    image[ENTRY..ENTRY + prologue.len()].copy_from_slice(prologue);
                    let at = ENTRY + prologue.len();
                    image[at..at + 2].copy_from_slice(xor);
                    image[at + 2..at + 5].copy_from_slice(if target == Target::X86 {
                        b"\xc2\x08\0"
                    } else {
                        b"\xc3\x90\x90"
                    });
                    let original = image.clone();
                    let altered = altered_entry(&image).unwrap();
                    assert_eq!(image, original);
                    assert_only_patch(&image, &altered, at, b"\xb0\x01");
                    assert!(altered_entry(&altered).is_err());
                }
            }
        }
    }

    #[test]
    fn entry_mutation_rejects_unexpected_code_unmapped_rva_and_truncation() {
        for target in [Target::X64, Target::X86] {
            for code in [
                b"\x90\x90\xc3".as_slice(),
                b"\x55\x8b\xec\x31\xc0",
                b"\x55\x89\xe5\x90\xc3",
            ] {
                let mut image = synthetic_pe(target);
                image[ENTRY..ENTRY + code.len()].copy_from_slice(code);
                assert_eq!(
                    altered_entry(&image).unwrap_err(),
                    "expected xor eax,eax entry"
                );
            }
            let mut unmapped = synthetic_pe(target);
            put_dword(&mut unmapped, OPT + 16, 0x3000);
            assert_eq!(
                altered_entry(&unmapped).unwrap_err(),
                "RVA outside file sections"
            );
            let mut short = synthetic_pe(target);
            short.truncate(ENTRY + 1);
            assert_eq!(altered_entry(&short).unwrap_err(), "short entry");
            short = synthetic_pe(target);
            short[ENTRY..ENTRY + 3].copy_from_slice(b"\x55\x89\xe5");
            short.truncate(ENTRY + 4);
            assert_eq!(altered_entry(&short).unwrap_err(), "short entry");
        }
    }

    #[test]
    fn export_mutation_follows_pe32_and_pe32_plus_rvas_and_changes_only_name() {
        for target in [Target::X64, Target::X86] {
            let image = synthetic_pe(target);
            let altered = altered_export(&image).unwrap();
            assert_only_patch(&image, &altered, NAME, b"X");
            assert_eq!(altered_export(&altered).unwrap_err(), "wrong first export");
            let mut unterminated = image.clone();
            unterminated[NAME + 13] = b'!';
            assert_eq!(
                altered_export(&unterminated).unwrap_err(),
                "wrong first export"
            );
            for field in [
                OPT + if target == Target::X64 { 112 } else { 96 },
                EXPORT + 32,
                NAMES,
            ] {
                let mut unmapped = image.clone();
                put_dword(&mut unmapped, field, 0x3000);
                assert_eq!(
                    altered_export(&unmapped).unwrap_err(),
                    "RVA outside file sections"
                );
            }
            let mut short = image;
            short.truncate(NAME + 13);
            assert_eq!(altered_export(&short).unwrap_err(), "wrong first export");
        }
    }

    #[test]
    fn payload_mutation_requires_one_terminated_module_string_in_rdata() {
        for target in [Target::X64, Target::X86] {
            let mut image = synthetic_pe(target);
            // Matching bytes outside .rdata must not be selected or counted.
            image[ENTRY + 0x40..ENTRY + 0x40 + 11].copy_from_slice(b"wmilib.sys\0");
            let altered = altered_payload(&image).unwrap();
            assert_only_patch(&image, &altered, PAYLOAD, b"X");
            assert_eq!(
                altered_payload(&altered).unwrap_err(),
                "expected one payload module string in .rdata"
            );
            let mut duplicate = image.clone();
            duplicate[PAYLOAD + 0x20..PAYLOAD + 0x20 + 11].copy_from_slice(b"wmilib.sys\0");
            assert_eq!(
                altered_payload(&duplicate).unwrap_err(),
                "expected one payload module string in .rdata"
            );
            let mut unterminated = image.clone();
            unterminated[PAYLOAD + 10] = b'!';
            assert!(altered_payload(&unterminated).is_err());
            let table = OPT + word(&image, PE + 20).unwrap() as usize;
            let mut no_rdata = image.clone();
            no_rdata[table + 40] = b'X';
            assert_eq!(altered_payload(&no_rdata).unwrap_err(), "no .rdata payload");
            let mut short = image.clone();
            short.truncate(image.len() - 1);
            assert_eq!(altered_payload(&short).unwrap_err(), "short .rdata");
        }
    }
}

#[test]
#[ignore = "explicit opt-in Wine 11.22 builtin baseline; mandatory bwrap"]
fn builtin_baseline() -> Result<()> {
    opt_in()?;
    let root = root()?;
    let target = Target::options()?;
    let work = setup(&root, target, "baseline")?;
    lane(&root, &work, target, None).map(|_| ())
}
#[test]
#[ignore = "explicit opt-in Wine 11.22 paired native driver comparison; mandatory bwrap"]
fn native_wmilib_matches_wine() -> Result<()> {
    opt_in()?;
    let root = root()?;
    let target = Target::options()?;
    let work = setup(&root, target, "paired")?;
    let builtin = lane(&root, &work, target, None)?;
    let image = build(&root, &work, target)?;
    let native = lane(&root, &work, target, Some(&image))?;
    if builtin != native {
        return Err("builtin/native traces differ".into());
    }
    write_new(
        &work.join("paired-summary.txt"),
        format!(
            "PASS {}: builtin and fresh native driver traces identical (2x{} lines); 75 entry cases, 30 stub catches, 10 retry cases and positive caller SEH control per trace; corruption controls and mandatory kill/wait cleanup\n",
            target.triple(),
            builtin.stdout[0].lines().count()
        ),
    )
}
