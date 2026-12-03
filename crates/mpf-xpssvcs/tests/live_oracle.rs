//! Live Wine oracle check for every named xpssvcs stub export.
//!
//! The Wine spec snapshot has nine named `@ stub NAME` entries and no unnamed entries or
//! architecture-conditional declarations. The supplied oracle DLL is the x86_64-windows build,
//! so this exercises every named stub in that build, not other architectures or ordinal-only
//! exports that could be added in the future.

use mpf_xpssvcs::{invoke_export, STUB_EXPORTS};
use std::{path::PathBuf, process::Command};

fn run_live_probe() -> String {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let project_root = manifest_dir.join("../..");
    let oracle = project_root.join("target/oracle");
    let oracle_dll = oracle.join("wine-build/dlls/xpssvcs/x86_64-windows/xpssvcs.dll");
    assert!(
        oracle_dll.is_file(),
        "x86_64 xpssvcs oracle DLL must exist at {}",
        oracle_dll.display()
    );

    let output = Command::new("timeout")
        .arg("60")
        .arg(oracle.join("wine-build/wine"))
        .arg(oracle.join("probes/stubprobe.exe"))
        .arg("xpssvcs.dll")
        .args(STUB_EXPORTS)
        .env("WINEPREFIX", oracle.join("prefix"))
        .env("WINEDEBUG", "-all")
        .env("WINEDLLPATH", oracle.join("wine-build/dlls"))
        .output()
        .expect("timeout and the Wine oracle must be runnable");

    assert!(
        output.status.success(),
        "Wine stub probe must exit successfully; stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    String::from_utf8(output.stdout)
        .expect("Wine probe stdout must be UTF-8")
        .replace("\r\n", "\n")
}

#[test]
fn live_wine_rows_match_the_model_for_every_named_stub_export() {
    let actual = run_live_probe();
    let expected: String = STUB_EXPORTS
        .iter()
        .map(|&name| {
            let record = invoke_export(name).expect("every public stub export has a model");
            format!(
                "{name} code=0x{:08x} flags=0x{:x} n={} module=[{}] function=[{}]\n",
                record.code, record.flags, record.number_parameters, record.module, record.function
            )
        })
        .collect();

    assert_eq!(
        actual, expected,
        "the live Wine probe rows must match the Rust model in export-table order"
    );
}
