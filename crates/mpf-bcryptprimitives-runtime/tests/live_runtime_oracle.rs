//! Independent, opt-in Wine 11.22 bcryptprimitives oracle. Never imports the
//! runtime crate. Builtin (`=b`) and freshly built native (`=n`) images must
//! produce the same exact traces; main, hook and entry traces must also equal
//! the traces derived here from the pinned source contract. Invalid-buffer
//! outcomes are recorded from the builtin and must match exactly.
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
use sandbox::{bounded, checked, write_new, Session};
type Result<T> = std::result::Result<T, String>;

const MODULE: &str = "bcryptprimitives";
const EVIDENCE: &str = "bcryptprimitives-runtime-live-oracle";
const PIN: &str = "9f8c4ae4d35c7ff4153267aba9618c026f5f5583";
const SOURCES: [(&str, &str); 5] = [
    (
        "dlls/bcryptprimitives/Makefile.in",
        "77dd217c8a10d8f6ef9a87ca951d1baac1370e2137f569298eb7538aa1892ee5",
    ),
    (
        "dlls/bcryptprimitives/main.c",
        "73e58ea053c74dfcdeee9e66d81353cf58d4d4a25241fa1aa6b8d83f8bcc6b7a",
    ),
    (
        "dlls/bcryptprimitives/bcryptprimitives.spec",
        "9f46008c6f5c95641c80df566896c8a266e19317c0c8d5932794082eaf5a625b",
    ),
    (
        "libs/winecrt0/dll_main.c",
        "19a371c2dad3b98b8fd3b1a570192be1a308d92b261794a3f52e948b09504ea9",
    ),
    (
        "libs/winecrt0/crt_dllmain.c",
        "3de7afca3674f57ccbc0f9307c0ea4df9ce9084bb5fbbcf41d3a5b1c6bf9c406",
    ),
];
const SIZES: [u64; 12] = [0, 1, 2, 3, 15, 16, 17, 31, 64, 4095, 4096, 65539];
const ENTRY_REASONS: [u32; 6] = [0, 1, 2, 3, 4, u32::MAX];
const FAULTS: [&str; 3] = ["null", "noaccess", "readonly"];
const ULONG_MAX: u64 = 0xffff_ffff;

/// Hook case: name, requested size, backend EAX results, injected last error.
struct Hook {
    name: &'static str,
    size: u64,
    results: &'static [u32],
    error: u32,
}
const HOOKS: [Hook; 12] = [
    Hook {
        name: "zero",
        size: 0,
        results: &[1],
        error: 0,
    },
    Hook {
        name: "one",
        size: 16,
        results: &[1],
        error: 0,
    },
    Hook {
        name: "false",
        size: 16,
        results: &[0],
        error: 0,
    },
    Hook {
        name: "low-byte-zero",
        size: 16,
        results: &[0x100],
        error: 0,
    },
    Hook {
        name: "low-byte-one",
        size: 16,
        results: &[0xffff_ff01],
        error: 0,
    },
    Hook {
        name: "last-error",
        size: 16,
        results: &[1],
        error: 0xbeef,
    },
    Hook {
        name: "last-error-false",
        size: 16,
        results: &[0],
        error: 0xbeef,
    },
    Hook {
        name: "ulong-max",
        size: ULONG_MAX,
        results: &[1],
        error: 0,
    },
    Hook {
        name: "split",
        size: 0x1_0000_0005,
        results: &[1, 1],
        error: 0,
    },
    Hook {
        name: "split-exact",
        size: 0x1_ffff_fffe,
        results: &[1, 1],
        error: 0,
    },
    Hook {
        name: "split-second-false",
        size: 0x1_0000_0001,
        results: &[1, 0],
        error: 0,
    },
    Hook {
        name: "split-first-false",
        size: 0x1_0000_0001,
        results: &[0, 1],
        error: 0,
    },
];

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
        Self::parse(env::var_os("MPF_BCRYPTPRIMITIVES_RUNTIME_TARGET").as_deref())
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
            Self::X64 => "/usr/lib/wine/x86_64-windows/bcryptprimitives.dll",
            Self::X86 => "/usr/lib/wine/i386-windows/bcryptprimitives.dll",
        }
    }
    fn prefix_file(self) -> &'static str {
        match self {
            Self::X64 => "prefix/drive_c/windows/system32/bcryptprimitives.dll",
            Self::X86 => "prefix/drive_c/windows/syswow64/bcryptprimitives.dll",
        }
    }
    fn builtin(self) -> &'static str {
        match self {
            Self::X64 => "C:\\windows\\system32\\bcryptprimitives.dll",
            Self::X86 => "C:\\windows\\syswow64\\bcryptprimitives.dll",
        }
    }
    fn candidate(self) -> &'static str {
        match self {
            Self::X64 => "target/bcryptprimitives-runtime/bcryptprimitives.dll",
            Self::X86 => "target/bcryptprimitives-runtime/i686/bcryptprimitives.dll",
        }
    }
    /// SIZE_T must hold the requested size; split cases exist only on x64.
    fn hooks(self) -> impl Iterator<Item = &'static Hook> {
        HOOKS
            .iter()
            .filter(move |h| self == Self::X64 || h.size <= ULONG_MAX)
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
    let line = expected
        .lines()
        .zip(actual.lines())
        .position(|(a, b)| a != b)
        .unwrap_or(expected.lines().count().min(actual.lines().count()));
    Err(format!(
        "trace mismatch at line {}: expected {:?}, actual {:?}",
        line + 1,
        expected.lines().nth(line),
        actual.lines().nth(line)
    ))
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

/// The main trace derived from main.c, the spec, Makefile.in and winecrt0.
fn expected_main(target: Target) -> String {
    let (machine, characteristics, dll_characteristics) = match target {
        Target::X64 => ("8664", "2026", "0160"),
        Target::X86 => ("014c", "2106", "0140"),
    };
    let mut s = format!(
        "header machine={machine} characteristics={characteristics} subsystem=3 subsystem-version=6.0 os-version=4.0 dll-characteristics={dll_characteristics} entry=1\n\
         directories resource=0 tls=0\n\
         import advapi32.dll!SystemFunction036 resolved=1\n\
         import kernel32.dll!DisableThreadLibraryCalls resolved=1\n\
         imports dlls=2\n\
         exports base=1 functions=1 names=1 name=bcryptprimitives.dll\n\
         export 1 ProcessPrng executable=1 absent=15\n\
         ldr attach entry-matches=1 no-dll-calls=1 process-attached=1 image-dll=1\n"
    );
    for size in SIZES {
        s.push_str(&format!(
            "call size={size} result=1 error-kept=1 guards=1 stack=0 zero-untouched=1 random=1\n"
        ));
    }
    s.push_str(
        "repeat-differs=1\n\
         repeat same-handle=1\n\
         unload gone=1\n\
         ldr reload entry-matches=1 no-dll-calls=1 process-attached=1 image-dll=1\n\
         reload call result=1 guards=1 stack=0\n\
         final gone=1\n",
    );
    s
}

/// Backend-hook rows: the loop of main.c applied to the hook's results, where
/// only the low byte of the BOOLEAN return is meaningful.
fn expected_hooks(target: Target) -> String {
    let mut s = String::new();
    for hook in target.hooks() {
        let (mut left, mut offset, mut calls, mut result) = (hook.size, 0u64, Vec::new(), 1);
        while left != 0 {
            let len = left.min(ULONG_MAX);
            let ok = hook.results[calls.len() % hook.results.len()] & 0xff != 0;
            calls.push(format!(" [{offset:x},{len:x}]"));
            if !ok {
                result = 0;
                break;
            }
            offset += len;
            left -= len;
        }
        let error = if hook.error != 0 && !calls.is_empty() {
            hook.error
        } else {
            0x4321
        };
        s.push_str(&format!(
            "hook {} result={result} calls={} stack=0 error={error:x} restored=1{}\n",
            hook.name,
            calls.len(),
            calls.concat()
        ));
    }
    s
}

/// Entry rows are architecture independent: x86 measures the callee's stack
/// pop, and a correct WINAPI entry leaves a zero residual.
fn expected_entry() -> String {
    let mut s = String::new();
    for reason in ENTRY_REASONS {
        for hook in 0..2 {
            for reserved in 0..2 {
                let calls = u32::from(reason == 1);
                s.push_str(&format!(
                    "entry reason={reason:08x} hook={hook} reserved={reserved} result=1 calls={calls} module=1 stack=0 restored=1\n"
                ));
            }
        }
    }
    s
}

fn source_audit(root: &Path, work: &Path) -> Result<()> {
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
        "@ stdcall ProcessPrng(ptr long)\n",
        &text(&cache.join("dlls/bcryptprimitives/bcryptprimitives.spec"))?,
    )?;
    exact(
        "MODULE    = bcryptprimitives.dll\nIMPORTS   = advapi32\n\nSOURCES = \\\n\tmain.c\n",
        &text(&cache.join("dlls/bcryptprimitives/Makefile.in"))?,
    )?;
    write_new(&work.join("wine-pin.txt"), format!("Wine 11.22 {PIN}\n"))
}

fn marker(image: &[u8], builtin: bool) -> Result<()> {
    if image.windows(16).any(|w| w == b"Wine builtin DLL") == builtin {
        Ok(())
    } else {
        Err(format!("builtin marker presence must be {builtin}"))
    }
}

fn setup(root: &Path, target: Target, label: &str) -> Result<PathBuf> {
    let work = sandbox::fresh_in(root, EVIDENCE, label)?;
    eprintln!("{MODULE} {} artifacts: {}", target.triple(), work.display());
    checked(
        &mut bounded(root, &work, OsStr::new("/bin/true"), "10s"),
        &work,
        "confinement-check",
    )?;
    source_audit(root, &work)?;
    checked(
        bounded(root, &work, OsStr::new(target.gcc()), "30s")
            .args(["-std=c11", "-Wall", "-Wextra", "-Werror"])
            .arg(root.join(
                "crates/mpf-bcryptprimitives-runtime/tests/data/bcryptprimitives-runtime-oracle.c",
            ))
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
    Ok(work)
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
        s.command("/usr/bin/wine", "45s")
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
    hooks: String,
    faults: String,
    entry: String,
}

fn run_traces(s: &Session<'_>, artifacts: &Path, target: Target, path: &str) -> Result<Traces> {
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
    let mut hooks = String::new();
    for hook in target.hooks() {
        hooks.push_str(&probe(
            s,
            artifacts,
            &["--hook".into(), path.into(), hook.name.into()],
            path,
            &format!("hook-{}", hook.name),
        )?);
    }
    let mut faults = String::new();
    for kind in FAULTS {
        let label = format!("fault-{kind}");
        let (code, out) = probe_status(
            s,
            artifacts,
            &["--fault".into(), path.into(), kind.into()],
            path,
            &label,
        )?;
        let fault_row = out.starts_with("fault exception=") && code == 77;
        let return_row = out.starts_with(&format!("fault {kind} returned ")) && code == 0;
        if out.lines().count() != 1 || !(fault_row || return_row) {
            return Err(format!("{label}: unexpected outcome {code} {out:?}"));
        }
        faults.push_str(&format!("{kind} status={code} {out}"));
    }
    let mut entry = String::new();
    for reason in ENTRY_REASONS {
        for hook in 0..2 {
            for reserved in 0..2 {
                entry.push_str(&probe(
                    s,
                    artifacts,
                    &[
                        "--entry".into(),
                        path.into(),
                        format!("{reason:08x}"),
                        hook.to_string(),
                        reserved.to_string(),
                    ],
                    path,
                    &format!("entry-{reason:08x}-{hook}-{reserved}"),
                )?);
            }
        }
    }
    Ok(Traces {
        main,
        hooks,
        faults,
        entry,
    })
}

fn verify(target: Target, t: &Traces) -> Result<()> {
    for trace in &t.main {
        exact(&expected_main(target), trace)?;
    }
    exact(&expected_hooks(target), &t.hooks)?;
    exact(&expected_entry(), &t.entry)
}

/// Rename the only NUL-preceded `ProcessPrng` name: the probe must reject it.
fn altered_export(image: &[u8]) -> Result<Vec<u8>> {
    let needle = b"\0ProcessPrng\0";
    let hits: Vec<usize> = image
        .windows(needle.len())
        .enumerate()
        .filter_map(|(i, w)| (w == needle).then_some(i))
        .collect();
    let [at] = hits[..] else {
        return Err(format!("expected one export name, found {}", hits.len()));
    };
    let mut altered = image.to_vec();
    altered[at + needle.len() - 2] = b'B';
    Ok(altered)
}

fn lane(root: &Path, artifacts: &Path, target: Target, candidate: Option<&[u8]>) -> Result<Traces> {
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
                let p = s.work.join("bcryptprimitives.dll");
                write_new(&p, image)?;
                windows_path(&p)?
            }
            None => target.builtin().into(),
        };
        let traces = run_traces(&s, artifacts, target, &path)?;
        verify(target, &traces)?;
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
                let p = s.work.join("native-reference/bcryptprimitives.dll");
                write_new(&p, &unmarked)?;
                let native = windows_path(&p)?;
                let mut command = s.command("/usr/bin/wine", "45s");
                command.env("WINEDLLOVERRIDES", format!("{MODULE}=n"));
                checked(
                    command
                        .arg(artifacts.join("probe.exe"))
                        .args(["--main", &native]),
                    &s.work,
                    "native-reference-main",
                )?;
                exact(
                    &expected_main(target),
                    &text(&s.work.join("native-reference-main.stdout"))?,
                )?;
                unmarked
            }
        };
        // Negative controls: an altered export table and a missing native file must fail.
        fs::create_dir(s.work.join("altered")).map_err(|e| e.to_string())?;
        let altered = s.work.join("altered/bcryptprimitives.dll");
        write_new(&altered, altered_export(&reference)?)?;
        for (label, path) in [
            ("altered-export", windows_path(&altered)?),
            (
                "missing-native",
                windows_path(&s.work.join("missing/bcryptprimitives.dll"))?,
            ),
        ] {
            let mut command = s.command("/usr/bin/wine", "45s");
            command.env("WINEDLLOVERRIDES", format!("{MODULE}=n"));
            let status = sandbox::logged(
                command
                    .arg(artifacts.join("probe.exe"))
                    .args(["--main", &path]),
                &s.work,
                label,
            )?;
            if status.code() != Some(90) {
                return Err(format!(
                    "{label}: expected deliberate rejection 90, got {status}"
                ));
            }
            let stderr = text(&s.work.join(format!("{label}.stderr")))?;
            let reason = if label == "missing-native" {
                "probe failure: load/path"
            } else {
                "probe failure: export name/ordinal order"
            };
            if !stderr.lines().any(|l| l.starts_with(reason)) {
                return Err(format!("{label}: missing {reason:?} in {stderr:?}"));
            }
        }
        write_new(&s.work.join("faults.txt"), &traces.faults)?;
        write_new(
            &s.work.join("lane-summary.txt"),
            format!(
                "PASS {}: 2 main traces, {} hook rows and {} entry rows equal the source-derived traces; {} fault outcomes recorded; altered/missing controls rejected\n",
                target.triple(),
                expected_hooks(target).lines().count(),
                expected_entry().lines().count(),
                FAULTS.len()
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
            fs::rename(&output, work.join("pre-build-bcryptprimitives.dll"))
                .map_err(|e| e.to_string())?;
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
        "bcryptprimitives-dll",
        "--target",
        target.triple(),
    ]);
    if target == Target::X86 {
        c.arg("--build-std");
    }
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
    if env::var_os("MPF_BCRYPTPRIMITIVES_RUNTIME_LIVE").as_deref() == Some(OsStr::new("1")) {
        Ok(())
    } else {
        Err("set MPF_BCRYPTPRIMITIVES_RUNTIME_LIVE=1".into())
    }
}

#[test]
fn expected_traces_follow_the_source_contract() {
    for target in [Target::X64, Target::X86] {
        let main = expected_main(target);
        assert_eq!(main.lines().count(), 26);
        assert_eq!(main.matches("result=1 error-kept=1").count(), SIZES.len());
        assert!(exact(&main, &main.replacen("gone=1", "gone=0", 1)).is_err());
        let entry = expected_entry();
        assert_eq!(entry.lines().count(), 24);
        assert_eq!(entry.matches("calls=1").count(), 4);
        assert_eq!(entry.matches("stack=0 ").count(), 24);
    }
    let x86 = expected_hooks(Target::X86);
    let x64 = expected_hooks(Target::X64);
    assert_eq!(x86.lines().count(), 8);
    assert_eq!(x64.lines().count(), 12);
    assert!(x64.starts_with(&x86));
    for row in [
        "hook zero result=1 calls=0 stack=0 error=4321 restored=1\n",
        "hook false result=0 calls=1 stack=0 error=4321 restored=1 [0,10]\n",
        "hook low-byte-zero result=0 calls=1 stack=0 error=4321 restored=1 [0,10]\n",
        "hook low-byte-one result=1 calls=1 stack=0 error=4321 restored=1 [0,10]\n",
        "hook last-error-false result=0 calls=1 stack=0 error=beef restored=1 [0,10]\n",
        "hook ulong-max result=1 calls=1 stack=0 error=4321 restored=1 [0,ffffffff]\n",
    ] {
        assert!(x86.contains(row), "{row}");
    }
    for row in [
        "hook split result=1 calls=2 stack=0 error=4321 restored=1 [0,ffffffff] [ffffffff,6]\n",
        "hook split-exact result=1 calls=2 stack=0 error=4321 restored=1 [0,ffffffff] [ffffffff,ffffffff]\n",
        "hook split-second-false result=0 calls=2 stack=0 error=4321 restored=1 [0,ffffffff] [ffffffff,2]\n",
        "hook split-first-false result=0 calls=1 stack=0 error=4321 restored=1 [0,ffffffff]\n",
    ] {
        assert!(x64.contains(row), "{row}");
    }
    assert_eq!(
        Target::parse(Some(OsStr::new("i686-pc-windows-gnu"))),
        Ok(Target::X86)
    );
    assert_eq!(Target::parse(None), Ok(Target::X64));
    assert!(Target::parse(Some(OsStr::new("aarch64-pc-windows-gnu"))).is_err());
}

#[test]
fn altered_export_control_changes_only_the_export_name() {
    let image = b"x\0mpf_ProcessPrng\0bcryptprimitives.dll\0ProcessPrng\0".to_vec();
    let altered = altered_export(&image).unwrap();
    assert_eq!(altered.len(), image.len());
    assert_eq!(
        altered.iter().zip(&image).filter(|(a, b)| a != b).count(),
        1
    );
    assert!(altered.ends_with(b"\0ProcessPrnB\0"));
    assert!(altered_export(b"none").is_err());
    assert!(altered_export(b"\0ProcessPrng\0ProcessPrng\0").is_err());
    assert!(windows_path(Path::new("/a b")).is_err());
    assert_eq!(windows_path(Path::new("/a/b")).unwrap(), "Z:\\a\\b");
}

#[test]
#[ignore = "explicit opt-in; Wine 11.22 builtin baseline only; mandatory bwrap"]
fn builtin_baseline() -> Result<()> {
    opt_in()?;
    let root = root()?;
    let target = Target::options()?;
    let work = setup(&root, target, "baseline")?;
    lane(&root, &work, target, None).map(|_| ())
}

#[test]
#[ignore = "explicit opt-in; builtin baseline, fresh native build, paired comparison; mandatory bwrap"]
fn native_bcryptprimitives_matches_wine() -> Result<()> {
    opt_in()?;
    let root = root()?;
    let target = Target::options()?;
    let work = setup(&root, target, "paired")?;
    let builtin = lane(&root, &work, target, None)?;
    let image = build(&root, &work, target)?;
    let native = lane(&root, &work, target, Some(&image))?;
    if builtin != native {
        return Err(format!(
            "builtin and native traces differ: builtin faults {:?}, native faults {:?}",
            builtin.faults, native.faults
        ));
    }
    write_new(
        &work.join("paired-summary.txt"),
        format!(
            "PASS {}: builtin and fresh native traces identical (2x26 main lines, {} hook rows, {} fault outcomes, 24 entry rows each); native-reference, altered-export and missing-native controls; mandatory kill/wait cleanup\n",
            target.triple(),
            expected_hooks(target).lines().count(),
            FAULTS.len()
        ),
    )
}
