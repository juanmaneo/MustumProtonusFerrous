//! Wine 11.22 dmusic32 native DLL differential oracle, Linux host only.
//!
//! Host-only (also works before the runtime crate exists):
//! CARGO_MANIFEST_DIR="$PWD/crates/mpf-dmusic32-runtime" rustc --edition=2021 --test \
//!   crates/mpf-dmusic32-runtime/tests/live_runtime_oracle.rs -o target/dmusic32-oracle
//! target/dmusic32-oracle --nocapture
//!
//! Live: MPF_DMUSIC32_RUNTIME_LIVE=1 target/dmusic32-oracle --ignored --nocapture
//! Set MPF_DMUSIC32_RUNTIME_TARGET=i686-pc-windows-gnu and
//! MPF_DMUSIC32_RUNTIME_BUILD_STD=1 for the i686 build. The default is x64.
//! Requires the four pinned Wine source files documented in tests/README.md,
//! Wine/winebuild 11.22, MinGW, bwrap user namespaces and the dmusic32-dll xtask.
//! Executable overrides: MPF_WINE, MPF_WINESERVER, MPF_WINEBUILD, MPF_CARGO.
//! All child commands are foreground, timeout-bounded, and confined; no fallback.
//! Artifacts and full logs remain under target/dmusic32-runtime-live-oracle/.
//! Assumes trusted tools and no adversarial concurrent replacement of paths.
#![cfg(target_os = "linux")]

#[path = "data/version_resource.rs"]
mod version_resource;

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};

type Result<T> = std::result::Result<T, String>;
const PIN: &str = "9f8c4ae4d35c7ff4153267aba9618c026f5f5583";
const SPEC: &str = "1 stdcall CreateCDirectMusicEmulatePort (ptr ptr ptr) DMUSIC32_CreateCDirectMusicEmulatePort\n2 stdcall EnumLegacyDevices (ptr ptr) DMUSIC32_EnumLegacyDevices\n";
const SOURCES: [(&str, &str); 4] = [
    (
        "dlls/dmusic32/dmusic32.spec",
        "f9f51fd7f19542e685752874e25cb5e7f04c024e27fc0b61c73105a6ca0fc731",
    ),
    (
        "dlls/dmusic32/dmusic32_main.c",
        "e671eb799b70c3fa7ad9350f25b3544d306405d8476ea42a68600a68e0a7d25d",
    ),
    (
        "dlls/dmusic32/Makefile.in",
        "bb8629024e6c5b762359cbde8d50826181ef418db53c87dc8fe57662674845df",
    ),
    (
        "libs/winecrt0/dll_main.c",
        "19a371c2dad3b98b8fd3b1a570192be1a308d92b261794a3f52e948b09504ea9",
    ),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    X64,
    X86,
}
impl Target {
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
    fn winebuild(self) -> &'static str {
        match self {
            Self::X64 => "x86_64-windows",
            Self::X86 => "i386-windows",
        }
    }
    fn candidate(self) -> &'static str {
        match self {
            Self::X64 => "target/dmusic32-runtime/dmusic32.dll",
            Self::X86 => "target/dmusic32-runtime/i686/dmusic32.dll",
        }
    }
    fn builtin(self) -> &'static str {
        match self {
            Self::X64 => "C:\\windows\\system32\\dmusic32.dll",
            Self::X86 => "C:\\windows\\syswow64\\dmusic32.dll",
        }
    }
    fn prefix_file(self) -> &'static str {
        match self {
            Self::X64 => "prefix/drive_c/windows/system32/dmusic32.dll",
            Self::X86 => "prefix/drive_c/windows/syswow64/dmusic32.dll",
        }
    }
    fn installed(self) -> &'static str {
        match self {
            Self::X64 => "/usr/lib/wine/x86_64-windows/dmusic32.dll",
            Self::X86 => "/usr/lib/wine/i386-windows/dmusic32.dll",
        }
    }
    fn headers(self) -> (u16, u16) {
        match self {
            Self::X64 => (0x8664, 0x20b),
            Self::X86 => (0x14c, 0x10b),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Options {
    target: Target,
    build_std: bool,
}
impl Options {
    fn parse(target: Option<&OsStr>, std: Option<&OsStr>) -> Result<Self> {
        let target = match target {
            None => Target::X64,
            Some(v) if v == "x86_64-pc-windows-gnu" => Target::X64,
            Some(v) if v == "i686-pc-windows-gnu" => Target::X86,
            _ => return Err("invalid target".into()),
        };
        let build_std = match std {
            None => false,
            Some(v) if v == "1" => true,
            _ => return Err("BUILD_STD must be unset or 1".into()),
        };
        if build_std && target != Target::X86 {
            return Err("BUILD_STD requires i686".into());
        }
        Ok(Self { target, build_std })
    }
}
fn root() -> Result<PathBuf> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())
}
fn tool(name: &str, default: &str) -> OsString {
    let value = env::var_os(name).unwrap_or_else(|| default.into());
    assert!(!value.is_empty(), "empty executable override {name}");
    value
}
fn artifact_parent(root: &Path) -> Result<PathBuf> {
    let mut p = root.to_path_buf();
    for part in ["target", "dmusic32-runtime-live-oracle"] {
        let parent = p.clone();
        p.push(part);
        match fs::create_dir(&p) {
            Ok(()) => (),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
            Err(e) => return Err(e.to_string()),
        }
        let real = p.canonicalize().map_err(|e| e.to_string())?;
        if real != p || !real.starts_with(&parent) || !real.is_dir() {
            return Err(format!("unsafe artifact path {}", p.display()));
        }
    }
    Ok(p)
}
fn new_file(p: &Path) -> io::Result<File> {
    OpenOptions::new().write(true).create_new(true).open(p)
}
fn write_new(p: &Path, bytes: impl AsRef<[u8]>) -> io::Result<()> {
    new_file(p)?.write_all(bytes.as_ref())
}
fn prepare(p: &Path) -> Result<()> {
    for d in ["home", "tmp", "xdg", "run", "dev", "dev/shm"] {
        fs::create_dir(p.join(d)).map_err(|e| e.to_string())?;
    }
    new_file(&p.join("dev/null")).map_err(|e| e.to_string())?;
    fs::set_permissions(p.join("xdg"), fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())
}
// Only target/ is writable. /tmp and /dev/shm are persistent repo-backed mounts
// shared by init, probe, kill and wait; /run and all other host paths are masked/ro.
fn bounded(root: &Path, work: &Path, program: &OsStr, duration: &str) -> Command {
    assert!(
        root.is_absolute()
            && work.starts_with(root.join("target"))
            && !work
                .components()
                .any(|c| c == std::path::Component::ParentDir)
    );
    let mut c = Command::new("/usr/bin/timeout");
    c.args([
        "--kill-after=3s",
        duration,
        "/usr/bin/bwrap",
        "--die-with-parent",
        "--unshare-user",
        "--disable-userns",
        "--unshare-net",
        "--cap-drop",
        "ALL",
        "--ro-bind",
        "/",
        "/",
        "--bind",
    ])
    .arg(root.join("target"))
    .arg(root.join("target"))
    .arg("--bind")
    .arg(work.join("tmp"))
    .arg("/tmp")
    .arg("--ro-bind")
    .arg(work.join("run"))
    .arg("/run")
    .arg("--ro-bind")
    .arg(work.join("dev"))
    .arg("/dev")
    .args(["--dev-bind", "/dev/null", "/dev/null", "--bind"])
    .arg(work.join("dev/shm"))
    .arg("/dev/shm")
    .arg("--chdir")
    .arg(root)
    .arg("--")
    .arg(program)
    .current_dir(root)
    .stdin(Stdio::null())
    .env_clear()
    .env("PATH", "/usr/bin:/bin")
    .env("PWD", root)
    .env("HOME", work.join("home"))
    .env("LC_ALL", "C")
    .env("TZ", "UTC")
    .env(
        "CARGO_HOME",
        root.join("target/version-runtime-live-runner/cargo-home"),
    )
    .env("CARGO_TARGET_DIR", root.join("target"))
    .env("RUSTUP_AUTO_INSTALL", "0")
    .env("RUSTUP_NO_UPDATE_CHECK", "1");
    for k in ["TMPDIR", "TMP", "TEMP"] {
        c.env(k, work.join("tmp"));
    }
    for k in [
        "XDG_CONFIG_HOME",
        "XDG_CACHE_HOME",
        "XDG_DATA_HOME",
        "XDG_STATE_HOME",
        "XDG_RUNTIME_DIR",
        "XDG_CONFIG_DIRS",
        "XDG_DATA_DIRS",
    ] {
        c.env(k, work.join("xdg"));
    }
    c
}
fn logged(c: &mut Command, dir: &Path, label: &str) -> Result<ExitStatus> {
    let p = dir.join(label);
    write_new(&p.with_extension("invocation.txt"), format!("{c:?}\n"))
        .map_err(|e| e.to_string())?;
    let out = new_file(&p.with_extension("stdout")).map_err(|e| e.to_string())?;
    let err = new_file(&p.with_extension("stderr")).map_err(|e| e.to_string())?;
    let status = c
        .stdout(out)
        .stderr(err)
        .status()
        .map_err(|e| format!("{label}: {e}"))?;
    write_new(&p.with_extension("status"), format!("{status}\n")).map_err(|e| e.to_string())?;
    Ok(status)
}
fn checked(c: &mut Command, dir: &Path, label: &str) -> Result<()> {
    let s = logged(c, dir, label)?;
    if s.success() {
        Ok(())
    } else {
        Err(format!("{label} failed: {s}; logs in {}", dir.display()))
    }
}
fn text(p: &Path) -> Result<String> {
    fs::read_to_string(p)
        .map(|s| s.replace("\r\n", "\n"))
        .map_err(|e| format!("{}: {e}", p.display()))
}
fn build(root: &Path, work: &Path, cargo: &Path, options: Options) -> Result<Command> {
    if !cargo.is_absolute() {
        return Err("MPF_CARGO must be an absolute installed cargo binary".into());
    }
    let mut c = bounded(root, work, cargo.as_os_str(), "420s");
    let paths = env::join_paths([
        cargo.parent().ok_or("cargo parent")?,
        Path::new("/usr/bin"),
        Path::new("/bin"),
    ])
    .map_err(|e| e.to_string())?;
    c.env("PATH", paths).args([
        "run",
        "--locked",
        "--offline",
        "-p",
        "xtask",
        "--",
        "dmusic32-dll",
    ]);
    if options.target == Target::X86 {
        c.args(["--target", options.target.triple()]);
    }
    if options.build_std {
        c.arg("--build-std");
    }
    Ok(c)
}
fn pe(bytes: &[u8], target: Target) -> Result<()> {
    if bytes.get(..2) != Some(b"MZ") {
        return Err("not MZ".into());
    }
    let off = u32::from_le_bytes(
        bytes
            .get(0x3c..0x40)
            .ok_or("short DOS header")?
            .try_into()
            .unwrap(),
    ) as usize;
    let h = bytes.get(off..).ok_or("PE offset")?;
    if h.get(..4) != Some(b"PE\0\0") || h.len() < 26 {
        return Err("short/bad PE header".into());
    }
    let size = u16::from_le_bytes(h[20..22].try_into().unwrap()) as usize;
    if size < 2 || h.len() < 24 + size {
        return Err("short optional header".into());
    }
    let pair = (
        u16::from_le_bytes(h[4..6].try_into().unwrap()),
        u16::from_le_bytes(h[24..26].try_into().unwrap()),
    );
    if pair != target.headers() {
        return Err(format!("wrong PE machine/magic {pair:?}"));
    }
    Ok(())
}
fn audit_pe(path: &Path, target: Target) -> Result<()> {
    pe(
        &fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?,
        target,
    )
}
fn image_kind(bytes: &[u8], native: bool) -> Result<()> {
    let builtin = bytes.get(0x40..0x50) == Some(b"Wine builtin DLL");
    if builtin == native {
        return Err("Wine builtin image marker does not match requested lane".into());
    }
    Ok(())
}
fn no_import(s: &str) -> Result<()> {
    if s.lines().any(|l| {
        l.trim()
            .split_once(':')
            .is_some_and(|(a, b)| a == "DLL Name" && b.trim().eq_ignore_ascii_case("dmusic32.dll"))
    }) {
        Err("probe statically imports dmusic32".into())
    } else {
        Ok(())
    }
}
fn definition(s: &str, target: Target) -> Result<()> {
    let rows: Vec<_> = s
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with(';'))
        .collect();
    let expected = match target {
        Target::X64 => [
            "LIBRARY dmusic32.dll",
            "EXPORTS",
            "CreateCDirectMusicEmulatePort=DMUSIC32_CreateCDirectMusicEmulatePort @1",
            "EnumLegacyDevices=DMUSIC32_EnumLegacyDevices @2",
        ],
        Target::X86 => [
            "LIBRARY dmusic32.dll",
            "EXPORTS",
            "CreateCDirectMusicEmulatePort@12=DMUSIC32_CreateCDirectMusicEmulatePort@12 @1",
            "EnumLegacyDevices@8=DMUSIC32_EnumLegacyDevices@8 @2",
        ],
    };
    if rows != expected {
        return Err(format!("unexpected winebuild definition: {rows:?}"));
    }
    Ok(())
}
fn expected(target: Target) -> String {
    let mut s =
        String::from("loader repeat=1\nexports base=1 functions=2 names=2 exact=1 absent=9\n");
    s.push_str(if target == Target::X86 {
        "stack-control cdecl-delta=12\n"
    } else {
        "stack-control x64-not-applicable\n"
    });
    for which in 0..2 {
        for i in 0..10 {
            let error = if i % 2 == 0 { "12345678" } else { "87654321" };
            s.push_str(&format!(
                "call {which} {i} result=00000000 error={error} unchanged=1 stack=0\n"
            ));
        }
    }
    s.push_str("loader thread-attach-detach=1\nloader free-reload-free=1\n");
    s
}
const ENTRY_REASONS: [u32; 8] = [0, 1, 2, 3, 4, 0x7fffffff, 0x80000000, 0xffffffff];
fn expected_entry() -> String {
    let mut trace = String::new();
    for reason in ENTRY_REASONS {
        for hook in 0..2 {
            for reserved in 0..2 {
                trace.push_str(&format!("entry reason={reason:08x} hook={hook} reserved={reserved} result=1 calls={} module=1 stack=0 control=1 restored=1\n", u8::from(reason == 1)));
            }
        }
    }
    trace
}
fn verify_entry(trace: &str) -> Result<()> {
    if trace != expected_entry() {
        return Err(format!(
            "entry trace mismatch: expected 32 rows, got {}",
            trace.lines().count()
        ));
    }
    Ok(())
}
fn verify_trace(s: &str, target: Target) -> Result<()> {
    if s != expected(target) {
        return Err(format!(
            "trace mismatch: expected {} rows, got {}",
            expected(target).lines().count(),
            s.lines().count()
        ));
    }
    Ok(())
}
fn loaded(stderr: &str, expected: &str) -> Result<()> {
    let paths: Vec<_> = stderr
        .lines()
        .filter_map(|l| l.strip_prefix("loaded module: "))
        .collect();
    if paths.len() != 1
        || !paths[0].eq_ignore_ascii_case(expected)
        || stderr.to_ascii_lowercase().contains("probe failure:")
        || stderr.to_ascii_lowercase().contains("unhandled")
    {
        return Err(format!("loader proof failed: {paths:?}"));
    }
    Ok(())
}
fn windows_path(p: &Path) -> Result<String> {
    let s = p.to_str().ok_or("non-UTF8 path")?;
    if !p.is_absolute()
        || !s.is_ascii()
        || s.contains(['\\', '"', '\0', '\n', '\r', '\t'])
        || s.len() + 2 >= 240
    {
        return Err("unsafe Windows path".into());
    }
    Ok(format!("Z:{}", s.replace('/', "\\")))
}
struct Session<'a> {
    root: &'a Path,
    work: PathBuf,
    server: &'a OsStr,
    native: bool,
    active: bool,
}
impl Session<'_> {
    fn command(&self, exe: &OsStr, timeout: &str) -> Command {
        let mut c = bounded(self.root, &self.work, exe, timeout);
        c.env("WINESERVER", self.server)
            .env("WINEPREFIX", self.work.join("prefix"))
            .env("WINEARCH", "win64")
            .env("WINEDEBUG", "-all")
            .env(
                "WINEDLLOVERRIDES",
                if self.native {
                    "dmusic32=n"
                } else {
                    "dmusic32=b"
                },
            );
        c
    }
    fn finish(&mut self) -> Result<()> {
        self.active = false;
        let mut failures = Vec::new();
        for (arg, label) in [("-k", "shutdown-kill"), ("-w", "shutdown-wait")] {
            let r = logged(self.command(self.server, "20s").arg(arg), &self.work, label);
            match r {
                Ok(s) if s.success() || (arg == "-k" && s.code() == Some(1)) => (),
                other => failures.push(format!("{label}: {other:?}")),
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(failures.join("; "))
        }
    }
}
impl Drop for Session<'_> {
    fn drop(&mut self) {
        if self.active {
            if let Err(e) = self.finish() {
                eprintln!("cleanup: {e}");
            }
        }
    }
}
struct SessionOutput {
    trace: String,
    versions: version_resource::Versions,
}
fn session(
    root: &Path,
    artifacts: &Path,
    wine: &OsStr,
    server: &OsStr,
    target: Target,
    native: bool,
) -> Result<SessionOutput> {
    let work = artifacts.join(if native { "candidate" } else { "builtin" });
    fs::create_dir(&work).map_err(|e| e.to_string())?;
    prepare(&work)?;
    let dll = if native {
        let dest = work.join("dmusic32.dll");
        io::copy(
            &mut File::open(root.join(target.candidate()))
                .map_err(|e| format!("candidate missing: {e}"))?,
            &mut new_file(&dest).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        audit_pe(&dest, target)?;
        windows_path(&dest)?
    } else {
        target.builtin().to_string()
    };
    let mut s = Session {
        root,
        work,
        server,
        native,
        active: true,
    };
    let result = (|| -> Result<SessionOutput> {
        checked(
            s.command(wine, "100s")
                .env("WINEDLLOVERRIDES", "dmusic32=b")
                .args(["wineboot.exe", "--init"]),
            &s.work,
            "prefix-init",
        )?;
        let image = if native {
            s.work.join("dmusic32.dll")
        } else {
            s.work.join(target.prefix_file())
        };
        audit_pe(&image, target)?;
        let actual = fs::read(&image).map_err(|e| e.to_string())?;
        image_kind(&actual, native)?;
        if !native {
            let installed = fs::read(target.installed()).map_err(|e| e.to_string())?;
            if actual != installed {
                return Err("prefix builtin does not match installed Wine image".into());
            }
            write_new(
                &s.work.join("builtin-image-proof.txt"),
                format!("byte-identical to {}\n", target.installed()),
            )
            .map_err(|e| e.to_string())?;
        }
        checked(
            s.command(OsStr::new(target.objdump()), "10s")
                .arg("-p")
                .arg(&image),
            &s.work,
            "dll-pe",
        )?;
        let status = checked(
            s.command(wine, "90s")
                .arg(artifacts.join("probe.exe"))
                .arg(&dll),
            &s.work,
            "probe",
        );
        let trace = text(&s.work.join("probe.stdout"))?;
        write_new(&s.work.join("normalized.trace"), &trace).map_err(|e| e.to_string())?;
        status?;
        loaded(&text(&s.work.join("probe.stderr"))?, &dll)?;
        verify_trace(&trace, target)?;
        let mut entries = String::new();
        for reason in ENTRY_REASONS {
            for hook in 0..2 {
                for reserved in 0..2 {
                    let label = format!("entry-{reason:08x}-{hook}-{reserved}");
                    let status = checked(
                        s.command(wine, "30s")
                            .arg(artifacts.join("probe.exe"))
                            .arg("--entry")
                            .arg(&dll)
                            .arg(format!("{reason:08x}"))
                            .arg(hook.to_string())
                            .arg(reserved.to_string()),
                        &s.work,
                        &label,
                    );
                    entries.push_str(&text(&s.work.join(format!("{label}.stdout")))?);
                    status?;
                    loaded(&text(&s.work.join(format!("{label}.stderr")))?, &dll)?;
                }
            }
        }
        write_new(&s.work.join("entry.trace"), &entries).map_err(|e| e.to_string())?;
        verify_entry(&entries)?;
        let status = checked(
            s.command(wine, "30s")
                .arg(artifacts.join("probe.exe"))
                .arg("--version-resources")
                .arg(&dll),
            &s.work,
            "versions",
        );
        let resource_trace = text(&s.work.join("versions.stdout"))?;
        status?;
        loaded(&text(&s.work.join("versions.stderr"))?, &dll)?;
        let versions = version_resource::parse_trace(&resource_trace)?;
        write_new(&s.work.join("version-semantics.txt"), versions.describe())
            .map_err(|e| e.to_string())?;
        let control_path = windows_path(&artifacts.join("no-version-control.dll"))?;
        checked(
            s.command(wine, "30s")
                .arg(artifacts.join("probe.exe"))
                .arg("--version-resources")
                .arg(&control_path),
            &s.work,
            "versions-control",
        )?;
        loaded(
            &text(&s.work.join("versions-control.stderr"))?,
            &control_path,
        )?;
        let control_trace = text(&s.work.join("versions-control.stdout"))?;
        if control_trace != "versions count=0\n"
            || version_resource::parse_trace(&control_trace)?.count() != 0
        {
            return Err(
                "resource-less DLL negative control did not report zero RT_VERSION resources"
                    .into(),
            );
        }
        Ok(SessionOutput {
            trace: format!("{trace}{entries}"),
            versions,
        })
    })();
    let cleanup = s.finish();
    match (result, cleanup) {
        (Ok(t), Ok(())) => Ok(t),
        (a, b) => Err(format!(
            "probe={:?}; cleanup={:?}; {}",
            a.err(),
            b.err(),
            s.work.display()
        )),
    }
}
fn source_audit(root: &Path, work: &Path, target: Target, winebuild: &OsStr) -> Result<()> {
    write_new(&work.join("wine-pin.txt"), format!("{PIN}\n")).map_err(|e| e.to_string())?;
    for (index, (name, hash)) in SOURCES.iter().enumerate() {
        let file = root.join("target/wine").join(name);
        let label = format!("source-{index}");
        checked(
            bounded(root, work, OsStr::new("/usr/bin/sha256sum"), "10s").arg(&file),
            work,
            &label,
        )?;
        if text(&work.join(format!("{label}.stdout")))?
            .split_whitespace()
            .next()
            != Some(*hash)
        {
            return Err(format!("pinned source hash mismatch: {name}"));
        }
    }
    let default_entry = text(&root.join("target/wine/libs/winecrt0/dll_main.c"))?;
    if !default_entry.contains(
        "if (reason == DLL_PROCESS_ATTACH) DisableThreadLibraryCalls( inst );\n    return TRUE;",
    ) {
        return Err("unexpected Wine default loader entry".into());
    }
    let spec = root.join("target/wine/dlls/dmusic32/dmusic32.spec");
    if text(&spec)? != SPEC {
        return Err("spec mismatch".into());
    }
    checked(
        bounded(root, work, winebuild, "10s").arg("--version"),
        work,
        "winebuild-version",
    )?;
    if text(&work.join("winebuild-version.stdout"))?.trim_end() != "winebuild version 11.22" {
        return Err("wrong winebuild version".into());
    }
    checked(
        bounded(root, work, winebuild, "10s")
            .args(["--def", "-b", target.winebuild(), "-E"])
            .arg(spec),
        work,
        "wine-definition",
    )?;
    definition(&text(&work.join("wine-definition.stdout"))?, target)
}
#[test]
#[ignore = "requires explicit opt-in, pinned Wine 11.22 sources, bwrap, MinGW and native DLL builder"]
fn native_dmusic32_matches_wine_builtin() -> Result<()> {
    if env::var_os("MPF_DMUSIC32_RUNTIME_LIVE").as_deref() != Some(OsStr::new("1")) {
        return Err("set MPF_DMUSIC32_RUNTIME_LIVE=1".into());
    }
    let options = Options::parse(
        env::var_os("MPF_DMUSIC32_RUNTIME_TARGET").as_deref(),
        env::var_os("MPF_DMUSIC32_RUNTIME_BUILD_STD").as_deref(),
    )?;
    let root = root()?;
    let parent = artifact_parent(&root)?;
    let work = parent.join(format!(
        "{}-{}",
        options.target.triple(),
        std::process::id()
    ));
    fs::create_dir(&work).map_err(|e| e.to_string())?;
    prepare(&work)?;
    eprintln!("{} artifacts: {}", options.target.triple(), work.display());
    write_new(&work.join("expected.trace"), expected(options.target)).map_err(|e| e.to_string())?;
    write_new(&work.join("entry-expected.trace"), expected_entry()).map_err(|e| e.to_string())?;
    write_new(
        &work.join("version-control-expected.trace"),
        "versions count=0\n",
    )
    .map_err(|e| e.to_string())?;
    checked(
        &mut bounded(&root, &work, OsStr::new("/bin/true"), "10s"),
        &work,
        "confinement-check",
    )
    .map_err(|e| format!("mandatory bwrap unavailable: {e}"))?;
    let wine = tool("MPF_WINE", "/usr/bin/wine");
    let server = tool("MPF_WINESERVER", "/usr/bin/wineserver");
    let winebuild = tool("MPF_WINEBUILD", "/usr/bin/winebuild");
    let cargo = PathBuf::from(tool("MPF_CARGO", option_env!("CARGO").unwrap_or("cargo")));
    checked(
        bounded(&root, &work, &wine, "10s").arg("--version"),
        &work,
        "wine-version",
    )?;
    if text(&work.join("wine-version.stdout"))?.trim_end() != "wine-11.22" {
        return Err("expected wine-11.22".into());
    }
    source_audit(&root, &work, options.target, &winebuild)?;
    checked(
        bounded(&root, &work, OsStr::new(options.target.gcc()), "30s")
            .args([
                "-std=c11",
                "-Wall",
                "-Wextra",
                "-Werror",
                "-Wshadow",
                "-Wstrict-prototypes",
                "-Wmissing-prototypes",
            ])
            .arg(root.join("crates/mpf-dmusic32-runtime/tests/data/dmusic32-runtime-oracle.c"))
            .arg("-o")
            .arg(work.join("probe.exe")),
        &work,
        "compile",
    )?;
    audit_pe(&work.join("probe.exe"), options.target)?;
    checked(
        bounded(&root, &work, OsStr::new(options.target.gcc()), "30s")
            .args([
                "-std=c11",
                "-Wall",
                "-Wextra",
                "-Werror",
                "-Wstrict-prototypes",
                "-Wmissing-prototypes",
                "-shared",
                "-nostdlib",
                "-Wl,--entry,0",
            ])
            .arg(root.join("crates/mpf-dmusic32-runtime/tests/data/no-version-control.c"))
            .arg("-o")
            .arg(work.join("no-version-control.dll")),
        &work,
        "compile-control",
    )?;
    audit_pe(&work.join("no-version-control.dll"), options.target)?;
    checked(
        bounded(&root, &work, OsStr::new(options.target.objdump()), "10s")
            .arg("-p")
            .arg(work.join("probe.exe")),
        &work,
        "probe-pe",
    )?;
    no_import(&text(&work.join("probe-pe.stdout"))?)?;
    // Build failure never hides the independent builtin result. Never reuse a stale DLL.
    let built = checked(&mut build(&root, &work, &cargo, options)?, &work, "build");
    let builtin = session(&root, &work, &wine, &server, options.target, false);
    let candidate = if built.is_ok() {
        session(&root, &work, &wine, &server, options.target, true)
    } else {
        Err("candidate build failed; stale artifact not used".into())
    };
    if builtin.is_ok() {
        write_new(
            &work.join("version-expected.trace"),
            text(&work.join("builtin/versions.stdout"))?,
        )
        .map_err(|e| e.to_string())?;
    }
    let a = format!(
        "{}{}",
        text(&work.join("builtin/normalized.trace")).unwrap_or_default(),
        text(&work.join("builtin/entry.trace")).unwrap_or_default()
    );
    let b = format!(
        "{}{}",
        text(&work.join("candidate/normalized.trace")).unwrap_or_default(),
        text(&work.join("candidate/entry.trace")).unwrap_or_default()
    );
    write_new(
        &work.join("comparison.txt"),
        format!("builtin:\n{a}candidate:\n{b}"),
    )
    .map_err(|e| e.to_string())?;
    if let (Ok(a), Ok(b), Ok(())) = (&builtin, &candidate, &built) {
        if a.trace != b.trace {
            return Err("individually validated traces differ".into());
        }
        let version_comparison = version_resource::compare(&a.versions, &b.versions);
        let report = match &version_comparison {
            Ok(()) => format!(
                "resources={} names-languages=equal semantics=equal bytes=equal\n",
                a.versions.count()
            ),
            Err(error) => format!("resource comparison failed: {error}\n"),
        };
        write_new(&work.join("version-comparison.txt"), report).map_err(|e| e.to_string())?;
        version_comparison.map_err(|error| format!("{error}; artifacts: {}", work.display()))?;
        eprintln!("{}: 25 baseline and 32 isolated loader-entry rows per DLL; {} dynamic RT_VERSION resource(s) matched semantically and byte-for-byte, missing-resource control passed; exact paths, PE, hook restoration and cleanup verified", options.target.triple(), a.versions.count());
        Ok(())
    } else {
        Err(format!(
            "build={:?}; builtin={:?}; candidate={:?}; artifacts={}",
            built.err(),
            builtin.err(),
            candidate.err(),
            work.display()
        ))
    }
}

#[test]
fn options_and_builder_are_architecture_specific() {
    let root = Path::new("/repo");
    let work = root.join("target/work");
    let cargo = Path::new("/tool/bin/cargo");
    let a = Options::parse(None, None).unwrap();
    assert_eq!(a.target, Target::X64);
    let b = Options::parse(
        Some(OsStr::new("i686-pc-windows-gnu")),
        Some(OsStr::new("1")),
    )
    .unwrap();
    assert!(Options::parse(None, Some(OsStr::new("1"))).is_err());
    assert!(Options::parse(Some(OsStr::new("x86")), None).is_err());
    assert!(Options::parse(None, Some(OsStr::new("0"))).is_err());
    let args = |o| {
        build(root, &work, cargo, o)
            .unwrap()
            .get_args()
            .map(|s| s.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
    };
    let x = args(a);
    assert!(x.ends_with(&["xtask", "--", "dmusic32-dll"].map(String::from)));
    let x = args(b);
    assert!(x.ends_with(
        &[
            "dmusic32-dll",
            "--target",
            "i686-pc-windows-gnu",
            "--build-std"
        ]
        .map(String::from)
    ));
    assert!(build(root, &work, Path::new("cargo"), a).is_err());
}
#[test]
fn independent_expected_traces_reject_missing_duplicate_or_modified_rows() {
    for target in [Target::X64, Target::X86] {
        let trace = expected(target);
        assert_eq!(trace.lines().count(), 25);
        verify_trace(&trace, target).unwrap();
        assert!(verify_trace(&trace.replace("error=12345678", "error=00000000"), target).is_err());
        assert!(verify_trace(&trace.replace("stack=0", "stack=8"), target).is_err());
        assert!(verify_trace(&format!("{trace}extra\n"), target).is_err());
        assert!(verify_trace(trace.trim_end(), target).is_err());
    }
}
#[test]
fn entry_expectations_require_every_reason_hook_result_and_restoration() {
    let trace = expected_entry();
    assert_eq!(trace.lines().count(), 32);
    verify_entry(&trace).unwrap();
    assert_eq!(
        trace
            .lines()
            .filter(|line| line.contains("calls=1"))
            .count(),
        4
    );
    for (from, to) in [
        ("calls=1", "calls=0"),
        ("calls=0", "calls=1"),
        ("module=1", "module=0"),
        ("result=1", "result=0"),
        ("stack=0", "stack=12"),
        ("control=1", "control=0"),
        ("restored=1", "restored=0"),
        ("reserved=0", "reserved=1"),
    ] {
        assert!(
            verify_entry(&trace.replacen(from, to, 1)).is_err(),
            "{from}"
        );
    }
    for reason in ENTRY_REASONS {
        for hook in 0..2 {
            for reserved in 0..2 {
                assert_eq!(
                    trace
                        .lines()
                        .filter(|line| line.starts_with(&format!(
                            "entry reason={reason:08x} hook={hook} reserved={reserved} "
                        )))
                        .count(),
                    1
                );
            }
        }
    }
    assert!(verify_entry(&trace.replace("hook=1", "hook=0")).is_err());
    assert!(verify_entry(&trace.lines().skip(1).collect::<Vec<_>>().join("\n")).is_err());
}

#[test]
fn definitions_require_exact_stdcall_aliases_and_ordinals() {
    let x = "LIBRARY dmusic32.dll\nEXPORTS\nCreateCDirectMusicEmulatePort@12=DMUSIC32_CreateCDirectMusicEmulatePort@12 @1\nEnumLegacyDevices@8=DMUSIC32_EnumLegacyDevices@8 @2\n";
    definition(x, Target::X86).unwrap();
    assert!(definition(x, Target::X64).is_err());
    assert!(definition(&x.replace("@8", "@12"), Target::X86).is_err());
    assert!(definition(&x.replace("@2", "@3"), Target::X86).is_err());
}
#[test]
fn pe_import_and_path_audits_fail_closed() {
    let mut image = vec![0u8; 128];
    image[..2].copy_from_slice(b"MZ");
    image[0x3c] = 64;
    image[64..68].copy_from_slice(b"PE\0\0");
    image[68..70].copy_from_slice(&0x8664u16.to_le_bytes());
    image[84..86].copy_from_slice(&2u16.to_le_bytes());
    image[88..90].copy_from_slice(&0x20bu16.to_le_bytes());
    pe(&image, Target::X64).unwrap();
    assert!(pe(&image, Target::X86).is_err());
    assert!(pe(&image[..70], Target::X64).is_err());
    image_kind(&image, true).unwrap();
    assert!(image_kind(&image, false).is_err());
    image[0x40..0x50].copy_from_slice(b"Wine builtin DLL");
    image_kind(&image, false).unwrap();
    assert!(image_kind(&image, true).is_err());
    no_import("DLL Name: kernel32.dll\n").unwrap();
    assert!(no_import(" DLL Name: DMusic32.DLL\n").is_err());
    assert_eq!(
        windows_path(Path::new("/repo/target/a.dll")).unwrap(),
        "Z:\\repo\\target\\a.dll"
    );
    assert!(windows_path(Path::new("relative")).is_err());
    assert!(windows_path(Path::new("/bad\\path")).is_err());
    loaded(
        "loaded module: C:\\windows\\system32\\dmusic32.dll\n",
        "c:\\WINDOWS\\system32\\dmusic32.dll",
    )
    .unwrap();
    assert!(loaded("loaded module: wrong\n", "right").is_err());
    assert!(loaded("loaded module: x\nloaded module: x\n", "x").is_err());
}
#[test]
fn commands_use_only_target_writable_clear_environment_and_cleanup_policy() {
    let root = Path::new("/repo");
    let work = root.join("target/work");
    let s = Session {
        root,
        work,
        server: OsStr::new("/usr/bin/wineserver"),
        native: true,
        active: false,
    };
    let c = s.command(OsStr::new("/usr/bin/wine"), "90s");
    let args: Vec<_> = c.get_args().collect();
    assert_eq!(c.get_program(), "/usr/bin/timeout");
    assert!(args
        .windows(3)
        .any(|x| x == ["--bind", "/repo/target", "/repo/target"]));
    assert!(!args.windows(3).any(|x| x == ["--bind", "/repo", "/repo"]));
    for x in [
        ["--bind", "/repo/target/work/tmp", "/tmp"],
        ["--bind", "/repo/target/work/dev/shm", "/dev/shm"],
        ["--ro-bind", "/repo/target/work/run", "/run"],
    ] {
        assert!(args.windows(3).any(|a| a == x));
    }
    let vars: Vec<_> = c.get_envs().collect();
    for (k, v) in [
        ("PWD", "/repo"),
        ("WINEDLLOVERRIDES", "dmusic32=n"),
        ("WINEARCH", "win64"),
        ("WINEPREFIX", "/repo/target/work/prefix"),
    ] {
        assert!(vars.contains(&(OsStr::new(k), Some(OsStr::new(v)))));
    }
    assert!(format!("{c:?}").contains("env -i"));
    assert!(!vars.iter().any(|(k, _)| *k == "LD_PRELOAD"));
    let kill = s.command(s.server, "20s");
    assert_eq!(
        &args[2..args.len() - 1],
        &kill.get_args().collect::<Vec<_>>()[2..args.len() - 1]
    );
}

#[test]
fn actual_bubblewrap_mounts_environment_and_network_are_isolated() {
    use std::os::unix::fs::MetadataExt;
    if let Some(work) = env::var_os("DMUSIC32_SANDBOX_CHILD") {
        let work = PathBuf::from(work);
        let mounts = fs::read_to_string("/proc/self/mountinfo").unwrap();
        for path in ["/", "/run", "/dev"] {
            let mount = mounts
                .lines()
                .map(|line| line.split_whitespace().collect::<Vec<_>>())
                .filter(|fields| Path::new(path).starts_with(fields[4]))
                .max_by_key(|fields| fields[4].len())
                .unwrap();
            assert!(
                mount[5].split(',').any(|flag| flag == "ro"),
                "{path}: {mount:?}"
            );
        }
        let run = fs::metadata("/run").unwrap();
        let backing = fs::metadata(work.join("run")).unwrap();
        assert_eq!((run.dev(), run.ino()), (backing.dev(), backing.ino()));
        assert!(fs::read_dir("/run").unwrap().next().is_none());
        for (visible, backing) in [
            ("/tmp/isolation-proof", work.join("tmp/isolation-proof")),
            (
                "/dev/shm/isolation-proof",
                work.join("dev/shm/isolation-proof"),
            ),
        ] {
            write_new(Path::new(visible), b"target-backed").unwrap();
            let a = fs::metadata(visible).unwrap();
            let b = fs::metadata(backing).unwrap();
            assert_eq!((a.dev(), a.ino()), (b.dev(), b.ino()));
        }
        assert_eq!(
            env::var_os("PWD"),
            Some(env::current_dir().unwrap().into_os_string())
        );
        for key in [
            "LD_PRELOAD",
            "LD_AUDIT",
            "LD_LIBRARY_PATH",
            "DISPLAY",
            "DBUS_SESSION_BUS_ADDRESS",
        ] {
            assert!(env::var_os(key).is_none(), "inherited {key}");
        }
        assert_ne!(
            fs::read_link("/proc/self/ns/net").unwrap(),
            PathBuf::from(env::var_os("DMUSIC32_HOST_NETNS").unwrap())
        );
        return;
    }
    let root = root().unwrap();
    let parent = artifact_parent(&root).unwrap();
    let work = parent.join(format!("confinement-{}", std::process::id()));
    fs::create_dir(&work).unwrap();
    prepare(&work).unwrap();
    checked(
        bounded(&root, &work, env::current_exe().unwrap().as_os_str(), "10s")
            .args([
                "--exact",
                "actual_bubblewrap_mounts_environment_and_network_are_isolated",
                "--nocapture",
            ])
            .env("DMUSIC32_SANDBOX_CHILD", &work)
            .env(
                "DMUSIC32_HOST_NETNS",
                fs::read_link("/proc/self/ns/net").unwrap(),
            ),
        &work,
        "sandbox-proof",
    )
    .unwrap();
    assert_eq!(
        fs::read(work.join("tmp/isolation-proof")).unwrap(),
        b"target-backed"
    );
    assert_eq!(
        fs::read(work.join("dev/shm/isolation-proof")).unwrap(),
        b"target-backed"
    );
}
