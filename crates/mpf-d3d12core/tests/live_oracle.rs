//! Live x86-64 Wine oracle for every named `d3d12core.dll` stub export.
//!
//! `objdump -p` on the supplied oracle PE reports PE32+ x86-64, export base 1, and exactly two
//! named exports: `D3D12GetInterface` at ordinal 1 and `D3D12SDKVersion` at ordinal 2. There are no
//! ordinal-only exports. This test resolves every named export through Wine's `stubprobe.exe` and
//! compares the observed exception records with the crate model. Other architectures are not
//! covered by the supplied oracle artifacts.

use mpf_d3d12core::{export_stub, EXPORTS};
use std::path::PathBuf;
use std::process::Command;

const DLL_NAME: &str = "d3d12core.dll";

#[test]
fn live_wine_matches_every_named_stub_export() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let oracle = root.join("target/oracle");
    let wine = oracle.join("wine-build/wine");
    let probe = oracle.join("probes/stubprobe.exe");
    let dll_directory = oracle.join("wine-build/dlls");
    let oracle_dll = dll_directory
        .join("d3d12core/x86_64-windows")
        .join(DLL_NAME);
    let prefix = oracle.join("prefix");

    for required_file in [&wine, &probe, &oracle_dll] {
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
        .arg("60")
        .arg(&wine)
        .arg(&probe)
        .arg(DLL_NAME)
        .args(EXPORTS.iter().copied())
        .current_dir(&root)
        .env("WINEPREFIX", &prefix)
        .env("WINEDEBUG", "-all")
        .env("WINEDLLPATH", &dll_directory)
        .output()
        .expect("`timeout` and the Wine oracle must be runnable");
    assert!(
        output.status.success(),
        "stubprobe failed with {}; stdout:\n{}; stderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8(output.stdout).expect("probe stdout must be UTF-8");
    let normalized_stdout = stdout.replace("\r\n", "\n");
    assert!(
        normalized_stdout.ends_with('\n'),
        "probe output must end with a newline; stdout:\n{normalized_stdout}"
    );
    let actual_rows: Vec<String> = normalized_stdout.lines().map(str::to_owned).collect();
    let expected_rows: Vec<String> = EXPORTS
        .iter()
        .map(|&name| {
            let record = export_stub(name).expect("every named spec export must have a stub");
            assert_eq!(record.function, name, "stub helper for {name}");
            format!(
                "{name} code=0x{:08x} flags=0x{:x} n={} module=[{}] function=[{}]",
                record.code, record.flags, record.number_parameters, record.module, record.function
            )
        })
        .collect();

    assert_eq!(
        actual_rows,
        expected_rows,
        "live Wine rows must match the crate model; stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
