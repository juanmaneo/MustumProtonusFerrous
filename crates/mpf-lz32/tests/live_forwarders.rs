//! Live Wine 11.22 check for every `lz32.dll` name and ordinal forwarder.
//!
//! It requires installed Wine and MinGW-w64. The generated prefix and executable stay under
//! `target/`.

use mpf_lz32::{EXPORTS, MODULE_NAME};
use std::{path::Path, process::Command};

fn checked_output(command: &mut Command, label: &str) -> std::process::Output {
    let output = command
        .output()
        .unwrap_or_else(|error| panic!("failed to launch {label}: {error}"));
    assert!(
        output.status.success(),
        "{label} failed with {}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

#[test]
fn wine_resolves_all_lz32_names_and_ordinals_to_kernel32() {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = crate_dir
        .parent()
        .and_then(Path::parent)
        .expect("mpf-lz32 should be under the repository crates directory");
    let artifacts = root.join("target/lz32-live-oracle");
    let prefix = artifacts.join("prefix");
    let executable = artifacts.join("lz32-forwarder-oracle.exe");
    let source = crate_dir.join("tests/lz32-forwarder-oracle.c");
    std::fs::create_dir_all(&artifacts).expect("create target oracle directory");

    let mut compiler = Command::new("timeout");
    compiler
        .args(["30", "x86_64-w64-mingw32-gcc"])
        .args([
            "-std=c11",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-Wshadow",
            "-Wstrict-prototypes",
            "-Wmissing-prototypes",
        ])
        .arg(&source)
        .arg("-o")
        .arg(&executable);
    checked_output(&mut compiler, "MinGW-w64 lz32 probe compilation");

    let mut wine = Command::new("timeout");
    wine.arg("60")
        .arg("wine")
        .arg(&executable)
        .current_dir(root)
        .env("WINEPREFIX", &prefix)
        .env("WINEARCH", "win64")
        .env("WINEDEBUG", "-all")
        .env("WINEDLLOVERRIDES", "winemenubuilder.exe=d;mscoree,mshtml=")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY");
    for export in EXPORTS {
        wine.arg(export.name).arg(export.ordinal.to_string());
    }
    let output = checked_output(&mut wine, "Wine lz32 forwarder probe");

    let actual = String::from_utf8(output.stdout)
        .expect("Wine probe stdout should be UTF-8")
        .replace("\r\n", "\n");
    let expected = EXPORTS
        .iter()
        .map(|export| {
            format!(
                "{} ordinal={} named=kernel32 ordinal=kernel32\n",
                export.name, export.ordinal
            )
        })
        .collect::<String>();
    assert_eq!(actual, expected, "live {MODULE_NAME} forwarders differ");
}
