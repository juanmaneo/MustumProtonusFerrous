//! Live Wine oracle for `cryptxml.dll` stub exports.
//!
//! This invokes the supplied Wine runner and `stubprobe.exe` against the built oracle DLL
//! (`target/oracle/wine-build/dlls/cryptxml/x86_64-windows/cryptxml.dll`) under
//! `target/oracle/prefix`. The probe calls each named export on a worker thread and reports
//! the exception record that `__wine_spec_unimplemented_stub` raises for stub exports.
//!
//! Run with: `cargo test -p mpf-cryptxml --test live_oracle`

use std::path::Path;
use std::process::Command;

use mpf_cryptxml::{stub_fault, STUB_EXPORTS};

#[test]
fn live_wine_stub_exports_match_the_model() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .and_then(Path::parent)
        .expect("crate manifest directory must be under <project>/crates/<crate>");
    let oracle = repo_root.join("target/oracle");
    let wine = oracle.join("wine-build/wine");
    let probe = oracle.join("probes/stubprobe.exe");
    let dll_directory = oracle.join("wine-build/dlls/cryptxml/x86_64-windows");
    let oracle_dll = dll_directory.join("cryptxml.dll");
    let prefix = oracle.join("prefix");

    for artifact in [&wine, &probe, &oracle_dll] {
        assert!(
            artifact.is_file(),
            "required Wine oracle artifact is missing: {}",
            artifact.display()
        );
    }
    assert!(
        prefix.is_dir(),
        "Wine oracle prefix is missing: {}",
        prefix.display()
    );

    let output = Command::new("timeout")
        .arg("60")
        .env("WINEPREFIX", &prefix)
        .env("WINEDEBUG", "-all")
        .arg(&probe)
        .arg("cryptxml.dll")
        .args(STUB_EXPORTS)
        .current_dir(repo_root)
        .env("WINEPREFIX", &prefix)
        .env("WINEDEBUG", "-all")
        .env("WINEDLLPATH", &dll_directory)
        .output()
        .expect("failed to launch the Wine stubprobe oracle");

    let stdout = String::from_utf8(output.stdout)
        .expect("stubprobe stdout should be UTF-8")
        .replace("\r\n", "\n");
    let stderr = String::from_utf8_lossy(&output.stderr).replace("\r\n", "\n");
    assert!(
        output.status.success(),
        "Wine oracle exited with {}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        stdout,
        stderr
    );

    let expected: Vec<String> = STUB_EXPORTS
        .iter()
        .map(|name| {
            let fault = stub_fault(name).expect("stub export must resolve to its fault");
            format!(
                "{} code=0x{:08x} flags=0x{:x} n=2 module=[{}] function=[{}]",
                name, fault.code, fault.flags, fault.module, fault.function
            )
        })
        .collect();
    let expected_stdout = format!("{}\n", expected.join("\n"));
    assert_eq!(stdout, expected_stdout, "Wine probe stderr:\n{stderr}");
}
