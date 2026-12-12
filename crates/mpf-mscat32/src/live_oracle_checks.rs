//! Live Wine 11.22 checks for the `mscat32.dll` export surface and generated stubs.

use super::{ExportKind, EXPORTS};
use std::{path::Path, process::Command};

fn repository_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("mpf-mscat32 should be under the repository crates directory")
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

fn assert_spec_matches_table() {
    let spec_path = repository_root().join("target/wine/dlls/mscat32/mscat32.spec");
    let spec = std::fs::read_to_string(&spec_path)
        .unwrap_or_else(|error| panic!("could not read {}: {error}", spec_path.display()));
    let mut next_ordinal = 1u16;
    let rows = spec
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }

            let fields = line.split_whitespace().collect::<Vec<_>>();
            let ordinal = if fields[0] == "@" {
                next_ordinal
            } else {
                fields[0]
                    .parse::<u16>()
                    .unwrap_or_else(|error| panic!("invalid ordinal in {line:?}: {error}"))
            };
            next_ordinal = ordinal
                .checked_add(1)
                .expect("spec ordinal should not overflow");

            let is_forward = fields.contains(&"stdcall");
            let name = if is_forward {
                fields
                    .iter()
                    .find(|field| field.contains('('))
                    .expect("stdcall spec row should have a declaration")
                    .split_once('(')
                    .expect("stdcall declaration should have a signature")
                    .0
            } else {
                assert!(fields.contains(&"stub"), "unknown spec row {line:?}");
                fields[2]
            };
            let target = is_forward.then(|| *fields.last().expect("forward target"));
            let private = fields.contains(&"-private") || fields.contains(&"stub");
            Some((name, ordinal, target, private))
        })
        .collect::<Vec<_>>();

    assert_eq!(rows.len(), EXPORTS.len(), "source spec export count");
    for (row, export) in rows.iter().zip(EXPORTS) {
        let expected_target = match export.kind {
            ExportKind::Forwarded(target) => Some(target),
            ExportKind::Stub => None,
        };
        assert_eq!(
            *row,
            (export.name, export.ordinal, expected_target, export.private),
            "source spec row for {}",
            export.name
        );
    }
}

#[test]
fn live_wine_matches_all_mscat32_forwards_and_stub_records() {
    assert_spec_matches_table();

    let root = repository_root();
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let artifacts = root.join("target/mscat32-live-oracle");
    let prefix = artifacts.join("prefix");
    let executable = artifacts.join("mscat32-live-probe.exe");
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
    checked_output(&mut compiler, "MinGW-w64 mscat32 probe compilation");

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
        let target = match export.kind {
            ExportKind::Forwarded(target) => target
                .strip_prefix("wintrust.")
                .expect("every mscat32 forward should target wintrust"),
            ExportKind::Stub => "",
        };
        wine.arg(export.name)
            .arg(export.ordinal.to_string())
            .arg(target);
    }
    let output = checked_output(&mut wine, "Wine mscat32 export probe");

    let expected_exports = EXPORTS
        .iter()
        .map(|export| match export.kind {
            ExportKind::Forwarded(target) => format!(
                "{} ordinal={} forward={}\n",
                export.name, export.ordinal, target
            ),
            ExportKind::Stub => format!("{} ordinal={} stub\n", export.name, export.ordinal),
        })
        .collect::<String>();
    let actual_exports = String::from_utf8(output.stdout)
        .expect("Wine export probe stdout should be UTF-8")
        .replace("\r\n", "\n");
    assert_eq!(actual_exports, expected_exports, "live mscat32 exports");

    for export in EXPORTS {
        if export.kind != ExportKind::Stub {
            continue;
        }

        let mut wine = Command::new("timeout");
        wine.arg("20")
            .arg("wine")
            .arg(&executable)
            .arg("--stub")
            .arg(export.name)
            .current_dir(root)
            .env("WINEPREFIX", &prefix)
            .env("WINEARCH", "win64")
            .env("WINEDEBUG", "-all")
            .env("WINEDLLOVERRIDES", "winemenubuilder.exe=d;mscoree,mshtml=")
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY");
        let output = wine
            .output()
            .unwrap_or_else(|error| panic!("failed to launch Wine stub probe: {error}"));
        let actual = String::from_utf8(output.stdout)
            .expect("Wine stub probe stdout should be UTF-8")
            .replace("\r\n", "\n");
        let expected = super::stub_for_export(export.name)
            .expect("every stub export should have a Rust record");
        let expected = format!(
            "code=0x{:08x} flags=0x{:x} count={} module={} function={}\n",
            expected.code,
            expected.flags,
            expected.number_parameters,
            expected.module,
            expected.function
        );
        assert_eq!(
            actual,
            expected,
            "live Wine exception record for {} (status {})\nstderr:\n{}",
            export.name,
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
