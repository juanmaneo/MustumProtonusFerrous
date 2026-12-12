//! Live Wine 11.22 checks for the `normaliz.dll` forwarder table.

use super::{ordinal, ArgKind, Export, EXPORTS, ORDINAL_BASE};
use std::{path::Path, process::Command};

fn repository_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("mpf-normaliz should be under the repository crates directory")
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

fn source_rows() -> Vec<(String, Vec<ArgKind>, String, String)> {
    let path = repository_root().join("target/wine/dlls/normaliz/normaliz.spec");
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("could not read {}: {error}", path.display()));

    source
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
        .map(|line| {
            let declaration = line
                .trim()
                .strip_prefix("@ stdcall ")
                .unwrap_or_else(|| panic!("unknown normaliz.spec row {line:?}"));
            let (signature, target) = declaration
                .split_once(')')
                .unwrap_or_else(|| panic!("missing signature close in {line:?}"));
            let (name, args) = signature
                .split_once('(')
                .unwrap_or_else(|| panic!("missing signature open in {line:?}"));
            let args = args
                .split_whitespace()
                .map(|arg| match arg {
                    "long" => ArgKind::Long,
                    "ptr" => ArgKind::Ptr,
                    "wstr" => ArgKind::Wstr,
                    other => panic!("unknown normaliz.spec argument {other:?}"),
                })
                .collect();
            let (module, function) = target
                .trim()
                .split_once('.')
                .unwrap_or_else(|| panic!("missing forward target in {line:?}"));
            (
                name.to_owned(),
                args,
                module.to_owned(),
                function.to_owned(),
            )
        })
        .collect()
}

fn assert_source_matches_table() {
    let makefile_path = repository_root().join("target/wine/dlls/normaliz/Makefile.in");
    let makefile = std::fs::read_to_string(&makefile_path)
        .unwrap_or_else(|error| panic!("could not read {}: {error}", makefile_path.display()));
    assert!(makefile.contains("MODULE    = normaliz.dll"));
    assert!(makefile.contains("IMPORTLIB = normaliz"));
    assert!(makefile.contains("-Wl,-noentry"));
    assert!(makefile.contains("normaliz.spec"));

    let rows = source_rows();
    assert_eq!(rows.len(), EXPORTS.len(), "source export count");
    for (index, ((name, args, module, function), export)) in rows.iter().zip(EXPORTS).enumerate() {
        assert_eq!(name, export.name, "source export order");
        assert_eq!(args, export.args, "{name} arguments");
        assert_eq!(module, export.forward_module, "{name} forward module");
        assert_eq!(function, export.forward_name, "{name} forward name");
        assert_eq!(
            ordinal(export.name),
            Some(ORDINAL_BASE + index as u16),
            "{name} Wine-assigned ordinal"
        );
    }
}

fn expected_forward_record(export: &Export) -> String {
    format!(
        "{} ordinal={} forward={}.{}\n",
        export.name,
        ordinal(export.name).expect("every source export has an ordinal"),
        export.forward_module,
        export.forward_name
    )
}

#[test]
fn source_normaliz_spec_matches_every_rust_forward() {
    assert_source_matches_table();
}

#[test]
fn live_wine_resolves_all_normaliz_names_and_ordinals_to_kernel32() {
    assert_source_matches_table();

    let root = repository_root();
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let artifacts = root.join("target/normaliz-live-oracle");
    let prefix = artifacts.join("prefix");
    let executable = artifacts.join("normaliz-live-probe.exe");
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
    checked_output(&mut compiler, "MinGW-w64 normaliz probe compilation");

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
        assert_eq!(export.forward_module, "kernel32");
        wine.arg(export.name)
            .arg(
                ordinal(export.name)
                    .expect("every export has an ordinal")
                    .to_string(),
            )
            .arg(export.forward_name);
    }
    let output = checked_output(&mut wine, "Wine normaliz export probe");

    let expected = EXPORTS
        .iter()
        .map(expected_forward_record)
        .collect::<String>();
    let actual = String::from_utf8(output.stdout)
        .expect("Wine normaliz probe stdout should be UTF-8")
        .replace("\r\n", "\n");
    assert_eq!(actual, expected, "live normaliz forwarder resolution");
}
