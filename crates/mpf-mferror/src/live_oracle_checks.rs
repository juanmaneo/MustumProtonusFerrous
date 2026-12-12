//! Live Wine 11.22 checks for the `mferror.mc` message table and compiled message resource.

use super::{Message, MESSAGES, STATUS_SEVERITY_ERROR, STATUS_SEVERITY_SUCCESS};
use std::{path::Path, process::Command};

fn repository_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("mpf-mferror should be under the repository crates directory")
}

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

fn source_rows() -> Vec<(u32, u32, String, String)> {
    let path = repository_root().join("target/wine/dlls/mferror/mferror.mc");
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("could not read {}: {error}", path.display()));

    source
        .split("MessageId=")
        .skip(1)
        .map(|section| {
            let (id, section) = section
                .split_once('\n')
                .expect("MessageId row should have a following line");
            let id = id
                .trim()
                .parse::<u32>()
                .unwrap_or_else(|error| panic!("invalid MessageId {id:?}: {error}"));
            let mut lines = section.lines();
            let severity = match lines.next().expect("severity line").trim() {
                "Severity=Error" => STATUS_SEVERITY_ERROR,
                "Severity=Success" => STATUS_SEVERITY_SUCCESS,
                other => panic!("unknown severity {other:?} for MessageId {id}"),
            };
            assert_eq!(lines.next(), Some("Facility=MF"), "MessageId {id} facility");
            let symbol = lines
                .next()
                .and_then(|line| line.strip_prefix("SymbolicName="))
                .unwrap_or_else(|| panic!("missing SymbolicName for MessageId {id}"))
                .to_owned();
            assert_eq!(
                lines.next(),
                Some("Language=ENU"),
                "MessageId {id} language"
            );

            let mut text = Vec::new();
            for line in lines {
                if line == "." {
                    break;
                }
                text.push(line);
            }
            assert!(!text.is_empty(), "empty message text for {symbol}");
            (id, severity, symbol, text.join("\n"))
        })
        .collect()
}

fn assert_source_matches_table() {
    let makefile_path = repository_root().join("target/wine/dlls/mferror/Makefile.in");
    let makefile = std::fs::read_to_string(&makefile_path)
        .unwrap_or_else(|error| panic!("could not read {}: {error}", makefile_path.display()));
    assert!(makefile.contains("MODULE    = mferror.dll"));
    assert!(makefile.contains("EXTRADLLFLAGS = -Wl,-noentry"));
    assert!(makefile.contains("mferror.mc"));

    let rows = source_rows();
    assert_eq!(rows.len(), MESSAGES.len(), "source message count");
    for ((id, severity, symbol, text), message) in rows.iter().zip(MESSAGES) {
        assert_eq!(*id, message.id, "{symbol} MessageId");
        assert_eq!(*severity, message.severity, "{symbol} severity");
        assert_eq!(symbol.as_str(), message.symbol, "source order and symbol");
        assert_eq!(text, message.text, "{symbol} message text");
    }
}

fn rust_message_record(message: &Message) -> String {
    let utf16 = message
        .text
        .encode_utf16()
        .chain([0x000d, 0x000a])
        .map(|unit| format!("{unit:04x}"))
        .collect::<String>();
    format!("{:08x}:{utf16}\n", message.hresult())
}

#[test]
fn source_mferror_mc_matches_every_rust_message() {
    assert_source_matches_table();
}

#[test]
fn live_wine_format_message_matches_all_mferror_entries() {
    assert_source_matches_table();

    let root = repository_root();
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let artifacts = root.join("target/mferror-live-oracle");
    let prefix = artifacts.join("prefix");
    let executable = artifacts.join("mferror-live-probe.exe");
    let source = crate_dir.join("src/live_probe.c");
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
    checked_output(&mut compiler, "MinGW-w64 mferror probe compilation");

    let mut wine = Command::new("timeout");
    wine.arg("90")
        .arg("wine")
        .arg(&executable)
        .current_dir(root)
        .env("WINEPREFIX", &prefix)
        .env("WINEARCH", "win64")
        .env("WINEDEBUG", "-all")
        .env("WINEDLLOVERRIDES", "winemenubuilder.exe=d;mscoree,mshtml=")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY");
    for message in MESSAGES {
        wine.arg(format!("{:08x}", message.hresult()));
    }
    let output = checked_output(&mut wine, "Wine mferror FormatMessageW probe");

    let expected = MESSAGES.iter().map(rust_message_record).collect::<String>();
    let actual = String::from_utf8(output.stdout)
        .expect("Wine mferror probe stdout should be UTF-8")
        .replace("\r\n", "\n");
    assert_eq!(actual, expected, "live mferror message resource");
}
