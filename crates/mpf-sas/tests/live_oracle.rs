//! Compares the sole sas export and its raised stub exception with Wine 11.22.

#![cfg(target_os = "linux")]

use mpf_sas::{ExportKind, EXPORTS, MODULE_NAME};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("mpf-sas should be under the repository's crates directory")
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
fn wine_spec_and_live_i386_stub_match() {
    assert_eq!(EXPORTS.len(), 1);
    assert_eq!(EXPORTS[0].name, "SendSAS");
    assert_eq!(EXPORTS[0].ordinal, 1);
    assert_eq!(EXPORTS[0].kind, ExportKind::Stub);

    let root = repo_root();
    let work = root.join("target/sas-live-oracle");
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

    let spec_path = "target/wine/dlls/sas/sas.spec";
    let def = successful_output(
        Command::new("winebuild")
            .current_dir(&root)
            .args(["--def", "-E", spec_path])
            .output()
            .expect("launch winebuild --def"),
        "winebuild --def",
    );
    let expected_def = format!(
        "; File generated automatically from {spec_path}; do not edit!\n\nLIBRARY {}\n\nEXPORTS\n  SendSAS @1 PRIVATE\n",
        MODULE_NAME
    );
    assert_eq!(def, expected_def);

    let makefile = fs::read_to_string(root.join("target/wine/dlls/sas/Makefile.in"))
        .expect("Wine Makefile.in should be present under target/wine");
    assert!(makefile.lines().any(|line| {
        line.split_once('=')
            .is_some_and(|(name, value)| name.trim() == "MODULE" && value.trim() == MODULE_NAME)
    }));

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
    let executable = work.join("sas-live-probe.exe");
    let compile = Command::new("i686-w64-mingw32-gcc")
        .args(["-Wall", "-Wextra", "-Werror", "-Wno-cast-function-type"])
        .arg(root.join("crates/mpf-sas/tests/live_probe.c"))
        .arg("-o")
        .arg(&executable)
        .env("TMPDIR", &temp)
        .env("TMP", &temp)
        .env("TEMP", &temp)
        .output()
        .expect("launch i686-w64-mingw32-gcc");
    successful_output(compile, "compile sas i386 live probe");

    let mut command = Command::new("timeout");
    configure_wine(&mut command, &root, &work);
    command.args(["90", "wine"]).arg(&executable);
    let stdout = successful_output(
        command.output().expect("launch bounded Wine sas probe"),
        "live sas i386 stub",
    )
    .replace("\r\n", "\n");
    assert_eq!(
        stdout,
        "SendSAS ordinal=1 code=0x80000100 flags=0x1 n=2 module=[sas.dll] function=[SendSAS]\n"
    );
    fs::write(work.join("live.stdout"), stdout).expect("save Wine output under target/");
}
