//! Live Wine oracle for `resutils.dll`: invoke every named export from the public table through
//! Wine's `stubprobe.exe` and compare the exception rows with the Rust helpers.
//!
//! Each probe process takes at most 16 names. The rows are concatenated in spec order, and CRLF
//! from Windows stdout is normalized to LF before comparison.

use mpf_resutils::EXPORTS;
use std::path::PathBuf;
use std::process::Command;

const BATCH_SIZE: usize = 16;

fn probe_batch(names: &[&str]) -> String {
    let oracle = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("target/oracle");
    let output = Command::new("timeout")
        .arg("60")
        .arg(oracle.join("wine-build/wine"))
        .arg(oracle.join("probes/stubprobe.exe"))
        .arg("resutils.dll")
        .args(names)
        .env("WINEPREFIX", oracle.join("prefix"))
        .env("WINEDEBUG", "-all")
        .env("WINEDLLPATH", oracle.join("wine-build/dlls"))
        .output()
        .expect("`timeout` and the Wine oracle must be runnable");

    assert!(
        output.status.success(),
        "stubprobe must exit 0: status={:?}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    String::from_utf8(output.stdout)
        .expect("probe stdout must be UTF-8")
        .replace("\r\n", "\n")
}

#[test]
fn live_wine_matches_every_named_export_stub() {
    assert_eq!(
        EXPORTS.len(),
        71,
        "resutils.spec has 71 named @stub exports"
    );

    let mut actual = String::new();
    for batch in EXPORTS.chunks(BATCH_SIZE) {
        let names: Vec<&str> = batch.iter().map(|(name, _)| *name).collect();
        actual.push_str(&probe_batch(&names));
    }

    let expected: String = EXPORTS
        .iter()
        .map(|(name, helper)| {
            let record = helper();
            format!(
                "{name} code=0x{:08x} flags=0x{:x} n={} module=[{}] function=[{}]\n",
                record.code, record.flags, record.number_parameters, record.module, record.function,
            )
        })
        .collect();

    assert_eq!(
        actual, expected,
        "every Wine probe output line must match its Rust export helper"
    );
}
