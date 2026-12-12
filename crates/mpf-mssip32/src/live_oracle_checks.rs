//! Source and live Wine 11.22 checks for mssip32 exports and generated entry behavior.

use super::{
    dll_register_server, dll_unregister_server, export, wine_spec_unimplemented_stub, Export,
    ExportKind, EXPORTS,
};
use std::{path::Path, process::Command};

fn repository_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("mpf-mssip32 should be under the repository crates directory")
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

fn source_exports() -> Vec<(String, u16, ExportKind, bool)> {
    let path = repository_root().join("target/wine/dlls/mssip32/mssip32.spec");
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("could not read {}: {error}", path.display()));

    source
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
        .enumerate()
        .map(|(index, line)| {
            let fields = line.split_whitespace().collect::<Vec<_>>();
            assert_eq!(
                fields.first(),
                Some(&"@"),
                "unknown ordinal syntax: {line:?}"
            );
            let ordinal = u16::try_from(index + 1).expect("mssip32 ordinal fits u16");

            let (name, kind, private) = match fields.get(1).copied() {
                Some("stub") => {
                    assert_eq!(fields.len(), 3, "unexpected stub syntax: {line:?}");
                    (fields[2], ExportKind::Stub, true)
                }
                Some("stdcall") => {
                    assert_eq!(fields.get(2), Some(&"-private"), "stdcall must be private");
                    let declaration = fields
                        .get(3)
                        .expect("private stdcall declaration")
                        .split_once('(')
                        .expect("private stdcall signature")
                        .0;
                    (declaration, ExportKind::StdcallPrivate, true)
                }
                _ => panic!("unknown mssip32.spec row {line:?}"),
            };

            (name.to_owned(), ordinal, kind, private)
        })
        .collect()
}

fn assert_source_matches_table() {
    let makefile_path = repository_root().join("target/wine/dlls/mssip32/Makefile.in");
    let makefile = std::fs::read_to_string(&makefile_path)
        .unwrap_or_else(|error| panic!("could not read {}: {error}", makefile_path.display()));
    assert!(makefile.contains("MODULE    = mssip32.dll"));

    let rows = source_exports();
    assert_eq!(rows.len(), EXPORTS.len(), "source export count");
    for (row, entry) in rows.iter().zip(EXPORTS) {
        assert_eq!(
            row,
            &(
                entry.name.to_owned(),
                entry.ordinal,
                entry.kind,
                entry.private
            ),
            "source row for {}",
            entry.name
        );
    }
}

fn assert_winebuild_definition_matches_table(artifacts: &Path) {
    let spec = repository_root().join("target/wine/dlls/mssip32/mssip32.spec");
    let definition = artifacts.join("mssip32.def");
    let mut winebuild = Command::new("timeout");
    winebuild
        .args(["30", "winebuild", "--def", "-E"])
        .arg(&spec)
        .arg("-o")
        .arg(&definition);
    checked_output(&mut winebuild, "Wine 11.22 mssip32 winebuild definition");

    let actual = std::fs::read_to_string(&definition)
        .unwrap_or_else(|error| panic!("could not read {}: {error}", definition.display()))
        .lines()
        .filter(|line| line.contains(" PRIVATE"))
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let expected = EXPORTS
        .iter()
        .map(|entry| format!("  {} @{} PRIVATE", entry.name, entry.ordinal))
        .collect::<Vec<_>>();
    assert_eq!(actual, expected, "winebuild .def rows");
}

fn wine_command(root: &Path, prefix: &Path, executable: &Path) -> Command {
    let mut wine = Command::new("timeout");
    wine.arg("30")
        .arg("wine")
        .arg(executable)
        .current_dir(root)
        .env("WINEPREFIX", prefix)
        .env("WINEARCH", "win64")
        .env("WINEDEBUG", "-all")
        .env("WINEDLLOVERRIDES", "winemenubuilder.exe=d;mscoree,mshtml=")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY");
    wine
}

fn expected_call(export: Export) -> String {
    match export.kind {
        ExportKind::Stub => {
            let record = wine_spec_unimplemented_stub("mssip32.dll", export.name);
            format!(
                "code=0x{:08x} flags=0x{:x} count={} module={} function={}\n",
                record.code, record.flags, record.number_parameters, record.module, record.function
            )
        }
        ExportKind::StdcallPrivate => {
            let result = match export.name {
                "DllRegisterServer" => dll_register_server(),
                "DllUnregisterServer" => dll_unregister_server(),
                _ => panic!("unmodeled private stdcall {}", export.name),
            };
            format!("returned=0x{:08x}\n", result as u32)
        }
    }
}

#[test]
fn pinned_mssip32_source_matches_the_rust_model() {
    assert_source_matches_table();
}

#[test]
fn live_wine_matches_all_mssip32_exports_and_entry_behavior() {
    assert_source_matches_table();

    let root = repository_root();
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let artifacts = root.join("target/mssip32-live-oracle");
    let prefix = artifacts.join("prefix");
    let executable = artifacts.join("mssip32-live-probe.exe");
    let source = crate_dir.join("src/live_probe.c");
    std::fs::create_dir_all(&artifacts).expect("create target oracle directory");
    assert_winebuild_definition_matches_table(&artifacts);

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
    checked_output(&mut compiler, "MinGW-w64 mssip32 probe compilation");

    let mut wine = wine_command(root, &prefix, &executable);
    for entry in EXPORTS {
        let kind = match entry.kind {
            ExportKind::Stub => "stub",
            ExportKind::StdcallPrivate => "private",
        };
        wine.arg(entry.name)
            .arg(entry.ordinal.to_string())
            .arg(kind);
    }
    let output = checked_output(&mut wine, "Wine mssip32 export probe");
    let expected_exports = EXPORTS
        .iter()
        .map(|entry| {
            let kind = match entry.kind {
                ExportKind::Stub => "stub",
                ExportKind::StdcallPrivate => "private",
            };
            format!("{} ordinal={} kind={}\n", entry.name, entry.ordinal, kind)
        })
        .collect::<String>();
    let actual_exports = String::from_utf8(output.stdout)
        .expect("Wine mssip32 export output should be UTF-8")
        .replace("\r\n", "\n");
    assert_eq!(actual_exports, expected_exports, "live mssip32 exports");

    for entry in EXPORTS {
        let mut wine = wine_command(root, &prefix, &executable);
        wine.arg("--call").arg(entry.name);
        let output = wine
            .output()
            .unwrap_or_else(|error| panic!("failed to launch Wine call probe: {error}"));
        let exit_code = output.status.code();
        assert!(
            exit_code.is_some_and(|code| code != 124 && code != 137),
            "Wine call probe for {} timed out or was killed; status {}\nstderr:\n{}",
            entry.name,
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
        let actual = String::from_utf8(output.stdout)
            .expect("Wine call output should be UTF-8")
            .replace("\r\n", "\n");
        assert_eq!(
            actual,
            expected_call(entry),
            "live mssip32 behavior for {} (status {})\nstderr:\n{}",
            entry.name,
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
    }

    for name in ["DllRegisterServer", "DllUnregisterServer"] {
        assert_eq!(
            export(name).expect("private export").kind,
            ExportKind::StdcallPrivate
        );
    }
}
