//! Live comparison against Wine's `stubprobe.exe` for every named winbio export.
//!
//! The probe calls each export on a worker thread and reports the exception record raised by the
//! spec stub. The oracle artifacts are intentionally required rather than silently skipped.

use mpf_winbio::{export_stub, EXPORTS, MODULE};
use std::path::PathBuf;
use std::process::Command;

const PROBE_TIMEOUT_SECONDS: &str = "60";

#[test]
fn live_wine_matches_every_named_export_stub() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let oracle = root.join("target/oracle");
    let wine = oracle.join("wine-build/wine");
    let probe = oracle.join("probes/stubprobe.exe");
    let dll_directory = oracle.join("wine-build/dlls");
    let dll = dll_directory
        .join("winbio")
        .join("x86_64-windows")
        .join(MODULE);
    let prefix = oracle.join("prefix");

    for required_file in [&wine, &probe, &dll] {
        assert!(
            required_file.is_file(),
            "required Wine oracle artifact is missing: {}",
            required_file.display()
        );
    }
    assert!(
        prefix.is_dir(),
        "Wine oracle prefix is missing: {}",
        prefix.display()
    );

    let output = Command::new("timeout")
        .arg(PROBE_TIMEOUT_SECONDS)
        .arg(&wine)
        .arg(&probe)
        .arg(MODULE)
        .args(EXPORTS.iter().map(|export| export.name))
        .current_dir(&root)
        .env("WINEPREFIX", &prefix)
        .env("WINEDEBUG", "-all")
        .env("WINEDLLPATH", &dll_directory)
        .output()
        .expect("`timeout` and the Wine oracle must be runnable");

    let stdout = String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "Wine probe failed with {}; stdout:\n{}; stderr:\n{}",
        output.status,
        stdout,
        stderr
    );

    let observed: Vec<_> = stdout.lines().collect();
    let expected: Vec<_> = EXPORTS
        .iter()
        .map(|export| {
            let exception = export_stub(export.name)
                .expect("every inventory entry must have a modeled stub exception");
            format!(
                "{} code=0x{:08x} flags=0x{:x} n={} module=[{}] function=[{}]",
                export.name,
                exception.code,
                exception.flags,
                exception.number_parameters,
                exception.module,
                exception.function
            )
        })
        .collect();

    assert_eq!(
        observed.len(),
        EXPORTS.len(),
        "stubprobe must emit exactly one row for each named export; stdout:\n{}; stderr:\n{}",
        stdout,
        stderr
    );
    assert_eq!(
        observed,
        expected.iter().map(String::as_str).collect::<Vec<_>>()
    );
}
