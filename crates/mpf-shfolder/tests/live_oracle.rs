//! Compares shfolder's Wine 11.22 build metadata and live forwarders with Wine.

#![cfg(target_os = "linux")]

use mpf_shfolder::{
    def_file, Cpu, EXPORTS, EXTRA_DLL_FLAGS, FILE_DESCRIPTION, IMPORT_LIB, MODULE_NAME,
    OLE_SELF_REGISTER, PRODUCT_VERSION, SOURCES,
};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("mpf-shfolder should be under the repository's crates directory")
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
fn winebuild_and_live_i386_forwarders_match_the_port() {
    let root = repo_root();
    let source = root.join("target/wine/dlls/shfolder");
    let work = root.join("target/shfolder-live-oracle");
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

    for (target, cpu) in [
        ("i386-windows", Cpu::I386),
        ("x86_64-windows", Cpu::X86_64),
        ("arm-windows", Cpu::Arm),
        ("aarch64-windows", Cpu::Arm64),
    ] {
        let output = successful_output(
            Command::new("winebuild")
                .current_dir(&source)
                .args(["-b", target, "--def", "-E", "shfolder.spec"])
                .output()
                .expect("launch winebuild --def"),
            &format!("winebuild --def for {target}"),
        );
        assert_eq!(output, def_file(cpu), "winebuild output for {target}");
    }

    let makefile = fs::read_to_string(source.join("Makefile.in"))
        .expect("Wine Makefile.in should be present under target/wine");
    for (key, expected) in [
        ("MODULE", MODULE_NAME.to_string()),
        ("IMPORTLIB", IMPORT_LIB.to_string()),
        ("EXTRADLLFLAGS", EXTRA_DLL_FLAGS.join(" ")),
        ("VER_FILEDESCRIPTION_STR", format!("\"{FILE_DESCRIPTION}\"")),
        (
            "VER_PRODUCTVERSION",
            format!(
                "{},{:02},{},{}",
                PRODUCT_VERSION[0], PRODUCT_VERSION[1], PRODUCT_VERSION[2], PRODUCT_VERSION[3]
            ),
        ),
        (
            "VER_OLESELFREGISTER",
            if OLE_SELF_REGISTER { "1" } else { "0" }.to_string(),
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
    assert!(makefile.contains(&format!("SOURCES = \\\n\t{}", SOURCES.join(" "))));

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
    let executable = work.join("shfolder-live-probe.exe");
    let compile = Command::new("i686-w64-mingw32-gcc")
        .args(["-Wall", "-Wextra", "-Werror", "-Wno-cast-function-type"])
        .arg(root.join("crates/mpf-shfolder/tests/live_probe.c"))
        .arg("-o")
        .arg(&executable)
        .env("TMPDIR", &temp)
        .env("TMP", &temp)
        .env("TEMP", &temp)
        .output()
        .expect("launch i686-w64-mingw32-gcc");
    successful_output(compile, "compile shfolder i386 live probe");

    let mut command = Command::new("timeout");
    configure_wine(&mut command, &root, &work);
    command.args(["90", "wine"]).arg(&executable);
    for export in EXPORTS {
        command.arg(export.name).arg(export.ordinal.to_string());
    }
    let stdout = successful_output(
        command
            .output()
            .expect("launch bounded Wine shfolder probe"),
        "live shfolder i386 forwarders",
    )
    .replace("\r\n", "\n");
    let expected: String = EXPORTS
        .iter()
        .map(|export| {
            format!(
                "{} ordinal={} forwards-to-shell32=1\n",
                export.name, export.ordinal
            )
        })
        .collect();
    assert_eq!(stdout, expected);
    fs::write(work.join("live.stdout"), stdout).expect("save Wine output under target/");
}
