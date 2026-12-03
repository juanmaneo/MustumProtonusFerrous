//! Live Wine comparison for every named `adsldpc.dll` stub export available in the x86-64 build.
//!
//! The x86-64 PE contains the 175 spec entries available on `win64`. The 14 ARM/i386-only
//! decorated variants are correctly absent from this architecture and cannot be tested here.

use mpf_adsldpc::{dispatch_export, Arch, EXPORTS, MODULE_NAME};
use std::path::{Path, PathBuf};
use std::process::Command;

const EXPORTS_PER_BATCH: usize = 32;

#[test]
fn every_x86_64_named_export_matches_the_live_wine_stub() {
    let repo_root = repository_root();
    let oracle_root = repo_root.join("target/oracle");
    let wine = oracle_root.join("wine-build/wine");
    let probe = oracle_root.join("probes/stubprobe.exe");
    let prefix = oracle_root.join("prefix");
    let dll_directory = oracle_root.join("wine-build/dlls");
    let dll = dll_directory
        .join("adsldpc/x86_64-windows")
        .join(MODULE_NAME);

    for artifact in [&wine, &probe, &dll] {
        assert!(
            artifact.is_file(),
            "required live-oracle artifact is missing: {}",
            artifact.display()
        );
    }
    assert!(
        prefix.is_dir(),
        "Wine oracle prefix is missing: {}",
        prefix.display()
    );

    let exports = EXPORTS
        .iter()
        .copied()
        .filter(|export| export.arch.is_none() || export.arch == Some(Arch::Win64))
        .collect::<Vec<_>>();
    assert_eq!(exports.len(), 175, "wrong x86-64 export count");

    for batch in exports.chunks(EXPORTS_PER_BATCH) {
        let names = batch.iter().map(|export| export.name).collect::<Vec<_>>();
        let output = Command::new("timeout")
            .arg("60")
            .arg(&wine)
            .arg(&probe)
            .arg(MODULE_NAME)
            .args(names.iter().copied())
            .current_dir(&repo_root)
            .env("WINEPREFIX", &prefix)
            .env("WINEDEBUG", "-all")
            .env("WINEDLLPATH", &dll_directory)
            .output()
            .unwrap_or_else(|error| {
                panic!("failed to launch Wine probe for exports {names:?}: {error}")
            });

        assert!(
            output.status.success(),
            "Wine probe failed for exports {names:?} with {}\nstdout:\n{}\nstderr:\n{}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );

        let expected = batch
            .iter()
            .map(|export| {
                let record = dispatch_export(export.name, Arch::Win64)
                    .expect("filtered x86-64 export must dispatch");
                format!(
                    "{} code=0x{:08x} flags=0x{:x} n={} module=[{}] function=[{}]\n",
                    export.name,
                    record.code,
                    record.flags,
                    record.number_parameters,
                    record.module,
                    record.function
                )
            })
            .collect::<String>();
        let actual = String::from_utf8(output.stdout)
            .expect("Wine probe stdout must be UTF-8")
            .replace("\r\n", "\n");

        assert_eq!(
            actual,
            expected,
            "live Wine rows differed for exports {names:?}; stderr:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("CARGO_MANIFEST_DIR must be <repo>/crates/mpf-adsldpc")
        .to_path_buf()
}
