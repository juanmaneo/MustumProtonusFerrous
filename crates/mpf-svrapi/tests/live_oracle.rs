//! Live Wine oracle for every named `svrapi.dll` spec stub.
//!
//! Expected rows are rendered from this crate's public export table and stub-record helper; no
//! captured oracle output is embedded here.

use mpf_svrapi::{stub_for_export, wine_spec_unimplemented_stub, MODULE, STUB_EXPORTS};
use std::path::PathBuf;
use std::process::Command;

fn probe_stdout() -> String {
    let project_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let oracle = project_root.join("target/oracle");
    let output = Command::new("timeout")
        .arg("60")
        .arg(oracle.join("wine-build/wine"))
        .arg(oracle.join("probes/stubprobe.exe"))
        .arg("svrapi.dll")
        .args(STUB_EXPORTS)
        .env("WINEPREFIX", oracle.join("prefix"))
        .env("WINEDEBUG", "-all")
        .env("WINEDLLPATH", oracle.join("wine-build/dlls"))
        .output()
        .expect("`timeout` and the supplied Wine oracle/probe must be runnable");

    // Require a clean probe exit so rows from a failed run cannot pass as oracle results.
    assert!(
        output.status.success(),
        "probe exited unexpectedly: {:?}; stderr: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );

    String::from_utf8(output.stdout)
        .expect("probe stdout must be UTF-8")
        .replace("\r\n", "\n")
}

#[test]
fn live_wine_rows_match_every_named_stub_record() {
    assert_eq!(STUB_EXPORTS.len(), 20);
    let stdout = probe_stdout();
    let actual_rows = stdout.lines().collect::<Vec<_>>();
    assert_eq!(
        actual_rows.len(),
        STUB_EXPORTS.len(),
        "probe must print exactly one row for every named spec stub"
    );

    for (function, actual_row) in STUB_EXPORTS.iter().copied().zip(actual_rows) {
        let record = stub_for_export(function).expect("every public stub name must be mapped");
        assert_eq!(
            record,
            wine_spec_unimplemented_stub(MODULE, function),
            "Rust record for {function}"
        );
        let expected_row = format!(
            "{} code=0x{:08x} flags=0x{:x} n={} module=[{}] function=[{}]",
            record.function,
            record.code,
            record.flags,
            record.number_parameters,
            record.module,
            record.function
        );
        assert_eq!(actual_row, expected_row, "live oracle row for {function}");
    }
}
