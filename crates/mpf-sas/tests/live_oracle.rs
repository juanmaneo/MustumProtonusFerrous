//! Live Wine oracle for `sas.dll` exports and the `SendSAS` stub exception.
//!
//! This invokes the supplied Wine runner and `stubprobe.exe` against the built oracle DLL. The
//! probe handles stub exceptions on a worker thread and reports `GetProcAddress` misses to stdout.

use std::path::Path;
use std::process::Command;

use mpf_sas::{export_stub_by_ordinal, Export, ExportKind, EXPORTS, MODULE_NAME};
const LIVE_MISSING: [&str; 6] = [
    "sendsas",
    "SENDSAS",
    "SendSA",
    "SendSAS2",
    "SendSAS2x",
    "__wine_spec_unimplemented_stub",
];

#[test]
fn live_wine_exports_match_the_model() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .and_then(Path::parent)
        .expect("crate manifest directory must be under <project>/crates/<crate>");
    let oracle = repo_root.join("target/oracle");
    let wine = oracle.join("wine-build/wine");
    let probe = oracle.join("probes/stubprobe.exe");
    let dll_directory = oracle.join("wine-build/dlls");
    let oracle_dll = dll_directory.join("sas/x86_64-windows/sas.dll");
    let prefix = oracle.join("prefix");

    for artifact in [&wine, &probe, &oracle_dll] {
        assert!(
            artifact.is_file(),
            "required Wine oracle artifact is missing: {}",
            artifact.display()
        );
    }
    assert!(
        prefix.is_dir(),
        "Wine oracle prefix is missing: {}",
        prefix.display()
    );

    // The PE export directory has one function and one name: SendSAS, ordinal 1. Name and ordinal
    // are aliases for the same function-table entry, not separate exports.
    assert_eq!(MODULE_NAME, "sas.dll");
    assert_eq!(EXPORTS.len(), 1);
    assert_eq!(
        EXPORTS[0],
        Export {
            ordinal: 1,
            name: "SendSAS",
            kind: ExportKind::Stub,
        }
    );

    let requested_names: Vec<&str> = EXPORTS
        .iter()
        .map(|export| export.name)
        .chain(LIVE_MISSING.iter().copied())
        .collect();
    let output = Command::new("timeout")
        .arg("60")
        .arg(&wine)
        .arg(&probe)
        .arg(MODULE_NAME)
        .args(&requested_names)
        .current_dir(repo_root)
        .env("WINEPREFIX", &prefix)
        .env("WINEDEBUG", "-all")
        .env("WINEDLLPATH", &dll_directory)
        .output()
        .expect("failed to launch Wine stubprobe oracle");

    let stdout = String::from_utf8(output.stdout)
        .expect("stubprobe stdout should be UTF-8")
        .replace("\r\n", "\n");
    let stderr = String::from_utf8_lossy(&output.stderr).replace("\r\n", "\n");
    assert!(
        output.status.success(),
        "Wine oracle exited with {}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        stdout,
        stderr
    );

    let mut expected_rows = Vec::with_capacity(requested_names.len());
    for export in EXPORTS {
        let record = export_stub_by_ordinal(export.ordinal)
            .expect("every exported SAS ordinal must dispatch to a stub record");
        expected_rows.push(format!(
            "{} code=0x{:08x} flags=0x{:x} n={} module=[{}] function=[{}]",
            export.name,
            record.code,
            record.flags,
            record.number_parameters,
            record.module,
            record.function
        ));
    }
    expected_rows.extend(LIVE_MISSING.iter().map(|name| format!("{name} missing")));
    let expected_stdout = format!("{}\n", expected_rows.join("\n"));
    assert_eq!(stdout, expected_stdout, "Wine probe stderr:\n{stderr}");
    assert!(
        stderr.contains("unimplemented function sas.dll.SendSAS, aborting"),
        "Wine should report the called stub; stderr:\n{stderr}"
    );
}
