//! Compares sccbase's Wine 11.22 metadata and every declared entry with live Wine.

#![cfg(target_os = "linux")]

use mpf_sccbase::{
    wine_spec_unimplemented_stub, ExportKind, EXPORTS, EXTRA_DLL_FLAGS, MODULE_NAME,
};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("mpf-sccbase should be under the repository's crates directory")
        .to_path_buf()
}

fn configure_wine(command: &mut Command, root: &Path, work: &Path) {
    let home = work.join("home");
    let prefix = work.join("prefix");
    let xdg_runtime = work.join("xdg-runtime");
    let temp = work.join("tmp");
    for directory in [&home, &prefix, &xdg_runtime, &temp] {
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

#[test]
fn wine_spec_and_live_i386_entries_match_all_exports() {
    assert_eq!(EXPORTS.len(), 26);

    let root = repo_root();
    let work = root.join("target/sccbase-live-oracle");
    let _cleanup = WineCleanup {
        root: root.clone(),
        work: work.clone(),
    };
    let version = fs::read_to_string(root.join("target/wine/VERSION"))
        .expect("Wine source version should be present under target/wine");
    assert!(
        version.contains("11.22"),
        "unexpected Wine source: {version}"
    );

    let spec_path = "target/wine/dlls/sccbase/sccbase.spec";
    let def = successful_output(
        Command::new("winebuild")
            .current_dir(&root)
            .args(["--def", "-E", spec_path])
            .output()
            .expect("launch winebuild --def"),
        "winebuild --def",
    );
    let mut expected_def = format!(
        "; File generated automatically from {spec_path}; do not edit!\n\nLIBRARY {MODULE_NAME}\n\nEXPORTS\n"
    );
    for (index, &(name, _)) in EXPORTS.iter().enumerate() {
        expected_def.push_str(&format!("  {name} @{} PRIVATE\n", index + 1));
    }
    assert_eq!(def, expected_def);

    let makefile = fs::read_to_string(root.join("target/wine/dlls/sccbase/Makefile.in"))
        .expect("Wine Makefile.in should be present under target/wine");
    for (key, expected) in [
        ("MODULE", MODULE_NAME.to_string()),
        ("EXTRADLLFLAGS", EXTRA_DLL_FLAGS.join(" ")),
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

    let mut wine_version = Command::new("wine");
    configure_wine(&mut wine_version, &root, &work);
    let wine_version = successful_output(
        wine_version.arg("--version").output().expect("launch Wine"),
        "wine --version",
    );
    assert!(
        wine_version.contains("11.22"),
        "unexpected Wine runtime: {wine_version}"
    );

    let temp = work.join("tmp");
    fs::create_dir_all(&temp).expect("create compiler temp directory under target/");
    let executable = work.join("sccbase-live-probe.exe");
    let compile = Command::new("i686-w64-mingw32-gcc")
        .args(["-Wall", "-Wextra", "-Werror", "-Wno-cast-function-type"])
        .arg(root.join("crates/mpf-sccbase/tests/live_probe.c"))
        .arg("-o")
        .arg(&executable)
        .env("TMPDIR", &temp)
        .env("TMP", &temp)
        .env("TEMP", &temp)
        .output()
        .expect("launch i686-w64-mingw32-gcc");
    successful_output(compile, "compile sccbase i386 live probe");

    let mut command = Command::new("timeout");
    configure_wine(&mut command, &root, &work);
    command.args(["120", "wine"]).arg(&executable);
    for (index, &(name, kind)) in EXPORTS.iter().enumerate() {
        command
            .arg(name)
            .arg((index + 1).to_string())
            .arg(match kind {
                ExportKind::Stub => "stub",
                ExportKind::StdcallPrivate => "private",
            });
    }
    let stdout = successful_output(
        command.output().expect("launch bounded Wine sccbase probe"),
        "live sccbase i386 exports",
    )
    .replace("\r\n", "\n");

    let mut expected = String::new();
    for (index, &(name, kind)) in EXPORTS.iter().enumerate() {
        match kind {
            ExportKind::Stub => {
                let stub = wine_spec_unimplemented_stub(MODULE_NAME, name);
                expected.push_str(&format!(
                    "{name} code=0x{:08x} flags=0x{:x} n={} module=[{}] function=[{}]\n",
                    stub.code, stub.flags, stub.number_parameters, stub.module, stub.function
                ));
            }
            ExportKind::StdcallPrivate => {
                expected.push_str(&format!("{name} ordinal={} kind=private\n", index + 1));
            }
        }
    }
    assert_eq!(stdout, expected);
    fs::write(work.join("live.stdout"), stdout).expect("save Wine output under target/");
}
