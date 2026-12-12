//! Compare msctfmonitor's metadata and live behavior with Wine 11.22.

#![cfg(target_os = "linux")]

use mpf_msctfmonitor::{ExportArg, ExportKind, EXPORTS, E_FAIL};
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

fn installed_msctfmonitor_dll() -> PathBuf {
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
        .map(|directory| directory.join("i386-windows/msctfmonitor.dll"))
        .find(|path| path.is_file())
        .expect("locate Wine's installed i386 msctfmonitor.dll")
}

fn expected_spec() -> String {
    let lines = EXPORTS
        .iter()
        .map(|entry| match entry.kind {
            ExportKind::Stub => format!("@ stub {}", entry.name),
            _ => {
                let private = if entry.private { "-private " } else { "" };
                let args = entry
                    .args
                    .iter()
                    .map(|arg| match arg {
                        ExportArg::Long => "long",
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                format!("@ stdcall {private}{}({args})", entry.name)
            }
        })
        .collect::<Vec<_>>();
    format!("{}\n", lines.join("\n"))
}

fn expected_def(target: &str) -> String {
    let i386 = target == "i386-windows";
    let mut output = String::from(
        "; File generated automatically from target/wine/dlls/msctfmonitor/msctfmonitor.spec; do not edit!\n\nLIBRARY msctfmonitor.dll\n\nEXPORTS\n",
    );
    for entry in EXPORTS {
        let name = if i386 {
            format!("{}@{}", entry.name, entry.stdcall_arg_bytes())
        } else {
            entry.name.to_string()
        };
        let private = if entry.private { " PRIVATE" } else { "" };
        output.push_str(&format!("  {name} @{}{private}\n", entry.ordinal));
    }
    output
}

fn expected_probe_output(stub: Option<&str>) -> String {
    let mut output = String::new();
    for entry in EXPORTS {
        output.push_str(&format!(
            "ordinal={} name={} named=1 ordinal_present=1 same=1\n",
            entry.ordinal, entry.name
        ));
    }
    output.push_str(
        "DllCanUnloadNow hr=00000001\nDllRegisterServer hr=00000000\nDllUnregisterServer hr=00000000\n",
    );
    for flags in [0u32, 1, 0x8000_0000, 0xffff_ffff] {
        output.push_str(&format!(
            "InitLocalMsCtfMonitor flags={flags:08x} hr={:08x}\n",
            E_FAIL as u32
        ));
    }
    if let Some(function) = stub {
        output.push_str(&format!(
            "stub code=80000100 flags=00000001 count=2 module=msctfmonitor.dll function={function}\n"
        ));
    }
    output
}

#[test]
fn wine_11_22_metadata_exports_and_runtime_match() {
    let root = repo_root();
    let source = root.join("target/wine/dlls/msctfmonitor");
    let crt = root.join("target/wine/libs/winecrt0");
    let exception = root.join("target/wine/dlls/ntdll/exception.c");
    let work = root.join("target/msctfmonitor-live-oracle");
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
    assert_eq!(
        fs::read_to_string(source.join("Makefile.in")).expect("read Wine Makefile.in"),
        "MODULE    = msctfmonitor.dll\n\nSOURCES = \\\n\tmain.c\n"
    );
    assert_eq!(
        fs::read_to_string(source.join("msctfmonitor.spec")).expect("read Wine spec"),
        expected_spec()
    );
    let c_source = fs::read_to_string(source.join("main.c")).expect("read Wine C source");
    assert!(c_source.contains("return E_FAIL"));
    assert!(c_source.contains("InitLocalMsCtfMonitor(DWORD flags)"));
    assert!(!fs::read_to_string(source.join("Makefile.in"))
        .expect("read Makefile.in")
        .contains("WINE_REGISTRY"));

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
    let dll_main = fs::read_to_string(crt.join("dll_main.c")).expect("read Wine default DllMain");
    assert!(
        dll_main.contains("if (reason == DLL_PROCESS_ATTACH) DisableThreadLibraryCalls( inst )")
    );
    assert!(dll_main.contains("return TRUE"));
    let exception_source = fs::read_to_string(exception).expect("read Wine stub exception source");
    assert!(exception_source.contains("record.ExceptionCode    = EXCEPTION_WINE_STUB"));
    assert!(exception_source.contains("record.ExceptionFlags   = EXCEPTION_NONCONTINUABLE"));
    assert!(exception_source.contains("record.NumberParameters = 2"));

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
            .arg("target/wine/dlls/msctfmonitor/msctfmonitor.spec")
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
    fs::write(
        work.join("exports_generated.h"),
        format!(
            "struct export_row {{ unsigned short ordinal; const char *name; }};\nstatic const struct export_row exports[] = {{\n{}\n}};\n",
            EXPORTS
                .iter()
                .map(|entry| format!("    {{{}, \"{}\"}},", entry.ordinal, entry.name))
                .collect::<Vec<_>>()
                .join("\n")
        ),
    )
    .expect("write generated model header under target/");
    let executable = work.join("msctfmonitor-live-probe.exe");
    let compile = Command::new("i686-w64-mingw32-gcc")
        .args(["-std=c11", "-Wall", "-Wextra", "-Werror"])
        .arg(root.join("crates/mpf-msctfmonitor/tests/live_probe.c"))
        .arg("-I")
        .arg(&work)
        .arg("-o")
        .arg(&executable)
        .env("TMPDIR", work.join("tmp"))
        .env("TMP", work.join("tmp"))
        .env("TEMP", work.join("tmp"))
        .output()
        .expect("launch i686-w64-mingw32-gcc");
    successful_output(compile, "compile msctfmonitor i386 runtime probe");
    fs::copy(installed_msctfmonitor_dll(), work.join("msctfmonitor.dll"))
        .expect("copy Wine's reference DLL under target/ for local probing");

    for stub in [
        None,
        Some("DllGetClassObject"),
        Some("DoMsCtfMonitor"),
        Some("UnInitLocalMsCtfMonitor"),
    ] {
        let mut command = Command::new("timeout");
        configure_wine(&mut command, &root, &work);
        let invocation = command.args(["45", "wine"]).arg(&executable);
        if let Some(name) = stub {
            invocation.arg(name);
        }
        let actual = successful_output(
            invocation
                .output()
                .expect("launch bounded Wine runtime probe"),
            &format!("live msctfmonitor exports ({stub:?})"),
        )
        .replace("\r\n", "\n");
        assert_eq!(actual, expected_probe_output(stub));
        fs::write(
            work.join(match stub {
                Some(name) => format!("stub-{name}.stdout"),
                None => "live.stdout".to_string(),
            }),
            actual,
        )
        .expect("save Wine output under target/");
    }
}
