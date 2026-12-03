//! Live Wine checks for the named `@ stub` exports in `STUB_EXPORTS`.
//!
//! This covers the public name table only. Ordinal-only exports and exports available only in a
//! different architecture's DLL cannot be matched by this name-based probe and remain uncovered.

use mpf_npptools::{call_export, StubException, STUB_EXPORTS};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const EXPORTS_PER_BATCH: usize = 10;
const PROBE_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Debug, PartialEq, Eq)]
struct ExceptionRow {
    code: u32,
    flags: u32,
    number_parameters: u32,
    module: String,
    function: String,
}

impl From<StubException> for ExceptionRow {
    fn from(exception: StubException) -> Self {
        Self {
            code: exception.code,
            flags: exception.flags,
            number_parameters: exception.number_parameters,
            module: exception.module.to_owned(),
            function: exception.function.to_owned(),
        }
    }
}

#[test]
fn named_stub_exports_match_live_wine_exception_rows() {
    let repo_root = repository_root();
    let probe = repo_root.join("target/oracle/probes/stubprobe.exe");
    let wine = repo_root.join("target/oracle/wine-build/wine");
    let dll = repo_root.join("target/oracle/wine-build/dlls/npptools/x86_64-windows/npptools.dll");
    let dll_search_path = repo_root.join("target/oracle/wine-build/dlls");
    let wine_prefix = repo_root.join("target/oracle/prefix");

    for artifact in [&probe, &wine, &dll] {
        assert!(
            artifact.is_file(),
            "required live-oracle artifact is missing: {}",
            artifact.display()
        );
    }

    let exports = STUB_EXPORTS
        .iter()
        .map(|(name, _)| *name)
        .collect::<Vec<_>>();
    assert!(!exports.is_empty(), "the public stub export table is empty");

    let dll_path_for_wine = wine_path(&dll);
    for batch in exports.chunks(EXPORTS_PER_BATCH) {
        let stdout = run_probe_batch(
            &repo_root,
            &probe,
            &wine,
            &dll_path_for_wine,
            &dll_search_path,
            &wine_prefix,
            batch,
        );
        compare_batch(batch, &stdout);
    }
}

fn repository_root() -> PathBuf {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    crate_dir
        .parent()
        .and_then(Path::parent)
        .expect("CARGO_MANIFEST_DIR should be <repo>/crates/mpf-npptools")
        .to_path_buf()
}

fn wine_path(path: &Path) -> String {
    let path = path
        .to_str()
        .expect("oracle DLL path should be valid UTF-8");
    assert!(
        path.starts_with('/'),
        "Wine Z: path conversion expects an absolute Unix path: {path}"
    );
    format!("Z:{}", path.replace('/', "\\"))
}

fn run_probe_batch(
    repo_root: &Path,
    probe: &Path,
    wine: &Path,
    dll: &str,
    dll_search_path: &Path,
    wine_prefix: &Path,
    exports: &[&str],
) -> String {
    let batch_description = format!(
        "{}..{} ({} exports)",
        exports[0],
        exports[exports.len() - 1],
        exports.len()
    );
    let mut child = Command::new(wine)
        .arg(probe)
        .arg(dll)
        .args(exports.iter().copied())
        .current_dir(repo_root)
        .env("WINEPREFIX", wine_prefix)
        .env("WINEDEBUG", "-all")
        .env("WINEDLLPATH", dll_search_path)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|error| {
            panic!("failed to start Wine probe for {batch_description}: {error}")
        });

    wait_for_probe(&mut child, &batch_description);
    let output = child
        .wait_with_output()
        .unwrap_or_else(|error| panic!("failed to collect Wine probe output: {error}"));
    assert!(
        output.status.success(),
        "Wine probe failed for {batch_description} with {}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    String::from_utf8(output.stdout)
        .unwrap_or_else(|error| panic!("Wine probe stdout was not UTF-8: {error}"))
        .replace("\r\n", "\n")
}

fn wait_for_probe(child: &mut Child, batch_description: &str) {
    let deadline = Instant::now() + PROBE_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return,
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                panic!("Wine probe timed out after 60 seconds for {batch_description}");
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                panic!("failed waiting for Wine probe for {batch_description}: {error}");
            }
        }
    }
}

fn compare_batch(exports: &[&str], stdout: &str) {
    let rows = stdout.lines().collect::<Vec<_>>();
    assert_eq!(
        rows.len(),
        exports.len(),
        "probe returned the wrong number of rows for {exports:?}:\n{stdout}"
    );

    for (expected_export, line) in exports.iter().copied().zip(rows) {
        let (actual_export, actual_row) = parse_exception_row(line)
            .unwrap_or_else(|error| panic!("invalid oracle row for {expected_export}: {error}"));
        assert_eq!(
            actual_export, expected_export,
            "oracle output was out of order or named the wrong export"
        );

        let expected_row = call_export(expected_export)
            .unwrap_or_else(|| panic!("STUB_EXPORTS entry {expected_export} has no Rust model"));
        assert_eq!(
            actual_row,
            ExceptionRow::from(expected_row),
            "live Wine exception row did not match the Rust model for {expected_export}"
        );
    }
}

fn parse_exception_row(line: &str) -> Result<(String, ExceptionRow), String> {
    let (export, fields) = line
        .split_once(" code=0x")
        .ok_or_else(|| format!("missing exception code in {line:?}"))?;
    let (code, fields) = fields
        .split_once(" flags=0x")
        .ok_or_else(|| format!("missing exception flags in {line:?}"))?;
    let (flags, fields) = fields
        .split_once(" n=")
        .ok_or_else(|| format!("missing parameter count in {line:?}"))?;
    let (number_parameters, fields) = fields
        .split_once(" module=[")
        .ok_or_else(|| format!("missing module name in {line:?}"))?;
    let (module, function) = fields
        .split_once("] function=[")
        .ok_or_else(|| format!("missing function name in {line:?}"))?;
    let function = function
        .strip_suffix(']')
        .ok_or_else(|| format!("unterminated function name in {line:?}"))?;

    let code = u32::from_str_radix(code, 16)
        .map_err(|error| format!("invalid exception code {code:?}: {error}"))?;
    let flags = u32::from_str_radix(flags, 16)
        .map_err(|error| format!("invalid exception flags {flags:?}: {error}"))?;
    let number_parameters = number_parameters
        .parse::<u32>()
        .map_err(|error| format!("invalid parameter count {number_parameters:?}: {error}"))?;

    Ok((
        export.to_owned(),
        ExceptionRow {
            code,
            flags,
            number_parameters,
            module: module.to_owned(),
            function: function.to_owned(),
        },
    ))
}
