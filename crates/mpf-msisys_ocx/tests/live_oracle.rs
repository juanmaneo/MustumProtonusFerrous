//! Compares every msisys.ocx export with Wine 11.22 and the pinned Wine source/spec.

#![cfg(target_os = "linux")]

use mpf_msisys_ocx::{
    ExportKind, CLASS_E_CLASSNOTAVAILABLE, EXPORTS, IMPORTS, MODULE_NAME, SOURCES,
};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("mpf-msisys_ocx should be under the repository's crates directory")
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
fn wine_spec_and_live_dll_match_all_exports_and_behavior() {
    assert_eq!(EXPORTS.len(), 4, "msisys.ocx.spec has four exports");
    assert_eq!(CLASS_E_CLASSNOTAVAILABLE as u32, 0x8004_0111);

    let root = repo_root();
    let source = fs::read_to_string(root.join("target/wine/dlls/msisys.ocx/msisys.c"))
        .expect("pinned Wine source should be present under target/wine");
    let version = fs::read_to_string(root.join("target/wine/VERSION"))
        .expect("Wine source version should be present under target/wine");
    assert!(
        version.contains("11.22"),
        "unexpected Wine source: {version}"
    );
    assert!(source.contains("return CLASS_E_CLASSNOTAVAILABLE;"));
    let makefile = fs::read_to_string(root.join("target/wine/dlls/msisys.ocx/Makefile.in"))
        .expect("pinned Wine Makefile.in should be present under target/wine");
    let module_line = makefile
        .lines()
        .find(|line| line.trim_start().starts_with("MODULE"))
        .expect("Makefile.in should declare MODULE");
    assert_eq!(module_line.split_once('=').unwrap().1.trim(), MODULE_NAME);
    assert!(
        makefile.contains("\tmsisys.c"),
        "Makefile.in SOURCES should contain msisys.c"
    );

    let import_line = makefile
        .lines()
        .find(|line| line.trim_start().starts_with("IMPORTS"))
        .expect("Makefile.in should declare IMPORTS");
    let imports = import_line
        .split_once('=')
        .expect("IMPORTS line should contain an equals sign")
        .1
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert_eq!(imports, IMPORTS.join(" "));
    assert_eq!(SOURCES, ["msisys.c"]);

    let spec_path = "target/wine/dlls/msisys.ocx/msisys.ocx.spec";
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
    for export in EXPORTS {
        let private = match export.kind {
            ExportKind::PrivateImplemented | ExportKind::PrivateWithoutBody => " PRIVATE",
        };
        expected_def.push_str(&format!("  {} @{}{private}\n", export.name, export.ordinal));
    }
    assert_eq!(def, expected_def);

    let work = root.join("target/msisys-ocx-live-oracle");
    let _cleanup = WineCleanup {
        root: root.clone(),
        work: work.clone(),
    };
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
    let executable = work.join("msisys-ocx-live-probe.exe");
    let compile = Command::new("i686-w64-mingw32-gcc")
        .args(["-Wall", "-Wextra", "-Werror", "-Wno-cast-function-type"])
        .arg(root.join("crates/mpf-msisys_ocx/tests/live_probe.c"))
        .arg("-lole32")
        .arg("-o")
        .arg(&executable)
        .env("TMPDIR", &temp)
        .env("TMP", &temp)
        .env("TEMP", &temp)
        .output()
        .expect("launch i686-w64-mingw32-gcc");
    successful_output(compile, "compile msisys.ocx i386 live probe");

    let mut command = Command::new("timeout");
    configure_wine(&mut command, &root, &work);
    command.args(["90", "wine"]).arg(&executable);
    for export in EXPORTS {
        command.arg(export.name).arg(export.ordinal.to_string());
    }
    let stdout = successful_output(
        command
            .output()
            .expect("launch bounded Wine msisys.ocx probe"),
        "live msisys.ocx i386 exports",
    )
    .replace("\r\n", "\n");

    let mut expected = String::new();
    for export in EXPORTS {
        match export.name {
            "DllCanUnloadNow" => expected.push_str("DllCanUnloadNow result=0x00000001\n"),
            "DllGetClassObject" => expected.push_str(&format!(
                "DllGetClassObject calls=18 result=0x{:08x} slot_preserved=1\n",
                CLASS_E_CLASSNOTAVAILABLE as u32
            )),
            "DllRegisterServer" => expected.push_str("DllRegisterServer result=0x00000000\n"),
            "DllUnregisterServer" => expected.push_str("DllUnregisterServer result=0x00000000\n"),
            _ => unreachable!("unmodeled export: {}", export.name),
        }
        expected.push_str(&format!(
            "export {} ordinal={} resolved=1\n",
            export.name, export.ordinal
        ));
    }
    assert_eq!(stdout, expected);
    fs::write(work.join("live.stdout"), stdout).expect("save Wine output under target/");
}
