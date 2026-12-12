//! Opt-in runtime comparison for `VerQueryValueW` over a 16-bit NE block.
//!
//! Run with `cargo test -p mpf-version --test live_ne_query_oracle -- --ignored --nocapture`.
//! All generated artifacts and the Wine prefix stay under workspace `target/`.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use mpf_version::{query_value_w_ne, NeValueW, VersionQueryAnsiCodec};

/// The same 48-byte NE block the probe embeds: `VS_VERSION_INFO -> Group -> Name`.
const BLOCK: [u8; 48] = [
    48, 0, 0, 0, b'V', b'S', b'_', b'V', b'E', b'R', b'S', b'I', b'O', b'N', b'_', b'I', b'N',
    b'F', b'O', 0, 28, 0, 0, 0, b'G', b'r', b'o', b'u', b'p', 0, 0, 0, 16, 0, 3, 0, b'N', b'a',
    b'm', b'e', 0, 0, 0, 0, b'A', b'B', 0, 0,
];

/// CP1252 for the ASCII range the probe uses.
struct Cp1252;

impl VersionQueryAnsiCodec for Cp1252 {
    fn ansi_to_wide(&self, text: &[u8]) -> Option<Vec<u16>> {
        Some(text.iter().map(|&byte| u16::from(byte)).collect())
    }

    fn wide_to_ansi(&self, text: &[u16]) -> Option<Vec<u8>> {
        Some(text.iter().map(|&unit| unit as u8).collect())
    }
}

fn checked(command: &mut Command) -> Output {
    let output = command.output().expect("start bounded process");
    assert!(
        output.status.success(),
        "command failed: {command:?}\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn command_timeout(executable: &str, duration: &str) -> Command {
    let mut command = Command::new("/usr/bin/timeout");
    command.args(["--kill-after=3s", duration, executable]);
    command
}

#[test]
#[ignore = "requires installed Wine and MinGW"]
fn ver_query_value_w_converts_ne_values_like_wine() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let artifacts = workspace
        .join("target/test-artifacts/ne-query-oracle")
        .join(std::process::id().to_string());
    fs::create_dir_all(&artifacts).expect("create artifact directory");

    let probe = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/ne-query-oracle.c");
    let executable = artifacts.join("ne-query-oracle.exe");
    let mut compiler = command_timeout("/usr/bin/x86_64-w64-mingw32-gcc", "30s");
    compiler
        .args([
            "-std=c11",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-Wshadow",
            "-Wstrict-prototypes",
            "-Wmissing-prototypes",
        ])
        .arg(&probe)
        .arg("-o")
        .arg(&executable)
        .arg("-lversion");
    checked(&mut compiler);

    let prefix = artifacts.join("prefix");
    let mut wine = command_timeout("/usr/local/bin/wine", "60s");
    wine.arg(&executable)
        .env("WINEPREFIX", prefix)
        .env("WINEARCH", "win64")
        .env("WINEDEBUG", "-all")
        .env("WINEDLLOVERRIDES", "winemenubuilder.exe=d;mscoree,mshtml=")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY");
    let output = checked(&mut wine);
    let stdout = String::from_utf8(output.stdout).expect("Wine output is UTF-8");
    let field = |prefix: &str| -> String {
        stdout
            .split_whitespace()
            .find_map(|token| token.strip_prefix(prefix))
            .unwrap_or_else(|| panic!("missing {prefix} in Wine output:\n{stdout}"))
            .to_owned()
    };
    assert_eq!(field("ok="), "1", "Wine must find the value");
    let wine_len: usize = field("len=").parse().expect("len value");
    let wine_units = field("units=");

    let path: Vec<u16> = "\\Group\\Name".encode_utf16().collect();
    let value = query_value_w_ne(&BLOCK, &path, &Cp1252).expect("Rust finds the value");
    let NeValueW::Wide(units) = value else {
        panic!("Wine converts this path, so the Rust value must be wide");
    };
    assert_eq!(units.len(), wine_len, "returned length must match Wine");
    let rust_units: String = units.iter().map(|unit| format!("{unit:04x}")).collect();
    assert_eq!(
        rust_units, wine_units,
        "converted code units must match Wine"
    );
}
