//! Independent Wine 11.22 d3d8thk oracle. No implementation/model imports.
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
const EVIDENCE: &str = "d3d8thk-oracle-work";
const PIN: &str = "9f8c4ae4d35c7ff4153267aba9618c026f5f5583";
const EXPORTS: [&str; 56] = [
    "OsThunkD3dContextCreate",
    "OsThunkD3dContextDestroy",
    "OsThunkD3dContextDestroyAll",
    "OsThunkD3dDrawPrimitives2",
    "OsThunkD3dValidateTextureStageState",
    "OsThunkDdAddAttachedSurface",
    "OsThunkDdAlphaBlt",
    "OsThunkDdAttachSurface",
    "OsThunkDdBeginMoCompFrame",
    "OsThunkDdBlt",
    "OsThunkDdCanCreateD3DBuffer",
    "OsThunkDdCanCreateSurface",
    "OsThunkDdColorControl",
    "OsThunkDdCreateD3DBuffer",
    "OsThunkDdCreateDirectDrawObject",
    "OsThunkDdCreateMoComp",
    "OsThunkDdCreateSurface",
    "OsThunkDdCreateSurfaceEx",
    "OsThunkDdCreateSurfaceObject",
    "OsThunkDdDeleteDirectDrawObject",
    "OsThunkDdDeleteSurfaceObject",
    "OsThunkDdDestroyD3DBuffer",
    "OsThunkDdDestroyMoComp",
    "OsThunkDdDestroySurface",
    "OsThunkDdEndMoCompFrame",
    "OsThunkDdFlip",
    "OsThunkDdFlipToGDISurface",
    "OsThunkDdGetAvailDriverMemory",
    "OsThunkDdGetBltStatus",
    "OsThunkDdGetDC",
    "OsThunkDdGetDriverInfo",
    "OsThunkDdGetDriverState",
    "OsThunkDdGetDxHandle",
    "OsThunkDdGetFlipStatus",
    "OsThunkDdGetInternalMoCompInfo",
    "OsThunkDdGetMoCompBuffInfo",
    "OsThunkDdGetMoCompFormats",
    "OsThunkDdGetMoCompGuids",
    "OsThunkDdGetScanLine",
    "OsThunkDdLock",
    "OsThunkDdLockD3D",
    "OsThunkDdQueryDirectDrawObject",
    "OsThunkDdQueryMoCompStatus",
    "OsThunkDdReenableDirectDrawObject",
    "OsThunkDdReleaseDC",
    "OsThunkDdRenderMoComp",
    "OsThunkDdResetVisrgn",
    "OsThunkDdSetColorKey",
    "OsThunkDdSetExclusiveMode",
    "OsThunkDdSetGammaRamp",
    "OsThunkDdSetOverlayPosition",
    "OsThunkDdUnattachSurface",
    "OsThunkDdUnlock",
    "OsThunkDdUnlockD3D",
    "OsThunkDdUpdateOverlay",
    "OsThunkDdWaitForVerticalBlank",
];
const SOURCES: [(&str, &str); 15] = [
    (
        "dlls/d3d8thk/Makefile.in",
        "b11931b86070e1d9f33ffcb04871ff0f7aac20deccb70543448641b85c0d4042",
    ),
    (
        "dlls/d3d8thk/d3d8thk.spec",
        "13d76ed6c044e40051a90adb60f03917055ce81ae6854086ac5ea087a1576c99",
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
        Self::parse(env::var_os("MPF_D3D8THK_RUNTIME_TARGET").as_deref())
    }
    fn characteristics(self) -> u16 {
        if self == Self::X64 {
            0x0160
        } else {
            0x0140
        }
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
            "/usr/lib/wine/x86_64-windows/d3d8thk.dll"
        } else {
            "/usr/lib/wine/i386-windows/d3d8thk.dll"
        }
    }
    fn candidate(self) -> &'static str {
        if self == Self::X64 {
            "target/d3d8thk-runtime/d3d8thk.dll"
        } else {
            "target/d3d8thk-runtime/i686/d3d8thk.dll"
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
    if dword(b, table + 16)? != 1 || count != EXPORTS.len() {
        return Err("wrong export base or count".into());
    }
    let names = raw_offset(b, dword(b, table + 32)?)?;
    let ordinals = raw_offset(b, dword(b, table + 36)?)?;
    // Do not assume the alphabetical PE name table follows ordinal order.
    let mut first = None;
    for i in 0..count {
        if word(b, ordinals + i * 2)? == 0
            && first
                .replace(raw_offset(b, dword(b, names + i * 4)?)?)
                .is_some()
        {
            return Err("duplicate ordinal-one export".into());
        }
    }
    let at = first.ok_or("missing ordinal-one export")?;
    let expected = format!("{}\0", EXPORTS[0]);
    if b.get(at..at + expected.len()) != Some(expected.as_bytes()) {
        return Err("wrong first export".into());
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
        let payload = b"d3d8thk.dll\0";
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
fn require_characteristics(image: &[u8], target: Target) -> Result<()> {
    let actual = word(image, pe(image)? + 0x5e)?;
    if actual != target.characteristics() {
        return Err(format!(
            "ordinary DllCharacteristics must be {:04x}, got {actual:04x}",
            target.characteristics()
        ));
    }
    policy::require_prefer(image, false)
}
fn altered_prefer(image: &[u8]) -> Result<Vec<u8>> {
    policy::require_prefer(image, false)?;
    let at = pe(image)? + 0x5e;
    let flags = word(image, at)?;
    let mut out = image.to_vec();
    out[at..at + 2].copy_from_slice(&(flags | 0x10).to_le_bytes());
    Ok(out)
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
// Constructed from d3d8thk.spec, dll_main.c, stub.c and loader flags; never captured output.
fn expected_trace(target: Target) -> String {
    let mut out = format!(
        "pe subsystem=console version=6.0 os=4.0 dll=1 entry=code resources=1 tls=0 prefer_native=0 characteristics={:04x}\nexports base=1 functions=56 names=56 code=56 forwarders=0 entry_exported=0\n",
        target.characteristics()
    );
    for (i, name) in EXPORTS.iter().enumerate() {
        out.push_str(&format!(
            "export ordinal={} name={name} named=1 ordinal_present=1 same=1\n",
            i + 1
        ));
    }
    out.push_str("missing names=9 ordinals=3 absent=1\nimports dll=kernel32.dll functions=2 names=DisableThreadLibraryCalls,RaiseException resolved=1\n");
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
                    out.push_str(&format!("unwind phase={phase} ordinal={} via={mode} retry={retry} hook_calls={calls} code=80000100 flags=00000001 parameters=2 module=d3d8thk.dll function={name} caught=1 finally=1 abnormal=1 continued=1 stack=1 persistent=1 usable=1\n",i+1));
                }
            }
        }
        let (catches, stubs, retry, controls) = if round == 0 {
            (225, 224, 112, 1)
        } else {
            (56, 56, 0, 0)
        };
        out.push_str(&format!("unwind complete phase={phase} catches={catches} stubs={stubs} retry={retry} controls={controls} persisted={catches} usable={catches}\n"));
        out.push_str(&format!("lifecycle phase={phase} repeat=1 same=1 release=1 retained=1 attached=1\nlifecycle phase={phase} thread=1 joined=1 no_thread_calls=1 attached=1\nlifecycle phase={phase} unload=1 absent=1\n"));
    }
    out.push_str("complete loads=6 unloads=6 reloads=2 entry_cases=2880 catches=337 stubs=336 retry=112 controls=1\n");
    out
}
fn compile(root: &Path, work: &Path, target: Target) -> Result<()> {
    let source = root.join("crates/mpf-d3d8thk-runtime/tests/data/d3d8thk-runtime-oracle.c");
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
    EXPORTS
        .iter()
        .map(|name| format!("@ stub {name}\n"))
        .collect()
}
fn setup(root: &Path, target: Target, label: &str) -> Result<PathBuf> {
    let work = sandbox::fresh_in(root, EVIDENCE, label)?;
    eprintln!("d3d8thk {} artifacts: {}", target.triple(), work.display());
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
        "MODULE    = d3d8thk.dll\n\nVER_FILEDESCRIPTION_STR = \"Wine d3d8thk\"\nVER_PRODUCTVERSION      = 5,3,2600,5512\n",
        &text(&root.join("target/wine/dlls/d3d8thk/Makefile.in"))?,
    )?;
    exact(
        &expected_spec(),
        &text(&root.join("target/wine/dlls/d3d8thk/d3d8thk.spec"))?,
    )?;
    write_new(&work.join("wine-pin.txt"), format!("Wine 11.22 {PIN}\n"))?;
    write_new(&work.join("expected.txt"), expected_trace(target))?;
    let reference = fs::read(target.installed()).map_err(|e| e.to_string())?;
    marker(&reference, true)?;
    require_characteristics(&reference, target)?;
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
        if native { "d3d8thk=n" } else { "d3d8thk=b" },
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
            if line.starts_with("unwind control=local ") {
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
        .map(|name| ("d3d8thk.dll", name.as_str()))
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
        .strip_prefix(&format!("d3d8thk failure: {reason} (last-error="))
        .and_then(|s| s.strip_suffix(')'))
        .ok_or("unexpected rejection failure line")?;
    let value = error.parse::<u32>().map_err(|e| e.to_string())?;
    if value.to_string() != error {
        return Err("invalid rejection last-error".into());
    }
    if control == "altered-payload" {
        let diagnostic = format!("\nunwind payload: phase=filter expected={} code=80000100 flags=00000001 parameters=2 module=0 function=1", EXPORTS[0]);
        let dispatcher = preceding
            .strip_suffix(&diagnostic)
            .ok_or("unexpected payload rejection")?;
        normalize_dispatcher(
            target,
            path,
            &format!("{dispatcher}\n"),
            &[
                ("d3d8thk.dll", "positive-control"),
                ("X3d8thk.dll", EXPORTS[0]),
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
        || stderr != "d3d8thk failure: ordinary LoadLibraryA (last-error=126)\n"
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
    let mut s = Session::named(root, work, "d3d8thk");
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
            require_characteristics(image, target)?;
            let p = s.work.join("d3d8thk.dll");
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
        let reference = match candidate {
            Some(image) => image.to_vec(),
            None => fs::read(target.installed()).map_err(|e| e.to_string())?,
        };
        resources::audit(&reference)?;
        let dir = s.work.join("altered-version");
        fs::create_dir(&dir).map_err(|e| e.to_string())?;
        let p = dir.join("d3d8thk.dll");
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
            "PASS observed Xine d3d8thk in all 12 leaves and VerQueryValueW; unmodified expectation rejects every changed byte; no metadata masking\n")?;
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
                "unexpected prefer-native DllCharacteristics bit",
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
            let p = dir.join("d3d8thk.dll");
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
            let p = s.work.join("native-reference/d3d8thk.dll");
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
        let missing = windows_path(&s.work.join("missing/d3d8thk.dll"))?;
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
        env::var_os("MPF_D3D8THK_RUNTIME_BUILD_STD").as_deref() == Some(OsStr::new("1"));
    if target == Target::X86 && !build_std {
        return Err("i686 paired build requires MPF_D3D8THK_RUNTIME_BUILD_STD=1".into());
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
        "d3d8thk-dll",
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
    require_characteristics(&image, target)?;
    resources::audit(&image)?;
    write_new(&work.join("fresh-candidate.dll"), &image)?;
    Ok(image)
}
fn opt_in() -> Result<()> {
    if env::var_os("MPF_D3D8THK_RUNTIME_LIVE").as_deref() == Some(OsStr::new("1")) {
        Ok(())
    } else {
        Err("set MPF_D3D8THK_RUNTIME_LIVE=1".into())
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
fn native_d3d8thk_matches_wine() -> Result<()> {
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
    const PATH: &str = r"Z:\fixture\d3d8thk.dll";
    fn diagnostics(target: Target) -> String {
        let mut s = format!("{PATH}\n");
        let widths: &[usize] = if target == Target::X64 {
            &[16]
        } else {
            &[16, 8]
        };
        for name in diagnostic_names(target) {
            for &width in widths {
                s.push_str(&format!("wine: Call from {:0width$x} (kernelbase.dll+00018a2b) to unimplemented function d3d8thk.dll.{name}, aborting\n",0x7b001234u64));
            }
        }
        s
    }
    #[test]
    fn free_space_guard_accepts_threshold_and_fails_closed_below_or_on_bad_reports() {
        for available in [MIN_FREE_BYTES, MIN_FREE_BYTES + 1, u64::MAX] {
            assert!(check_available_space(&format!("  Avail\n  {available}\n")).is_ok());
        }
        for available in [0, 1, MIN_FREE_BYTES - 1] {
            let error = check_available_space(&format!("Avail\n{available}\n")).unwrap_err();
            assert!(error.contains("stop before large write"));
        }
        for report in [
            "",
            "Avail\n",
            "Avail\n\n",
            "Available\n9999999999\n",
            "Avail\n+9999999999\n",
            "Avail\n-1\n",
            "Avail\n18446744073709551616\n",
            "Avail\n9999999999\nextra\n",
        ] {
            assert!(check_available_space(report).is_err(), "{report:?}");
        }
    }
    #[test]
    fn independent_trace_has_the_complete_source_inventory() {
        for target in [Target::X64, Target::X86] {
            let trace = expected_trace(target);
            assert_eq!(trace.lines().count(), 3299);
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
                    .filter(|s| s.starts_with("entry phase="))
                    .count(),
                2880
            );
            assert_eq!(
                trace
                    .lines()
                    .filter(|s| s.starts_with("unwind phase="))
                    .count(),
                336
            );
            assert_eq!(
                trace.lines().filter(|s| s.contains("hook_calls=3")).count(),
                112
            );
            let names = diagnostic_names(target);
            assert_eq!(names.len(), 337);
            for export in EXPORTS {
                assert_eq!(names.iter().filter(|n| n.as_str() == export).count(), 6);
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
    fn export_mutation_follows_ordinal_one_not_alphabetical_name_order() {
        assert_eq!(EXPORTS[0], "OsThunkD3dContextCreate");
        assert_eq!(EXPORTS[1], "OsThunkD3dContextDestroy");
        assert_eq!(EXPORTS[55], "OsThunkDdWaitForVerticalBlank");
        let mut sorted = EXPORTS.iter().copied().enumerate().collect::<Vec<_>>();
        // Alter ordinal three so the fixture proves ordinal-one lookup
        // independently of the real, alphabetically ordered source inventory.
        sorted[2].1 = "AardvarkControl";
        sorted.sort_by_key(|(_, name)| *name);
        assert_eq!(sorted[0].0, 2);
        let first_index = sorted
            .iter()
            .position(|(ordinal, _)| *ordinal == 0)
            .unwrap();
        assert_ne!(first_index, 0);
        let names_at = 576usize;
        let ordinals_at = names_at + EXPORTS.len() * 4;
        let strings_at = ordinals_at + EXPORTS.len() * 2;
        let strings_size = sorted.iter().map(|(_, name)| name.len() + 1).sum::<usize>();
        let image_size = (strings_at + strings_size).next_multiple_of(512);
        assert!(512 + 40 <= names_at);
        assert!(names_at + EXPORTS.len() * 4 <= ordinals_at);
        assert!(ordinals_at + EXPORTS.len() * 2 <= strings_at);
        assert!(strings_at + strings_size <= image_size);
        for magic in [0x10bu16, 0x20b] {
            let mut image = vec![0u8; image_size];
            image[..2].copy_from_slice(b"MZ");
            image[60..64].copy_from_slice(&128u32.to_le_bytes());
            image[128..132].copy_from_slice(b"PE\0\0");
            image[134..136].copy_from_slice(&1u16.to_le_bytes());
            let optional_size = if magic == 0x10b { 224u16 } else { 240 };
            image[148..150].copy_from_slice(&optional_size.to_le_bytes());
            image[152..154].copy_from_slice(&magic.to_le_bytes());
            let dirs = 152 + if magic == 0x10b { 96 } else { 112 };
            image[dirs..dirs + 4].copy_from_slice(&0x1000u32.to_le_bytes());
            let section = 152 + usize::from(optional_size);
            assert!(section + 40 <= 512);
            image[section + 12..section + 16].copy_from_slice(&0x1000u32.to_le_bytes());
            image[section + 16..section + 20]
                .copy_from_slice(&((image_size - 512) as u32).to_le_bytes());
            image[section + 20..section + 24].copy_from_slice(&512u32.to_le_bytes());
            image[528..532].copy_from_slice(&1u32.to_le_bytes());
            image[536..540].copy_from_slice(&(EXPORTS.len() as u32).to_le_bytes());
            image[544..548].copy_from_slice(&(0x1000 + names_at as u32 - 512).to_le_bytes());
            image[548..552].copy_from_slice(&(0x1000 + ordinals_at as u32 - 512).to_le_bytes());
            let mut next = strings_at;
            let mut first = 0;
            for (i, &(ordinal_index, name)) in sorted.iter().enumerate() {
                let rva = 0x1000 + next as u32 - 512;
                image[names_at + i * 4..names_at + (i + 1) * 4].copy_from_slice(&rva.to_le_bytes());
                image[ordinals_at + i * 2..ordinals_at + (i + 1) * 2]
                    .copy_from_slice(&(ordinal_index as u16).to_le_bytes());
                image[next..next + name.len()].copy_from_slice(name.as_bytes());
                if ordinal_index == 0 {
                    first = next;
                }
                next += name.len() + 1;
            }
            assert_eq!(next, strings_at + strings_size);
            assert!(next <= image.len());
            let altered = altered_export(&image).unwrap();
            let changes = image
                .iter()
                .zip(&altered)
                .enumerate()
                .filter(|(_, (a, b))| a != b)
                .map(|(at, (a, b))| (at, *a, *b))
                .collect::<Vec<_>>();
            assert_eq!(changes, [(first, b'O', b'X')]);
            assert!(altered_export(&altered).is_err());
            // Check each actual name/WORD/string and the full-table scan,
            // not merely its first ordinal-one match.
            for ordinal_index in [1usize, 3, 4, 31, 32, 54, 55] {
                let slot = sorted
                    .iter()
                    .position(|(index, _)| *index == ordinal_index)
                    .unwrap();
                let word_at = ordinals_at + slot * 2;
                assert!(word_at + 2 <= strings_at);
                assert_eq!(word(&image, word_at).unwrap(), ordinal_index as u16);
                let rva = dword(&image, names_at + slot * 4).unwrap();
                let at = raw_offset(&image, rva).unwrap();
                let expected = format!("{}\0", EXPORTS[ordinal_index]);
                assert!(at >= strings_at && at + expected.len() <= next);
                assert_eq!(&image[at..at + expected.len()], expected.as_bytes());
                let mut duplicate = image.clone();
                duplicate[word_at..word_at + 2].copy_from_slice(&0u16.to_le_bytes());
                assert_eq!(
                    altered_export(&duplicate).unwrap_err(),
                    "duplicate ordinal-one export"
                );
            }
            let ordinal_slot = ordinals_at + first_index * 2;
            image[ordinal_slot..ordinal_slot + 2].copy_from_slice(&1u16.to_le_bytes());
            assert!(altered_export(&image).is_err());
        }
    }
    #[test]
    fn positive_contract_requires_exact_characteristics_and_negative_mutation_sets_only_prefer() {
        for target in [Target::X64, Target::X86] {
            let first = format!(
                "pe subsystem=console version=6.0 os=4.0 dll=1 entry=code resources=1 tls=0 prefer_native=0 characteristics={:04x}",
                target.characteristics()
            );
            assert_eq!(expected_trace(target).lines().next(), Some(first.as_str()));
            let mut image = vec![0u8; 512];
            image[..2].copy_from_slice(b"MZ");
            image[60..64].copy_from_slice(&128u32.to_le_bytes());
            image[128..132].copy_from_slice(b"PE\0\0");
            image[128 + 0x5e..128 + 0x60].copy_from_slice(&target.characteristics().to_le_bytes());
            require_characteristics(&image, target).unwrap();
            let altered = altered_prefer(&image).unwrap();
            policy::require_prefer(&altered, true).unwrap();
            assert!(require_characteristics(&altered, target).is_err());
            assert!(policy::require_prefer(&altered, false).is_err());
            assert!(altered_prefer(&altered).is_err());
            let changes = image
                .iter()
                .zip(&altered)
                .enumerate()
                .filter(|(_, (a, b))| a != b)
                .map(|(at, (a, b))| (at, *a ^ *b))
                .collect::<Vec<_>>();
            assert_eq!(changes, [(128 + 0x5e, 0x10)]);

            let mut wrong = image;
            let flags = target.characteristics() & !0x40;
            wrong[128 + 0x5e..128 + 0x60].copy_from_slice(&flags.to_le_bytes());
            policy::require_prefer(&wrong, false).unwrap();
            assert!(require_characteristics(&wrong, target).is_err());
        }
    }
    #[test]
    fn all_fifty_six_exports_are_invoked_as_unknown_signature_code_stubs() {
        assert_eq!(EXPORTS.len(), 56);
        for target in [Target::X64, Target::X86] {
            let trace = expected_trace(target);
            for (index, name) in EXPORTS.iter().enumerate() {
                assert!(trace.contains(&format!(
                    "export ordinal={} name={name} named=1 ordinal_present=1 same=1\n",
                    index + 1
                )));
                let calls = trace
                    .lines()
                    .filter(|l| {
                        l.starts_with("unwind phase=") && l.contains(&format!("function={name} "))
                    })
                    .collect::<Vec<_>>();
                assert_eq!(calls.len(), 6);
                for mode in ["name", "ordinal"] {
                    for retry in [0, 2] {
                        assert!(calls.iter().any(|l| l.starts_with(&format!(
                            "unwind phase=initial ordinal={} via={mode} retry={retry} ",
                            index + 1
                        ))));
                    }
                }
                for call in calls {
                    assert!(call
                        .contains("code=80000100 flags=00000001 parameters=2 module=d3d8thk.dll "));
                    assert!(call.contains(
                        "caught=1 finally=1 abnormal=1 continued=1 stack=1 persistent=1 usable=1"
                    ));
                }
            }
        }
    }
    #[test]
    fn probe_import_audit_rejects_module_and_backend_dependencies() {
        let valid = "  DLL Name: KERNEL32.dll\n  DLL Name: msvcrt.dll\n";
        assert!(audit_probe_imports(valid).is_ok());
        assert!(audit_probe_imports(
            "DLL Name: kernel32.dll\nDLL Name: api-ms-win-crt-runtime-l1-1-0.dll\n"
        )
        .is_ok());
        assert!(
            audit_probe_imports(&valid.to_ascii_uppercase().replace("DLL NAME:", "DLL Name:"))
                .is_ok()
        );
        for forbidden in [
            "d3d8thk.dll",
            "D3D8THK.DLL",
            "d3d8.dll",
            "DDRAW.DLL",
            "wined3d.dll",
            "d3d9.dll",
            "d3d10.dll",
            "dxgi.dll",
            "advapi32.dll",
            "netapi32.dll",
            "ws2_32.dll",
            "unexpected.dll",
            "kernel32.dll",
        ] {
            assert!(
                audit_probe_imports(&format!("{valid}DLL Name: {forbidden}\n")).is_err(),
                "{forbidden}"
            );
        }
        assert!(audit_probe_imports("").is_err());
        assert!(audit_probe_imports("DLL Name: kernel32.dll\n").is_err());
        assert!(audit_probe_imports("DLL Name: msvcrt.dll\n").is_err());
    }
    #[test]
    fn rejection_controls_validate_entire_stdout_and_stderr_without_hiding_extra_lines() {
        for target in [Target::X64, Target::X86] {
            let trace = expected_trace(target);
            for (control, reason, end) in [
                (
                    "altered-prefer",
                    "unexpected prefer-native DllCharacteristics bit",
                    "pe subsystem=",
                ),
                (
                    "altered-export",
                    "wrong export name or ordinal",
                    "exports base=",
                ),
                (
                    "altered-entry",
                    "module not registered as attached DLL with thread calls disabled",
                    "loader phase=initial ",
                ),
                (
                    "altered-payload",
                    "incorrect exception code/flags/parameters/string pointers",
                    "unwind phase=initial ",
                ),
            ] {
                let stdout = trace.split_once(end).unwrap().0;
                let mut stderr = format!("{PATH}\n");
                if control == "altered-payload" {
                    for (module, name) in [
                        ("d3d8thk.dll", "positive-control"),
                        ("X3d8thk.dll", EXPORTS[0]),
                    ] {
                        for &width in if target == Target::X64 {
                            &[16][..]
                        } else {
                            &[16, 8][..]
                        } {
                            stderr.push_str(&format!("wine: Call from {:0width$x} (kernelbase.dll+00018a2b) to unimplemented function {module}.{name}, aborting\n", 0x7b001234u64));
                        }
                    }
                    stderr.push_str(&format!("unwind payload: phase=filter expected={} code=80000100 flags=00000001 parameters=2 module=0 function=1\n", EXPORTS[0]));
                }
                stderr.push_str(&format!("d3d8thk failure: {reason} (last-error=127)\n"));
                validate_rejection(target, PATH, control, reason, stdout, &stderr).unwrap();
                for bad in [
                    format!("{stderr}Assertion: safe_close(). Aborting.\n"),
                    format!("unrelated\n{stderr}"),
                    stderr.replacen("d3d8thk failure:", "unexpected\nd3d8thk failure:", 1),
                    stderr.replace("last-error=127", "last-error=0127"),
                    stderr.replace("last-error=127", "last-error=-1"),
                    stderr.replace("last-error=127", "last-error=4294967296"),
                    stderr.replace("last-error=127", "last-error=unknown"),
                    stderr.replace(reason, "wrong failure"),
                    stderr.replace(PATH, r"Z:\wrong.dll"),
                    stderr.trim_end().to_owned(),
                ] {
                    assert!(
                        validate_rejection(target, PATH, control, reason, stdout, &bad).is_err(),
                        "{control}: {bad:?}"
                    );
                }
                assert!(validate_rejection(
                    target,
                    PATH,
                    control,
                    reason,
                    &format!("{stdout}extra\n"),
                    &stderr
                )
                .is_err());
                assert!(
                    validate_rejection(target, PATH, "unknown", reason, stdout, &stderr).is_err()
                );
            }
        }
    }
    #[test]
    fn resource_rejections_require_exact_stdout_path_reason_and_canonical_error() {
        let stdout = "resource-load mode=normal stage=first tag=0 registered=1\n";
        for target in [Target::X64, Target::X86] {
            for (control, reason) in [
                (
                    "wrong-resource-handle",
                    "resource inventory must contain exactly RT_VERSION/1/0",
                ),
                ("altered-version-positive", "version string query"),
            ] {
                let stderr = format!("{PATH}\nd3d8thk failure: {reason} (last-error=1813)\n");
                validate_rejection(target, PATH, control, reason, stdout, &stderr).unwrap();
                for bad in [
                    format!("{stderr}Assertion: safe_close(). Aborting.\n"),
                    format!("unexpected\n{stderr}"),
                    stderr.replace(PATH, r"Z:\wrong.dll"),
                    stderr.replace(reason, "wrong failure"),
                    stderr.replace("1813", "01813"),
                    stderr.replace("1813", "-1"),
                    stderr.replace("1813", "4294967296"),
                    stderr.replace("1813", "unknown"),
                    stderr.trim_end().to_owned(),
                ] {
                    assert!(
                        validate_rejection(target, PATH, control, reason, stdout, &bad).is_err(),
                        "{bad:?}"
                    );
                }
                for bad in [
                    "".to_owned(),
                    format!("{stdout}extra\n"),
                    resources::trace(false),
                ] {
                    assert!(
                        validate_rejection(target, PATH, control, reason, &bad, &stderr).is_err()
                    );
                }
            }
        }
    }
    #[test]
    fn fifty_six_auto_ordinals_resources_and_policy_contract_are_independent() {
        assert_eq!(
            expected_spec(),
            include_str!("../../../target/wine/dlls/d3d8thk/d3d8thk.spec")
        );
        assert_eq!(
            include_str!("../../../target/wine/dlls/d3d8thk/Makefile.in"),
            "MODULE    = d3d8thk.dll\n\nVER_FILEDESCRIPTION_STR = \"Wine d3d8thk\"\nVER_PRODUCTVERSION      = 5,3,2600,5512\n"
        );
        let source = include_str!("data/d3d8thk-runtime-oracle.c");
        let inventory = source
            .split_once("static const struct stub_row stubs[] = {\n")
            .unwrap()
            .1
            .split_once("};\n_Static_assert(ARRAY_COUNT(stubs) == 56")
            .unwrap()
            .0;
        let rows = inventory.lines().collect::<Vec<_>>();
        assert_eq!(rows.len(), 56);
        for (index, (row, name)) in rows.iter().zip(EXPORTS.iter()).enumerate() {
            let comma = if index == 55 { "" } else { "," };
            assert_eq!(*row, format!("    {{{}, \"{name}\"}}{comma}", index + 1));
        }
        assert!(source.contains("unsigned char seen[ARRAY_COUNT(stubs)]"));
        assert!(source.contains(
            "static int mark_export_seen(unsigned char seen[ARRAY_COUNT(stubs)], SIZE_T index)"
        ));
        assert!(source.contains("static const SIZE_T boundaries[] = {0, 1, 31, 32, 54, 55};"));
        assert!(source.contains("static const SIZE_T invalid[] = {56, 57, 65535};"));
        assert!(source.contains("resource_bytes(module, \"policy\", \"loaded\", 0);"));
        let resource_source = include_str!("data/resources.h");
        assert!(resource_source.contains("VerQueryValueW"));
        assert!(
            resource_source.contains("884")
                && resource_source.contains("724")
                && resource_source.contains("688")
        );
        assert!(source.contains("{56, \"OsThunkDdWaitForVerticalBlank\"}"));
        assert!(resource_source.contains("Wine d3d8thk"));
        for target in [Target::X64, Target::X86] {
            let trace = expected_trace(target);
            assert_eq!(
                trace
                    .lines()
                    .filter(|l| l.starts_with("resource mode="))
                    .count(),
                3
            );
            for phase in ["initial", "reload1", "reload2"] {
                assert!(trace.contains(&resources::row("normal", phase, false)));
            }
        }
    }
    #[test]
    fn missing_native_requires_exact_error_126_and_no_stdout_or_extra_diagnostics() {
        let expected = "d3d8thk failure: ordinary LoadLibraryA (last-error=126)\n";
        validate_missing_native(91, "", expected).unwrap();
        for code in [0, 1, 90, 92, 126, -1] {
            assert!(validate_missing_native(code, "", expected).is_err());
        }
        for stdout in ["\n", "extra\n", "policy loaded=1\n"] {
            assert!(validate_missing_native(91, stdout, expected).is_err());
        }
        for stderr in [
            String::new(),
            expected.trim_end().to_owned(),
            format!("unrelated\n{expected}"),
            format!("{expected}Assertion: safe_close(). Aborting.\n"),
            format!("{expected}\n"),
            expected.replace("ordinary LoadLibraryA", "different failure"),
            expected.replace("126", "127"),
            expected.replace("126", "0126"),
            expected.replace("126", "-126"),
            expected.replace("126", "4294967296"),
            expected.replace("126", "unknown"),
        ] {
            assert!(
                validate_missing_native(91, "", &stderr).is_err(),
                "{stderr:?}"
            );
        }
    }
    #[test]
    fn retains_every_dispatcher_line_and_only_masks_path_and_pc() {
        for target in [Target::X64, Target::X86] {
            let s = diagnostics(target);
            let actual = normalize_stderr(target, PATH, &s).unwrap();
            assert_eq!(
                actual.lines().count(),
                if target == Target::X64 { 338 } else { 675 }
            );
            assert!(actual.starts_with("loaded module: <MODULE>\n"));
            assert!(actual.contains("(kernelbase.dll+00018a2b)"));
            assert_eq!(
                actual,
                normalize_stderr(target, PATH, &s.replace("7b001234", "7c001234")).unwrap()
            );
            for bad in [
                s.replace(PATH, r"Z:\other.dll"),
                s.replace("d3d8thk.dll.", "wrong.dll."),
                s.replace("00018a2b", "00018a2g"),
                s.replace("kernelbase.dll", "other.dll"),
                format!("{s}extra\n"),
                s.trim_end().to_owned(),
                s.replacen("7b001234", "00000000", 1),
                s.replacen("OsThunkD3dContextCreate", "WrongExport", 1),
                format!("{s}\n"),
                s.replacen("aborting", "continuing", 1),
                s.replacen("00018a2b", "0x018a2b", 1),
            ] {
                assert!(normalize_stderr(target, PATH, &bad).is_err());
            }
            let first = s.lines().nth(1).unwrap();
            let bad = s.replacen(&format!("{first}\n"), "", 1);
            assert!(normalize_stderr(target, PATH, &bad).is_err());
            let bad = s.replacen("00018a2b", "00018a2c", 1);
            assert!(normalize_stderr(target, PATH, &bad).is_err());
        }
    }
}
