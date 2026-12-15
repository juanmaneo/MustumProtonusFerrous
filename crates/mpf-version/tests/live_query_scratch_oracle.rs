//! Opt-in Wine 11.22 comparison using valid NE resources and bounded scratch.
//!
//! `cargo test -p mpf-version --test live_query_scratch_oracle -- --ignored --nocapture`
//! Artifacts, temporary files, and the isolated Wine prefix stay under `target/`.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use mpf_version::{query_value_a, query_value_w_ne, NeValueW, VersionQueryAnsiCodec};

struct Ascii;

impl VersionQueryAnsiCodec for Ascii {
    fn ansi_to_wide(&self, text: &[u8]) -> Option<Vec<u16>> {
        text.is_ascii()
            .then(|| text.iter().map(|&byte| u16::from(byte)).collect())
    }

    fn wide_to_ansi(&self, text: &[u16]) -> Option<Vec<u8>> {
        text.iter()
            .map(|&unit| u8::try_from(unit).ok().filter(u8::is_ascii))
            .collect()
    }
}

fn bounded(executable: &str, duration: &str) -> Command {
    let mut command = Command::new("/usr/bin/timeout");
    command.args(["--kill-after=3s", duration, executable]);
    command
}

fn checked(command: &mut Command) -> Output {
    let output = command.output().expect("start bounded process");
    assert!(
        output.status.success(),
        "command failed: {command:?}\nstatus: {}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

struct WineSession<'a> {
    artifacts: &'a Path,
    active: bool,
}

impl WineSession<'_> {
    fn command(&self, executable: &str, duration: &str) -> Command {
        let mut command = bounded(executable, duration);
        command
            .current_dir(self.artifacts)
            .env("WINEPREFIX", self.artifacts.join("prefix"))
            .env("WINEARCH", "win64")
            .env("WINEDEBUG", "-all")
            .env(
                "WINEDLLOVERRIDES",
                "version=b;winemenubuilder.exe=d;mscoree,mshtml=",
            )
            .env("HOME", self.artifacts.join("home"))
            .env("TMPDIR", self.artifacts.join("tmp"))
            .env("XDG_RUNTIME_DIR", self.artifacts.join("run"))
            .env("XDG_CACHE_HOME", self.artifacts.join("cache"))
            .env("XDG_CONFIG_HOME", self.artifacts.join("config"))
            .env("XDG_DATA_HOME", self.artifacts.join("data"))
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY");
        command
    }

    fn finish(&mut self) {
        let output = self
            .command("/usr/bin/wineserver", "10s")
            .arg("-k")
            .output()
            .expect("stop isolated Wine server");
        // Exit 1 also means there is no server left to stop.
        assert!(
            matches!(output.status.code(), Some(0 | 1)),
            "wineserver -k failed: {output:?}"
        );
        checked(self.command("/usr/bin/wineserver", "10s").arg("-w"));
        self.active = false;
    }
}

impl Drop for WineSession<'_> {
    fn drop(&mut self) {
        if self.active {
            // Also stop the isolated server when compilation, Wine, or an assertion fails.
            let _ = self
                .command("/usr/bin/wineserver", "10s")
                .arg("-k")
                .output();
            let _ = self
                .command("/usr/bin/wineserver", "10s")
                .arg("-w")
                .output();
        }
    }
}

fn unhex(text: &str) -> Vec<u8> {
    assert_eq!(text.len() % 2, 0);
    (0..text.len())
        .step_by(2)
        .map(|offset| u8::from_str_radix(&text[offset..offset + 2], 16).unwrap())
        .collect()
}

#[test]
#[ignore = "requires Wine 11.22 and MinGW"]
fn ne_query_scratch_capacity_matches_wine() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let workspace = manifest.join("../..").canonicalize().unwrap();
    let artifacts = workspace
        .join("target/query-scratch-oracle")
        .join(std::process::id().to_string());
    for name in ["home", "tmp", "run", "cache", "config", "data"] {
        fs::create_dir_all(artifacts.join(name)).unwrap();
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(artifacts.join("run"), fs::Permissions::from_mode(0o700)).unwrap();
    }

    let executable = artifacts.join("query-scratch-oracle.exe");
    checked(
        bounded("/usr/bin/x86_64-w64-mingw32-gcc", "30s")
            .args(["-std=c11", "-Wall", "-Wextra", "-Werror"])
            .env("TMPDIR", artifacts.join("tmp"))
            .arg(manifest.join("tests/data/query-scratch-oracle.c"))
            .arg("-o")
            .arg(&executable)
            .arg("-lversion"),
    );

    let mut wine = WineSession {
        artifacts: &artifacts,
        active: true,
    };
    let version = checked(wine.command("/usr/local/bin/wine", "10s").arg("--version"));
    assert_eq!(
        String::from_utf8_lossy(&version.stdout).trim(),
        "wine-11.22"
    );
    let output = checked(wine.command("/usr/local/bin/wine", "60s").arg(&executable));
    fs::write(artifacts.join("wine.stdout"), &output.stdout).unwrap();
    fs::write(artifacts.join("wine.stderr"), &output.stderr).unwrap();
    wine.finish();
    println!("Wine probe artifacts: {}", artifacts.display());

    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<_> = stdout.lines().collect();
    assert_eq!(lines.len(), 4, "{stdout}");
    let path = "\\StringFileInfo\\040904E4\\FileDescription";
    let wide_path = path.encode_utf16().collect::<Vec<_>>();
    for (line, (value_length, capacity, expected_wide_length)) in
        lines
            .iter()
            .zip([(32, 8, 0), (78, 77, 0), (80, 80, 80), (82, 83, 82)])
    {
        let fields: BTreeMap<_, _> = line
            .split_whitespace()
            .map(|field| field.split_once('=').unwrap())
            .collect();
        let number = |key: &str| fields[key].parse::<usize>().unwrap();
        assert_eq!(number("case"), value_length);
        assert_eq!(number("root"), 128 + value_length);
        assert_eq!(number("size"), (number("root") - 52) * 4);
        assert_eq!(number("capacity"), capacity);
        assert_eq!(number("w_offset"), number("root") + 2 * 128);
        assert_eq!(number("a_ok"), 1);
        assert_eq!(number("w_ok"), 1);
        assert_eq!(number("a_len"), value_length);
        assert_eq!(number("w_len"), expected_wide_length);
        if expected_wide_length == 0 {
            assert_eq!(number("w_error"), 122, "ERROR_INSUFFICIENT_BUFFER");
        }

        // Compare the same serialized resource, with exactly Wine's reported allocation.
        let mut block = unhex(fields["block"]);
        assert_eq!(block.len(), number("root"));
        block.resize(number("size"), 0xa5);
        let ansi = query_value_a(&block, path.as_bytes(), &Ascii).unwrap();
        assert_eq!(ansi.len, number("a_len"));
        assert_eq!(ansi.bytes, unhex(fields["a_bytes"]));
        let wide = query_value_w_ne(&block, &wide_path, &Ascii).unwrap();
        let NeValueW::Wide(units) = wide else {
            panic!("text query must return a converted NE value");
        };
        println!(
            "value_length={value_length} capacity={capacity} Wine length={} Rust length={}",
            number("w_len"),
            units.len()
        );
        assert_eq!(units.len(), number("w_len"), "value_length={value_length}");
        let bytes: Vec<_> = units.iter().flat_map(|unit| unit.to_le_bytes()).collect();
        assert_eq!(
            bytes,
            unhex(fields["w_bytes"]),
            "value_length={value_length}"
        );
    }
}
