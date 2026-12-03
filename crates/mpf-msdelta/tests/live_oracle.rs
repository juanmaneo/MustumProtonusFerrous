use std::{
    path::{Path, PathBuf},
    process::Command,
};

use mpf_msdelta::{export_stub, EXPORTS};

fn oracle_path(manifest_dir: &Path, relative: &str) -> PathBuf {
    manifest_dir
        .join("../..")
        .join(relative)
        .canonicalize()
        .unwrap_or_else(|error| panic!("failed to resolve oracle path `{relative}`: {error}"))
}

#[test]
fn live_wine_stub_records_match_crate_api() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let wine = oracle_path(manifest_dir, "target/oracle/wine-build/wine");
    let probe = oracle_path(manifest_dir, "target/oracle/probes/stubprobe.exe");
    let prefix = oracle_path(manifest_dir, "target/oracle/prefix");
    let dll_path = oracle_path(manifest_dir, "target/oracle/wine-build/dlls");

    let names: Vec<&str> = EXPORTS.iter().map(|(name, _)| *name).collect();
    let output = Command::new("timeout")
        .arg("60")
        .arg(&wine)
        .arg(&probe)
        .arg("msdelta.dll")
        .args(names.iter().copied())
        .env("WINEPREFIX", &prefix)
        .env("WINEDEBUG", "-all")
        .env("WINEDLLPATH", &dll_path)
        .output()
        .unwrap_or_else(|error| panic!("failed to launch the Wine msdelta oracle: {error}"));

    assert!(
        output.status.success(),
        "Wine msdelta oracle exited with {}.\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    let expected = EXPORTS
        .iter()
        .map(|(name, _)| {
            let record = export_stub(name)
                .unwrap_or_else(|| panic!("`{name}` from EXPORTS has no crate API record"));
            format!(
                "{name} code=0x{:08x} flags=0x{:x} n={} module=[{}] function=[{}]\n",
                record.code, record.flags, record.number_parameters, record.module, record.function,
            )
        })
        .collect::<Vec<_>>()
        .join("");
    let actual = String::from_utf8(output.stdout)
        .expect("Wine msdelta oracle stdout was not valid UTF-8")
        .replace("\r\n", "\n");

    assert_eq!(
        actual,
        expected,
        "complete live oracle output differed from the crate API; stderr:\n{}",
        String::from_utf8_lossy(&output.stderr),
    );
}
