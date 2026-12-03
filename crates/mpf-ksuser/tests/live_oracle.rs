//! Live Wine oracle check for every named `ksuser` export.
//!
//! This runs the x86_64 Wine build's `stubprobe.exe` against the generated `ksuser.dll` in
//! `target/oracle/wine-build/dlls/ksuser/x86_64-windows/` and compares every stdout row with the
//! crate's export model. Wine's unimplemented-stub diagnostics are expected on stderr.

use mpf_ksuser::{stub_for_export, stub_for_ordinal, StubException, EXPORTS};
use std::path::{Path, PathBuf};
use std::process::Command;

const DLL_NAME: &str = "ksuser.dll";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("mpf-ksuser should be under the repository's crates directory")
        .to_path_buf()
}

fn expected_row(name: &str, stub: StubException) -> String {
    format!(
        "{name} code=0x{:08x} flags=0x{:x} n={} module=[{}] function=[{}]\n",
        stub.code, stub.flags, stub.number_parameters, stub.module, stub.function
    )
}

#[test]
fn live_wine_stub_records_match_every_named_export() {
    assert_eq!(EXPORTS.len(), 4, "ksuser.spec has four named exports");

    let root = repo_root();
    let oracle = root.join("target/oracle");
    let wine = oracle.join("wine-build/wine");
    let probe = oracle.join("probes/stubprobe.exe");
    let prefix = oracle.join("prefix");
    let dll_directory = oracle.join("wine-build/dlls");
    let dll = dll_directory.join("ksuser/x86_64-windows/ksuser.dll");

    for (label, path) in [
        ("Wine executable", &wine),
        ("stubprobe executable", &probe),
        ("Wine prefix", &prefix),
        ("ksuser oracle DLL", &dll),
    ] {
        assert!(path.exists(), "missing {label}: {}", path.display());
    }

    let output = Command::new("timeout")
        .arg("60")
        .arg(&wine)
        .arg(&probe)
        .arg(DLL_NAME)
        .args(EXPORTS.iter().map(|export| export.name))
        .current_dir(&root)
        .env("WINEPREFIX", &prefix)
        .env("WINEDEBUG", "-all")
        .env("WINEDLLPATH", &dll_directory)
        .output()
        .expect("failed to launch the live Wine ksuser probe");

    assert!(
        output.status.success(),
        "Wine ksuser probe failed with {}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let mut expected = String::new();
    for export in EXPORTS {
        let stub = (export.stub)();
        assert_eq!(
            stub_for_export(export.name),
            Some(stub),
            "named lookup differs for {}",
            export.name
        );
        assert_eq!(
            stub_for_ordinal(export.ordinal),
            Some(stub),
            "ordinal {} lookup differs for {}",
            export.ordinal,
            export.name
        );
        expected.push_str(&expected_row(export.name, stub));
    }

    let actual = String::from_utf8(output.stdout)
        .expect("Wine probe stdout should contain UTF-8 records")
        .replace("\r\n", "\n");
    assert_eq!(
        actual,
        expected,
        "complete live Wine stdout must match all named exports; stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
