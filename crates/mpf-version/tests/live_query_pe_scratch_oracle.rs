//! Opt-in PE VerQueryValueA scratch comparison with Wine 11.22.
//!
//! `cargo test -p mpf-version --test live_query_pe_scratch_oracle -- --ignored --nocapture`
//! An embedded manifest requests UTF-8 ACP; the probe verifies the actual ACP.
//! All generated files and the isolated Wine prefix remain under `target/`.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use mpf_version::{query_value_a, VersionQueryAnsiCodec};

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="1.0.0.0" processorArchitecture="amd64" name="mpf.query.pe.scratch.oracle" type="win32"/>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <activeCodePage xmlns="http://schemas.microsoft.com/SMI/2019/WindowsSettings">UTF-8</activeCodePage>
    </windowsSettings>
  </application>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application><supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application>
  </compatibility>
</assembly>
"#;

struct Utf8;

impl VersionQueryAnsiCodec for Utf8 {
    fn ansi_to_wide(&self, text: &[u8]) -> Option<Vec<u16>> {
        Some(std::str::from_utf8(text).ok()?.encode_utf16().collect())
    }

    fn wide_to_ansi(&self, text: &[u16]) -> Option<Vec<u8>> {
        Some(String::from_utf16(text).ok()?.into_bytes())
    }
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

struct Session<'a> {
    artifacts: &'a Path,
    active: bool,
}

impl Session<'_> {
    fn command(&self, executable: &str, duration: &str) -> Command {
        let mut command = Command::new("/usr/bin/timeout");
        command
            .args(["--kill-after=3s", duration, executable])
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
            .env("XDG_STATE_HOME", self.artifacts.join("state"))
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("TMP")
            .env_remove("TEMP");
        command
    }

    fn finish(&mut self) {
        let output = self
            .command("/usr/bin/wineserver", "10s")
            .arg("-k")
            .output()
            .expect("stop isolated Wine server");
        // Exit 1 also means the isolated server has already exited.
        assert!(
            matches!(output.status.code(), Some(0 | 1)),
            "wineserver -k failed: {output:?}"
        );
        checked(self.command("/usr/bin/wineserver", "10s").arg("-w"));
        self.active = false;
    }
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        if self.active {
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
#[ignore = "requires Wine 11.22, MinGW GCC and windres"]
fn pe_ansi_query_scratch_capacity_matches_wine() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let workspace = manifest.join("../..").canonicalize().unwrap();
    let artifacts = workspace
        .join("target/pe-query-oracle")
        .join(std::process::id().to_string());
    for name in ["home", "tmp", "run", "cache", "config", "data", "state"] {
        fs::create_dir_all(artifacts.join(name)).unwrap();
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(artifacts.join("run"), fs::Permissions::from_mode(0o700)).unwrap();
    }
    fs::write(artifacts.join("query-pe-scratch.manifest"), MANIFEST).unwrap();
    fs::write(
        artifacts.join("query-pe-scratch.rc"),
        "1 24 \"query-pe-scratch.manifest\"\n",
    )
    .unwrap();
    let mut session = Session {
        artifacts: &artifacts,
        active: false,
    };
    let resource = artifacts.join("query-pe-scratch.res.o");
    checked(
        session
            .command("/usr/bin/x86_64-w64-mingw32-windres", "30s")
            .args(["query-pe-scratch.rc", "-O", "coff", "-o"])
            .arg(&resource),
    );
    let executable = artifacts.join("query-pe-scratch-oracle.exe");
    checked(
        session
            .command("/usr/bin/x86_64-w64-mingw32-gcc", "30s")
            .args(["-std=c11", "-Wall", "-Wextra", "-Werror"])
            .arg(manifest.join("tests/data/query-pe-scratch-oracle.c"))
            .arg(&resource)
            .arg("-o")
            .arg(&executable)
            .arg("-lversion"),
    );
    let version = checked(
        session
            .command("/usr/local/bin/wine", "10s")
            .arg("--version"),
    );
    assert_eq!(
        String::from_utf8_lossy(&version.stdout).trim(),
        "wine-11.22"
    );
    fs::write(artifacts.join("wine.version"), &version.stdout).unwrap();
    session.active = true;
    let output = checked(
        session
            .command("/usr/local/bin/wine", "60s")
            .arg(&executable),
    );
    fs::write(artifacts.join("wine.stdout"), &output.stdout).unwrap();
    fs::write(artifacts.join("wine.stderr"), &output.stderr).unwrap();
    session.finish();
    println!("Wine PE query artifacts: {}", artifacts.display());

    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<_> = stdout.lines().collect();
    assert_eq!(lines.len(), 4, "{stdout}");
    let path = b"\\StringFileInfo\\040904E4\\FileDescription";
    for (line, (label, units, needed, capacity, expected_length)) in lines.iter().zip([
        ("short", 3, 7, 6, 0),
        ("exact", 4, 8, 8, 8),
        ("spare", 5, 9, 10, 9),
        ("ascii", 3, 3, 6, 3),
    ]) {
        let fields: BTreeMap<_, _> = line
            .split_whitespace()
            .map(|field| field.split_once('=').unwrap())
            .collect();
        let number = |key: &str| fields[key].parse::<usize>().unwrap();
        assert_eq!(fields["case"], label);
        assert_eq!(
            number("acp"),
            65001,
            "UTF-8 process ACP manifest not active"
        );
        assert_eq!(number("root"), 192 + 2 * units);
        assert_eq!(number("size"), 2 * number("root") + 4);
        assert_eq!(number("units"), units);
        assert_eq!(number("needed"), needed);
        assert_eq!(number("capacity"), capacity);
        assert_eq!(number("ok"), 1);
        assert_eq!(number("len"), expected_length);
        assert_eq!(number("offset"), number("root") + 4 + 192);
        assert_eq!(number("w_len"), units);
        assert_eq!(number("w_offset"), 192);
        assert_eq!(number("root_len"), 52);
        assert_eq!(number("root_offset"), 40);
        assert_eq!(number("guards"), 1);
        if expected_length == 0 {
            assert_eq!(number("error"), 122, "ERROR_INSUFFICIENT_BUFFER");
        }

        let mut block = unhex(fields["block"]);
        let root_length = block.len();
        assert_eq!(root_length, number("root"));
        let value: Vec<_> = block[192..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        assert_eq!(
            Utf8.wide_to_ansi(&value).unwrap(),
            unhex(fields["reference"]),
            "Rust codec must match the live CP_ACP conversion"
        );
        block.resize(number("size"), 0xa5);
        block[root_length..root_length + 4].copy_from_slice(b"FE2X");
        let root = query_value_a(&block, b"\\", &Utf8).unwrap();
        assert_eq!(root.bytes, block[40..92]);
        assert_eq!(root.len, 52);
        assert!(!root.is_text);
        let value = query_value_a(&block, path, &Utf8).unwrap();
        println!(
            "case={label} ACP={} required={needed} capacity={capacity} Wine length={} Rust length={}",
            number("acp"),
            number("len"),
            value.len
        );
        assert!(value.is_text);
        assert_eq!(value.len, number("len"), "case={label}");
        assert_eq!(value.bytes, unhex(fields["data"]), "case={label}");
    }
}
