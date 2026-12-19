//! Independent Wine 11.22 xpsprint oracle. No implementation/model imports.
//! Can be compiled with rustc --test before manifest/lock integration.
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
#[path = "data/policy.rs"]
mod policy;
#[path = "data/resources.rs"]
mod resources;
#[allow(dead_code)]
#[path = "../../mpf-vga-runtime/tests/data/sandbox.rs"]
mod sandbox;
use sandbox::{bounded, checked, write_new, Session};
type Result<T> = std::result::Result<T, String>;
const EVIDENCE: &str = "xpsprint-runtime-live-oracle";
const PIN: &str = "9f8c4ae4d35c7ff4153267aba9618c026f5f5583";
#[derive(Clone, Copy, Debug)]
struct Export {
    ordinal: u16,
    name: Option<&'static str>,
}
impl Export {
    fn label(self) -> &'static str {
        match (self.name, self.ordinal) {
            (Some(name), _) => name,
            (None, 3) => "3",
            (None, 5) => "5",
            _ => unreachable!("source inventory has only two NONAME ordinals"),
        }
    }
    fn modes(self, round: usize) -> &'static [&'static str] {
        if self.name.is_none() {
            return &["ordinal"];
        }
        match round {
            0 => &["name", "ordinal"],
            1 => &["name"],
            _ => &["ordinal"],
        }
    }
}
const EXPORT_BASE: u32 = 3;
const NAMED_EXPORTS: usize = 3;
const EXPORTS: [Export; 5] = [
    Export {
        ordinal: 3,
        name: None,
    },
    Export {
        ordinal: 4,
        name: Some("DllMain"),
    },
    Export {
        ordinal: 5,
        name: None,
    },
    Export {
        ordinal: 6,
        name: Some("StartXpsPrintJob1"),
    },
    Export {
        ordinal: 7,
        name: Some("StartXpsPrintJob"),
    },
];
const SOURCES: [(&str, &str); 16] = [
    (
        "dlls/xpsprint/Makefile.in",
        "44a2cee5cf71cbafe859e8b07cc61e04a21fa8bfbb9e8925a6e1ded642d655b5",
    ),
    (
        "dlls/xpsprint/xpsprint.spec",
        "77b7e703b4f92ba7d1d0a6f2963e76ef87d2d413153b676bf80f051200a8e371",
    ),
    (
        "libs/winecrt0/dll_main.c",
        "19a371c2dad3b98b8fd3b1a570192be1a308d92b261794a3f52e948b09504ea9",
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
    (
        "dlls/ntdll/unix/loadorder.c",
        "6a588f9897fb598d6f9cd06606ab7bd8b0aa60bde5958fd1c8ba2a9b8147197d",
    ),
    (
        "dlls/ntdll/unix/loader.c",
        "59c0f22ef472f53ec194c5130d442892d9c1ba0c3969c50b4f77f3cc1401e38b",
    ),
    (
        "dlls/ntdll/unix/virtual.c",
        "a7abe518ae1c55d0a625f0df1a2360d1cc5a9f983b05e765b6df5016e5010cfe",
    ),
    (
        "server/mapping.c",
        "324c70f0710e813e8a783cb95aa5aefa595ca8aaeac270d542c59d9c0b13a074",
    ),
    (
        "include/common.ver",
        "912c1754132eea6ecdb669fe7365331a939bebb4abc3cfc695e50b5b63ac9ce0",
    ),
    (
        "include/ntverp.h.in",
        "a074483cfd35210216b27a4c61f25836687155e5a697d4dca68e6c42c74fe0c0",
    ),
    (
        "include/verrsrc.h",
        "9f65715106cf02a4635a900be64971e1b442e91b1597132701f29d12038fbe0b",
    ),
    (
        "tools/makedep.c",
        "40c2b51c54bf426e458724ba05fb5b6df9950f44e7cb0e4cbf58992e37c8bf50",
    ),
    (
        "tools/wrc/genres.c",
        "cd347870e341ebdd27a8142b4e21fd91e83ed85f59c1532df3d9b283c12c4666",
    ),
    (
        "dlls/ntdll/exception.c",
        "8482b84eb5cfb69ec0d574f8ca8448100a299dddd030f19b735cb2c0ac67ea8b",
    ),
];
const HANDLER_DEF: &str = "LIBRARY msvcrt.dll\nEXPORTS\n    _except_handler3\n";
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    X64,
    X86,
}
impl Target {
    fn parse(v: Option<&OsStr>) -> Result<Self> {
        match v.map(OsStr::to_str) {
            None | Some(Some("x86_64-pc-windows-gnu")) => Ok(Self::X64),
            Some(Some("i686-pc-windows-gnu")) => Ok(Self::X86),
            _ => Err("expected x86_64-pc-windows-gnu or i686-pc-windows-gnu".into()),
        }
    }
    fn options() -> Result<Self> {
        Self::parse(env::var_os("MPF_XPSPRINT_RUNTIME_TARGET").as_deref())
    }
    fn triple(self) -> &'static str {
        if self == Self::X64 {
            "x86_64-pc-windows-gnu"
        } else {
            "i686-pc-windows-gnu"
        }
    }
    fn tool(self, suffix: &str) -> String {
        format!(
            "/usr/bin/{}-w64-mingw32-{suffix}",
            if self == Self::X64 { "x86_64" } else { "i686" }
        )
    }
    fn installed(self) -> &'static str {
        if self == Self::X64 {
            "/usr/lib/wine/x86_64-windows/xpsprint.dll"
        } else {
            "/usr/lib/wine/i386-windows/xpsprint.dll"
        }
    }
    fn candidate(self) -> &'static str {
        if self == Self::X64 {
            "target/xpsprint-runtime/xpsprint.dll"
        } else {
            "target/xpsprint-runtime/i686/xpsprint.dll"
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
    let n = expected
        .lines()
        .zip(actual.lines())
        .position(|(a, b)| a != b)
        .unwrap_or(expected.lines().count().min(actual.lines().count()));
    Err(format!(
        "line {}: expected {:?}, got {:?}",
        n + 1,
        expected.lines().nth(n),
        actual.lines().nth(n)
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
fn word(b: &[u8], o: usize) -> Result<u16> {
    b.get(o..o + 2)
        .map(|s| u16::from_le_bytes(s.try_into().unwrap()))
        .ok_or("short WORD".into())
}
fn dword(b: &[u8], o: usize) -> Result<u32> {
    b.get(o..o + 4)
        .map(|s| u32::from_le_bytes(s.try_into().unwrap()))
        .ok_or("short DWORD".into())
}
fn pe(b: &[u8]) -> Result<usize> {
    let p = dword(b, 60)? as usize;
    if b.get(..2) != Some(b"MZ") || b.get(p..p + 4) != Some(b"PE\0\0") {
        return Err("invalid PE signature".into());
    }
    Ok(p)
}
fn raw_offset(b: &[u8], rva: u32) -> Result<usize> {
    let p = pe(b)?;
    let table = p + 24 + word(b, p + 20)? as usize;
    for i in 0..word(b, p + 6)? as usize {
        let s = table + i * 40;
        let start = dword(b, s + 12)?;
        let n = dword(b, s + 16)?;
        if rva >= start && rva - start < n {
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
    let positions = b
        .windows(16)
        .enumerate()
        .filter_map(|(i, s)| (s == b"Wine builtin DLL").then_some(i))
        .collect::<Vec<_>>();
    let [at] = positions[..] else {
        return Err("expected one builtin marker".into());
    };
    let mut out = b.to_vec();
    out[at..at + 16].fill(0);
    Ok(out)
}
fn altered_entry(b: &[u8]) -> Result<Vec<u8>> {
    let p = pe(b)?;
    let at = raw_offset(b, dword(b, p + 24 + 16)?)?;
    // Return nonzero BOOL=2, so ordinary load succeeds but real attach no longer
    // disables thread callbacks. No original code instruction pattern is assumed.
    let code: &[u8] = if word(b, p + 4)? == 0x8664 {
        b"\xb8\x02\0\0\0\xc3"
    } else {
        b"\xb8\x02\0\0\0\xc2\x0c\0"
    };
    let mut out = b.to_vec();
    out.get_mut(at..at + code.len())
        .ok_or("short entry")?
        .copy_from_slice(code);
    Ok(out)
}
fn altered_export(b: &[u8]) -> Result<Vec<u8>> {
    let opt = pe(b)? + 24;
    let dirs = opt + if word(b, opt)? == 0x20b { 112 } else { 96 };
    let table = raw_offset(b, dword(b, dirs)?)?;
    let count = dword(b, table + 24)? as usize;
    if dword(b, table + 16)? != EXPORT_BASE
        || count != NAMED_EXPORTS
        || dword(b, table + 20)? as usize != EXPORTS.len()
    {
        return Err("wrong export base or count".into());
    }
    let names = raw_offset(b, dword(b, table + 32)?)?;
    let ordinals = raw_offset(b, dword(b, table + 36)?)?;
    let target_index = EXPORTS[1].ordinal - EXPORT_BASE as u16;
    let mut target = None;
    for i in 0..count {
        if word(b, ordinals + i * 2)? == target_index
            && target
                .replace(raw_offset(b, dword(b, names + i * 4)?)?)
                .is_some()
        {
            return Err("duplicate named ordinal-four export".into());
        }
    }
    let at = target.ok_or("missing named ordinal-four export")?;
    let expected = format!("{}\0", EXPORTS[1].label());
    if b.get(at..at + expected.len()) != Some(expected.as_bytes()) {
        return Err("wrong ordinal-four export".into());
    }
    let mut out = b.to_vec();
    out[at] = b'X';
    Ok(out)
}
fn altered_payload(b: &[u8]) -> Result<Vec<u8>> {
    let p = pe(b)?;
    let table = p + 24 + word(b, p + 20)? as usize;
    for i in 0..word(b, p + 6)? as usize {
        let s = table + i * 40;
        if b.get(s..s + 8) != Some(b".rdata\0\0") {
            continue;
        }
        let at = dword(b, s + 20)? as usize;
        let n = dword(b, s + 16)? as usize;
        let data = b.get(at..at + n).ok_or("short .rdata")?;
        let payload = b"xpsprint.dll\0";
        let matches = data
            .windows(payload.len())
            .enumerate()
            .filter_map(|(i, w)| (w == payload).then_some(i))
            .collect::<Vec<_>>();
        let [offset] = matches[..] else {
            return Err("expected one payload module string in .rdata".into());
        };
        let mut out = b.to_vec();
        out[at + offset] = b'X';
        return Ok(out);
    }
    Err("no .rdata payload".into())
}
fn altered_prefer(image: &[u8]) -> Result<Vec<u8>> {
    policy::require_prefer(image, true)?;
    let at = pe(image)? + 0x5e;
    let flags = word(image, at)?;
    let mut out = image.to_vec();
    out[at..at + 2].copy_from_slice(&(flags & !0x10).to_le_bytes());
    Ok(out)
}
fn require_source_characteristics(image: &[u8], target: Target) -> Result<()> {
    policy::require_prefer(image, true)?;
    let expected = if target == Target::X64 { 0x170 } else { 0x150 };
    if word(image, pe(image)? + 0x5e)? != expected {
        return Err("unexpected source-image DllCharacteristics".into());
    }
    Ok(())
}
const MIN_FREE_BYTES: u64 = 4 * 1024 * 1024 * 1024;
fn check_available_space(report: &str) -> Result<()> {
    let mut lines = report.lines();
    if lines.next().map(str::trim) != Some("Avail") {
        return Err("invalid available-space report header".into());
    }
    let raw = lines.next().ok_or("missing available-space count")?.trim();
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) || lines.next().is_some() {
        return Err("invalid available-space count".into());
    }
    let available = raw.parse::<u64>().map_err(|e| e.to_string())?;
    if available < MIN_FREE_BYTES {
        return Err(format!("stop before large write: {available} bytes free; require at least {MIN_FREE_BYTES} (4 GiB)"));
    }
    Ok(())
}
fn require_free_space(root: &Path, work: &Path, label: &str) -> Result<()> {
    checked(
        bounded(root, work, OsStr::new("/usr/bin/df"), "10s")
            .args(["-B1", "--output=avail"])
            .arg(root.join("target")),
        work,
        label,
    )?;
    check_available_space(&text(&work.join(format!("{label}.stdout")))?)
}
// Constructed from xpsprint.spec, dll_main.c, stub.c and loader flags; never captured output.
fn expected_trace(_target: Target) -> String {
    let mut out=String::from("pe subsystem=console version=6.0 os=4.0 dll=1 entry=code resources=1 tls=0 prefer_native=1\nexports base=3 functions=5 names=3 code=5 forwarders=0 entry_exported=0\n");
    for export in EXPORTS {
        let named = u8::from(export.name.is_some());
        let name = export.name.unwrap_or("<NONAME>");
        out.push_str(&format!(
            "export ordinal={} name={name} named={named} ordinal_present=1 same={named}\n",
            export.ordinal
        ));
    }
    out.push_str("missing names=9 ordinals=5 absent=1\nimports dll=kernel32.dll functions=2 names=DisableThreadLibraryCalls,RaiseException resolved=1\n");
    for (round, phase) in ["initial", "reload1", "reload2"].into_iter().enumerate() {
        out.push_str(&format!("loader phase={phase} registered=1 entry_matches=1 image_dll=1 attached=1 no_thread_calls=1 resolved=1\n"));
        out.push_str(&resources::row("normal", phase, false));
        for instance in [
            "null",
            "invalid",
            "fullwidth",
            "highbit",
            "buffer",
            "module",
        ] {
            for reserved in ["null", "invalid", "fullwidth", "highbit", "buffer"] {
                for reason in [0u32, 1, 2, 3, 4, 0xffffffff, 0x10001, 0x80000001] {
                    for backend in [0u32, 1, 0xffffffff, 0x80000000] {
                        let (calls, error) = if reason == 1 {
                            (1, 0x76543210u32)
                        } else {
                            (0, 0x12345678u32)
                        };
                        out.push_str(&format!("entry phase={phase} instance={instance} reserved={reserved} reason={reason:08x} backend={backend:08x} result=00000001 calls={calls} instance_exact=1 error={error:08x} writes=0 stack=1 guards=1\n"));
                    }
                }
            }
        }
        out.push_str(&format!(
            "entry complete phase={phase} cases=960 restored=1\n"
        ));
        if round == 0 {
            out.push_str("unwind control=local phase=initial caught=1 finally=1 abnormal=1 continued=1 stack=1 persistent=1 usable=1\n");
            for ordinal in [3, 5] {
                out.push_str(&format!("unwind control=local-ordinal ordinal={ordinal} phase=initial caught=1 finally=1 abnormal=1 continued=1 stack=1 persistent=1 usable=1\n"));
            }
        }
        for export in EXPORTS {
            for mode in export.modes(round) {
                for &retry in if round == 0 { &[0, 2][..] } else { &[0][..] } {
                    let calls = if retry == 0 { 0 } else { 3 };
                    let name = export.label();
                    let kind = if export.name.is_some() {
                        "pointer"
                    } else {
                        "literal"
                    };
                    out.push_str(&format!("unwind phase={phase} ordinal={} via={mode} retry={retry} hook_calls={calls} code=80000100 flags=00000001 parameters=2 module=xpsprint.dll function={name} argument={kind} caught=1 finally=1 abnormal=1 continued=1 stack=1 persistent=1 usable=1\n", export.ordinal));
                }
            }
        }
        let (catches, stubs, retry, controls) = if round == 0 {
            (19, 16, 8, 3)
        } else {
            (5, 5, 0, 0)
        };
        out.push_str(&format!("unwind complete phase={phase} catches={catches} stubs={stubs} retry={retry} controls={controls} persisted={catches} usable={catches}\n"));
        out.push_str(&format!("lifecycle phase={phase} repeat=1 same=1 release=1 retained=1 attached=1\nlifecycle phase={phase} thread=1 joined=1 no_thread_calls=1 attached=1\nlifecycle phase={phase} unload=1 absent=1\n"));
    }
    out.push_str("complete loads=6 unloads=6 reloads=2 entry_cases=2880 catches=29 stubs=26 retry=8 controls=3\n");
    out
}
fn compile(root: &Path, work: &Path, target: Target) -> Result<()> {
    let source = root.join("crates/mpf-xpsprint-runtime/tests/data/xpsprint-runtime-oracle.c");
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
    audit_probe_imports(&text(&work.join("probe-pe.stdout"))?)
}
// Only the probe's ordinary OS/CRT dependencies are allowed. In particular,
// neither the module under test nor another backend may supply behavior.
fn audit_probe_imports(report: &str) -> Result<()> {
    const ALLOWED: [&str; 10] = [
        "kernel32.dll",
        "msvcrt.dll",
        "api-ms-win-crt-environment-l1-1-0.dll",
        "api-ms-win-crt-heap-l1-1-0.dll",
        "api-ms-win-crt-locale-l1-1-0.dll",
        "api-ms-win-crt-math-l1-1-0.dll",
        "api-ms-win-crt-private-l1-1-0.dll",
        "api-ms-win-crt-runtime-l1-1-0.dll",
        "api-ms-win-crt-stdio-l1-1-0.dll",
        "api-ms-win-crt-string-l1-1-0.dll",
    ];
    let mut imports = report
        .lines()
        .filter_map(|l| {
            l.trim()
                .strip_prefix("DLL Name: ")
                .map(str::to_ascii_lowercase)
        })
        .collect::<Vec<_>>();
    imports.sort();
    if !imports.iter().any(|s| s == "kernel32.dll")
        || !imports
            .iter()
            .any(|s| s == "msvcrt.dll" || s.starts_with("api-ms-win-crt-"))
        || imports.iter().any(|s| !ALLOWED.contains(&s.as_str()))
        || imports.windows(2).any(|w| w[0] == w[1])
    {
        return Err(format!("probe import audit failed: {imports:?}"));
    }
    Ok(())
}
fn expected_spec() -> String {
    "3 stub @\n5 stub @\n\n@ stub DllMain\n@ stub StartXpsPrintJob1\n@ stub StartXpsPrintJob\n"
        .into()
}
fn setup(root: &Path, target: Target, label: &str) -> Result<PathBuf> {
    let work = sandbox::fresh_in(root, EVIDENCE, label)?;
    eprintln!("xpsprint {} artifacts: {}", target.triple(), work.display());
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
    exact(
        "MODULE = xpsprint.dll\n\nEXTRADLLFLAGS = -Wb,--prefer-native\n\nVER_FILEDESCRIPTION_STR = \"Wine XPS Print dll\"\nVER_PRODUCTVERSION      = 7,0,6002,18363\n",
        &text(&root.join("target/wine/dlls/xpsprint/Makefile.in"))?,
    )?;
    exact(
        &expected_spec(),
        &text(&root.join("target/wine/dlls/xpsprint/xpsprint.spec"))?,
    )?;
    write_new(&work.join("wine-pin.txt"), format!("Wine 11.22 {PIN}\n"))?;
    write_new(&work.join("expected.txt"), expected_trace(target))?;
    let reference = fs::read(target.installed()).map_err(|e| e.to_string())?;
    marker(&reference, true)?;
    require_source_characteristics(&reference, target)?;
    resources::audit(&reference)?;
    write_new(
        &work.join("expected-version.hex"),
        format!("{}\n", resources::hex(&resources::version(false))),
    )?;
    write_new(
        &work.join("expected-resources.txt"),
        resources::trace(false),
    )?;
    write_new(&work.join("installed-reference.dll"), reference)?;
    compile(root, &work, target)?;
    Ok(work)
}
fn wine(s: &Session<'_>, native: bool, duration: &str) -> Command {
    let mut c = s.command("/usr/bin/wine", duration);
    c.env(
        "WINEDLLOVERRIDES",
        if native { "xpsprint=n" } else { "xpsprint=b" },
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
fn run_resources(
    s: &Session<'_>,
    artifacts: &Path,
    native: bool,
    path: &str,
    label: &str,
    mode: &str,
) -> Result<(i32, String, String)> {
    let status = sandbox::logged(
        wine(s, native, "60s")
            .arg(artifacts.join("probe.exe"))
            .args([mode, path]),
        &s.work,
        label,
    )?;
    Ok((
        status.code().ok_or("resource probe killed by signal")?,
        text(&s.work.join(format!("{label}.stdout")))?,
        text(&s.work.join(format!("{label}.stderr")))?,
    ))
}
fn diagnostic_names(target: Target) -> Vec<String> {
    expected_trace(target)
        .lines()
        .filter_map(|line| {
            if line.starts_with("unwind control=local-ordinal ") {
                line.split_whitespace()
                    .find_map(|s| s.strip_prefix("ordinal=").map(str::to_owned))
            } else if line.starts_with("unwind control=local ") {
                Some("positive-control".to_owned())
            } else if line.starts_with("unwind phase=") {
                line.split_whitespace()
                    .find_map(|s| s.strip_prefix("function=").map(str::to_owned))
            } else {
                None
            }
        })
        .collect()
}
// Retain every dispatcher line, caller module+offset and export name. Only the
// validated lane-specific path and absolute ASLR PC are replaced, never dropped.
fn normalize_stderr(target: Target, path: &str, stderr: &str) -> Result<String> {
    let names = diagnostic_names(target);
    let functions = names
        .iter()
        .map(|name| ("xpsprint.dll", name.as_str()))
        .collect::<Vec<_>>();
    normalize_dispatcher(target, path, stderr, &functions)
}
fn normalize_dispatcher(
    target: Target,
    path: &str,
    stderr: &str,
    functions: &[(&str, &str)],
) -> Result<String> {
    let rest = stderr
        .strip_prefix(&format!("{path}\n"))
        .ok_or("wrong loaded module path")?;
    if !rest.ends_with('\n') {
        return Err("unterminated dispatcher diagnostic".into());
    }
    let widths: &[usize] = if target == Target::X64 {
        &[16]
    } else {
        &[16, 8]
    };
    let functions = functions
        .iter()
        .flat_map(|&(module, name)| widths.iter().map(move |w| (module, name, *w)))
        .collect::<Vec<_>>();
    let lines = rest.lines().collect::<Vec<_>>();
    if lines.len() != functions.len() {
        return Err("wrong dispatcher diagnostic count".into());
    }
    let mut out = String::from("loaded module: <MODULE>\n");
    let mut origin = None;
    for (line, (module, name, width)) in lines.iter().zip(functions) {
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
            || origin.is_some_and(|prev| prev != (address, location))
        {
            return Err("inconsistent diagnostic caller".into());
        }
        origin = Some((address, location));
        exact(
            &format!("unimplemented function {module}.{name}, aborting"),
            message,
        )?;
        out.push_str(&format!("wine: Call from <PC> {location} to {message}\n"));
    }
    Ok(out)
}
// Rejection controls must not accept unrelated stderr just because the expected
// failure appears somewhere. Last-error is diagnostically retained, not compared:
// LoadLibrary does not promise its success-path value before these assertions.
fn validate_rejection(
    target: Target,
    path: &str,
    control: &str,
    reason: &str,
    stdout: &str,
    stderr: &str,
) -> Result<()> {
    let trace = expected_trace(target);
    let expected_stdout = match control {
        "altered-prefer" => "",
        "wrong-ordinal-pointer" => "payload-negative target=3 injected=pointer\n",
        "wrong-literal-ordinal" => "payload-negative target=3 injected=literal5\n",
        "wrong-named-literal" => "payload-negative target=DllMain injected=literal4\n",
        "wrong-resource-handle" | "altered-version-positive" => {
            "resource-load mode=normal stage=first tag=0 registered=1\n"
        }
        "altered-export" => trace.split_once("exports base=").ok_or("export trace")?.0,
        "altered-entry" => {
            trace
                .split_once("loader phase=initial ")
                .ok_or("loader trace")?
                .0
        }
        "altered-payload" => {
            trace
                .split_once("unwind phase=initial ")
                .ok_or("unwind trace")?
                .0
        }
        _ => return Err("unknown rejection control".into()),
    };
    exact(expected_stdout, stdout)?;
    let body = stderr
        .strip_suffix('\n')
        .ok_or("unterminated rejection stderr")?;
    let (preceding, failure) = body
        .rsplit_once('\n')
        .ok_or("missing rejection diagnostic")?;
    let error = failure
        .strip_prefix(&format!("xpsprint failure: {reason} (last-error="))
        .and_then(|s| s.strip_suffix(')'))
        .ok_or("unexpected rejection failure line")?;
    let value = error.parse::<u32>().map_err(|e| e.to_string())?;
    if value.to_string() != error {
        return Err("invalid rejection last-error".into());
    }
    if matches!(
        control,
        "wrong-ordinal-pointer" | "wrong-literal-ordinal" | "wrong-named-literal"
    ) {
        let (expected, dispatched) = match control {
            "wrong-ordinal-pointer" => ("3", "3"),
            "wrong-literal-ordinal" => ("3", "5"),
            _ => ("DllMain", "4"),
        };
        let diagnostic = format!("\nunwind payload: phase=filter expected={expected} code=80000100 flags=00000001 parameters=2 module=1 function=0");
        let dispatcher = preceding
            .strip_suffix(&diagnostic)
            .ok_or("unexpected typed payload rejection")?;
        normalize_dispatcher(
            target,
            path,
            &format!("{dispatcher}\n"),
            &[("xpsprint.dll", dispatched)],
        )?;
    } else if control == "altered-payload" {
        let diagnostic = format!("\nunwind payload: phase=filter expected={} code=80000100 flags=00000001 parameters=2 module=0 function=1", EXPORTS[0].label());
        let dispatcher = preceding
            .strip_suffix(&diagnostic)
            .ok_or("unexpected payload rejection")?;
        normalize_dispatcher(
            target,
            path,
            &format!("{dispatcher}\n"),
            &[
                ("xpsprint.dll", "positive-control"),
                ("xpsprint.dll", "3"),
                ("xpsprint.dll", "5"),
                ("Xpsprint.dll", EXPORTS[0].label()),
            ],
        )?;
    } else {
        exact(path, preceding)?;
    }
    Ok(())
}
fn validate_missing_native(code: i32, stdout: &str, stderr: &str) -> Result<()> {
    if code != 91
        || !stdout.is_empty()
        || stderr != "xpsprint failure: ordinary LoadLibraryA (last-error=126)\n"
    {
        return Err(format!(
            "missing-native: expected no fallback, got {code} stdout={stdout:?} stderr={stderr:?}"
        ));
    }
    Ok(())
}
#[derive(Debug, PartialEq, Eq)]
struct Traces {
    stdout: Vec<String>,
    stderr: Vec<String>,
    resources: Vec<String>,
}
fn lane(root: &Path, artifacts: &Path, target: Target, candidate: Option<&[u8]>) -> Result<Traces> {
    let work = artifacts.join(if candidate.is_some() {
        "native"
    } else {
        "builtin"
    });
    fs::create_dir(&work).map_err(|e| e.to_string())?;
    sandbox::prepare(&work)?;
    let mut s = Session::named(root, work, "xpsprint");
    let result = (|| -> Result<Traces> {
        require_free_space(root, &s.work, "disk-before-prefix")?;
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
            let p = s.work.join("xpsprint.dll");
            write_new(&p, image)?;
            windows_path(&p)?
        } else {
            windows_path(Path::new(target.installed()))?
        };
        let mut traces = Vec::new();
        let mut diagnostics = Vec::new();
        let mut resource_traces = Vec::new();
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
            exact(&expected_trace(target), &out)?;
            traces.push(out);
            diagnostics.push(normalized);
        }
        for i in 0..2 {
            let (code, out, err) = run_resources(
                &s,
                artifacts,
                candidate.is_some(),
                &path,
                &format!("resources-{i}"),
                "--resources",
            )?;
            if code != 0 {
                return Err(format!("resources-{i}: exit {code} {err:?}"));
            }
            exact(&format!("{path}\n"), &err)?;
            exact(&resources::trace(false), &out)?;
            resource_traces.push(out);
        }
        let reason = "resource inventory must contain exactly RT_VERSION/1/0";
        let (code, out, err) = run_resources(
            &s,
            artifacts,
            candidate.is_some(),
            &path,
            "wrong-resource-handle",
            "--wrong-resource-handle",
        )?;
        if code != 91 {
            return Err(format!("wrong-resource-handle: exit {code} {err:?}"));
        }
        validate_rejection(target, &path, "wrong-resource-handle", reason, &out, &err)?;
        for control in [
            "wrong-ordinal-pointer",
            "wrong-literal-ordinal",
            "wrong-named-literal",
        ] {
            let mode = format!("--{control}");
            let (code, out, err) =
                run_resources(&s, artifacts, candidate.is_some(), &path, control, &mode)?;
            if code != 91 {
                return Err(format!(
                    "{control}: expected rejection 91, got {code} {err:?}"
                ));
            }
            validate_rejection(
                target,
                &path,
                control,
                "incorrect exception code/flags/parameters/string pointers",
                &out,
                &err,
            )?;
        }
        let reference = match candidate {
            Some(image) => image.to_vec(),
            None => fs::read(target.installed()).map_err(|e| e.to_string())?,
        };
        resources::audit(&reference)?;
        let dir = s.work.join("altered-version");
        fs::create_dir(&dir).map_err(|e| e.to_string())?;
        let p = dir.join("xpsprint.dll");
        write_new(&p, resources::altered(&reference)?)?;
        let control_path = if candidate.is_none() {
            s.finish()?;
            s.active = true;
            s.overlays = vec![(p, PathBuf::from(target.installed()))];
            windows_path(Path::new(target.installed()))?
        } else {
            windows_path(&p)?
        };
        let (code, out, err) = run_resources(
            &s,
            artifacts,
            candidate.is_some(),
            &control_path,
            "altered-version",
            "--altered-resources",
        )?;
        if code != 0 {
            return Err(format!("altered-version: exit {code} {err:?}"));
        }
        exact(&format!("{control_path}\n"), &err)?;
        exact(&resources::trace(true), &out)?;
        if exact(&resources::trace(false), &out).is_ok() {
            return Err("altered version passed unchanged resource expectation".into());
        }
        write_new(&s.work.join("altered-version-rejected.txt"),
            "PASS observed Xine XPS Print dll in all 12 leaves and VerQueryValueW; unmodified expectation rejects every changed byte; no metadata masking\n")?;
        let (code, out, err) = run_resources(
            &s,
            artifacts,
            candidate.is_some(),
            &control_path,
            "altered-version-positive",
            "--resources",
        )?;
        if code != 91 {
            return Err(format!("altered-version-positive: exit {code} {err:?}"));
        }
        validate_rejection(
            target,
            &control_path,
            "altered-version-positive",
            "version string query",
            &out,
            &err,
        )?;
        for (name, image, reason) in [
            (
                "altered-prefer",
                altered_prefer(&reference)?,
                "missing prefer-native DllCharacteristics bit",
            ),
            (
                "altered-entry",
                altered_entry(&reference)?,
                "module not registered as attached DLL with thread calls disabled",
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
            let p = dir.join("xpsprint.dll");
            write_new(&p, image)?;
            let control_path = if candidate.is_none() {
                s.finish()?;
                s.active = true;
                s.overlays = vec![(p, PathBuf::from(target.installed()))];
                windows_path(Path::new(target.installed()))?
            } else {
                windows_path(&p)?
            };
            let (code, out, err) =
                run_probe(&s, artifacts, candidate.is_some(), &control_path, name)?;
            if code != 91 {
                return Err(format!(
                    "{name}: expected rejection 91 / {reason:?}, got {code} {err:?}"
                ));
            }
            validate_rejection(target, &control_path, name, reason, &out, &err)
                .map_err(|e| format!("{name}: {e}; stderr={err:?}"))?;
        }
        if candidate.is_none() {
            s.finish()?;
            s.active = true;
            s.overlays.clear();
            let p = s.work.join("native-reference/xpsprint.dll");
            fs::create_dir(p.parent().ok_or("reference parent")?).map_err(|e| e.to_string())?;
            write_new(&p, unmark(&reference)?)?;
            let path = windows_path(&p)?;
            let (code, out, err) = run_probe(&s, artifacts, true, &path, "unmarked-reference")?;
            if code != 0 {
                return Err(format!("unmarked-reference: exit {code} {err:?}"));
            }
            exact(&expected_trace(target), &out)?;
            exact(&diagnostics[0], &normalize_stderr(target, &path, &err)?)?;
            let (code, out, err) = run_resources(
                &s,
                artifacts,
                true,
                &path,
                "unmarked-reference-resources",
                "--resources",
            )?;
            if code != 0 {
                return Err(format!("unmarked-reference-resources: exit {code} {err:?}"));
            }
            exact(&format!("{path}\n"), &err)?;
            exact(&resources::trace(false), &out)?;
        }
        let missing = windows_path(&s.work.join("missing/xpsprint.dll"))?;
        let (code, out, err) = run_probe(&s, artifacts, true, &missing, "missing-native")?;
        validate_missing_native(code, &out, &err)?;
        if traces[0] != traces[1]
            || diagnostics[0] != diagnostics[1]
            || resource_traces[0] != resource_traces[1]
        {
            return Err("repeated full traces or diagnostics differ".into());
        }
        write_new(&s.work.join("lane-summary.txt"),format!("PASS {}: 2x{} source-derived stdout lines and all dispatcher stderr; entry/SEH/retry/loader/lifecycle; altered-prefer/entry/export/payload, native-reference, exact resource/query/lifecycle/wrong-handle/version-mutation and missing controls; kill AND wait\n",target.triple(),traces[0].lines().count()))?;
        Ok(Traces {
            stdout: traces,
            stderr: diagnostics,
            resources: resource_traces,
        })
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
fn build(root: &Path, work: &Path, target: Target) -> Result<Vec<u8>> {
    let cargo = PathBuf::from(
        env::var_os("MPF_CARGO").ok_or("MPF_CARGO must name a direct installed cargo")?,
    );
    let real = cargo.canonicalize().map_err(|e| e.to_string())?;
    if !cargo.is_absolute() || !real.is_file() || real.file_name() != Some(OsStr::new("cargo")) {
        return Err("MPF_CARGO must name a direct installed cargo".into());
    }
    let bin = real.parent().ok_or("cargo parent")?;
    let build_std =
        env::var_os("MPF_XPSPRINT_RUNTIME_BUILD_STD").as_deref() == Some(OsStr::new("1"));
    if target == Target::X86 && !build_std {
        return Err("i686 paired build requires MPF_XPSPRINT_RUNTIME_BUILD_STD=1".into());
    }
    if target == Target::X64 && build_std {
        return Err("BUILD_STD requires i686 target".into());
    }
    require_free_space(root, work, "disk-before-build")?;
    let output = archive::archive_previous(root, work, target)?;
    let mut c = sandbox::bounded_build(root, work, real.as_os_str(), "600s");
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
        "-p",
        "xtask",
        "--",
        "xpsprint-dll",
        "--target",
        target.triple(),
    ]);
    if build_std {
        c.arg("--build-std");
    }
    checked(&mut c, work, "build-candidate")?;
    let meta = fs::symlink_metadata(&output).map_err(|e| e.to_string())?;
    if !meta.file_type().is_file() || output.canonicalize().map_err(|e| e.to_string())? != output {
        return Err("candidate must be a regular in-target file".into());
    }
    let image = fs::read(output).map_err(|e| e.to_string())?;
    marker(&image, false)?;
    require_source_characteristics(&image, target)?;
    resources::audit(&image)?;
    write_new(&work.join("fresh-candidate.dll"), &image)?;
    Ok(image)
}
fn opt_in() -> Result<()> {
    if env::var_os("MPF_XPSPRINT_RUNTIME_LIVE").as_deref() == Some(OsStr::new("1")) {
        Ok(())
    } else {
        Err("set MPF_XPSPRINT_RUNTIME_LIVE=1".into())
    }
}
#[test]
#[ignore = "explicit opt-in; installed Wine 11.22 baseline; mandatory sandbox"]
fn builtin_baseline() -> Result<()> {
    opt_in()?;
    let root = root()?;
    let t = Target::options()?;
    let work = setup(&root, t, "baseline")?;
    lane(&root, &work, t, None)?;
    policy::run(&root, &work, t, None)
}
#[test]
#[ignore = "explicit opt-in; baseline/fresh native paired oracle; mandatory sandbox"]
fn native_xpsprint_matches_wine() -> Result<()> {
    opt_in()?;
    let root = root()?;
    let t = Target::options()?;
    let work = setup(&root, t, "paired")?;
    let builtin = lane(&root, &work, t, None)?;
    policy::run(&root, &work, t, None)?;
    let image = build(&root, &work, t)?;
    let native = lane(&root, &work, t, Some(&image))?;
    policy::run(&root, &work, t, Some(&image))?;
    if builtin != native {
        return Err("paired full stdout/normalized stderr differ".into());
    }
    write_new(&work.join("paired-summary.txt"),format!("PASS {}: 2x{} source-derived stdout lines and 2x{} retained normalized stderr lines per lane; all controls; kill AND wait\n",t.triple(),builtin.stdout[0].lines().count(),builtin.stderr[0].lines().count()))
}
#[cfg(test)]
mod helper_tests {
    use super::*;
    const PATH: &str = r"Z:\fixture\xpsprint.dll";

    fn dispatcher(target: Target, functions: &[(&str, &str)]) -> String {
        let mut out = format!("{PATH}\n");
        for &(module, name) in functions {
            for &width in if target == Target::X64 {
                &[16][..]
            } else {
                &[16, 8][..]
            } {
                out.push_str(&format!("wine: Call from {:0width$x} (kernelbase.dll+00018a2b) to unimplemented function {module}.{name}, aborting\n", 0x7b001234u64));
            }
        }
        out
    }
    fn diagnostics(target: Target) -> String {
        let names = diagnostic_names(target);
        let functions = names
            .iter()
            .map(|name| ("xpsprint.dll", name.as_str()))
            .collect::<Vec<_>>();
        dispatcher(target, &functions)
    }
    fn rejection(target: Target, control: &str) -> (String, String, &'static str) {
        let trace = expected_trace(target);
        let payload_reason = "incorrect exception code/flags/parameters/string pointers";
        let (stdout, reason) = match control {
            "altered-prefer" => (
                String::new(),
                "missing prefer-native DllCharacteristics bit",
            ),
            "altered-export" => (
                trace.split_once("exports base=").unwrap().0.into(),
                "wrong export name or ordinal",
            ),
            "altered-entry" => (
                trace.split_once("loader phase=initial ").unwrap().0.into(),
                "module not registered as attached DLL with thread calls disabled",
            ),
            "altered-payload" => (
                trace.split_once("unwind phase=initial ").unwrap().0.into(),
                payload_reason,
            ),
            "wrong-resource-handle" => (
                "resource-load mode=normal stage=first tag=0 registered=1\n".into(),
                "resource inventory must contain exactly RT_VERSION/1/0",
            ),
            "altered-version-positive" => (
                "resource-load mode=normal stage=first tag=0 registered=1\n".into(),
                "version string query",
            ),
            "wrong-ordinal-pointer" => (
                "payload-negative target=3 injected=pointer\n".into(),
                payload_reason,
            ),
            "wrong-literal-ordinal" => (
                "payload-negative target=3 injected=literal5\n".into(),
                payload_reason,
            ),
            "wrong-named-literal" => (
                "payload-negative target=DllMain injected=literal4\n".into(),
                payload_reason,
            ),
            _ => panic!("unknown helper control"),
        };
        let mut stderr = if control == "altered-payload" {
            let mut s = dispatcher(
                target,
                &[
                    ("xpsprint.dll", "positive-control"),
                    ("xpsprint.dll", "3"),
                    ("xpsprint.dll", "5"),
                    ("Xpsprint.dll", "3"),
                ],
            );
            s.push_str("unwind payload: phase=filter expected=3 code=80000100 flags=00000001 parameters=2 module=0 function=1\n");
            s
        } else if matches!(
            control,
            "wrong-ordinal-pointer" | "wrong-literal-ordinal" | "wrong-named-literal"
        ) {
            let (expected, actual) = match control {
                "wrong-ordinal-pointer" => ("3", "3"),
                "wrong-literal-ordinal" => ("3", "5"),
                _ => ("DllMain", "4"),
            };
            let mut s = dispatcher(target, &[("xpsprint.dll", actual)]);
            s.push_str(&format!("unwind payload: phase=filter expected={expected} code=80000100 flags=00000001 parameters=2 module=1 function=0\n"));
            s
        } else {
            format!("{PATH}\n")
        };
        stderr.push_str(&format!("xpsprint failure: {reason} (last-error=127)\n"));
        (stdout, stderr, reason)
    }
    #[test]
    fn source_inventory_has_noname_holes_in_the_name_table_and_a_distinct_dllmain_stub() {
        assert_eq!(expected_spec(), "3 stub @\n5 stub @\n\n@ stub DllMain\n@ stub StartXpsPrintJob1\n@ stub StartXpsPrintJob\n");
        assert_eq!(EXPORTS.map(|e| e.ordinal), [3, 4, 5, 6, 7]);
        assert_eq!(
            EXPORTS.map(|e| e.name),
            [
                None,
                Some("DllMain"),
                None,
                Some("StartXpsPrintJob1"),
                Some("StartXpsPrintJob")
            ]
        );
        let source = include_str!("data/xpsprint-runtime-oracle.c");
        assert!(source.contains("{3, NULL, \"3\"}"));
        assert!(source.contains("{5, NULL, \"5\"}"));
        assert!(source.contains("functions[i] == nt->OptionalHeader.AddressOfEntryPoint"));
        assert!(source.contains("DLL entry exported as a stub"));
        assert!(source.contains("static const WORD missing_ordinals[] = {0, 1, 2, 8, 65535};"));
        assert!(source.contains("unsigned char seen[ARRAY_COUNT(stubs)]"));
        assert!(source.contains("static const SIZE_T boundaries[] = {0, 1, 3, 4};"));
        assert!(source.contains("resource_bytes(module, \"policy\", \"loaded\", 0);"));
        assert_eq!(SOURCES.len(), 16);
        assert!(SOURCES
            .iter()
            .any(|(p, _)| *p == "tools/winebuild/import.c"));
        assert!(SOURCES.iter().any(|(p, _)| *p == "dlls/ntdll/exception.c"));
    }
    #[test]
    fn noname_payloads_are_literals_never_dereferenced_and_named_payloads_remain_pointers() {
        let source = include_str!("data/xpsprint-runtime-oracle.c");
        assert!(source.contains("saved[1] > 0xffff && string_equals(saved[1], expected->name)"));
        assert!(source.contains("saved[1] == expected->ordinal"));
        assert!(source.contains("local_ordinal3"));
        assert!(source.contains("local_ordinal5"));
        assert!(source.contains("static struct observation observations["));
        assert!(
            source.contains("__try")
                && source.contains("__finally")
                && source.contains("__except(catch_filter")
        );
        assert!(!source.contains("AddVectoredExceptionHandler"));
        assert!(
            source.contains("negative_kind == 0 ? (ULONG_PTR)\"3\" : negative_kind == 1 ? 5 : 4")
        );
        for target in [Target::X64, Target::X86] {
            let trace = expected_trace(target);
            for export in EXPORTS {
                let calls = trace
                    .lines()
                    .filter(|l| {
                        l.starts_with("unwind phase=")
                            && l.contains(&format!(" ordinal={} ", export.ordinal))
                    })
                    .collect::<Vec<_>>();
                let kind = if export.name.is_some() {
                    "pointer"
                } else {
                    "literal"
                };
                assert_eq!(calls.len(), if export.name.is_some() { 6 } else { 4 });
                assert!(calls
                    .iter()
                    .all(|l| l.contains(&format!("function={} argument={kind} ", export.label()))));
                for mode in export.modes(0) {
                    for retry in [0, 2] {
                        assert!(calls.iter().any(|l| l.starts_with(&format!(
                            "unwind phase=initial ordinal={} via={mode} retry={retry} ",
                            export.ordinal
                        ))));
                    }
                }
                if export.name.is_none() {
                    assert!(calls.iter().all(|l| l.contains("via=ordinal ")));
                }
                for call in calls {
                    assert!(call.contains(
                        "code=80000100 flags=00000001 parameters=2 module=xpsprint.dll "
                    ));
                    assert!(call.contains(
                        "caught=1 finally=1 abnormal=1 continued=1 stack=1 persistent=1 usable=1"
                    ));
                }
            }
            assert!(trace.contains("unwind control=local-ordinal ordinal=3 "));
            assert!(trace.contains("unwind control=local-ordinal ordinal=5 "));
        }
    }
    #[test]
    fn independent_trace_has_complete_entry_unwind_resource_and_lifecycle_counts() {
        for target in [Target::X64, Target::X86] {
            let trace = expected_trace(target);
            assert_eq!(trace.lines().count(), 2940);
            assert_eq!(
                trace
                    .lines()
                    .filter(|s| s.starts_with("entry phase="))
                    .count(),
                2880
            );
            assert_eq!(
                trace
                    .lines()
                    .filter(|s| s.starts_with("entry phase=") && s.contains("calls=1 "))
                    .count(),
                360
            );
            assert_eq!(
                trace
                    .lines()
                    .filter(|s| s.starts_with("entry phase=") && s.contains("calls=0 "))
                    .count(),
                2520
            );
            assert_eq!(
                trace
                    .lines()
                    .filter(|s| s.starts_with("unwind phase="))
                    .count(),
                26
            );
            assert_eq!(
                trace.lines().filter(|s| s.contains("hook_calls=3")).count(),
                8
            );
            assert_eq!(
                trace
                    .lines()
                    .filter(|s| s.starts_with("resource mode="))
                    .count(),
                3
            );
            assert_eq!(diagnostic_names(target).len(), 29);
            assert_eq!(
                diagnostic_names(target)
                    .iter()
                    .filter(|n| n.as_str() == "3")
                    .count(),
                5
            );
            assert_eq!(
                diagnostic_names(target)
                    .iter()
                    .filter(|n| n.as_str() == "5")
                    .count(),
                5
            );
            assert_eq!(trace.lines().last(), Some("complete loads=6 unloads=6 reloads=2 entry_cases=2880 catches=29 stubs=26 retry=8 controls=3"));
            for phase in ["initial", "reload1", "reload2"] {
                assert!(trace.contains(&resources::row("normal", phase, false)));
            }
            assert_eq!(Target::parse(Some(OsStr::new(target.triple()))), Ok(target));
        }
        assert!(Target::parse(Some(OsStr::new("aarch64-pc-windows-gnu"))).is_err());
        assert!(windows_path(Path::new("/a b")).is_err());
        assert_eq!(windows_path(Path::new("/a/b")).unwrap(), "Z:\\a\\b");
        for f in [
            altered_entry,
            altered_export,
            altered_payload,
            altered_prefer,
            unmark,
        ] {
            assert!(f(b"short").is_err());
        }
    }
    #[test]
    fn export_mutation_targets_named_ordinal_four_with_disjoint_tables_not_first_or_noname() {
        let mut sorted = [
            (1usize, "DllMain"),
            (3, "StartXpsPrintJob1"),
            (4, "AardvarkFixture"),
        ];
        sorted.sort_by_key(|(_, name)| *name);
        assert_eq!(sorted[0].0, 4);
        let target_slot = sorted.iter().position(|(index, _)| *index == 1).unwrap();
        assert_ne!(target_slot, 0);
        let names_at = 576usize;
        let ordinals_at = names_at + NAMED_EXPORTS * 4;
        let strings_at = ordinals_at + NAMED_EXPORTS * 2;
        let strings_size = sorted.iter().map(|(_, name)| name.len() + 1).sum::<usize>();
        let image_size = (strings_at + strings_size).next_multiple_of(512);
        assert!(512 + 40 <= names_at);
        assert!(names_at + NAMED_EXPORTS * 4 <= ordinals_at);
        assert!(ordinals_at + NAMED_EXPORTS * 2 <= strings_at);
        assert!(strings_at + strings_size <= image_size);
        for magic in [0x10bu16, 0x20b] {
            let mut image = vec![0u8; image_size];
            image[..2].copy_from_slice(b"MZ");
            image[60..64].copy_from_slice(&128u32.to_le_bytes());
            image[128..132].copy_from_slice(b"PE\0\0");
            image[134..136].copy_from_slice(&1u16.to_le_bytes());
            let optional = if magic == 0x10b { 224u16 } else { 240 };
            image[148..150].copy_from_slice(&optional.to_le_bytes());
            image[152..154].copy_from_slice(&magic.to_le_bytes());
            let dirs = 152 + if magic == 0x10b { 96 } else { 112 };
            image[dirs..dirs + 4].copy_from_slice(&0x1000u32.to_le_bytes());
            let section = 152 + usize::from(optional);
            assert!(section + 40 <= 512);
            image[section + 12..section + 16].copy_from_slice(&0x1000u32.to_le_bytes());
            image[section + 16..section + 20]
                .copy_from_slice(&((image_size - 512) as u32).to_le_bytes());
            image[section + 20..section + 24].copy_from_slice(&512u32.to_le_bytes());
            image[528..532].copy_from_slice(&EXPORT_BASE.to_le_bytes());
            image[532..536].copy_from_slice(&(EXPORTS.len() as u32).to_le_bytes());
            image[536..540].copy_from_slice(&(NAMED_EXPORTS as u32).to_le_bytes());
            image[544..548].copy_from_slice(&(0x1000 + names_at as u32 - 512).to_le_bytes());
            image[548..552].copy_from_slice(&(0x1000 + ordinals_at as u32 - 512).to_le_bytes());
            let mut next = strings_at;
            let mut target = 0;
            for (i, &(index, name)) in sorted.iter().enumerate() {
                image[names_at + i * 4..names_at + (i + 1) * 4]
                    .copy_from_slice(&(0x1000 + next as u32 - 512).to_le_bytes());
                image[ordinals_at + i * 2..ordinals_at + (i + 1) * 2]
                    .copy_from_slice(&(index as u16).to_le_bytes());
                image[next..next + name.len()].copy_from_slice(name.as_bytes());
                if index == 1 {
                    target = next;
                }
                next += name.len() + 1;
            }
            assert_eq!(next, strings_at + strings_size);
            let changed = altered_export(&image).unwrap();
            let changes = image
                .iter()
                .zip(&changed)
                .enumerate()
                .filter(|(_, (a, b))| a != b)
                .map(|(at, (a, b))| (at, *a, *b))
                .collect::<Vec<_>>();
            assert_eq!(changes, [(target, b'D', b'X')]);
            assert!(altered_export(&changed).is_err());
            for slot in [0, 2] {
                let mut duplicate = image.clone();
                duplicate[ordinals_at + slot * 2..ordinals_at + slot * 2 + 2]
                    .copy_from_slice(&1u16.to_le_bytes());
                assert_eq!(
                    altered_export(&duplicate).unwrap_err(),
                    "duplicate named ordinal-four export"
                );
            }
            for bad_index in [0u16, 2, 5, 65535] {
                let mut bad = image.clone();
                let at = ordinals_at + target_slot * 2;
                bad[at..at + 2].copy_from_slice(&bad_index.to_le_bytes());
                assert!(altered_export(&bad).is_err());
            }
            for (at, value) in [(528, 1u32), (532, 3), (536, 5)] {
                let mut bad = image.clone();
                bad[at..at + 4].copy_from_slice(&value.to_le_bytes());
                assert!(altered_export(&bad).is_err());
            }
        }
    }
    #[test]
    fn positive_preference_set_negative_clears_only_that_bit() {
        for target in [Target::X64, Target::X86] {
            assert_eq!(expected_trace(target).lines().next(), Some("pe subsystem=console version=6.0 os=4.0 dll=1 entry=code resources=1 tls=0 prefer_native=1"));
        }
        for flags in [0x0170u16, 0x0150] {
            let mut image = vec![0u8; 512];
            image[..2].copy_from_slice(b"MZ");
            image[60..64].copy_from_slice(&128u32.to_le_bytes());
            image[128..132].copy_from_slice(b"PE\0\0");
            image[128 + 0x5e..128 + 0x60].copy_from_slice(&flags.to_le_bytes());
            policy::require_prefer(&image, true).unwrap();
            let altered = altered_prefer(&image).unwrap();
            policy::require_prefer(&altered, false).unwrap();
            assert!(policy::require_prefer(&altered, true).is_err());
            assert!(altered_prefer(&altered).is_err());
            let changes = image
                .iter()
                .zip(&altered)
                .enumerate()
                .filter(|(_, (a, b))| a != b)
                .map(|(at, (a, b))| (at, *a ^ *b))
                .collect::<Vec<_>>();
            assert_eq!(changes, [(128 + 0x5e, 0x10)]);
        }
    }
    #[test]
    fn full_rejections_require_entire_output_canonical_error_and_exact_dispatcher() {
        for target in [Target::X64, Target::X86] {
            for control in [
                "altered-prefer",
                "altered-entry",
                "altered-export",
                "altered-payload",
                "wrong-resource-handle",
                "altered-version-positive",
                "wrong-ordinal-pointer",
                "wrong-literal-ordinal",
                "wrong-named-literal",
            ] {
                let (stdout, stderr, reason) = rejection(target, control);
                validate_rejection(target, PATH, control, reason, &stdout, &stderr).unwrap();
                for bad in [
                    format!("{stderr}Assertion: safe_close(). Aborting.\n"),
                    format!("unexpected\n{stderr}"),
                    stderr.replacen("xpsprint failure:", "extra\nxpsprint failure:", 1),
                    stderr.replace("last-error=127", "last-error=0127"),
                    stderr.replace("last-error=127", "last-error=-1"),
                    stderr.replace("last-error=127", "last-error=4294967296"),
                    stderr.replace("last-error=127", "last-error=unknown"),
                    stderr.replace(reason, "wrong failure"),
                    stderr.replace(PATH, r"Z:\wrong.dll"),
                    stderr.trim_end().to_owned(),
                ] {
                    assert!(
                        validate_rejection(target, PATH, control, reason, &stdout, &bad).is_err(),
                        "{control}: {bad:?}"
                    );
                }
                for bad in [format!("{stdout}extra\n"), format!("unexpected\n{stdout}")] {
                    assert!(
                        validate_rejection(target, PATH, control, reason, &bad, &stderr).is_err()
                    );
                }
                assert!(
                    validate_rejection(target, PATH, "unknown", reason, &stdout, &stderr).is_err()
                );
            }
        }
    }
    #[test]
    fn typed_negative_controls_distinguish_pointer_integer_and_wrong_literal_without_relaxing_diagnostics(
    ) {
        for target in [Target::X64, Target::X86] {
            for control in [
                "wrong-ordinal-pointer",
                "wrong-literal-ordinal",
                "wrong-named-literal",
            ] {
                let (stdout, stderr, reason) = rejection(target, control);
                let expected = if control == "wrong-named-literal" {
                    "DllMain"
                } else {
                    "3"
                };
                for bad in [
                    stderr.replace("module=1 function=0", "module=0 function=1"),
                    stderr.replace(&format!("expected={expected}"), "expected=Wrong"),
                    stderr.replace("parameters=2", "parameters=1"),
                    stderr.replace("flags=00000001", "flags=00000000"),
                    stderr.replace("code=80000100", "code=c0000005"),
                    stderr.replace(
                        "unimplemented function xpsprint.dll.",
                        "unimplemented function Xpsprint.dll.",
                    ),
                ] {
                    assert!(
                        validate_rejection(target, PATH, control, reason, &stdout, &bad).is_err()
                    );
                }
                for other in [
                    "wrong-ordinal-pointer",
                    "wrong-literal-ordinal",
                    "wrong-named-literal",
                ] {
                    if other != control {
                        assert!(
                            validate_rejection(target, PATH, other, reason, &stdout, &stderr)
                                .is_err()
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn retains_every_dispatcher_line_and_only_normalizes_checked_path_and_absolute_pc() {
        for target in [Target::X64, Target::X86] {
            let raw = diagnostics(target);
            let normalized = normalize_stderr(target, PATH, &raw).unwrap();
            assert_eq!(
                normalized.lines().count(),
                if target == Target::X64 { 30 } else { 59 }
            );
            assert!(normalized.starts_with("loaded module: <MODULE>\n"));
            assert!(normalized.contains("(kernelbase.dll+00018a2b)"));
            assert_eq!(
                normalized,
                normalize_stderr(target, PATH, &raw.replace("7b001234", "7c001234")).unwrap()
            );
            for bad in [
                raw.replace(PATH, r"Z:\other.dll"),
                raw.replace("xpsprint.dll.", "wrong.dll."),
                raw.replace("00018a2b", "00018a2g"),
                raw.replace("kernelbase.dll", "other.dll"),
                format!("{raw}extra\n"),
                raw.trim_end().to_owned(),
                raw.replacen("7b001234", "00000000", 1),
                raw.replacen("DllMain", "WrongExport", 1),
                format!("{raw}\n"),
                raw.replacen("aborting", "continuing", 1),
                raw.replacen("00018a2b", "00018a2c", 1),
            ] {
                assert!(normalize_stderr(target, PATH, &bad).is_err());
            }
            let first = raw.lines().nth(1).unwrap();
            assert!(
                normalize_stderr(target, PATH, &raw.replacen(&format!("{first}\n"), "", 1))
                    .is_err()
            );
        }
    }
    #[test]
    fn missing_native_requires_exact_126_empty_stdout_and_no_other_diagnostics() {
        let expected = "xpsprint failure: ordinary LoadLibraryA (last-error=126)\n";
        validate_missing_native(91, "", expected).unwrap();
        for code in [0, 1, 90, 92, 126, -1] {
            assert!(validate_missing_native(code, "", expected).is_err());
        }
        for out in ["\n", "extra\n", "policy loaded=1\n"] {
            assert!(validate_missing_native(91, out, expected).is_err());
        }
        for err in [
            String::new(),
            expected.trim_end().to_owned(),
            format!("unexpected\n{expected}"),
            format!("{expected}Assertion: safe_close(). Aborting.\n"),
            format!("{expected}\n"),
            expected.replace("ordinary LoadLibraryA", "different failure"),
            expected.replace("126", "127"),
            expected.replace("126", "0126"),
            expected.replace("126", "-126"),
            expected.replace("126", "4294967296"),
            expected.replace("126", "unknown"),
        ] {
            assert!(validate_missing_native(91, "", &err).is_err());
        }
    }
    #[test]
    fn probe_import_allowlist_denies_target_and_all_printing_or_xps_backends() {
        let valid = "DLL Name: KERNEL32.dll\nDLL Name: msvcrt.dll\n";
        audit_probe_imports(valid).unwrap();
        audit_probe_imports(
            "DLL Name: kernel32.dll\nDLL Name: api-ms-win-crt-runtime-l1-1-0.dll\n",
        )
        .unwrap();
        for forbidden in [
            "xpsprint.dll",
            "XPSPRINT.DLL",
            "xpssvcs.dll",
            "xpssvcs2.dll",
            "prntvpt.dll",
            "winspool.drv",
            "spoolss.dll",
            "gdi32.dll",
            "combase.dll",
            "ole32.dll",
            "d3d12.dll",
            "clr.dll",
            "unexpected.dll",
            "kernel32.dll",
        ] {
            assert!(
                audit_probe_imports(&format!("{valid}DLL Name: {forbidden}\n")).is_err(),
                "{forbidden}"
            );
        }
        for invalid in ["", "DLL Name: kernel32.dll\n", "DLL Name: msvcrt.dll\n"] {
            assert!(audit_probe_imports(invalid).is_err());
        }
    }
    #[test]
    fn free_space_guard_fails_closed_below_four_gib_and_on_malformed_reports() {
        for available in [MIN_FREE_BYTES, MIN_FREE_BYTES + 1, u64::MAX] {
            check_available_space(&format!("  Avail\n  {available}\n")).unwrap();
        }
        for available in [0, 1, MIN_FREE_BYTES - 1] {
            assert!(check_available_space(&format!("Avail\n{available}\n"))
                .unwrap_err()
                .contains("stop before large write"));
        }
        for invalid in [
            "",
            "Avail\n",
            "Avail\n\n",
            "Available\n9999999999\n",
            "Avail\n+9999999999\n",
            "Avail\n-1\n",
            "Avail\n18446744073709551616\n",
            "Avail\n9999999999\nextra\n",
        ] {
            assert!(check_available_space(invalid).is_err());
        }
    }
}
