//! Compare the ported model with Wine 11.22's source, winebuild output and live DLL behavior.

#![cfg(target_os = "linux")]

use mpf_d3dx11_42::{def_file, Cpu, ExportKind, EXPORTS, MODULE_NAME};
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
        "struct export_row { unsigned short ordinal; const char *name; int imported; };\nstatic const struct export_row exports[] = {\n",
    );
    for export in EXPORTS {
        let imported = matches!(export.kind, ExportKind::Import { .. });
        output.push_str(&format!(
            "    {{{}, \"{}\", {}}},\n",
            export.ordinal,
            export.name,
            i32::from(imported)
        ));
    }
    output.push_str("};\n");
    output
}

fn expected_live_output() -> String {
    let mut output = String::new();
    for export in EXPORTS {
        let import_target = if matches!(export.kind, ExportKind::Import { .. }) {
            "1"
        } else {
            "-"
        };
        output.push_str(&format!(
            "ordinal={} name={} named=1 ordinal_present=1 import_target_present={}\n",
            export.ordinal, export.name, import_target
        ));
    }
    for d3d in [0u32, 6, 7, 8, u32::MAX] {
        for d3dx in [0u32, 41, 42, 43, u32::MAX] {
            let result = i32::from(d3d == 7 && d3dx == 42);
            output.push_str(&format!(
                "check_version d3d={d3d} d3dx={d3dx} result={result}\n"
            ));
        }
    }
    output
}

#[test]
fn wine_11_22_build_exports_and_runtime_match() {
    let root = repo_root();
    let source = root.join("target/wine/dlls/d3dx11_42");
    let work = root.join("target/d3dx11_42-live-oracle");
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
    assert_eq!(MODULE_NAME, "d3dx11_42.dll");
    for file in ["Makefile.in", "d3dx11_42.spec", "d3dx11_42_main.c"] {
        assert!(
            source.join(file).is_file(),
            "missing Wine oracle file {file}"
        );
    }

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
            .arg("target/wine/dlls/d3dx11_42/d3dx11_42.spec")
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
        .expect("write generated model header under target/");
    let executable = work.join("d3dx11_42-live-probe.exe");
    let compile = Command::new("i686-w64-mingw32-gcc")
        .args(["-Wall", "-Wextra", "-Werror"])
        .arg(root.join("crates/mpf-d3dx11_42/tests/live_probe.c"))
        .arg("-I")
        .arg(&work)
        .arg("-o")
        .arg(&executable)
        .env("TMPDIR", work.join("tmp"))
        .env("TMP", work.join("tmp"))
        .env("TEMP", work.join("tmp"))
        .output()
        .expect("launch i686-w64-mingw32-gcc");
    successful_output(compile, "compile d3dx11_42 i386 runtime probe");

    let mut command = Command::new("timeout");
    configure_wine(&mut command, &root, &work);
    let actual = successful_output(
        command
            .args(["90", "wine"])
            .arg(&executable)
            .output()
            .expect("launch bounded Wine d3dx11_42 probe"),
        "live d3dx11_42 i386 exports",
    )
    .replace("\r\n", "\n");
    assert_eq!(actual, expected_live_output());
    fs::write(work.join("live.stdout"), actual).expect("save Wine output under target/");
}
