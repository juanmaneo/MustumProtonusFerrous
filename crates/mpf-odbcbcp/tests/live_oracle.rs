//! Runs the real Wine `odbcbcp` oracle against every named stub in the public export table.
//!
//! This uses the x86_64 Wine build and its generated `odbcbcp.dll` under `target/oracle`.

use mpf_odbcbcp::{export_stub, StubException, EXPORTS};
use std::path::{Path, PathBuf};
use std::process::Command;

const DLL_NAME: &str = "odbcbcp.dll";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("mpf-odbcbcp should be under the repository's crates directory")
        .to_path_buf()
}

fn expected_record(name: &str, stub: StubException) -> String {
    format!(
        "{name} code=0x{:08x} flags=0x{:x} n={} module=[{}] function=[{}]\n",
        stub.code, stub.flags, stub.number_parameters, stub.module, stub.function
    )
}

#[test]
fn live_wine_stub_records_match_every_named_export() {
    assert_eq!(EXPORTS.len(), 28, "the odbcbcp spec has 28 named stubs");

    let root = repo_root();
    let oracle = root.join("target/oracle");
    let wine = oracle.join("wine-build/wine");
    let dll_dir = oracle.join("wine-build/dlls");
    let dll = dll_dir.join("odbcbcp/x86_64-windows/odbcbcp.dll");
    let probe = oracle.join("probes/stubprobe.exe");
    let prefix = oracle.join("prefix");

    for (label, path) in [
        ("Wine executable", &wine),
        ("odbcbcp oracle DLL", &dll),
        ("stubprobe executable", &probe),
        ("Wine prefix", &prefix),
    ] {
        assert!(path.exists(), "missing {label}: {}", path.display());
    }

    let mut command = Command::new("timeout");
    command
        .arg("60")
        .arg(&wine)
        .arg(&probe)
        .arg(DLL_NAME)
        .current_dir(&root)
        .env("WINEPREFIX", &prefix)
        .env("WINEDEBUG", "-all")
        .env("WINEDLLPATH", &dll_dir);

    for (name, _) in EXPORTS.iter() {
        command.arg(name);
    }

    let output = command
        .output()
        .expect("failed to launch timeout with the Wine stub probe");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "Wine stub probe failed with {}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        stderr
    );

    let actual = String::from_utf8(output.stdout)
        .expect("Wine stub probe stdout should contain UTF-8 records")
        .replace("\r\n", "\n");
    let mut expected = String::new();
    for (name, helper) in EXPORTS.iter() {
        let stub = helper();
        assert_eq!(
            export_stub(name),
            Some(stub),
            "public lookup differs from the helper for {name}"
        );
        expected.push_str(&expected_record(name, stub));
    }

    assert_eq!(
        actual, expected,
        "complete Wine stdout must match the crate models"
    );
}
