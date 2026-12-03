use mpf_pwrshplugin::{export_stub, EXPORTS};
use std::path::{Path, PathBuf};
use std::process::Command;

#[test]
fn live_wine_stub_outputs_match_rust_records() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .and_then(Path::parent)
        .expect("mpf-pwrshplugin must be two levels below the repository root");
    let wine = repo_root.join("target/oracle/wine-build/wine");
    let probe = repo_root.join("target/oracle/probes/stubprobe.exe");
    let oracle_dll =
        repo_root.join("target/oracle/wine-build/dlls/pwrshplugin/x86_64-windows/pwrshplugin.dll");
    let prefix = repo_root.join("target/oracle/prefix");
    let wine_dll_path = repo_root.join("target/oracle/wine-build/dlls");

    for (description, path) in [
        ("Wine 11.22", wine.as_path()),
        ("stub probe", probe.as_path()),
        ("pwrshplugin oracle DLL", oracle_dll.as_path()),
    ] {
        assert!(
            path.is_file(),
            "{description} is unavailable at {}",
            path.display()
        );
    }
    assert!(
        prefix.is_dir(),
        "Wine prefix is unavailable at {}",
        prefix.display()
    );

    let version = Command::new(&wine)
        .arg("--version")
        .output()
        .expect("failed to query the requested Wine binary");
    let version_stdout = String::from_utf8_lossy(&version.stdout);
    let version_stderr = String::from_utf8_lossy(&version.stderr);
    assert!(
        version.status.success() && version_stdout.trim() == "wine-11.22",
        "expected Wine 11.22 at {}, got status {:?}, stdout {:?}, stderr {:?}",
        wine.display(),
        version.status,
        version_stdout,
        version_stderr
    );

    // Use the prefix's Z: mapping so LoadLibraryA opens this exact oracle DLL.
    let oracle_dll_wine_path = format!(
        "Z:{}",
        oracle_dll
            .to_str()
            .expect("oracle DLL path must be valid UTF-8")
            .replace('/', "\\")
    );
    let output = Command::new("timeout")
        .arg("60")
        .arg(&wine)
        .arg(&probe)
        .arg(oracle_dll_wine_path)
        .args(EXPORTS)
        .env("WINEPREFIX", &prefix)
        .env("WINEDEBUG", "-all")
        .env("WINEDLLPATH", &wine_dll_path)
        .output()
        .expect("failed to launch the Wine stub probe through timeout");

    let stdout_for_error = String::from_utf8_lossy(&output.stdout);
    let stderr_for_error = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "Wine stub probe failed with status {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        stdout_for_error,
        stderr_for_error
    );

    let stdout = String::from_utf8(output.stdout).expect("probe stdout must be UTF-8");
    let normalized_stdout = stdout.replace("\r\n", "\n");
    let actual_lines: Vec<_> = normalized_stdout.lines().collect();
    assert_eq!(
        actual_lines.len(),
        EXPORTS.len(),
        "expected one probe result per exported stub; stdout was:\n{normalized_stdout}"
    );

    for (name, actual_line) in EXPORTS.iter().zip(actual_lines) {
        let record =
            export_stub(name).unwrap_or_else(|| panic!("{name} is missing from export_stub"));
        let expected_line = format!(
            "{name} code=0x{:08x} flags=0x{:x} n={} module=[{}] function=[{}]",
            record.code, record.flags, record.number_parameters, record.module, record.function
        );
        assert_eq!(actual_line, expected_line, "live Wine result for {name}");
    }
}
