//! Sandboxed Wine 11.22 dsrole differential oracle; see tests/README.md.
#![cfg(target_os = "linux")]

#[path = "data/diagnostics.rs"]
mod diagnostics;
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
            Self::X64 => "target/dsrole-runtime/dsrole.dll",
            Self::X86 => "target/dsrole-runtime/i686/dsrole.dll",
        }
    }
    fn builtin(self) -> &'static str {
        match self {
            Self::X64 => "C:\\windows\\system32\\dsrole.dll",
            Self::X86 => "C:\\windows\\syswow64\\dsrole.dll",
        }
    }
    fn prefix_file(self) -> &'static str {
        match self {
            Self::X64 => "prefix/drive_c/windows/system32/dsrole.dll",
            Self::X86 => "prefix/drive_c/windows/syswow64/dsrole.dll",
        }
    }
    fn installed(self) -> &'static str {
        match self {
            Self::X64 => "/usr/lib/wine/x86_64-windows/dsrole.dll",
            Self::X86 => "/usr/lib/wine/i386-windows/dsrole.dll",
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
    for part in ["target", "dsrole-runtime-live-oracle"] {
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
        "dsrole-dll",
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
            .is_some_and(|(a, b)| a == "DLL Name" && b.trim().eq_ignore_ascii_case("dsrole.dll"))
    }) {
        Err("probe statically imports dsrole".into())
    } else {
        Ok(())
    }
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
                if self.native { "dsrole=n" } else { "dsrole=b" },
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
include!("data/live.rs");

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
    assert!(x.ends_with(&["xtask", "--", "dsrole-dll"].map(String::from)));
    let x = args(b);
    assert!(x.ends_with(
        &[
            "dsrole-dll",
            "--target",
            "i686-pc-windows-gnu",
            "--build-std"
        ]
        .map(String::from)
    ));
    assert!(build(root, &work, Path::new("cargo"), a).is_err());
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
    assert!(no_import(" DLL Name: DSROLE.DLL\n").is_err());
    assert_eq!(
        windows_path(Path::new("/repo/target/a.dll")).unwrap(),
        "Z:\\repo\\target\\a.dll"
    );
    assert!(windows_path(Path::new("relative")).is_err());
    assert!(windows_path(Path::new("/bad\\path")).is_err());
    loaded(
        "loaded module: C:\\windows\\system32\\dsrole.dll\n",
        "c:\\WINDOWS\\system32\\dsrole.dll",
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
        ("WINEDLLOVERRIDES", "dsrole=n"),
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
    if let Some(work) = env::var_os("DSROLE_SANDBOX_CHILD") {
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
            PathBuf::from(env::var_os("DSROLE_HOST_NETNS").unwrap())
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
            .env("DSROLE_SANDBOX_CHILD", &work)
            .env(
                "DSROLE_HOST_NETNS",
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
