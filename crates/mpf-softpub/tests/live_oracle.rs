//! Compares softpub's model with Wine 11.22 source, winebuild output and live exports.

#![cfg(target_os = "linux")]

use mpf_softpub::{
    def_file, Cpu, ExportKind, EXPORTS, EXTRA_DLL_FLAGS, IMPORTS, MODULE_NAME, SOURCES,
};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("mpf-softpub should be under the repository's crates directory")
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

fn generated_export_header() -> String {
    let mut output = String::from(
        "struct export_row { unsigned short ordinal; const char *name; const char *module; const char *function; };\nstatic const struct export_row exports[] = {\n",
    );
    for export in EXPORTS {
        let (module, function) = match export.kind {
            ExportKind::Forward { module, function } => {
                (format!("\"{module}\""), format!("\"{function}\""))
            }
            ExportKind::Stub => ("NULL".to_string(), "NULL".to_string()),
        };
        output.push_str(&format!(
            "    {{{}, \"{}\", {}, {}}},\n",
            export.ordinal, export.name, module, function
        ));
    }
    output.push_str("};\n");
    output
}

fn expected_live_output() -> String {
    let mut output = String::new();
    for export in EXPORTS {
        let forward = if matches!(export.kind, ExportKind::Forward { .. }) {
            "1"
        } else {
            "-"
        };
        output.push_str(&format!(
            "ordinal={} name={} named=1 ordinal_present=1 forward_match={}\n",
            export.ordinal, export.name, forward
        ));
    }
    output
}

#[test]
fn wine_11_22_build_metadata_def_exports_and_runtime_match() {
    let root = repo_root();
    let source = root.join("target/wine/dlls/softpub");
    let work = root.join("target/softpub-live-oracle");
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
    assert_eq!(MODULE_NAME, "softpub.dll");
    assert_eq!(IMPORTS, ["wintrust"]);
    assert_eq!(SOURCES, ["softpub.spec"]);
    const { assert!(EXTRA_DLL_FLAGS.is_empty()) };

    let makefile = fs::read_to_string(source.join("Makefile.in"))
        .expect("Wine Makefile.in should be present under target/wine");
    for (key, expected) in [
        ("MODULE", MODULE_NAME.to_string()),
        ("IMPORTS", IMPORTS.join(" ")),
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
    assert!(source.join(SOURCES[0]).is_file());
    assert!(!makefile.lines().any(|line| {
        line.split_once('=')
            .is_some_and(|(name, _)| name.trim() == "EXTRADLLFLAGS")
    }));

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
    for (cpu, target) in [
        (Cpu::I386, "i386-windows"),
        (Cpu::X86_64, "x86_64-windows"),
        (Cpu::Arm, "arm-windows"),
        (Cpu::Arm64, "aarch64-windows"),
    ] {
        let output = Command::new("winebuild")
            .current_dir(&root)
            .args(["--def", "-b", target, "-E"])
            .arg("target/wine/dlls/softpub/softpub.spec")
            .output()
            .unwrap_or_else(|error| panic!("launch winebuild for {target}: {error}"));
        let actual = successful_output(output, &format!("winebuild {target}"));
        assert_eq!(actual, def_file(cpu), "winebuild output for {target}");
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
        "unexpected Wine runtime: {wine_version}"
    );

    fs::create_dir_all(work.join("tmp")).expect("create compiler temp directory under target/");
    fs::write(work.join("exports_generated.h"), generated_export_header())
        .expect("write model export table under target/");
    let executable = work.join("softpub-live-probe.exe");
    let compile = Command::new("i686-w64-mingw32-gcc")
        .args(["-Wall", "-Wextra", "-Werror"])
        .arg(root.join("crates/mpf-softpub/tests/live_probe.c"))
        .arg("-I")
        .arg(&work)
        .arg("-o")
        .arg(&executable)
        .env("TMPDIR", work.join("tmp"))
        .env("TMP", work.join("tmp"))
        .env("TEMP", work.join("tmp"))
        .output()
        .expect("launch i686-w64-mingw32-gcc");
    successful_output(compile, "compile softpub i386 runtime probe");

    let mut command = Command::new("timeout");
    configure_wine(&mut command, &root, &work);
    let actual = successful_output(
        command
            .args(["90", "wine"])
            .arg(&executable)
            .output()
            .expect("launch bounded Wine softpub probe"),
        "live softpub i386 exports",
    )
    .replace("\r\n", "\n");
    assert_eq!(actual, expected_live_output());
    fs::write(work.join("live.stdout"), actual).expect("save Wine output under target/");
}
