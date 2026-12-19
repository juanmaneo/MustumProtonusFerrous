//! Independent Wine 11.22 d3dim oracle. No implementation/model imports.
//! Run through the workspace test target; live Wine lanes require explicit opt-in.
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
#[path = "data/sandbox.rs"]
mod sandbox;
use sandbox::{bounded, checked, write_new, Session};
type Result<T> = std::result::Result<T, String>;
const EVIDENCE: &str = "d3dim-oracle-work";
const PIN: &str = "9f8c4ae4d35c7ff4153267aba9618c026f5f5583";
// i686 objdump audit of this exact image: entry RVA 0x1340 has real __xi/__xc/__xt
// ranges. The __xi slot is null; __xc calls RVA 0x1440, which sees {-1, 0} at
// 0x3240 and returns without a callback; __xt calls RVA 0x14a0, which sees a null
// head at 0x324c and returns. Default DllMain is RVA 0x1310. This no-op result is
// specific to the pinned image and is not a general CRT callback-list model.
const INSTALLED_D3DIM_SHA256: &str =
    "3d47a03336de40cbb9e4ff1f75afd3e8b3544f8087c8ea48ae16d8c7e69dfeda";
const EXPORTS: [&str; 13] = [
    "D3DFree",
    "D3DMalloc",
    "D3DRealloc",
    "Direct3DCreate",
    "Direct3DCreateDevice",
    "Direct3DCreateTexture",
    "Direct3DGetSWRastZPixFmts",
    "Direct3D_HALCleanUp",
    "FlushD3DDevices2",
    "FlushD3DDevices",
    "PaletteAssociateNotify",
    "PaletteUpdateNotify",
    "SurfaceFlipNotify",
];
const SOURCES: [(&str, &str); 16] = [
    (
        "dlls/d3dim/Makefile.in",
        "83fac224dae2609c5dedd7c237b50b3be769ce4ca43767accabfc8bd64d28cdb",
    ),
    (
        "dlls/d3dim/d3dim.spec",
        "9a1c4796499f7adb8bc7c1ad8831ef33f6f0c55b2e75d8c1e81d156858545eff",
    ),
    (
        "libs/winecrt0/dll_main.c",
        "19a371c2dad3b98b8fd3b1a570192be1a308d92b261794a3f52e948b09504ea9",
    ),
    (
        "libs/winecrt0/crt_dllmain.c",
        "3de7afca3674f57ccbc0f9307c0ea4df9ce9084bb5fbbcf41d3a5b1c6bf9c406",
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
    X86,
}
impl Target {
    fn parse(v: Option<&OsStr>) -> Result<Self> {
        match v.map(OsStr::to_str) {
            None | Some(Some("i686-pc-windows-gnu")) => Ok(Self::X86),
            _ => Err("expected i686-pc-windows-gnu only".into()),
        }
    }
    fn options() -> Result<Self> {
        Self::parse(env::var_os("MPF_D3DIM_RUNTIME_TARGET").as_deref())
    }
    fn characteristics(self) -> u16 {
        0x0140
    }
    fn triple(self) -> &'static str {
        "i686-pc-windows-gnu"
    }
    fn tool(self, suffix: &str) -> String {
        format!("/usr/bin/i686-w64-mingw32-{suffix}")
    }
    fn installed(self) -> &'static str {
        "/usr/lib/wine/i386-windows/d3dim.dll"
    }
    fn candidate(self) -> &'static str {
        "target/d3dim-runtime/i686/d3dim.dll"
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
    // disables thread callbacks. This mutates the installed CRT wrapper entry;
    // it neither assumes nor claims direct-entry byte identity.
    if word(b, p + 4)? != 0x014c || word(b, p + 24)? != 0x010b {
        return Err("entry mutation requires an i386 PE32 image".into());
    }
    let code: &[u8] = b"\xb8\x02\0\0\0\xc2\x0c\0";
    let mut out = b.to_vec();
    out.get_mut(at..at + code.len())
        .ok_or("short entry")?
        .copy_from_slice(code);
    Ok(out)
}
fn altered_export(b: &[u8]) -> Result<Vec<u8>> {
    let opt = pe(b)? + 24;
    if word(b, opt)? != 0x010b {
        return Err("export mutation requires PE32".into());
    }
    let dirs = opt + 96;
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
        let payload = b"d3dim.dll\0";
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
    let p = pe(image)?;
    if word(image, p + 4)? != 0x014c || word(image, p + 24)? != 0x010b {
        return Err("expected an i386 PE32 image".into());
    }
    let actual = word(image, p + 0x5e)?;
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
const ENTRY_CASES_PER_PHASE: usize = 6 * 5 * 8 * 4;
// Constructed from d3dim.spec, dll_main.c, crt_dllmain.c, stub.c, loader flags,
// and the installed-entry audit above; never captured output. The oracle checks
// only the resulting observable behavior, not general CRT callback execution.
fn expected_trace(target: Target) -> String {
    let n = EXPORTS.len();
    let mut out = format!(
        "pe subsystem=console version=6.0 os=4.0 dll=1 entry=code resources=1 tls=0 prefer_native=0 characteristics={:04x}\nexports base=1 functions={n} names={n} code={n} forwarders=0 entry_exported=0\n",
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
            "entry complete phase={phase} cases={ENTRY_CASES_PER_PHASE} restored=1\n"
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
                    out.push_str(&format!("unwind phase={phase} ordinal={} via={mode} retry={retry} hook_calls={calls} code=80000100 flags=00000001 parameters=2 module=d3dim.dll function={name} caught=1 finally=1 abnormal=1 continued=1 stack=1 persistent=1 usable=1\n",i+1));
                }
            }
        }
        let (stubs, retry, controls) = if round == 0 {
            (4 * n, 2 * n, 1)
        } else {
            (n, 0, 0)
        };
        let catches = stubs + controls;
        out.push_str(&format!("unwind complete phase={phase} catches={catches} stubs={stubs} retry={retry} controls={controls} persisted={catches} usable={catches}\n"));
        out.push_str(&format!("lifecycle phase={phase} repeat=1 same=1 release=1 retained=1 attached=1\nlifecycle phase={phase} thread=1 joined=1 no_thread_calls=1 attached=1\nlifecycle phase={phase} unload=1 absent=1\n"));
    }
    out.push_str(&format!(
        "complete loads=6 unloads=6 reloads=2 entry_cases={} catches={} stubs={} retry={} controls=1\n",
        3 * ENTRY_CASES_PER_PHASE,
        6 * n + 1,
        6 * n,
        2 * n
    ));
    out
}
fn compile(root: &Path, work: &Path, target: Target) -> Result<()> {
    let source = root.join("crates/mpf-d3dim-runtime/tests/data/d3dim-runtime-oracle.c");
    let output = work.join("build-output");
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
    checked(
        bounded(root, work, OsStr::new("/usr/bin/clang"), "30s")
            .arg("--target=i686-w64-windows-gnu")
            .args(flags)
            .arg("-E")
            .arg(&source)
            .arg("-o")
            .arg(output.join("probe.i")),
        work,
        "preprocess",
    )?;
    checked(
        bounded(root, work, OsStr::new("/usr/bin/clang"), "30s")
            .arg("--target=i686-pc-windows-msvc")
            .args(flags)
            .arg("-c")
            .arg(output.join("probe.i"))
            .arg("-o")
            .arg(output.join("probe-msvc.o")),
        work,
        "compile",
    )?;
    checked(
        bounded(root, work, OsStr::new(&target.tool("objcopy")), "30s")
            .arg("--remove-section=.sxdata")
            .arg(output.join("probe-msvc.o"))
            .arg(output.join("probe.o")),
        work,
        "objcopy",
    )?;
    write_new(&output.join("handler.def"), HANDLER_DEF)?;
    checked(
        bounded(root, work, OsStr::new(&target.tool("dlltool")), "30s")
            .arg("--temp-prefix")
            .arg(output.join("handler-temp"))
            .arg("-d")
            .arg(output.join("handler.def"))
            .arg("-l")
            .arg(output.join("libhandler.a")),
        work,
        "dlltool",
    )?;
    let mut link = bounded(root, work, OsStr::new(&target.tool("gcc")), "30s");
    link.arg("-Wl,--fatal-warnings")
        .arg(output.join("probe.o"))
        .arg(output.join("libhandler.a"));
    checked(link.arg("-o").arg(output.join("probe.exe")), work, "link")?;
    checked(
        bounded(root, work, OsStr::new(&target.tool("objdump")), "10s")
            .arg("-p")
            .arg(output.join("probe.exe")),
        work,
        "probe-pe",
    )?;
    audit_probe_imports(&text(&work.join("probe-pe.stdout"))?)?;
    // Only the host test harness installs the finished probe at the evidence
    // root; every tested lane sees that probe through the read-only root bind.
    let probe = fs::read(output.join("probe.exe")).map_err(|e| e.to_string())?;
    write_new(&work.join("probe.exe"), probe)?;
    Ok(())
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
    eprintln!("d3dim {} artifacts: {}", target.triple(), work.display());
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
        "MODULE    = d3dim.dll\nENABLE_ARCHS = i386\n\nVER_FILEDESCRIPTION_STR = \"Wine Direct3D Immediate Mode Utility Functions\"\nVER_PRODUCTVERSION      = 5,3,2180,14\n",
        &text(&root.join("target/wine/dlls/d3dim/Makefile.in"))?,
    )?;
    exact(
        &expected_spec(),
        &text(&root.join("target/wine/dlls/d3dim/d3dim.spec"))?,
    )?;
    let mut inventory = fs::read_dir(root.join("target/wine/dlls/d3dim"))
        .map_err(|e| e.to_string())?
        .map(|entry| {
            entry
                .map_err(|e| e.to_string())?
                .file_name()
                .into_string()
                .map_err(|_| "non UTF-8 d3dim source name".to_owned())
        })
        .collect::<Result<Vec<_>>>()?;
    inventory.sort();
    exact(
        "Makefile.in\nd3dim.spec\n",
        &format!("{}\n", inventory.join("\n")),
    )?;
    write_new(
        &work.join("source-inventory.txt"),
        "PASS exactly Makefile.in and d3dim.spec; no d3dim C sources; installed CRT entry audited separately\n",
    )?;
    write_new(&work.join("wine-pin.txt"), format!("Wine 11.22 {PIN}\n"))?;
    write_new(&work.join("expected.txt"), expected_trace(target))?;
    checked(
        bounded(root, &work, OsStr::new("/usr/bin/sha256sum"), "10s").arg(target.installed()),
        &work,
        "installed-reference-sha256",
    )?;
    exact(
        &format!("{}  {}\n", INSTALLED_D3DIM_SHA256, target.installed()),
        &text(&work.join("installed-reference-sha256.stdout"))?,
    )?;
    let reference = fs::read(target.installed()).map_err(|e| e.to_string())?;
    marker(&reference, true)?;
    require_characteristics(&reference, target)?;
    resources::audit(&reference)?;
    let version = resources::version(false);
    let version_path = work.join("expected-version.bin");
    write_new(&version_path, &version)?;
    checked(
        bounded(root, &work, OsStr::new("/usr/bin/sha256sum"), "10s").arg(&version_path),
        &work,
        "expected-version-sha256",
    )?;
    exact(
        &format!(
            "{}  {}\n",
            resources::VERSION_SHA256,
            version_path.display()
        ),
        &text(&work.join("expected-version-sha256.stdout"))?,
    )?;
    write_new(
        &work.join("expected-version.hex"),
        format!("{}\n", resources::hex(&version)),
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
        if native { "d3dim=n" } else { "d3dim=b" },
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
        .map(|name| ("d3dim.dll", name.as_str()))
        .collect::<Vec<_>>();
    normalize_dispatcher(path, stderr, &functions)
}
fn normalize_dispatcher(path: &str, stderr: &str, functions: &[(&str, &str)]) -> Result<String> {
    let rest = stderr
        .strip_prefix(&format!("{path}\n"))
        .ok_or("wrong loaded module path")?;
    if !rest.ends_with('\n') {
        return Err("unterminated dispatcher diagnostic".into());
    }
    let widths: &[usize] = &[16, 8];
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
        if address == 0 || address > u32::MAX.into() {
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
        .strip_prefix(&format!("d3dim failure: {reason} (last-error="))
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
            path,
            &format!("{dispatcher}\n"),
            &[("d3dim.dll", "positive-control"), ("X3dim.dll", EXPORTS[0])],
        )?;
    } else {
        exact(path, preceding)?;
    }
    Ok(())
}
fn validate_missing_native(code: i32, stdout: &str, stderr: &str) -> Result<()> {
    if code != 91
        || !stdout.is_empty()
        || stderr != "d3dim failure: ordinary LoadLibraryA (last-error=126)\n"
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
    let mut s = Session::named(root, work, "d3dim");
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
            let p = s.work.join("d3dim.dll");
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
        let p = dir.join("d3dim.dll");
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
            "PASS observed Xine d3dim in all 12 leaves and VerQueryValueW; unmodified expectation rejects every changed byte; no metadata masking\n")?;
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
            let p = dir.join("d3dim.dll");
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
            let p = s.work.join("native-reference/d3dim.dll");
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
        let missing = windows_path(&s.work.join("missing/d3dim.dll"))?;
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
    if env::var_os("MPF_D3DIM_RUNTIME_BUILD_STD").as_deref() != Some(OsStr::new("1")) {
        return Err("i686 paired build requires MPF_D3DIM_RUNTIME_BUILD_STD=1".into());
    }
    require_free_space(root, work, "disk-before-build")?;
    // The outer xtask cargo resolves the workspace, unlike the builder's standalone
    // runtime package. Seed its isolated home from the repo-local offline cache;
    // dereference links so the tested build cannot inherit a writable alias.
    let cargo_home = root.join("target/version-runtime-live-runner/cargo-home");
    if cargo_home.canonicalize().map_err(|e| e.to_string())? != cargo_home {
        return Err("offline Cargo cache must be a canonical repo-local directory".into());
    }
    let mut seed = sandbox::bounded(root, work, OsStr::new("/usr/bin/cp"), "30s");
    seed.arg("-rL")
        .arg("--")
        .arg(cargo_home.join("."))
        .arg(work.join("home/cargo"));
    checked(&mut seed, work, "prepare-cargo-home")?;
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
        "d3dim-dll",
        "--target",
        target.triple(),
        "--build-std",
    ]);
    checked(&mut c, work, "build-candidate")?;
    let built = work.join("build-output/d3dim-runtime/i686/d3dim.dll");
    let meta = fs::symlink_metadata(&built).map_err(|e| e.to_string())?;
    if !meta.file_type().is_file() || built.canonicalize().map_err(|e| e.to_string())? != built {
        return Err("built candidate must be a regular dedicated-output file".into());
    }
    let image = fs::read(&built).map_err(|e| e.to_string())?;
    marker(&image, false)?;
    require_characteristics(&image, target)?;
    resources::audit(&image)?;
    write_new(&work.join("fresh-candidate.dll"), &image)?;
    // Installation is a host-side harness action after sandbox exit and full
    // validation, never a writable repository bind granted to the build command.
    let pending = output.with_file_name("d3dim-oracle-pending.dll");
    write_new(&pending, &image)?;
    fs::rename(&pending, &output).map_err(|e| e.to_string())?;
    let meta = fs::symlink_metadata(&output).map_err(|e| e.to_string())?;
    if !meta.file_type().is_file()
        || output.canonicalize().map_err(|e| e.to_string())? != output
        || fs::read(&output).map_err(|e| e.to_string())? != image
    {
        return Err("installed candidate differs from the validated build output".into());
    }
    Ok(image)
}
fn opt_in() -> Result<()> {
    if env::var_os("MPF_D3DIM_RUNTIME_LIVE").as_deref() == Some(OsStr::new("1")) {
        Ok(())
    } else {
        Err("set MPF_D3DIM_RUNTIME_LIVE=1".into())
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
fn native_d3dim_matches_wine() -> Result<()> {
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
mod helper_tests;
