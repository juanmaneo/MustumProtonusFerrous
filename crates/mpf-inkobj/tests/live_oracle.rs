//! Compare the port with Wine 11.22 source, winebuild output and live DLL behavior.

#![cfg(target_os = "linux")]

use mpf_inkobj::{ExportArg, EXPORTS, MODULE_NAME, SOURCES};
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
        let args = entry
            .args
            .iter()
            .map(|arg| match arg {
                ExportArg::Ptr => "ptr",
            })
            .collect::<Vec<_>>()
            .join(" ");
        lines.push(format!("@ stdcall -private {}({args})", entry.name));
    }
    format!("{}\n", lines.join("\n"))
}

fn expected_def(target: &str) -> String {
    let i386 = target == "i386-windows";
    let mut output = format!(
        "; File generated automatically from target/wine/dlls/inkobj/inkobj.spec; do not edit!\n\nLIBRARY {MODULE_NAME}\n\nEXPORTS\n"
    );
    for entry in EXPORTS {
        let name = if i386 {
            format!("{}@{}", entry.name, entry.stdcall_arg_bytes())
        } else {
            entry.name.to_string()
        };
        output.push_str(&format!("  {name} @{} PRIVATE\n", entry.ordinal));
    }
    output
}

fn installed_inkobj_dll() -> PathBuf {
    let mut directories =
        std::env::split_paths(&std::env::var_os("WINEDLLPATH").unwrap_or_default())
            .collect::<Vec<_>>();
    directories.extend([
        PathBuf::from("/usr/lib/wine"),
        PathBuf::from("/usr/lib64/wine"),
        PathBuf::from("/usr/lib32/wine"),
        PathBuf::from("/usr/local/lib/wine"),
        PathBuf::from("/usr/local/lib64/wine"),
        PathBuf::from("/lib/wine"),
        PathBuf::from("/lib64/wine"),
    ]);

    directories
        .into_iter()
        .map(|directory| directory.join("i386-windows/inkobj.dll"))
        .find(|path| path.is_file())
        .expect("locate Wine's installed i386 inkobj.dll")
}

fn expected_live_output() -> String {
    let mut output = String::new();
    for entry in EXPORTS {
        output.push_str(&format!(
            "ordinal={} name={} named=1 ordinal_present=1 same=1\n",
            entry.ordinal, entry.name
        ));
    }
    output.push_str(
        "DllCanUnloadNow hr=1\nDllGetClassObject hr=80040111 ppv_unchanged=1\nDllRegisterServer hr=0\nDllUnregisterServer hr=0\n",
    );
    output
}

#[test]
fn wine_11_22_metadata_exports_and_runtime_match() {
    let root = repo_root();
    let source = root.join("target/wine/dlls/inkobj");
    let crt = root.join("target/wine/libs/winecrt0");
    let work = root.join("target/inkobj-live-oracle");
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
    assert_eq!(MODULE_NAME, "inkobj.dll");
    assert_eq!(SOURCES, ["inkobj.c"]);

    let makefile = fs::read_to_string(source.join("Makefile.in"))
        .expect("Wine Makefile.in should be present under target/wine");
    assert!(makefile.contains("MODULE    = inkobj.dll"));
    assert!(makefile.lines().any(|line| line.trim() == "inkobj.c"));
    assert!(!makefile.contains("WINE_REGISTRY"));
    assert_eq!(
        fs::read_to_string(source.join("inkobj.spec")).expect("read Wine spec"),
        expected_spec()
    );
    let c_source = fs::read_to_string(source.join("inkobj.c")).expect("read Wine C source");
    assert!(c_source.contains("return CLASS_E_CLASSNOTAVAILABLE"));
    let can_unload = fs::read_to_string(crt.join("dll_canunload.c"))
        .expect("read Wine default DllCanUnloadNow source");
    assert!(can_unload.contains("return S_FALSE"));
    let register = fs::read_to_string(crt.join("dll_register.c"))
        .expect("read Wine default registration source");
    assert!(register.contains("return __wine_register_resources()"));
    assert!(register.contains("return __wine_unregister_resources()"));
    let resources =
        fs::read_to_string(crt.join("register.c")).expect("read Wine resource registration source");
    assert!(resources.contains("info.result = S_OK"));
    assert!(resources.contains("EnumResourceNamesW"));
    assert!(crt.join("dll_main.c").is_file());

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
            .arg("target/wine/dlls/inkobj/inkobj.spec")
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
    let executable = work.join("inkobj-live-probe.exe");
    let compile = Command::new("i686-w64-mingw32-gcc")
        .args(["-std=c11", "-Wall", "-Wextra", "-Werror"])
        .arg(root.join("crates/mpf-inkobj/tests/live_probe.c"))
        .arg("-I")
        .arg(&work)
        .arg("-o")
        .arg(&executable)
        .env("TMPDIR", work.join("tmp"))
        .env("TMP", work.join("tmp"))
        .env("TEMP", work.join("tmp"))
        .output()
        .expect("launch i686-w64-mingw32-gcc");
    successful_output(compile, "compile inkobj i386 runtime probe");

    fs::copy(installed_inkobj_dll(), work.join("inkobj.dll"))
        .expect("copy Wine's reference DLL under target/ for local probing");

    let mut command = Command::new("timeout");
    configure_wine(&mut command, &root, &work);
    let actual = successful_output(
        command
            .args(["90", "wine"])
            .arg(&executable)
            .output()
            .expect("launch bounded Wine inkobj probe"),
        "live inkobj exports",
    )
    .replace("\r\n", "\n");
    assert_eq!(actual, expected_live_output());
    fs::write(work.join("live.stdout"), actual).expect("save Wine output under target/");
}
