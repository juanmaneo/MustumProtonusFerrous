use super::*;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, ExitStatus, Stdio};

pub fn write_new(path: &Path, bytes: impl AsRef<[u8]>) -> Result<()> {
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .and_then(|mut f| f.write_all(bytes.as_ref()))
        .map_err(|e| format!("{}: {e}", path.display()))
}
pub fn fresh(root: &Path, label: &str) -> Result<PathBuf> {
    fresh_under(root, "vga-runtime-live-oracle", label)
}
#[allow(dead_code)] // Shared entry point; VGA deliberately keeps the original default.
pub fn fresh_in(root: &Path, work_parent: &str, label: &str) -> Result<PathBuf> {
    for name in [work_parent, label] {
        if name.is_empty()
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err("work parent and label must be single safe path components".into());
        }
    }
    fresh_under(root, work_parent, label)
}
fn fresh_under(root: &Path, work_parent: &str, label: &str) -> Result<PathBuf> {
    let mut parent = root.to_path_buf();
    for name in ["target", work_parent] {
        parent.push(name);
        match fs::create_dir(&parent) {
            Ok(()) => (),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
            Err(e) => return Err(e.to_string()),
        }
        if parent.canonicalize().map_err(|e| e.to_string())? != parent || !parent.is_dir() {
            return Err(format!("unsafe target directory {}", parent.display()));
        }
    }
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let work = parent.join(format!("{label}-{}-{nonce}", std::process::id()));
    fs::create_dir(&work).map_err(|e| e.to_string())?;
    prepare(&work)?;
    Ok(work)
}
pub fn prepare(work: &Path) -> Result<()> {
    for d in ["home", "tmp", "xdg", "run", "dev", "dev/shm"] {
        fs::create_dir(work.join(d)).map_err(|e| e.to_string())?;
    }
    write_new(&work.join("dev/null"), b"")?;
    fs::set_permissions(work.join("xdg"), fs::Permissions::from_mode(0o700))
        .map_err(|e| e.to_string())
}
// All commands, including Wine version, init, kill and wait, share this confinement.
pub fn bounded(root: &Path, work: &Path, program: &OsStr, duration: &str) -> Command {
    confined(root, work, program, duration, false, &[])
}
// Same confinement plus read-only binds of in-target files over host paths
// (e.g. a candidate over an installed Wine file). Never writable.
pub fn bounded_with(
    root: &Path,
    work: &Path,
    program: &OsStr,
    duration: &str,
    overlays: &[(PathBuf, PathBuf)],
) -> Command {
    confined(root, work, program, duration, false, overlays)
}
// Only the builder may create its own nested user namespace. This is an explicit
// call-site capability, never an environment-controlled weakening of Wine runs.
pub fn bounded_build(root: &Path, work: &Path, program: &OsStr, duration: &str) -> Command {
    confined(root, work, program, duration, true, &[])
}
fn confined(
    root: &Path,
    work: &Path,
    program: &OsStr,
    duration: &str,
    nested_build: bool,
    overlays: &[(PathBuf, PathBuf)],
) -> Command {
    let no_parent = |p: &Path| !p.components().any(|c| c == std::path::Component::ParentDir);
    assert!(root.is_absolute() && work.starts_with(root.join("target")) && no_parent(work));
    for (source, destination) in overlays {
        assert!(
            source.starts_with(root.join("target"))
                && no_parent(source)
                && destination.is_absolute()
                && no_parent(destination)
                && !destination.starts_with(root.join("target"))
        );
    }
    let mut c = Command::new("/usr/bin/timeout");
    c.args([
        "--kill-after=3s",
        duration,
        "/usr/bin/bwrap",
        "--die-with-parent",
        "--unshare-user",
    ]);
    if !nested_build {
        c.arg("--disable-userns");
    }
    if nested_build {
        // A fresh PID namespace permits a real procfs mount rather than bwrap's
        // read-only /proc bind fallback, which would still prohibit uid_map writes.
        c.arg("--unshare-pid");
    }
    c.args([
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
    .arg("/dev/shm");
    for (source, destination) in overlays {
        c.arg("--ro-bind").arg(source).arg(destination);
    }
    // Mount after the read-only host bind; reversing the order hides procfs.
    if nested_build {
        c.args(["--proc", "/proc"]);
    }
    c.arg("--chdir")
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
    for key in ["TMPDIR", "TMP", "TEMP"] {
        c.env(key, work.join("tmp"));
    }
    for key in [
        "XDG_CONFIG_HOME",
        "XDG_CACHE_HOME",
        "XDG_DATA_HOME",
        "XDG_STATE_HOME",
        "XDG_RUNTIME_DIR",
        "XDG_CONFIG_DIRS",
        "XDG_DATA_DIRS",
    ] {
        c.env(key, work.join("xdg"));
    }
    c
}
pub fn logged(c: &mut Command, work: &Path, label: &str) -> Result<ExitStatus> {
    let p = work.join(label);
    write_new(&p.with_extension("invocation.txt"), format!("{c:?}\n"))?;
    let out = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(p.with_extension("stdout"))
        .map_err(|e| e.to_string())?;
    let err = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(p.with_extension("stderr"))
        .map_err(|e| e.to_string())?;
    let status = c
        .stdout(out)
        .stderr(err)
        .status()
        .map_err(|e| format!("{label}: {e}"))?;
    write_new(&p.with_extension("status"), format!("{status}\n"))?;
    Ok(status)
}
pub fn checked(c: &mut Command, work: &Path, label: &str) -> Result<()> {
    let status = logged(c, work, label)?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{label}: {status}; logs in {}", work.display()))
    }
}
// Unlike normal command logging, cleanup must execute even when every artifact
// open fails. Null streams are safe fallbacks; logging errors still fail the run.
fn cleanup_logged(c: &mut Command, work: &Path, label: &str) -> (Result<ExitStatus>, Vec<String>) {
    let p = work.join(label);
    let mut errors = Vec::new();
    if let Err(e) = write_new(&p.with_extension("invocation.txt"), format!("{c:?}\n")) {
        errors.push(e);
    }
    fn stream(path: PathBuf, errors: &mut Vec<String>) -> Stdio {
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => Stdio::from(file),
            Err(e) => {
                errors.push(format!("{}: {e}", path.display()));
                Stdio::null()
            }
        }
    }
    c.stdout(stream(p.with_extension("stdout"), &mut errors))
        .stderr(stream(p.with_extension("stderr"), &mut errors));
    let status = c.status().map_err(|e| format!("{label} execution: {e}"));
    let observation = match &status {
        Ok(s) => format!("{s}\n"),
        Err(e) => format!("{e}\n"),
    };
    if let Err(e) = write_new(&p.with_extension("status"), &observation) {
        errors.push(format!("{e}; executed {label}: {}", observation.trim_end()));
    }
    (status, errors)
}
pub struct Session<'a> {
    pub root: &'a Path,
    pub work: PathBuf,
    pub active: bool,
    pub native: bool,
    pub server: &'a str,
    /// Read-only in-target files bound over host paths for every command.
    pub overlays: Vec<(PathBuf, PathBuf)>,
    module: &'a str,
    shutdowns: usize,
}
impl<'a> Session<'a> {
    pub fn new(root: &'a Path, work: PathBuf) -> Self {
        Self::named(root, work, "vga")
    }
    pub fn named(root: &'a Path, work: PathBuf, module: &'a str) -> Self {
        assert!(
            !module.is_empty()
                && module
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        );
        Self {
            root,
            work,
            active: true,
            native: true,
            server: "/usr/bin/wineserver",
            overlays: Vec::new(),
            module,
            shutdowns: 0,
        }
    }
    pub fn command(&self, program: &str, duration: &str) -> Command {
        let mut c = bounded_with(
            self.root,
            &self.work,
            OsStr::new(program),
            duration,
            &self.overlays,
        );
        c.env("WINESERVER", self.server)
            .env("WINEPREFIX", self.work.join("prefix"))
            .env("WINEARCH", "win64")
            .env("WINEDEBUG", "-all")
            // Candidate loading is native-only. The marked reference requires b;
            // its absolute prefix path and installed byte identity are checked separately.
            .env(
                "WINEDLLOVERRIDES",
                format!("{}={}", self.module, if self.native { "n" } else { "b" }),
            );
        c
    }
    pub fn finish(&mut self) -> Result<()> {
        let mut errors = Vec::new();
        let prefix = if self.shutdowns == 0 {
            "shutdown".to_owned()
        } else {
            format!("shutdown-{}", self.shutdowns)
        };
        self.shutdowns += 1;
        // Never short-circuit: WAIT is mandatory even when KILL fails.
        for (arg, suffix) in [("-k", "kill"), ("-w", "wait")] {
            let label = format!("{prefix}-{suffix}");
            let (status, logging_errors) = cleanup_logged(
                self.command(self.server, "20s").arg(arg),
                &self.work,
                &label,
            );
            errors.extend(logging_errors);
            match status {
                Ok(s) if s.success() || (arg == "-k" && s.code() == Some(1)) => (),
                other => errors.push(format!("{label}: {other:?}")),
            }
        }
        self.active = false;
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }
}
impl Drop for Session<'_> {
    fn drop(&mut self) {
        if self.active {
            if let Err(e) = self.finish() {
                eprintln!("cleanup failed: {e}; {}", self.work.display());
            }
        }
    }
}
