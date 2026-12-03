//! Compare every xpsprint export with the supplied live Wine build.

#[path = "../src/edge_checks.rs"]
mod edge_checks;
#[path = "../src/oracle_checks.rs"]
mod oracle_checks;

use mpf_xpsprint::{resolve_export, resolve_ordinal, StubException, StubFunction, EXPORTS, MODULE};
use std::{path::Path, process::Command};

#[test]
fn captured_stub_records_match_the_model() {
    for function in oracle_checks::ROWS {
        let actual = match function {
            StubFunction::Name(name) => resolve_export(name),
            StubFunction::Ordinal(ordinal) => resolve_ordinal(ordinal),
        };
        assert_eq!(
            actual,
            Some(oracle_checks::expected(function)),
            "{function:?} should match the captured Wine exception record"
        );
    }
}

#[test]
fn all_exports_match_live_wine_probes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("failed to locate the repository root");
    let wine = oracle_path(&root, "target/oracle/wine-build/wine");
    let prefix = oracle_path(&root, "target/oracle/prefix");
    let dll_directory = oracle_path(&root, "target/oracle/wine-build/dlls");
    let dll = oracle_path(
        &root,
        "target/oracle/wine-build/dlls/xpsprint/x86_64-windows/xpsprint.dll",
    );
    let named_probe = oracle_path(&root, "target/oracle/probes/stubprobe.exe");
    let ordinal_probe = oracle_path(&root, "target/oracle/probes/xpsprint/ordinalprobe.exe");

    assert!(
        prefix.is_dir(),
        "Wine prefix is missing: {}",
        prefix.display()
    );
    for artifact in [&wine, &dll, &named_probe, &ordinal_probe] {
        assert!(
            artifact.is_file(),
            "required live-oracle artifact is missing: {}",
            artifact.display()
        );
    }

    let names = EXPORTS
        .iter()
        .filter_map(|export| export.name)
        .collect::<Vec<_>>();
    assert_eq!(names, ["DllMain", "StartXpsPrintJob1", "StartXpsPrintJob"]);

    let named_args = std::iter::once(MODULE)
        .chain(names.iter().copied())
        .collect::<Vec<_>>();
    let named_stdout = run_probe(
        &root,
        &wine,
        &named_probe,
        &prefix,
        &dll_directory,
        &named_args,
    );
    let named_expected = names
        .iter()
        .map(|name| {
            let exception = resolve_export(name)
                .unwrap_or_else(|| panic!("named export {name} has no Rust stub model"));
            format_named_row(name, exception)
        })
        .collect::<String>();
    assert_eq!(
        named_stdout, named_expected,
        "named stubprobe output differed from the Rust model"
    );

    let ordinal_stdout = run_probe(&root, &wine, &ordinal_probe, &prefix, &dll_directory, &[]);
    let mut ordinal_expected = String::from("load ok\n");
    ordinal_expected.push_str(&format_ordinal_row(
        "ordinal3",
        resolve_ordinal(3).expect("ordinal 3 should be modeled"),
    ));
    ordinal_expected.push_str(&format_ordinal_row(
        "ordinal5",
        resolve_ordinal(5).expect("ordinal 5 should be modeled"),
    ));
    ordinal_expected.push_str(&format_named_row(
        "DllMain",
        resolve_export("DllMain").expect("DllMain should be modeled"),
    ));
    assert_eq!(
        ordinal_stdout, ordinal_expected,
        "ordinalprobe output differed from the Rust model"
    );
}

fn oracle_path(root: &Path, relative: &str) -> std::path::PathBuf {
    root.join(relative)
        .canonicalize()
        .unwrap_or_else(|error| panic!("failed to resolve oracle path `{relative}`: {error}"))
}

fn run_probe(
    root: &Path,
    wine: &Path,
    probe: &Path,
    prefix: &Path,
    dll_directory: &Path,
    args: &[&str],
) -> String {
    let output = Command::new("timeout")
        .arg("60")
        .arg(wine)
        .arg(probe)
        .args(args)
        .current_dir(root)
        .env("WINEPREFIX", prefix)
        .env("WINEDEBUG", "-all")
        .env("WINEDLLPATH", dll_directory)
        .output()
        .expect("failed to launch the Wine xpsprint oracle");

    assert!(
        output.status.success(),
        "Wine xpsprint oracle exited with {}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .expect("Wine xpsprint oracle stdout was not UTF-8")
        .replace("\r\n", "\n")
}

fn format_named_row(name: &str, exception: StubException) -> String {
    let StubFunction::Name(function) = exception.function else {
        panic!("named export {name} resolved to an ordinal stub");
    };
    assert_eq!(function, name, "named stub should preserve its export name");
    format!(
        "{name} code=0x{:08x} flags=0x{:x} n={} module=[{}] function=[{}]\n",
        exception.code, exception.flags, exception.number_parameters, exception.module, function,
    )
}

fn format_ordinal_row(label: &str, exception: StubException) -> String {
    let StubFunction::Ordinal(ordinal) = exception.function else {
        panic!("{label} resolved to a named stub");
    };
    format!(
        "{label} code=0x{:08x} flags=0x{:x} n={} module=[{}] function_ordinal={ordinal}\n",
        exception.code, exception.flags, exception.number_parameters, exception.module,
    )
}
