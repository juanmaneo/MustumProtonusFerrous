//! Wine 11.22 native data-only dpnaddr.dll oracle (Linux only).
//!
//! Build candidates first with `cargo xtask dpnaddr-dll` (default x64) and
//! `cargo xtask dpnaddr-dll --target i686-pc-windows-gnu`. Run the ignored test
//! with MPF_DPNADDR_RUNTIME_LIVE=1; select i686 with
//! MPF_DPNADDR_RUNTIME_TARGET=i686-pc-windows-gnu. No candidate is built or
//! downloaded by this test. The two pinned Wine sources must already exist at
//! target/wine/dlls/dpnaddr/{dpnaddr.spec,Makefile.in}; no full checkout is needed.
//! Every subprocess is bounded and bubblewrapped.
//! Live results establish forwarding into Wine's dpnet, not a ported dpnet.
//! To run host tests without the runtime crate: compile this file with rustc
//! --test, setting CARGO_MANIFEST_DIR to the runtime crate at compile time.

#![cfg(target_os = "linux")]
#[cfg(test)]
#[path = "data/host.rs"]
mod host;
#[path = "data/pe.rs"]
mod pe;

use std::{
    env,
    ffi::OsStr,
    fs::{self, File},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Stdio},
};
type Result<T> = std::result::Result<T, String>;

// Do not resolve `wine` through PATH: /usr/local/bin/wine may be a sandbox wrapper.
const WINE: &str = "/usr/bin/wine";
// Verbatim files at Wine 11.22 commit 9f8c4ae4d35c7ff4153267aba9618c026f5f5583:
// dlls/dpnaddr/dpnaddr.spec and dlls/dpnaddr/Makefile.in, respectively.
const SPEC: &str = "@ stdcall DirectPlay8AddressCreate(ptr ptr ptr) dpnet.DirectPlay8Create\n";
const MAKEFILE: &str = "MODULE    = dpnaddr.dll\nEXTRADLLFLAGS = -Wb,--data-only\n\nVER_FILEDESCRIPTION_STR = \"Wine DpnAddr dll\"\nVER_PRODUCTVERSION      = 5,3,2600,2180\n\nSOURCES = \\\n\tdpnaddr.spec\n";
const EXPECTED: &str = concat!(
    "version-signature=feef04bd\nfile-version=5.3.2600.2180\n",
    "product-version=5.3.2600.2180\nfile-type=2\n",
    "description=Wine DpnAddr dll\nfile-version-string=5.3.2600.2180\n",
    "product-version-string=5.3.2600.2180\n",
    "target-machine=ARCH\n",
    "name-present=1\nordinal-present=1\ntarget-present=1\n",
    "name-is-target=1\nordinal-is-target=1\ntarget-owned-by-dpnet=1\n",
    "missing-directplay8addresscreate=1\nmissing-DirectPlay8Create=1\n",
    "missing-_DirectPlay8AddressCreate@12=1\nmissing-DirectPlay8AddressCreate@12=1\n",
    "missing-NoSuchExport=1\nmissing-ordinal-2=1\n",
    "call-0-null=80004003 invalid=80070057 unchanged=1\n",
    "call-1-null=80004003 invalid=80070057 unchanged=1\n",
    "call-2-null=80004003 invalid=80070057 unchanged=1\ncomplete\n"
);

#[derive(Clone, Copy, Debug)]
enum Target {
    X64,
    X86,
}
impl Target {
    fn parse(s: Option<&OsStr>) -> Result<Self> {
        match s {
            None => Ok(Self::X64),
            Some(s) if s == "x86_64-pc-windows-gnu" => Ok(Self::X64),
            Some(s) if s == "i686-pc-windows-gnu" => Ok(Self::X86),
            _ => Err(format!("unsupported MPF_DPNADDR_RUNTIME_TARGET: {s:?}")),
        }
    }
    fn arch(self) -> pe::Arch {
        match self {
            Self::X64 => pe::Arch::X64,
            Self::X86 => pe::Arch::X86,
        }
    }
    fn candidate(self) -> &'static str {
        match self {
            Self::X64 => "target/dpnaddr-runtime/dpnaddr.dll",
            Self::X86 => "target/dpnaddr-runtime/i686/dpnaddr.dll",
        }
    }
    fn builtin(self) -> &'static str {
        match self {
            Self::X64 => "C:\\windows\\system32\\dpnaddr.dll",
            Self::X86 => "C:\\windows\\syswow64\\dpnaddr.dll",
        }
    }
    fn target_path(self) -> &'static str {
        // Wine's WoW64 loader reports system32 for dpnet in both processes.
        // The probe separately checks the loaded module's PE machine.
        "C:\\windows\\system32\\dpnet.dll"
    }
    fn expected_trace(self, probe: Probe) -> String {
        let machine = match self {
            Self::X64 => "8664",
            Self::X86 => "014c",
        };
        match probe {
            Probe::Main => EXPECTED.replace("target-machine=ARCH", &format!("target-machine={machine}")),
            Probe::ColdName | Probe::ColdOrdinal => format!(concat!(
                "cold-mode={}\npre-load-target-absent=1\npost-load-target-absent=1\n",
                "forward-present=1\ntarget-autoloaded=1\ntarget-machine={}\n",
                "target-export-present=1\nforward-is-target=1\ntarget-owned-by-dpnet=1\ncomplete\n"),
                probe.argument().unwrap(), machine),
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
}

#[derive(Clone, Copy, Debug)]
enum Probe {
    Main,
    ColdName,
    ColdOrdinal,
}
impl Probe {
    const ALL: [Self; 3] = [Self::Main, Self::ColdName, Self::ColdOrdinal];
    fn label(self) -> &'static str {
        match self {
            Self::Main => "probe",
            Self::ColdName => "cold-name",
            Self::ColdOrdinal => "cold-ordinal",
        }
    }
    fn trace(self) -> &'static str {
        match self {
            Self::Main => "normalized.trace",
            Self::ColdName => "cold-name.trace",
            Self::ColdOrdinal => "cold-ordinal.trace",
        }
    }
    fn argument(self) -> Option<&'static str> {
        match self {
            Self::Main => None,
            Self::ColdName => Some("name"),
            Self::ColdOrdinal => Some("ordinal"),
        }
    }
}

const WINE_PIN: &str = "9f8c4ae4d35c7ff4153267aba9618c026f5f5583";
fn validate_sources(spec: &str, makefile: &str) -> Result<()> {
    for (name, actual, expected) in [
        ("dpnaddr.spec", spec, SPEC),
        ("Makefile.in", makefile, MAKEFILE),
    ] {
        if actual != expected {
            return Err(format!("{name} differs from Wine 11.22 pin {WINE_PIN}"));
        }
    }
    Ok(())
}
fn read_pinned_source(directory: &Path, name: &str) -> Result<String> {
    let path = directory.join(name);
    fs::read_to_string(&path).map_err(|e| format!("cannot read pinned Wine 11.22 source {}: {e}; obtain this file individually at commit {WINE_PIN}", path.display()))
}
fn validate_sources_at(root: &Path) -> Result<()> {
    let directory = root.join("target/wine/dlls/dpnaddr");
    validate_sources(
        &read_pinned_source(&directory, "dpnaddr.spec")?,
        &read_pinned_source(&directory, "Makefile.in")?,
    )
}
fn windows_path(path: &Path) -> Result<String> {
    let text = path.to_str().ok_or("non-UTF8 path")?;
    if !path.is_absolute()
        || !text.is_ascii()
        || text.contains(['\\', '"', '\0', '\r', '\n', '\t'])
        || text.len() + 2 >= 240
    {
        return Err(format!("unsafe Windows path {text:?}"));
    }
    Ok(format!("Z:{}", text.replace('/', "\\")))
}
fn differences(a: &str, b: &str) -> String {
    let a_lines: Vec<_> = a.split_inclusive('\n').collect();
    let b_lines: Vec<_> = b.split_inclusive('\n').collect();
    let mut out = String::new();
    for i in 0..a_lines.len().max(b_lines.len()) {
        if a_lines.get(i) != b_lines.get(i) {
            out.push_str(&format!(
                "line {}\n  expected: {:?}\n  actual:   {:?}\n",
                i + 1,
                a_lines.get(i).unwrap_or(&"<missing>"),
                b_lines.get(i).unwrap_or(&"<missing>")
            ));
        }
    }

    out
}
fn validate_loader(stderr: &str, dll: &str, target: &str) -> Result<()> {
    for (prefix, expected) in [("loaded module: ", dll), ("loaded target: ", target)] {
        let paths: Vec<_> = stderr
            .lines()
            .filter_map(|s| s.strip_prefix(prefix))
            .collect();
        if paths.len() != 1 || !paths[0].eq_ignore_ascii_case(expected) {
            return Err(format!("{prefix}expected {expected:?}, got {paths:?}"));
        }
    }
    if stderr.to_ascii_lowercase().contains("unhandled") {
        return Err("Wine reported an unhandled failure".into());
    }
    Ok(())
}
fn no_static_import(text: &str) -> Result<()> {
    let mut kernel32 = false;
    let mut version = false;
    for line in text.lines() {
        if let Some((key, value)) = line.trim().split_once(':') {
            if key == "DLL Name" {
                kernel32 |= value.trim().eq_ignore_ascii_case("kernel32.dll");
                version |= value.trim().eq_ignore_ascii_case("version.dll");
            }
            if key == "DLL Name"
                && ["dpnaddr.dll", "dpnet.dll"]
                    .iter()
                    .any(|n| value.trim().eq_ignore_ascii_case(n))
            {
                return Err(format!("probe statically imports {}", value.trim()));
            }
        }
    }
    if !kernel32 || !version {
        return Err("probe import audit missing kernel32.dll or version.dll".into());
    }
    Ok(())
}

fn prepare(work: &Path) -> Result<()> {
    for p in ["home", "tmp", "xdg", "run", "dev/shm"] {
        fs::create_dir_all(work.join(p)).map_err(|e| e.to_string())?;
    }
    File::create(work.join("dev/null")).map_err(|e| e.to_string())?;
    fs::set_permissions(work.join("xdg"), fs::Permissions::from_mode(0o700))
        .map_err(|e| e.to_string())
}
// Same mount strategy as acledit's oracle: isolated network/user namespaces,
// read-only host, session-backed /tmp and /dev/shm, and no unconfined fallback.
fn bounded(root: &Path, work: &Path, program: &OsStr, duration: &str) -> Command {
    assert!(root.is_absolute() && work.starts_with(root.join("target")));
    assert!(!work
        .components()
        .any(|c| c == std::path::Component::ParentDir));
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
    .arg(work)
    .arg(work)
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
    .stdin(Stdio::null());
    // Wine 11.22 prefix initialization aborts here without PWD, despite --chdir.
    // Set it explicitly rather than inheriting an unchecked caller value.
    c.env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", work.join("home"))
        .env("PWD", root)
        .env("LC_ALL", "C")
        .env("TZ", "UTC");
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
fn logged(c: &mut Command, work: &Path, label: &str) -> Result<ExitStatus> {
    let p = work.join(label);
    fs::write(p.with_extension("invocation.txt"), format!("{c:?}\n")).map_err(|e| e.to_string())?;
    let stdout = File::create(p.with_extension("stdout")).map_err(|e| e.to_string())?;
    let stderr = File::create(p.with_extension("stderr")).map_err(|e| e.to_string())?;
    let status = c
        .stdout(stdout)
        .stderr(stderr)
        .status()
        .map_err(|e| format!("{label}: {e}"))?;
    fs::write(p.with_extension("status"), format!("{status}\n")).map_err(|e| e.to_string())?;
    Ok(status)
}
fn checked(c: &mut Command, work: &Path, label: &str) -> Result<()> {
    let status = logged(c, work, label)?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{label} failed: {status}; see {}", work.display()))
    }
}
fn text(path: &Path) -> Result<String> {
    let b = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(String::from_utf8(b)
        .map_err(|e| e.to_string())?
        .replace("\r\n", "\n"))
}
fn executable(var: &str, default: &str) -> Result<std::ffi::OsString> {
    let value = env::var_os(var).unwrap_or_else(|| default.into());
    if value.is_empty() {
        Err(format!("{var} must name one executable"))
    } else {
        Ok(value)
    }
}
struct Session<'a> {
    root: &'a Path,
    work: PathBuf,
    server: &'a OsStr,
    native: bool,
    active: bool,
}
impl Session<'_> {
    fn command(&self, program: &OsStr, duration: &str) -> Command {
        let mut c = bounded(self.root, &self.work, program, duration);
        c.env("WINESERVER", self.server)
            .env("WINEPREFIX", self.work.join("prefix"))
            .env("WINEARCH", "win64")
            .env("WINEDEBUG", "-all")
            .env(
                "WINEDLLOVERRIDES",
                if self.native {
                    "dpnaddr=n;dpnet=b"
                } else {
                    "dpnaddr=b;dpnet=b"
                },
            );
        c
    }
    fn finish(&mut self) -> Result<()> {
        self.active = false;
        let mut failures = Vec::new();
        for (arg, label) in [("-k", "shutdown-kill"), ("-w", "shutdown-wait")] {
            match logged(self.command(self.server, "20s").arg(arg), &self.work, label) {
                Ok(s) if s.success() || (arg == "-k" && s.code() == Some(1)) => (),
                e => failures.push(format!("{label}: {e:?}")),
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
                eprintln!("cleanup: {e}; {}", self.work.display());
            }
        }
    }
}

fn run_lane(
    root: &Path,
    artifacts: &Path,
    wine: &OsStr,
    server: &OsStr,
    target: Target,
    native: bool,
) -> Result<()> {
    let work = artifacts.join(if native { "candidate" } else { "builtin" });
    fs::create_dir(&work).map_err(|e| e.to_string())?;
    prepare(&work)?;
    let dll = if native {
        let snapshot = work.join("dpnaddr.dll");
        fs::copy(root.join(target.candidate()), &snapshot)
            .map_err(|e| format!("candidate {}: {e}", target.candidate()))?;
        pe::audit(
            &fs::read(&snapshot).map_err(|e| e.to_string())?,
            target.arch(),
        )?;
        windows_path(&snapshot)?
    } else {
        target.builtin().to_owned()
    };
    let mut session = Session {
        root,
        work,
        server,
        native,
        active: true,
    };
    let result = (|| -> Result<()> {
        checked(
            session.command(wine, "10s").arg("--version"),
            &session.work,
            "wine-version",
        )?;
        if text(&session.work.join("wine-version.stdout"))?.trim_end() != "wine-11.22" {
            return Err("installed Wine must be exactly 11.22".into());
        }
        checked(
            session
                .command(wine, "100s")
                .env("WINEDLLOVERRIDES", "dpnaddr=b;dpnet=b")
                .args(["wineboot.exe", "--init"]),
            &session.work,
            "prefix-init",
        )?;
        let mut failures = Vec::new();
        for probe in Probe::ALL {
            let result = (|| -> Result<()> {
                let mut command = session.command(wine, "40s");
                command.arg(artifacts.join("probe.exe")).arg(&dll);
                if let Some(arg) = probe.argument() {
                    command.arg(arg);
                }
                let run = checked(&mut command, &session.work, probe.label());
                // Preserve partial output even on an unsuccessful probe.
                let trace = text(&session.work.join(format!("{}.stdout", probe.label())))?;
                fs::write(session.work.join(probe.trace()), trace).map_err(|e| e.to_string())?;
                run?;
                validate_loader(
                    &text(&session.work.join(format!("{}.stderr", probe.label())))?,
                    &dll,
                    target.target_path(),
                )
            })();
            if let Err(error) = result {
                failures.push(format!("{}: {error}", probe.label()));
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(failures.join("; "))
        }
    })();
    let cleanup = session.finish();
    match (result, cleanup) {
        (Ok(()), Ok(())) => Ok(()),
        (a, b) => Err(format!(
            "probe: {:?}; cleanup: {:?}; artifacts: {}",
            a.err(),
            b.err(),
            session.work.display()
        )),
    }
}

#[test]
#[ignore = "requires the built native candidate; does not execute Wine"]
fn native_candidate_pe_is_data_only() -> Result<()> {
    let target = Target::parse(env::var_os("MPF_DPNADDR_RUNTIME_TARGET").as_deref())?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let path = root.join(target.candidate());
    let image = fs::read(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
    pe::audit(&image, target.arch()).map_err(|e| format!("{}: {e}", path.display()))
}

#[test]
#[ignore = "requires explicit opt-in, sandbox, Wine 11.22, MinGW and built native candidate"]
fn native_forwarder_matches_wine() -> Result<()> {
    if env::var_os("MPF_DPNADDR_RUNTIME_LIVE").as_deref() != Some(OsStr::new("1")) {
        return Err("set MPF_DPNADDR_RUNTIME_LIVE=1".into());
    }
    let target = Target::parse(env::var_os("MPF_DPNADDR_RUNTIME_TARGET").as_deref())?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    validate_sources_at(&root)?;
    let target_dir = root.join("target");
    if target_dir.canonicalize().map_err(|e| e.to_string())? != target_dir {
        return Err("target directory is not a real in-repository directory".into());
    }
    let parent = target_dir.join("dpnaddr-runtime-live-oracle");
    match fs::create_dir(&parent) {
        Ok(()) => (),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
        Err(e) => return Err(e.to_string()),
    }
    if parent.canonicalize().map_err(|e| e.to_string())? != parent {
        return Err("artifact directory escapes target".into());
    }
    let artifacts = parent.join(std::process::id().to_string());
    fs::create_dir(&artifacts).map_err(|e| e.to_string())?;
    prepare(&artifacts)?;
    eprintln!("dpnaddr {target:?} artifacts: {}", artifacts.display());
    for probe in Probe::ALL {
        fs::write(
            artifacts.join(format!("{}-expected.trace", probe.label())),
            target.expected_trace(probe),
        )
        .map_err(|e| e.to_string())?;
    }
    checked(
        &mut bounded(&root, &artifacts, OsStr::new("/bin/true"), "10s"),
        &artifacts,
        "confinement-check",
    )?;
    let wine = OsStr::new(WINE);
    let server = executable("MPF_WINESERVER", "/usr/bin/wineserver")?;
    let gcc = executable("MPF_MINGW_GCC", target.gcc())?;
    let objdump = executable("MPF_MINGW_OBJDUMP", target.objdump())?;

    checked(
        bounded(&root, &artifacts, &gcc, "30s")
            .args(["-std=c11", "-Wall", "-Wextra", "-Werror"])
            .arg(root.join("crates/mpf-dpnaddr-runtime/tests/data/forwarder_probe.c"))
            .arg("-lversion")
            .arg("-o")
            .arg(artifacts.join("probe.exe")),
        &artifacts,
        "compile",
    )?;
    checked(
        bounded(&root, &artifacts, &objdump, "10s")
            .arg("-p")
            .arg(artifacts.join("probe.exe")),
        &artifacts,
        "probe-pe",
    )?;
    no_static_import(&text(&artifacts.join("probe-pe.stdout"))?)?;
    let builtin = run_lane(&root, &artifacts, wine, &server, target, false);
    let native = run_lane(&root, &artifacts, wine, &server, target, true);
    let mut failures = Vec::new();
    for probe in Probe::ALL {
        let a = text(&artifacts.join("builtin").join(probe.trace())).unwrap_or_default();
        let b = text(&artifacts.join("candidate").join(probe.trace())).unwrap_or_default();
        let expected = target.expected_trace(probe);
        for (label, diff) in [
            ("comparison", differences(&a, &b)),
            ("builtin-expected", differences(&expected, &a)),
            ("candidate-expected", differences(&expected, &b)),
        ] {
            fs::write(
                artifacts.join(format!("{}-{label}.diff", probe.label())),
                &diff,
            )
            .map_err(|e| e.to_string())?;
            if !diff.is_empty() {
                failures.push(format!("{} {label}:\n{diff}", probe.label()));
            }
        }
    }
    if builtin.is_err() || native.is_err() || !failures.is_empty() {
        return Err(format!(
            "builtin: {:?}; candidate: {:?}\n{}\nartifacts: {}",
            builtin.err(),
            native.err(),
            failures.join("\n"),
            artifacts.display()
        ));
    }
    Ok(())
}
