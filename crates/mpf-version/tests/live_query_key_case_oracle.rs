//! Opt-in bounded Linux comparison against actual Wine 11.22.
//!
//! `cargo test -p mpf-version --test live_query_key_case_oracle -- --ignored --nocapture`
//! Artifacts, HOME/XDG/TMP directories and a fresh prefix stay under `target/`.
#![cfg(target_os = "linux")]

// Also run the regular regression when this integration-test binary is selected.
#[path = "query_key_case.rs"]
mod query_key_case;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use mpf_version::query_value_w;
use query_key_case::{fixture, CASES};

const WINE: &str = "/usr/bin/wine";
const WINESERVER: &str = "/usr/bin/wineserver";

fn save_output(artifacts: &Path, label: &str, output: &Output) -> io::Result<()> {
    fs::write(artifacts.join(format!("{label}.stdout")), &output.stdout)?;
    fs::write(artifacts.join(format!("{label}.stderr")), &output.stderr)?;
    fs::write(
        artifacts.join(format!("{label}.status")),
        output.status.to_string(),
    )
}

fn checked(artifacts: &Path, label: &str, command: &mut Command) -> Output {
    let output = command.output().expect("start bounded oracle process");
    save_output(artifacts, label, &output).expect("save oracle output");
    assert!(
        output.status.success(),
        "{label} failed: {command:?}\nstatus: {}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

struct Session {
    artifacts: PathBuf,
    active: bool,
    server: Option<Child>,
}

impl Session {
    fn command(&self, executable: &str, duration: &str) -> Command {
        let mut command = Command::new("/usr/bin/timeout");
        for (key, _) in std::env::vars_os() {
            if key.as_encoded_bytes().starts_with(b"XDG_") {
                command.env_remove(key);
            }
        }
        command
            .args(["--kill-after=3s", duration, executable])
            .current_dir(&self.artifacts)
            .env("WINEPREFIX", self.artifacts.join("prefix"))
            .env("WINEARCH", "win64")
            .env("WINEDEBUG", "-all")
            .env("WINESERVER", WINESERVER)
            .env("WINELOADER", WINE)
            .env(
                "WINEDLLOVERRIDES",
                "version=b;winemenubuilder.exe=d;mscoree,mshtml=",
            )
            .env("HOME", self.artifacts.join("home"))
            .env("TMPDIR", self.artifacts.join("tmp"))
            .env("TMP", self.artifacts.join("tmp"))
            .env("TEMP", self.artifacts.join("tmp"))
            .env("XDG_RUNTIME_DIR", self.artifacts.join("run"))
            .env("XDG_CACHE_HOME", self.artifacts.join("cache"))
            .env("XDG_CONFIG_HOME", self.artifacts.join("config"))
            .env("XDG_DATA_HOME", self.artifacts.join("data"))
            .env("XDG_STATE_HOME", self.artifacts.join("state"))
            .env("XDG_CONFIG_DIRS", self.artifacts.join("config"))
            .env("XDG_DATA_DIRS", self.artifacts.join("data"))
            .env("LANG", "en_US.UTF-8")
            .env("LC_ALL", "en_US.UTF-8")
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("DBUS_SESSION_BUS_ADDRESS")
            .env_remove("WINEPATH")
            .env_remove("WINEDLLPATH");
        command
    }

    fn start(&mut self) {
        let stdout = fs::File::create(self.artifacts.join("server.stdout")).unwrap();
        let stderr = fs::File::create(self.artifacts.join("server.stderr")).unwrap();
        self.active = true;
        self.server = Some(
            self.command(WINESERVER, "90s")
                .args(["--foreground", "--persistent"])
                .stdout(Stdio::from(stdout))
                .stderr(Stdio::from(stderr))
                .spawn()
                .expect("start bounded foreground wineserver"),
        );
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(
            self.server.as_mut().unwrap().try_wait().unwrap().is_none(),
            "foreground wineserver exited early; see server.stderr"
        );
    }

    fn stop(
        &mut self,
    ) -> (
        io::Result<Output>,
        io::Result<Output>,
        Option<io::Result<ExitStatus>>,
    ) {
        // Attempt both operations before inspecting either result, including
        // during unwinding. The owned foreground server also has a deadline.
        let kill = self.command(WINESERVER, "10s").arg("-k").output();
        let wait = self.command(WINESERVER, "10s").arg("-w").output();
        for (label, output) in [("server-kill", &kill), ("server-wait", &wait)] {
            if let Ok(output) = output {
                let _ = save_output(&self.artifacts, label, output);
            }
        }
        let server = self.server.take().map(|mut child| child.wait());
        if let Some(Ok(status)) = &server {
            let _ = fs::write(self.artifacts.join("server.status"), status.to_string());
        }
        self.active = false;
        (kill, wait, server)
    }

    fn finish(&mut self) {
        let (kill, wait, server) = self.stop();
        let kill = kill.expect("kill isolated Wine server");
        assert!(matches!(kill.status.code(), Some(0 | 1)), "{kill:?}");
        let wait = wait.expect("wait for isolated Wine server");
        assert!(wait.status.success(), "{wait:?}");
        assert!(
            server.unwrap().unwrap().success(),
            "foreground server failed"
        );
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if self.active {
            let _ = self.stop();
        }
    }
}

fn fields(line: &str) -> BTreeMap<&str, &str> {
    let mut fields = BTreeMap::new();
    for field in line.split_whitespace() {
        let (name, value) = field.split_once('=').expect("key=value oracle field");
        assert!(
            fields.insert(name, value).is_none(),
            "duplicate field: {line}"
        );
    }
    fields
}

fn unhex(text: &str) -> Vec<u8> {
    assert!(
        text.is_ascii() && text.len().is_multiple_of(2),
        "invalid hex: {text}"
    );
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).expect("hex byte"))
        .collect()
}

fn wide(bytes: &[u8]) -> Vec<u16> {
    assert_eq!(bytes.len() % 2, 0);
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect()
}

fn compare(stdout: &str) -> String {
    let mut lines = stdout.lines();
    assert_eq!(lines.next(), Some("oracle_version=wine-11.22"));
    let mut report = String::new();
    let mut count = 0;
    let mut successes = 0;
    for phase in ["startup", "process-default", "C"] {
        let header = fields(lines.next().expect("locale phase header"));
        assert_eq!(header.len(), 2);
        assert_eq!(header["phase"], phase);
        let locale = String::from_utf8(unhex(header["locale"])).unwrap();
        if phase == "process-default" {
            assert!(
                !locale.is_empty() && locale != "C",
                "default locale was not selected"
            );
        } else {
            assert_eq!(locale, "C");
        }
        writeln!(report, "phase={phase} locale={locale}").unwrap();
        for (index, &(label, _, _, matches)) in CASES.iter().enumerate() {
            for (direction, reverse) in [("forward", false), ("reverse", true)] {
                let line = lines.next().expect("lookup result");
                let result = fields(line);
                assert_eq!(result.len(), 8, "{line}");
                assert_eq!(result["case"], label);
                assert_eq!(result["direction"], direction);
                let expected = fixture(index, reverse);
                let block = unhex(result["block"]);
                let path = wide(&unhex(result["path"]));
                assert_eq!(block, expected.block, "{phase}/{label}/{direction} block");
                assert_eq!(path, expected.path, "{phase}/{label}/{direction} path");
                let ok: u8 = result["ok"].parse().unwrap();
                assert_eq!(ok, u8::from(matches), "{phase}/{label}/{direction}");
                let native_len: usize = result["len"].parse().unwrap();
                let rust = query_value_w(&block, &path);
                assert_eq!(rust.is_some(), matches, "{phase}/{label}/{direction}");
                if let Some(rust) = rust {
                    let native_offset: usize = result["offset"].parse().unwrap();
                    let native_data = unhex(result["data"]);
                    assert!(rust.is_text);
                    assert_eq!(native_len, expected.value.len());
                    assert_eq!(usize::from(rust.len), native_len);
                    assert_eq!(native_offset, expected.offset);
                    assert_eq!(rust.offset, native_offset);
                    assert_eq!(native_data.len(), 2 * native_len);
                    assert_eq!(wide(&native_data), expected.value);
                    assert_eq!(
                        block
                            .get(rust.offset..rust.offset + 2 * native_len)
                            .unwrap(),
                        native_data,
                        "{phase}/{label}/{direction} returned bytes"
                    );
                    successes += 1;
                } else {
                    assert_eq!(native_len, 0, "{phase}/{label}/{direction}");
                    assert_eq!(result["offset"], "-");
                    assert_eq!(result["data"], "-");
                }
                writeln!(
                    report,
                    "case={label} direction={direction} ok={ok} len={native_len} offset={}",
                    result["offset"]
                )
                .unwrap();
                count += 1;
            }
        }
    }
    assert!(lines.next().is_none(), "unexpected extra oracle output");
    assert_eq!(count, 114);
    assert_eq!(
        successes, 24,
        "positive controls must return decoded values"
    );
    writeln!(
        report,
        "lookups={count} matched={successes} missing={}",
        count - successes
    )
    .unwrap();
    report
}

#[test]
#[ignore = "requires Linux, Wine 11.22 and x86_64 MinGW GCC"]
fn pe_key_case_results_lengths_offsets_and_values_match_wine() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let workspace = manifest.join("../..").canonicalize().unwrap();
    let parent = workspace.join("target/query-key-case-oracle");
    fs::create_dir_all(&parent).unwrap();
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let artifacts = parent.join(format!("{}-{unique}", std::process::id()));
    fs::create_dir(&artifacts).expect("create fresh oracle directory");
    for name in [
        "home", "tmp", "run", "cache", "config", "data", "state", "prefix",
    ] {
        fs::create_dir(artifacts.join(name)).unwrap();
    }
    fs::set_permissions(artifacts.join("run"), fs::Permissions::from_mode(0o700)).unwrap();
    println!("Wine key-case artifacts: {}", artifacts.display());
    let mut session = Session {
        artifacts,
        active: false,
        server: None,
    };
    let executable = session.artifacts.join("query-key-case-oracle.exe");
    checked(
        &session.artifacts,
        "compile",
        session
            .command("/usr/bin/x86_64-w64-mingw32-gcc", "30s")
            .args([
                "-std=c11",
                "-O2",
                "-Wall",
                "-Wextra",
                "-Werror",
                "-pedantic",
            ])
            .arg(manifest.join("tests/data/query-key-case-oracle.c"))
            .arg("-o")
            .arg(&executable)
            .arg("-lversion"),
    );
    let version = checked(
        &session.artifacts,
        "wine-version",
        session.command(WINE, "10s").arg("--version"),
    );
    assert_eq!(
        String::from_utf8(version.stdout).unwrap().trim(),
        "wine-11.22"
    );
    session.start();
    let output = checked(
        &session.artifacts,
        "wine",
        session.command(WINE, "60s").arg(executable),
    );
    session.finish();
    let report = compare(&String::from_utf8(output.stdout).expect("UTF-8 oracle output"));
    fs::write(session.artifacts.join("comparison.txt"), &report).unwrap();
    println!("114 live lookups matched: 24 decoded text values, 90 missing keys");
}
