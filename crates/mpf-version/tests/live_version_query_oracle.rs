//! Opt-in comparison of non-ASCII `VerQueryValueW` key matching with Wine.
//!
//! Run with `cargo test -p mpf-version --test live_version_query_oracle -- --ignored --nocapture`.
//! Build artifacts stay under the workspace `target/` directory.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use mpf_version::query_value_w;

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

fn node(key: &[u16], children: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0; 2];
    bytes.extend(0u16.to_le_bytes());
    bytes.extend(0u16.to_le_bytes());
    bytes.extend(key.iter().copied().chain([0]).flat_map(u16::to_le_bytes));
    bytes.resize(bytes.len().next_multiple_of(4), 0);
    bytes.extend(children);
    let length = u16::try_from(bytes.len()).expect("test node fits in a WORD");
    bytes[..2].copy_from_slice(&length.to_le_bytes());
    bytes
}

fn child(key: u16) -> Vec<u8> {
    let mut bytes = vec![0; 2];
    bytes.extend(0u16.to_le_bytes());
    bytes.extend(0u16.to_le_bytes());
    bytes.extend([key, 0].into_iter().flat_map(u16::to_le_bytes));
    let length = u16::try_from(bytes.len()).expect("child node fits in a WORD");
    bytes[..2].copy_from_slice(&length.to_le_bytes());
    bytes.resize(bytes.len().next_multiple_of(4), 0);
    bytes
}

#[test]
#[ignore = "requires installed Wine and MinGW"]
fn non_ascii_key_matching_matches_wine() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let artifacts = workspace
        .join("target/test-artifacts/version-query-case-oracle")
        .join(std::process::id().to_string());
    fs::create_dir_all(&artifacts).expect("create artifact directory");

    let data_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    let executable = artifacts.join("version-query-case-oracle.exe");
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
        .arg(data_dir.join("version-query-case-oracle.c"))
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
    let wine_output = String::from_utf8(output.stdout).expect("Wine output is UTF-8");
    assert_eq!(
        wine_output.trim(),
        "ascii=1 latin=0 latin_exact=1 greek=0 greek_exact=1 cyrillic=0 cyrillic_exact=1 dotted_i=0 dotless_i_fold=0 sigma_upper=0 sigma_final=1 kelvin_fold=0 long_s_fold=0 null_root=1 empty_root=1"
    );

    let mut children = Vec::new();
    children.extend(child(u16::from(b'a')));
    children.extend(child(0x00e9));
    children.extend(child(0x03b2));
    children.extend(child(0x044f));
    children.extend(child(0x0069));
    children.extend(child(0x0131));
    children.extend(child(0x03c3));
    children.extend(child(0x03c2));
    children.extend(child(0x017f));
    let root = node(&"Root".encode_utf16().collect::<Vec<_>>(), &children);
    assert!(query_value_w(&root, &[]).is_some());
    assert!(query_value_w(&root, &[0]).is_some());
    assert!(query_value_w(&root, &[u16::from(b'\\')]).is_some());
    assert!(query_value_w(&root, &[u16::from(b'\\'), u16::from(b'A')]).is_some());
    for (uppercase, exact, label) in [
        (0x00c9, 0x00e9, "Latin"),
        (0x0392, 0x03b2, "Greek"),
        (0x042f, 0x044f, "Cyrillic"),
        (0x0130, 0x0069, "Turkish dotted I"),
        (0x03a3, 0x03c3, "Greek sigma"),
    ] {
        assert!(
            query_value_w(&root, &[u16::from(b'\\'), uppercase]).is_none(),
            "Rust should preserve case for the {label} key as Wine does"
        );
        assert!(
            query_value_w(&root, &[u16::from(b'\\'), exact]).is_some(),
            "Rust should match the exact {label} key as Wine does"
        );
    }

    let dotless = node(&"Root".encode_utf16().collect::<Vec<_>>(), &child(0x0131));
    assert!(query_value_w(&dotless, &[u16::from(b'\\'), u16::from(b'I')]).is_none());
    assert!(query_value_w(&dotless, &[u16::from(b'\\'), 0x0131]).is_some());

    let kelvin = node(&"Root".encode_utf16().collect::<Vec<_>>(), &child(0x212a));
    assert!(query_value_w(&kelvin, &[u16::from(b'\\'), u16::from(b'K')]).is_none());
    assert!(query_value_w(&kelvin, &[u16::from(b'\\'), 0x212a]).is_some());

    assert!(query_value_w(&root, &[u16::from(b'\\'), 0x03c2]).is_some());
    assert!(query_value_w(&root, &[u16::from(b'\\'), u16::from(b'S')]).is_none());
    assert!(query_value_w(&root, &[u16::from(b'\\'), 0x017f]).is_some());
}
