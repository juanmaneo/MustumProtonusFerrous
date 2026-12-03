use mpf_utildll::{EXPORT_DECLARATIONS, MODULE, NAMED_EXPORTS, STUB_DECLARATIONS};
use std::collections::HashSet;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const WINE_STUB_EXCEPTION: u32 = 0x8000_0100;
const WINE_STUB_EXCEPTION_FLAGS: u32 = 0x1;
const WINE_STUB_EXCEPTION_PARAMETERS: u32 = 2;
const ORACLE_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Debug, PartialEq, Eq)]
struct ProbeRow {
    export: String,
    code: u32,
    flags: u32,
    parameter_count: u32,
    module: String,
    function: String,
}

#[test]
fn every_named_export_matches_the_live_wine_stub_model() {
    assert_eq!(NAMED_EXPORTS.len(), EXPORT_DECLARATIONS);
    assert_eq!(NAMED_EXPORTS.len(), STUB_DECLARATIONS);
    let unique_exports: HashSet<_> = NAMED_EXPORTS.iter().copied().collect();
    assert_eq!(
        unique_exports.len(),
        NAMED_EXPORTS.len(),
        "duplicate export name"
    );

    let root = repository_root();
    let wine = root.join("target/oracle/wine-build/wine");
    let probe = root.join("target/oracle/probes/stubprobe.exe");
    let dll = root.join("target/oracle/wine-build/dlls/utildll/x86_64-windows/utildll.dll");
    let prefix = root.join("target/oracle/prefix");
    let dll_search_path = root.join("target/oracle/wine-build/dlls");

    assert!(
        wine.is_file(),
        "Wine executable not found at {}",
        wine.display()
    );
    assert!(
        probe.is_file(),
        "stubprobe.exe not found at {}",
        probe.display()
    );
    assert!(dll.is_file(), "oracle DLL not found at {}", dll.display());
    assert!(
        prefix.is_dir(),
        "Wine prefix not found at {}",
        prefix.display()
    );
    assert!(
        dll_search_path.is_dir(),
        "Wine DLL search path not found at {}",
        dll_search_path.display()
    );

    let mut command = Command::new(&wine);
    command
        .current_dir(&root)
        .arg(&probe)
        .arg(&dll)
        .args(NAMED_EXPORTS.iter().copied())
        .env("WINEPREFIX", &prefix)
        .env("WINEDEBUG", "-all")
        .env("WINEDLLPATH", &dll_search_path);

    let output = run_with_timeout(command);
    assert!(
        output.status.success(),
        "Wine stubprobe failed with {}:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8(output.stdout).expect("stubprobe stdout should be UTF-8");
    let normalized_stdout = stdout.replace("\r\n", "\n");
    let actual_rows: Vec<_> = normalized_stdout.lines().map(parse_row).collect();
    let expected_rows: Vec<_> = NAMED_EXPORTS
        .iter()
        .map(|name| model_stub_row(name))
        .collect();

    assert_eq!(
        actual_rows, expected_rows,
        "live Wine stub rows differ from the Rust model"
    );
}

fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|crates| crates.parent())
        .expect("CARGO_MANIFEST_DIR should be crates/mpf-utildll")
        .to_path_buf()
}

fn run_with_timeout(mut command: Command) -> Output {
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().expect("failed to spawn the Wine stubprobe");
    let deadline = Instant::now() + ORACLE_TIMEOUT;

    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                return child
                    .wait_with_output()
                    .expect("failed to collect probe output")
            }
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(50)),
            Ok(None) => {
                let _ = child.kill();
                let output = child
                    .wait_with_output()
                    .expect("failed to stop timed-out probe");
                panic!(
                    "Wine stubprobe exceeded the 60-second timeout\nstdout:\n{}\nstderr:\n{}",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                );
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                panic!("failed while waiting for Wine stubprobe: {error}");
            }
        }
    }
}

fn model_stub_row(export: &str) -> ProbeRow {
    ProbeRow {
        export: export.to_owned(),
        code: WINE_STUB_EXCEPTION,
        flags: WINE_STUB_EXCEPTION_FLAGS,
        parameter_count: WINE_STUB_EXCEPTION_PARAMETERS,
        module: MODULE.to_owned(),
        function: export.to_owned(),
    }
}

fn parse_row(line: &str) -> ProbeRow {
    let (export, rest) = line
        .split_once(" code=0x")
        .unwrap_or_else(|| panic!("malformed live stubprobe row: {line:?}"));
    let (code, rest) = rest
        .split_once(" flags=0x")
        .unwrap_or_else(|| panic!("malformed live stubprobe row: {line:?}"));
    let (flags, rest) = rest
        .split_once(" n=")
        .unwrap_or_else(|| panic!("malformed live stubprobe row: {line:?}"));
    let (parameter_count, rest) = rest
        .split_once(" module=[")
        .unwrap_or_else(|| panic!("malformed live stubprobe row: {line:?}"));
    let (module, function) = rest
        .split_once("] function=[")
        .unwrap_or_else(|| panic!("malformed live stubprobe row: {line:?}"));
    let function = function
        .strip_suffix(']')
        .unwrap_or_else(|| panic!("malformed live stubprobe row: {line:?}"));

    ProbeRow {
        export: export.to_owned(),
        code: u32::from_str_radix(code, 16)
            .unwrap_or_else(|error| panic!("invalid exception code in {line:?}: {error}")),
        flags: u32::from_str_radix(flags, 16)
            .unwrap_or_else(|error| panic!("invalid exception flags in {line:?}: {error}")),
        parameter_count: parameter_count
            .parse()
            .unwrap_or_else(|error| panic!("invalid parameter count in {line:?}: {error}")),
        module: module.to_owned(),
        function: function.to_owned(),
    }
}
