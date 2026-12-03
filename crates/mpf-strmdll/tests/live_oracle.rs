use mpf_strmdll::{expected_stub_exception, EXPORTS, MODULE};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Eq, PartialEq)]
struct OracleRecord {
    export: String,
    code: u32,
    flags: u32,
    parameter_count: u32,
    module: String,
    function: String,
}

fn parse_hex(value: &str, field: &str) -> Result<u32, String> {
    let digits = value
        .strip_prefix("0x")
        .ok_or_else(|| format!("{field} is not hexadecimal: {value:?}"))?;
    u32::from_str_radix(digits, 16).map_err(|error| format!("invalid {field}: {error}"))
}

fn parse_record(line: &str) -> Result<OracleRecord, String> {
    let (export, fields) = line
        .split_once(" code=")
        .ok_or_else(|| format!("missing code field in {line:?}"))?;
    let (code, fields) = fields
        .split_once(" flags=")
        .ok_or_else(|| format!("missing flags field in {line:?}"))?;
    let (flags, fields) = fields
        .split_once(" n=")
        .ok_or_else(|| format!("missing parameter count in {line:?}"))?;
    let (parameter_count, fields) = fields
        .split_once(" module=[")
        .ok_or_else(|| format!("missing module field in {line:?}"))?;
    let (module, function) = fields
        .split_once("] function=[")
        .ok_or_else(|| format!("missing function field in {line:?}"))?;
    let function = function
        .strip_suffix(']')
        .ok_or_else(|| format!("unterminated function field in {line:?}"))?;

    Ok(OracleRecord {
        export: export.to_owned(),
        code: parse_hex(code, "exception code")?,
        flags: parse_hex(flags, "exception flags")?,
        parameter_count: parameter_count
            .parse()
            .map_err(|error| format!("invalid parameter count: {error}"))?,
        module: module.to_owned(),
        function: function.to_owned(),
    })
}

#[test]
fn every_named_stub_matches_the_live_wine_oracle() {
    // The spec has five named @stub exports, with no ordinal-only or architecture-conditional rows.
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let project_root = manifest_dir.join("../..");
    let wine = project_root.join("target/oracle/wine-build/wine");
    let probe = project_root.join("target/oracle/probes/stubprobe.exe");
    let wine_dll_path = project_root.join("target/oracle/wine-build/dlls");
    let oracle_dll = wine_dll_path.join("strmdll/x86_64-windows/strmdll.dll");
    let wine_prefix = project_root.join("target/oracle/prefix");

    assert!(
        wine.exists(),
        "missing Wine oracle executable: {}",
        wine.display()
    );
    assert!(
        probe.is_file(),
        "missing Wine stub probe: {}",
        probe.display()
    );
    assert!(
        oracle_dll.is_file(),
        "missing strmdll oracle DLL: {}",
        oracle_dll.display()
    );
    assert!(
        wine_prefix.is_dir(),
        "missing Wine oracle prefix: {}",
        wine_prefix.display()
    );

    let output = Command::new("timeout")
        .arg("30s")
        .arg(&wine)
        .arg(&probe)
        .arg(MODULE)
        .args(EXPORTS)
        .current_dir(&project_root)
        .env("WINEPREFIX", &wine_prefix)
        .env("WINEDEBUG", "-all")
        .env("WINEDLLPATH", &wine_dll_path)
        .output()
        .expect("failed to run timeout with the Wine stub probe");
    let stdout = String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n");
    let stderr = String::from_utf8_lossy(&output.stderr).replace("\r\n", "\n");

    assert!(
        output.status.success(),
        "Wine stub probe failed with {}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        stdout,
        stderr
    );

    let mut records = HashMap::new();
    for line in stdout.lines().filter(|line| !line.is_empty()) {
        let record = parse_record(line)
            .unwrap_or_else(|error| panic!("could not parse Wine probe output: {error}"));
        let export = record.export.clone();
        assert!(
            records.insert(export.clone(), record).is_none(),
            "Wine probe returned duplicate records for {export}"
        );
    }
    assert_eq!(
        records.len(),
        EXPORTS.len(),
        "Wine probe did not return exactly one record for every named export; stdout:\n{stdout}"
    );

    for export in EXPORTS {
        let observed = records
            .remove(export)
            .unwrap_or_else(|| panic!("Wine probe omitted export {export}"));
        let expected = expected_stub_exception(export)
            .unwrap_or_else(|| panic!("no Rust stub model for export {export}"));
        assert_eq!(
            observed,
            OracleRecord {
                export: export.to_owned(),
                code: expected.code,
                flags: expected.flags,
                parameter_count: expected.parameter_count,
                module: expected.module.to_owned(),
                function: expected.function.to_owned(),
            },
            "live Wine result differed for {export}"
        );
    }
    assert!(records.is_empty(), "unexpected extra Wine probe records");
}
