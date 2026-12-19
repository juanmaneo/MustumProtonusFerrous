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
    fresh_under(root, "d3dim-oracle-work", label)
}
#[allow(dead_code)] // Shared entry point; d3dim always names its evidence directory.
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
    for d in [
        "home",
        "home/xdg",
        "home/cargo",
        "tmp",
        "tmp/run",
        "prefix",
        "run",
        "dev",
        "dev/shm",
        "build-output",
    ] {
        fs::create_dir(work.join(d)).map_err(|e| e.to_string())?;
    }
    write_new(&work.join("dev/null"), b"")?;
    for d in ["home/xdg", "tmp/run"] {
        fs::set_permissions(work.join(d), fs::Permissions::from_mode(0o700))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Confinement {
    Tools,
    Lane,
    Build,
}

// Trusted setup tools may write their dedicated output directory. Tested Wine
// lanes use bounded_with below and never receive this capability.
pub fn bounded(root: &Path, work: &Path, program: &OsStr, duration: &str) -> Command {
    confined(root, work, program, duration, Confinement::Tools, &[])
}
// Wine lanes receive only dedicated prefix/home/tmp writes. Every overlay is a
// read-only bind, including a same-path bind protecting an in-prefix candidate.
pub fn bounded_with(
    root: &Path,
    work: &Path,
    program: &OsStr,
    duration: &str,
    overlays: &[(PathBuf, PathBuf)],
) -> Command {
    confined(root, work, program, duration, Confinement::Lane, overlays)
}
// The builder gets a separate /tmp/build root and a dedicated output mount. The real
// repository and its target directory remain read-only at their original paths.
pub fn bounded_build(root: &Path, work: &Path, program: &OsStr, duration: &str) -> Command {
    confined(root, work, program, duration, Confinement::Build, &[])
}
fn confined(
    root: &Path,
    work: &Path,
    program: &OsStr,
    duration: &str,
    mode: Confinement,
    overlays: &[(PathBuf, PathBuf)],
) -> Command {
    let no_parent = |p: &Path| !p.components().any(|c| c == std::path::Component::ParentDir);
    let target = root.join("target");
    assert!(root.is_absolute() && work.starts_with(&target) && no_parent(work));
    for (source, destination) in overlays {
        assert!(
            source.starts_with(&target)
                && no_parent(source)
                && destination.is_absolute()
                && no_parent(destination)
                && (destination == source || !destination.starts_with(&target))
        );
    }
    let nested_build = mode == Confinement::Build;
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
    } else {
        // A fresh PID namespace permits a real procfs mount rather than bwrap's
        // read-only /proc bind fallback, which would still prohibit uid_map writes.
        c.arg("--unshare-pid");
    }
    c.args(["--unshare-net", "--cap-drop", "ALL", "--ro-bind", "/", "/"])
        .arg("--ro-bind")
        .arg(root)
        .arg(root)
        .arg("--ro-bind")
        .arg(&target)
        .arg(&target);

    for directory in ["prefix", "home", "tmp"] {
        c.arg("--bind")
            .arg(work.join(directory))
            .arg(work.join(directory));
    }
    c.arg("--bind").arg(work.join("tmp")).arg("/tmp");
    if mode != Confinement::Lane {
        c.arg("--bind")
            .arg(work.join("build-output"))
            .arg(work.join("build-output"));
    }
    c.arg("--ro-bind")
        .arg(work.join("run"))
        .arg("/run")
        .arg("--ro-bind")
        .arg(work.join("dev"))
        .arg("/dev")
        .args(["--dev-bind", "/dev/null", "/dev/null", "--bind"])
        .arg(work.join("dev/shm"))
        .arg("/dev/shm");
    // These mounts follow every writable bind so overlaid inputs stay read-only.
    for (source, destination) in overlays {
        c.arg("--ro-bind").arg(source).arg(destination);
    }
    // Create the build mount point only after /tmp is writable. Binding the
    // source root there would otherwise require creating /build on a read-only /.
    if nested_build {
        c.arg("--dir")
            .arg("/tmp/build")
            .arg("--ro-bind")
            .arg(root)
            .arg("/tmp/build")
            .arg("--bind")
            .arg(work.join("build-output"))
            .arg("/tmp/build/target");
        // Mount after the read-only host bind; reversing the order hides procfs.
        c.args(["--proc", "/proc"]);
    }
    let build_root = Path::new("/tmp/build");
    let (chdir, cargo_target) = if nested_build {
        (build_root, build_root.join("target"))
    } else {
        (root, work.join("tmp/cargo-target"))
    };
    c.arg("--chdir")
        .arg(chdir)
        .arg("--")
        .arg(program)
        .current_dir(root)
        .stdin(Stdio::null())
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("PWD", chdir)
        .env("HOME", work.join("home"))
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .env("CARGO_HOME", work.join("home/cargo"))
        .env("CARGO_TARGET_DIR", cargo_target)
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
        "XDG_CONFIG_DIRS",
        "XDG_DATA_DIRS",
    ] {
        c.env(key, work.join("home/xdg"));
    }
    // Keep Unix socket paths below sockaddr_un's 108-byte limit. The same
    // short path is backed by each lane's private mode-0700 tmp/run directory.
    c.env("XDG_RUNTIME_DIR", Path::new("/tmp/run"));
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
    /// Read-only in-target inputs bound over host paths or themselves for every command.
    pub overlays: Vec<(PathBuf, PathBuf)>,
    module: &'a str,
    shutdowns: usize,
}
impl<'a> Session<'a> {
    pub fn new(root: &'a Path, work: PathBuf) -> Self {
        Self::named(root, work, "d3dim")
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

#[cfg(test)]
mod tests {
    use super::*;

    fn binds(command: &Command, flag: &str) -> Vec<(String, String)> {
        command
            .get_args()
            .collect::<Vec<_>>()
            .windows(3)
            .filter(|args| args[0] == OsStr::new(flag))
            .map(|args| {
                (
                    args[1].to_string_lossy().into_owned(),
                    args[2].to_string_lossy().into_owned(),
                )
            })
            .collect()
    }

    fn bind_position(command: &Command, flag: &str, source: &Path, destination: &Path) -> usize {
        command
            .get_args()
            .collect::<Vec<_>>()
            .windows(3)
            .position(|args| {
                args[0] == OsStr::new(flag)
                    && args[1] == source.as_os_str()
                    && args[2] == destination.as_os_str()
            })
            .unwrap()
    }

    fn assert_repository_read_only(command: &Command, root: &Path) {
        let target = root.join("target");
        for (source, destination) in binds(command, "--bind") {
            for path in [source, destination] {
                let path = Path::new(&path);
                assert!(path != Path::new("/"));
                assert!(path != root);
                assert!(path != target);
            }
        }
    }

    fn assert_writable_bind_set(command: &Command, expected: &[(PathBuf, PathBuf)]) {
        let actual = binds(command, "--bind");
        assert_eq!(actual.len(), expected.len(), "unexpected binds: {actual:?}");
        for (source, destination) in expected {
            assert!(
                actual.iter().any(|(actual_source, actual_destination)| {
                    Path::new(actual_source) == source
                        && Path::new(actual_destination) == destination
                }),
                "missing writable bind {source:?} -> {destination:?}"
            );
        }
    }

    #[test]
    fn wine_lane_has_only_dedicated_writes_and_read_only_inputs() {
        let root = Path::new("/repo");
        let work = root.join("target/evidence/lane");
        let candidate = work.join("prefix/drive_c/windows/syswow64/d3dim.dll");
        let altered = work.join("altered.dll");
        let installed = Path::new("/usr/lib/wine/i386-windows/d3dim.dll");
        let command = bounded_with(
            root,
            &work,
            OsStr::new("/usr/bin/wine"),
            "60s",
            &[
                (altered.clone(), installed.to_path_buf()),
                (candidate.clone(), candidate.clone()),
            ],
        );
        assert_repository_read_only(&command, root);
        assert_eq!(
            command
                .get_envs()
                .find(|(key, _)| *key == OsStr::new("XDG_RUNTIME_DIR")),
            Some((OsStr::new("XDG_RUNTIME_DIR"), Some(OsStr::new("/tmp/run"))))
        );
        assert_writable_bind_set(
            &command,
            &[
                (work.join("prefix"), work.join("prefix")),
                (work.join("home"), work.join("home")),
                (work.join("tmp"), work.join("tmp")),
                (work.join("tmp"), PathBuf::from("/tmp")),
                (work.join("dev/shm"), PathBuf::from("/dev/shm")),
            ],
        );
        let read_only = binds(&command, "--ro-bind");
        for (source, destination) in [
            (root.to_path_buf(), root.to_path_buf()),
            (root.join("target"), root.join("target")),
            (altered, installed.to_path_buf()),
            (candidate.clone(), candidate.clone()),
        ] {
            assert!(read_only.iter().any(|(actual_source, actual_destination)| {
                Path::new(actual_source) == source && Path::new(actual_destination) == destination
            }));
        }
        assert!(
            bind_position(&command, "--ro-bind", &candidate, &candidate)
                > bind_position(
                    &command,
                    "--bind",
                    &work.join("prefix"),
                    &work.join("prefix"),
                )
        );
    }

    #[test]
    fn tools_and_build_write_only_dedicated_output() {
        let root = Path::new("/repo");
        let work = root.join("target/evidence/tools");
        let common = vec![
            (work.join("prefix"), work.join("prefix")),
            (work.join("home"), work.join("home")),
            (work.join("tmp"), work.join("tmp")),
            (work.join("tmp"), PathBuf::from("/tmp")),
            (work.join("dev/shm"), PathBuf::from("/dev/shm")),
        ];
        let output = work.join("build-output");
        let tools = bounded(root, &work, OsStr::new("/usr/bin/clang"), "30s");
        assert_repository_read_only(&tools, root);
        let mut tools_expected = common.clone();
        tools_expected.push((output.clone(), output.clone()));
        assert_writable_bind_set(&tools, &tools_expected);

        let build = bounded_build(root, &work, OsStr::new("/usr/bin/cargo"), "600s");
        assert_repository_read_only(&build, root);
        let mut build_expected = common;
        build_expected.push((output.clone(), PathBuf::from("/tmp/build/target")));
        build_expected.push((output.clone(), output));
        assert_writable_bind_set(&build, &build_expected);
        let tmp = bind_position(&build, "--bind", &work.join("tmp"), Path::new("/tmp"));
        let source = bind_position(&build, "--ro-bind", root, Path::new("/tmp/build"));
        let output = bind_position(
            &build,
            "--bind",
            &work.join("build-output"),
            Path::new("/tmp/build/target"),
        );
        assert!(tmp < source && source < output);
    }
}
