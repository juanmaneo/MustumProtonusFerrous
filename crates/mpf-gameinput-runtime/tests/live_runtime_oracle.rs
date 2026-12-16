#![cfg(target_os = "linux")]

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};

type Result<T> = std::result::Result<T, String>;
const PIN: &str = "9f8c4ae4d35c7ff4153267aba9618c026f5f5583";
const SPEC: &str = "@ stdcall GameInputCreate(ptr)\n@ stdcall -private DllCanUnloadNow()\n@ stdcall -private DllGetClassObject(ptr ptr ptr)\n";
const SOURCES: [(&str, &str); 6] = [
    (
        "dlls/gameinput/gameinput.spec",
        "9117f42884432d9aad4b86284270ef3bf420a1eb51011ee1f5c738413d6fe3da",
    ),
    (
        "dlls/gameinput/gameinput.c",
        "288b5d48bebf7b350261ede3a9ea95857467cae41d49a6e8e4673098a67c079c",
    ),
    (
        "dlls/gameinput/Makefile.in",
        "d47e1e8830845556453441fea7338dce79791bf0f0b4356f0937e1ebfaac225e",
    ),
    (
        "libs/winecrt0/dll_main.c",
        "19a371c2dad3b98b8fd3b1a570192be1a308d92b261794a3f52e948b09504ea9",
    ),
    (
        "libs/winecrt0/dll_canunload.c",
        "14fe40c35da82cc051d9759c3575ebaf64244ebb54a92904302ad77f116856e4",
    ),
    (
        "libs/winecrt0/Makefile.in",
        "4f28de57036d0646ceaee4e6577daefd0e1d91e2027aff274fb1c2bedcf6dd78",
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
            Self::X64 => "target/gameinput-runtime/gameinput.dll",
            Self::X86 => "target/gameinput-runtime/i686/gameinput.dll",
        }
    }
    fn builtin(self) -> &'static str {
        match self {
            Self::X64 => "C:\\windows\\system32\\gameinput.dll",
            Self::X86 => "C:\\windows\\syswow64\\gameinput.dll",
        }
    }
    fn prefix_file(self) -> &'static str {
        match self {
            Self::X64 => "prefix/drive_c/windows/system32/gameinput.dll",
            Self::X86 => "prefix/drive_c/windows/syswow64/gameinput.dll",
        }
    }
    fn installed(self) -> &'static str {
        match self {
            Self::X64 => "/usr/lib/wine/x86_64-windows/gameinput.dll",
            Self::X86 => "/usr/lib/wine/i386-windows/gameinput.dll",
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
    for part in ["target", "gameinput-runtime-live-oracle"] {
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
        "gameinput-dll",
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
            .is_some_and(|(a, b)| a == "DLL Name" && b.trim().eq_ignore_ascii_case("gameinput.dll"))
    }) {
        Err("probe statically imports gameinput".into())
    } else {
        Ok(())
    }
}
fn native_definition(s: &str, target: Target) -> Result<()> {
    let rows: Vec<_> = s
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with(';'))
        .collect();
    let expected = match target {
        Target::X64 => [
            "LIBRARY gameinput.dll",
            "EXPORTS",
            "GameInputCreate=mpf_GameInputCreate @1",
            "DllCanUnloadNow=mpf_DllCanUnloadNow @2 PRIVATE",
            "DllGetClassObject=mpf_DllGetClassObject @3 PRIVATE",
        ],
        Target::X86 => [
            "LIBRARY gameinput.dll",
            "EXPORTS",
            "GameInputCreate=mpf_GameInputCreate@4 @1",
            "DllCanUnloadNow=mpf_DllCanUnloadNow@0 @2 PRIVATE",
            "DllGetClassObject=mpf_DllGetClassObject@12 @3 PRIVATE",
        ],
    };
    if rows != expected {
        return Err(format!("unexpected native definition: {rows:?}"));
    }
    Ok(())
}
fn definition(s: &str, target: Target) -> Result<()> {
    let rows: Vec<_> = s
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with(';'))
        .collect();
    let expected = match target {
        Target::X64 => [
            "LIBRARY gameinput.dll",
            "EXPORTS",
            "GameInputCreate @1",
            "DllCanUnloadNow @2 PRIVATE",
            "DllGetClassObject @3 PRIVATE",
        ],
        Target::X86 => [
            "LIBRARY gameinput.dll",
            "EXPORTS",
            "GameInputCreate@4 @1",
            "DllCanUnloadNow@0 @2 PRIVATE",
            "DllGetClassObject@12 @3 PRIVATE",
        ],
    };
    if rows != expected {
        return Err(format!("unexpected winebuild definition: {rows:?}"));
    }
    Ok(())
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
                    "gameinput=n"
                } else {
                    "gameinput=b"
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
    if !text(&root.join("target/wine/libs/winecrt0/dll_canunload.c"))?.contains("return S_FALSE;") {
        return Err("unexpected winecrt0 unload default".into());
    }
    let spec = root.join("target/wine/dlls/gameinput/gameinput.spec");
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
    definition(&text(&work.join("wine-definition.stdout"))?, target)?;
    for (target, file) in [
        (Target::X64, "gameinput.def"),
        (Target::X86, "gameinput-i686.def"),
    ] {
        let contents = text(&root.join("crates/mpf-gameinput-runtime").join(file))?;
        native_definition(&contents, target)?;
        write_new(&work.join(format!("native-{file}.txt")), contents).map_err(|e| e.to_string())?;
    }
    Ok(())
}

include!("data/live.rs");
include!("data/logging.rs");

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
        ("WINEDLLOVERRIDES", "gameinput=n"),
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
    if let Some(work) = env::var_os("GAMEINPUT_SANDBOX_CHILD") {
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
            PathBuf::from(env::var_os("GAMEINPUT_HOST_NETNS").unwrap())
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
            .env("GAMEINPUT_SANDBOX_CHILD", &work)
            .env(
                "GAMEINPUT_HOST_NETNS",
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
