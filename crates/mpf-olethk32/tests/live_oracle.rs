//! Compares every named and ordinal export in olethk32 with Wine 11.22.

#![cfg(target_os = "linux")]

use mpf_olethk32::{
    export_stub, StubException, ENABLE_ARCHS, EXPORTS, EXTRA_DLL_FLAGS, MODULE_NAME,
    VER_PRODUCTVERSION,
};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const DLL_NAME: &str = MODULE_NAME;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("mpf-olethk32 should be under the repository's crates directory")
        .to_path_buf()
}

fn configure_wine(command: &mut Command, root: &Path, work: &Path) {
    let home = work.join("home");
    let prefix = work.join("prefix");
    let xdg_data = work.join("xdg-data");
    let xdg_config = work.join("xdg-config");
    let xdg_cache = work.join("xdg-cache");
    let xdg_runtime = work.join("xdg-runtime");
    let temp = work.join("tmp");
    for directory in [
        &home,
        &prefix,
        &xdg_data,
        &xdg_config,
        &xdg_cache,
        &xdg_runtime,
        &temp,
    ] {
        fs::create_dir_all(directory).expect("create Wine oracle directory under target/");
    }
    fs::set_permissions(&xdg_runtime, fs::Permissions::from_mode(0o700))
        .expect("restrict Wine runtime directory to the current user");

    command
        .current_dir(root)
        .env("HOME", home)
        .env("TMPDIR", &temp)
        .env("TMP", &temp)
        .env("TEMP", &temp)
        .env("XDG_DATA_HOME", xdg_data)
        .env("XDG_CONFIG_HOME", xdg_config)
        .env("XDG_CACHE_HOME", xdg_cache)
        .env("XDG_RUNTIME_DIR", xdg_runtime)
        .env("WINEPREFIX", prefix)
        .env("WINEDEBUG", "-all");
}

fn cleanup_wineserver(root: &Path, work: &Path) {
    for argument in ["-k", "-w"] {
        let mut command = Command::new("wineserver");
        configure_wine(&mut command, root, work);
        let _ = command.arg(argument).output();
    }
}

struct WineCleanup {
    root: PathBuf,
    work: PathBuf,
}

impl Drop for WineCleanup {
    fn drop(&mut self) {
        cleanup_wineserver(&self.root, &self.work);
    }
}

fn successful_output(output: Output, label: &str) -> String {
    assert!(
        output.status.success(),
        "{label} failed with {}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("oracle stdout should be UTF-8")
}

fn expected_record(name: &str, ordinal: u16, stub: StubException) -> String {
    format!(
        "{name} ordinal={ordinal} code=0x{:08x} flags=0x{:x} n={} module=[{}] function=[{}]",
        stub.code, stub.flags, stub.number_parameters, stub.module, stub.function
    )
}

#[test]
fn wine_spec_and_live_dll_match_all_named_and_ordinal_exports() {
    assert_eq!(EXPORTS.len(), 14, "olethk32.spec has 14 named stubs");

    let root = repo_root();
    let work = root.join("target/olethk32-live-oracle");
    let _cleanup = WineCleanup {
        root: root.clone(),
        work: work.clone(),
    };
    let spec = root.join("target/wine/dlls/olethk32/olethk32.spec");
    let source_version = fs::read_to_string(root.join("target/wine/VERSION"))
        .expect("Wine 11.22 source should be present under target/wine");
    assert!(
        source_version.contains("11.22"),
        "unexpected Wine source: {source_version}"
    );
    assert!(spec.exists(), "missing reference spec: {}", spec.display());

    let makefile = fs::read_to_string(root.join("target/wine/dlls/olethk32/Makefile.in"))
        .expect("Wine Makefile.in should be present under target/wine");
    for (key, expected) in [
        ("MODULE", MODULE_NAME.to_string()),
        ("ENABLE_ARCHS", ENABLE_ARCHS.join(" ")),
        ("EXTRADLLFLAGS", EXTRA_DLL_FLAGS.join(" ")),
        (
            "VER_PRODUCTVERSION",
            VER_PRODUCTVERSION
                .iter()
                .map(u16::to_string)
                .collect::<Vec<_>>()
                .join(","),
        ),
    ] {
        let line = makefile
            .lines()
            .find(|line| {
                line.split_once('=')
                    .is_some_and(|(name, _)| name.trim() == key)
            })
            .unwrap_or_else(|| panic!("Makefile.in has no {key}"));
        assert_eq!(line.split_once('=').unwrap().1.trim(), expected);
    }

    let def = successful_output(
        Command::new("winebuild")
            .current_dir(&root)
            .args(["--def", "-E", "target/wine/dlls/olethk32/olethk32.spec"])
            .output()
            .expect("launch winebuild --def"),
        "winebuild --def",
    );
    let mut expected_def = format!(
        "; File generated automatically from target/wine/dlls/olethk32/olethk32.spec; do not edit!\n\nLIBRARY {DLL_NAME}\n\nEXPORTS\n"
    );
    for export in EXPORTS {
        expected_def.push_str(&format!("  {} @{} PRIVATE\n", export.name, export.ordinal));
    }
    assert_eq!(def, expected_def);

    let mut wine_version = Command::new("wine");
    configure_wine(&mut wine_version, &root, &work);
    let version = successful_output(
        wine_version.arg("--version").output().expect("launch Wine"),
        "wine --version",
    );
    assert!(
        version.contains("11.22"),
        "unexpected Wine runtime: {version}"
    );

    let executable = work.join("olethk32-live-probe.exe");
    let temp = work.join("tmp");
    fs::create_dir_all(&temp).expect("create compiler temp directory under target/");
    let compile = Command::new("i686-w64-mingw32-gcc")
        .current_dir(&root)
        .args(["-Wall", "-Wextra", "-Werror", "-Wno-cast-function-type"])
        .arg(root.join("crates/mpf-olethk32/tests/live_probe.c"))
        .arg("-o")
        .arg(&executable)
        .env("TMPDIR", &temp)
        .env("TMP", &temp)
        .env("TEMP", &temp)
        .output()
        .expect("launch i686-w64-mingw32-gcc");
    successful_output(compile, "compile olethk32 i386 live probe");

    let mut command = Command::new("timeout");
    configure_wine(&mut command, &root, &work);
    command.args(["90", "wine"]).arg(&executable);
    for export in EXPORTS {
        command.arg(export.name).arg(export.ordinal.to_string());
    }
    let output = command
        .output()
        .expect("launch bounded Wine olethk32 probe");
    let stderr = output.stderr.clone();
    let stdout = successful_output(output, "live olethk32 i386 stubs");
    let actual = stdout.lines().collect::<Vec<_>>();
    let expected = EXPORTS
        .iter()
        .map(|export| expected_record(export.name, export.ordinal, (export.stub)()))
        .collect::<Vec<_>>();
    for export in EXPORTS {
        assert_eq!(export_stub(export.name), Some((export.stub)()));
    }
    assert_eq!(actual, expected);

    fs::write(work.join("live.stdout"), stdout).expect("save Wine stdout under target/");
    fs::write(work.join("live.stderr"), stderr).expect("save Wine stderr under target/");
}
