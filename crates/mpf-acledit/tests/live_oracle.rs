//! Compare the model with Wine 11.22 source, winebuild output and live DLL behavior.

#![cfg(target_os = "linux")]

use mpf_acledit::{SpecKind, MODULE_FILE_NAME, SPEC_ENTRIES};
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
    for entry in SPEC_ENTRIES {
        output.push_str(&format!("    {{{}, \"{}\"}},\n", entry.ordinal, entry.name));
    }
    output.push_str("};\n");
    output
}

fn expected_live_output() -> String {
    let mut output = String::new();
    for entry in SPEC_ENTRIES {
        output.push_str(&format!(
            "ordinal={} name={} named=1 ordinal_present=1 same=1\n",
            entry.ordinal, entry.name
        ));
    }
    output.push_str("FMExtensionProcW result=0\nDllMain detach=1\n");
    output
}

fn expected_def(target: &str) -> String {
    let i386 = target == "i386-windows";
    let mut output = format!(
        "; File generated automatically from target/wine/dlls/acledit/acledit.spec; do not edit!\n\nLIBRARY {MODULE_FILE_NAME}\n\nEXPORTS\n"
    );
    for entry in SPEC_ENTRIES {
        let name = if i386 {
            format!("{}@{}", entry.name, entry.stdcall_arg_bytes().unwrap_or(0))
        } else {
            entry.name.to_string()
        };
        let private = entry.private || matches!(entry.kind, SpecKind::Stub);
        output.push_str(&format!(
            "  {name} @{}{}\n",
            entry.ordinal,
            if private { " PRIVATE" } else { "" }
        ));
    }
    output
}

#[test]
fn wine_11_22_metadata_exports_and_runtime_match() {
    let root = repo_root();
    let source = root.join("target/wine/dlls/acledit");
    let work = root.join("target/acledit-live-oracle");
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
    assert_eq!(MODULE_FILE_NAME, "acledit.dll");

    let makefile = fs::read_to_string(source.join("Makefile.in"))
        .expect("Wine Makefile.in should be present under target/wine");
    assert!(makefile.lines().any(|line| {
        line.split_once('=')
            .is_some_and(|(key, value)| key.trim() == "MODULE" && value.trim() == MODULE_FILE_NAME)
    }));
    assert!(makefile.lines().any(|line| line.trim() == "main.c"));
    assert!(source.join("acledit.spec").is_file());
    assert!(source.join("main.c").is_file());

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
            .arg("target/wine/dlls/acledit/acledit.spec")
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
    let executable = work.join("acledit-live-probe.exe");
    let compile = Command::new("i686-w64-mingw32-gcc")
        .args(["-std=c11", "-Wall", "-Wextra", "-Werror"])
        .arg(root.join("crates/mpf-acledit/tests/live_probe.c"))
        .arg("-I")
        .arg(&work)
        .arg("-o")
        .arg(&executable)
        .env("TMPDIR", work.join("tmp"))
        .env("TMP", work.join("tmp"))
        .env("TEMP", work.join("tmp"))
        .output()
        .expect("launch i686-w64-mingw32-gcc");
    successful_output(compile, "compile acledit i386 runtime probe");

    let mut command = Command::new("timeout");
    configure_wine(&mut command, &root, &work);
    let actual = successful_output(
        command
            .args(["90", "wine"])
            .arg(&executable)
            .output()
            .expect("launch bounded Wine acledit probe"),
        "live acledit exports",
    )
    .replace("\r\n", "\n");
    assert_eq!(actual, expected_live_output());
    fs::write(work.join("live.stdout"), actual).expect("save Wine output under target/");
}
