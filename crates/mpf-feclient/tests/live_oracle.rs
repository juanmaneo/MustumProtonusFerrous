//! Live Wine-oracle check for every named `feclient.dll` stub export.
//!
//! `EXPORTS` supplies both the probe arguments and the expected row order. The oracle is the
//! x86_64 Windows DLL under `target/oracle/wine-build`; other architectures are not exercised.
//! Wine's stub diagnostics go to stderr, so this compares the probe's complete machine-readable
//! stdout after normalizing CRLF.

use std::{path::PathBuf, process::Command};

use mpf_feclient::{wine_spec_unimplemented_stub, EXPORTS};

const MODULE_NAME: &str = "feclient.dll";

#[test]
fn live_wine_output_matches_all_export_models() {
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("CARGO_MANIFEST_DIR should be crates/mpf-feclient")
        .to_path_buf();
    let wine = repo_root.join("target/oracle/wine-build/wine");
    let probe = repo_root.join("target/oracle/probes/stubprobe.exe");
    let prefix = repo_root.join("target/oracle/prefix");
    let dll_directory = repo_root.join("target/oracle/wine-build/dlls");
    let oracle_dll = dll_directory.join("feclient/x86_64-windows/feclient.dll");

    assert!(
        oracle_dll.is_file(),
        "expected x86_64 Wine oracle DLL at {}",
        oracle_dll.display()
    );

    let output = Command::new("timeout")
        .arg("60")
        .arg(wine)
        .arg(probe)
        .arg(MODULE_NAME)
        .args(EXPORTS.iter().copied())
        .current_dir(&repo_root)
        .env("WINEPREFIX", prefix)
        .env("WINEDEBUG", "-all")
        .env("WINEDLLPATH", dll_directory)
        .output()
        .expect("failed to launch Wine stubprobe oracle");

    let stdout = String::from_utf8(output.stdout).expect("stubprobe stdout should be UTF-8");
    let stdout = stdout.replace("\r\n", "\n");
    let stderr = String::from_utf8_lossy(&output.stderr).replace("\r\n", "\n");
    assert!(
        output.status.success(),
        "Wine stubprobe exited with {}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        stdout,
        stderr
    );

    let expected = EXPORTS
        .iter()
        .map(|function| {
            let record = wine_spec_unimplemented_stub(MODULE_NAME, function);
            format!(
                "{} code=0x{:x} flags=0x{:x} n={} module=[{}] function=[{}]",
                function,
                record.code,
                record.flags,
                record.number_parameters,
                record.module,
                record.function
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";

    assert_eq!(
        stdout, expected,
        "live Wine output differs from Rust stub models"
    );
}
