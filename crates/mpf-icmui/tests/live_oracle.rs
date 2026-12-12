//! Compare the port with Wine 11.22 source, winebuild output and live DLL behavior.

#![cfg(target_os = "linux")]

use mpf_icmui::{ExportArg, ExportKind, EXPORTS, EXTRA_DLL_FLAGS, IMPORTLIB, MODULE_NAME, SOURCES};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("crate should be under the repository's crates directory")
        .to_path_buf()
}

fn configure_wine(command: &mut Command, root: &Path, work: &Path) {
    let home = work.join("home");
    let prefix = work.join("prefix");
    let xdg_runtime = work.join("xdg-runtime");
    let temp = work.join("tmp");
    for directory in [&home, &prefix, &xdg_runtime, &temp] {
        fs::create_dir_all(directory).expect("create Wine oracle directories under target/");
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
        let mut command = Command::new("timeout");
        configure_wine(&mut command, root, work);
        let _ = command.args(["10", "wineserver", argument]).output();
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

fn generated_export_header() -> String {
    let mut output = String::from(
        "struct export_row { unsigned short ordinal; const char *name; };\nstatic const struct export_row exports[] = {\n",
    );
    for entry in EXPORTS {
        output.push_str(&format!("    {{{}, \"{}\"}},\n", entry.ordinal, entry.name));
    }
    output.push_str("};\n");
    output
}

fn expected_spec() -> String {
    let mut lines = Vec::new();
    for entry in EXPORTS {
        let line = match entry.kind {
            ExportKind::Stub => format!("@ stub {}", entry.name),
            ExportKind::Stdcall => {
                let args = entry
                    .args
                    .iter()
                    .map(|arg| match arg {
                        ExportArg::Ptr => "ptr",
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                format!("@ stdcall {}({args})", entry.name)
            }
        };
        lines.push(line);
    }
    format!("{}\n", lines.join("\n"))
}

fn expected_def(target: &str) -> String {
    let i386 = target == "i386-windows";
    let mut output = format!(
        "; File generated automatically from target/wine/dlls/icmui/icmui.spec; do not edit!\n\nLIBRARY {MODULE_NAME}\n\nEXPORTS\n"
    );
    for entry in EXPORTS {
        let name = if i386 {
            format!("{}@{}", entry.name, entry.stdcall_arg_bytes().unwrap_or(0))
        } else {
            entry.name.to_string()
        };
        output.push_str(&format!(
            "  {name} @{}{}\n",
            entry.ordinal,
            if entry.importable() { "" } else { " PRIVATE" }
        ));
    }
    output
}

fn expected_live_output() -> String {
    let mut output = String::new();
    for entry in EXPORTS {
        output.push_str(&format!(
            "ordinal={} name={} named=1 ordinal_present=1 same=1\n",
            entry.ordinal, entry.name
        ));
    }
    output.push_str("SetupColorMatchingW result=0 last_error=87\n");
    output
}

#[test]
fn wine_11_22_metadata_exports_and_runtime_match() {
    let root = repo_root();
    let source = root.join("target/wine/dlls/icmui");
    let work = root.join("target/icmui-live-oracle");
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
    assert_eq!(MODULE_NAME, "icmui.dll");
    assert_eq!(IMPORTLIB, "icmui");
    assert_eq!(SOURCES, ["icmui.c"]);
    assert!(EXTRA_DLL_FLAGS.is_empty());

    let makefile = fs::read_to_string(source.join("Makefile.in"))
        .expect("Wine Makefile.in should be present under target/wine");
    assert!(makefile.lines().any(|line| {
        line.split_once('=')
            .is_some_and(|(key, value)| key.trim() == "MODULE" && value.trim() == MODULE_NAME)
    }));
    assert!(makefile.lines().any(|line| {
        line.split_once('=')
            .is_some_and(|(key, value)| key.trim() == "IMPORTLIB" && value.trim() == IMPORTLIB)
    }));
    assert!(makefile.lines().any(|line| line.trim() == "icmui.c"));
    assert_eq!(
        fs::read_to_string(source.join("icmui.spec")).expect("read Wine spec"),
        expected_spec()
    );
    let c_source = fs::read_to_string(source.join("icmui.c")).expect("read Wine C source");
    assert!(c_source.contains("SetLastError( ERROR_INVALID_PARAMETER )"));
    assert!(c_source.contains("return FALSE"));
    let upstream_test =
        fs::read_to_string(source.join("tests/icmui.c")).expect("read upstream Wine test");
    assert!(upstream_test.contains("SetLastError( 0xdeadbeef )"));
    assert!(upstream_test.contains("SetupColorMatchingW( &cms )"));
    assert!(upstream_test.contains("ERROR_INVALID_PARAMETER"));
    assert!(root.join("target/wine/libs/winecrt0/dll_main.c").is_file());
    assert!(root.join("target/wine/libs/winecrt0/stub.c").is_file());

    let winebuild_version = successful_output(
        Command::new("winebuild")
            .arg("--version")
            .output()
            .expect("launch winebuild"),
        "winebuild --version",
    );
    assert!(
        winebuild_version.contains("11.22"),
        "unexpected winebuild: {winebuild_version}"
    );
    for target in [
        "i386-windows",
        "x86_64-windows",
        "arm-windows",
        "aarch64-windows",
    ] {
        let output = Command::new("winebuild")
            .current_dir(&root)
            .args(["--def", "-b", target, "-E"])
            .arg("target/wine/dlls/icmui/icmui.spec")
            .output()
            .unwrap_or_else(|error| panic!("launch winebuild for {target}: {error}"));
        assert_eq!(
            successful_output(output, &format!("winebuild {target}")),
            expected_def(target),
            "winebuild output for {target}"
        );
    }

    let wine_version = {
        let mut command = Command::new("wine");
        configure_wine(&mut command, &root, &work);
        successful_output(
            command.arg("--version").output().expect("launch Wine"),
            "wine --version",
        )
    };
    assert!(
        wine_version.contains("11.22"),
        "unexpected Wine: {wine_version}"
    );

    fs::create_dir_all(work.join("tmp")).expect("create compiler temp directory under target/");
    fs::write(work.join("exports_generated.h"), generated_export_header())
        .expect("write generated model header under target/");
    let executable = work.join("icmui-live-probe.exe");
    let compile = Command::new("i686-w64-mingw32-gcc")
        .args(["-std=c11", "-Wall", "-Wextra", "-Werror"])
        .arg(root.join("crates/mpf-icmui/tests/live_probe.c"))
        .arg("-I")
        .arg(&work)
        .arg("-o")
        .arg(&executable)
        .env("TMPDIR", work.join("tmp"))
        .env("TMP", work.join("tmp"))
        .env("TEMP", work.join("tmp"))
        .output()
        .expect("launch i686-w64-mingw32-gcc");
    successful_output(compile, "compile icmui i386 runtime probe");

    let mut command = Command::new("timeout");
    configure_wine(&mut command, &root, &work);
    let actual = successful_output(
        command
            .args(["90", "wine"])
            .arg(&executable)
            .output()
            .expect("launch bounded Wine icmui probe"),
        "live icmui exports",
    )
    .replace("\r\n", "\n");
    assert_eq!(actual, expected_live_output());
    fs::write(work.join("live.stdout"), actual).expect("save Wine output under target/");
}
