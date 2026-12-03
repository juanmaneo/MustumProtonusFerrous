use std::path::Path;
use std::process::{Child, Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use mpf_dhcpcsvc6::{StubException, EXPORTS};

const DLL_NAME: &str = "dhcpcsvc6.dll";
const PROBE_BATCH_SIZE: usize = 8;
const PROBE_TIMEOUT: Duration = Duration::from_secs(60);
type Export = (&'static str, fn() -> StubException);

#[test]
fn live_wine_stub_rows_match_rust_exports() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let project_root = manifest_dir
        .parent()
        .and_then(Path::parent)
        .expect("crate manifest directory must be under <project>/crates/<crate>");

    let wine = project_root.join("target/oracle/wine-build/wine");
    let probe = project_root.join("target/oracle/probes/stubprobe.exe");
    let dll_directory = project_root.join("target/oracle/wine-build/dlls");
    let dll = dll_directory
        .join("dhcpcsvc6")
        .join("x86_64-windows")
        .join(DLL_NAME);
    let prefix = project_root.join("target/oracle/prefix");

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

    let expected_rows: Vec<String> = EXPORTS
        .iter()
        .map(|&(export, helper)| format_row(export, helper()))
        .collect();
    let mut observed_rows = Vec::with_capacity(EXPORTS.len());

    // stubprobe waits up to five seconds for each export, so keep each invocation comfortably
    // below the 60-second process timeout even if a stub fails to raise its expected exception.
    for batch in EXPORTS.chunks(PROBE_BATCH_SIZE) {
        let output = run_probe(&wine, &probe, &dll_directory, &prefix, batch);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let normalized_stdout = stdout.replace("\r\n", "\n");
        let batch_rows: Vec<String> = normalized_stdout.lines().map(str::to_owned).collect();

        assert_eq!(
            batch_rows.len(),
            batch.len(),
            "stubprobe must emit exactly one row per requested export; exports: {}; stdout:\n{}; stderr:\n{}",
            batch
                .iter()
                .map(|(name, _)| *name)
                .collect::<Vec<_>>()
                .join(", "),
            normalized_stdout,
            String::from_utf8_lossy(&output.stderr)
        );
        observed_rows.extend(batch_rows);
    }

    assert_eq!(observed_rows, expected_rows);
}

fn run_probe(
    wine: &Path,
    probe: &Path,
    dll_directory: &Path,
    prefix: &Path,
    exports: &[Export],
) -> Output {
    let export_names = exports
        .iter()
        .map(|(name, _)| *name)
        .collect::<Vec<_>>()
        .join(", ");
    let mut command = Command::new(wine);
    command
        .arg(probe)
        .arg(DLL_NAME)
        .args(exports.iter().map(|(name, _)| *name))
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")))
        .env("WINEPREFIX", prefix)
        .env("WINEDEBUG", "-all")
        .env("WINEDLLPATH", dll_directory)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let child = command.spawn().unwrap_or_else(|error| {
        panic!("failed to start Wine probe for exports [{export_names}]: {error}")
    });
    let output = wait_with_timeout(child, PROBE_TIMEOUT, &export_names);
    assert!(
        output.status.success(),
        "Wine probe failed for exports [{export_names}] with {}; stdout:\n{}; stderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn wait_with_timeout(mut child: Child, timeout: Duration, exports: &str) -> Output {
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                return child
                    .wait_with_output()
                    .expect("failed to collect Wine probe output");
            }
            Ok(None) if started.elapsed() >= timeout => {
                let _ = child.kill();
                let output = child
                    .wait_with_output()
                    .expect("failed to collect timed-out Wine probe output");
                panic!(
                    "Wine probe timed out after {} seconds for exports [{exports}]; stdout:\n{}; stderr:\n{}",
                    timeout.as_secs(),
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                );
            }
            Ok(None) => thread::sleep(Duration::from_millis(50)),
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                panic!("failed while waiting for Wine probe for exports [{exports}]: {error}");
            }
        }
    }
}

fn format_row(export: &str, record: StubException) -> String {
    format!(
        "{export} code=0x{:08x} flags=0x{:x} n={} module=[{}] function=[{}]",
        record.code, record.flags, record.number_parameters, record.module, record.function
    )
}
