//! Runs the built Wine oracle against every named `@ stub` export in the spec.

use mpf_wmasf::{export_stub, EXPORT_DECLARATIONS, MODULE, STUB_DECLARATIONS, STUB_EXPORTS};
use std::path::PathBuf;
use std::process::Command;

#[test]
fn live_wine_matches_every_named_stub_record() {
    assert_eq!(STUB_EXPORTS.len(), EXPORT_DECLARATIONS);
    assert_eq!(STUB_EXPORTS.len(), STUB_DECLARATIONS);

    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let oracle = repo.join("target/oracle");
    let output = Command::new("timeout")
        .arg("60")
        .arg(oracle.join("wine-build/wine"))
        .arg(oracle.join("probes/stubprobe.exe"))
        .arg(MODULE)
        .args(STUB_EXPORTS.iter().copied())
        .env("WINEPREFIX", oracle.join("prefix"))
        .env("WINEDEBUG", "-all")
        .env("WINEDLLPATH", oracle.join("wine-build/dlls"))
        .output()
        .expect("`timeout` and the Wine oracle must be runnable");

    assert!(
        output.status.success(),
        "stubprobe must exit successfully (status {:?}); stderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );

    let live_stdout = String::from_utf8(output.stdout)
        .expect("probe stdout must be UTF-8")
        .replace("\r\n", "\n");
    let modeled_stdout: String = STUB_EXPORTS
        .iter()
        .map(|name| {
            let record = export_stub(name).expect("every table entry must resolve to a stub");
            format!(
                "{name} code=0x{:08x} flags=0x{:x} n={} module=[{}] function=[{}]\n",
                record.code, record.flags, record.number_parameters, record.module, record.function
            )
        })
        .collect();

    assert_eq!(
        live_stdout,
        modeled_stdout,
        "all {} named wmasf stub records from live Wine must match the Rust model",
        STUB_EXPORTS.len()
    );
}
