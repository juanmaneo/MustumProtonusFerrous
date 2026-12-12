//! Compare AVRT source, winebuild metadata and live behavior with Wine 11.22.

#![cfg(target_os = "linux")]

use mpf_avrt::{ExportKind, SpecArg, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB, EXPORTS};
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

fn installed_avrt_dll() -> PathBuf {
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
        .map(|directory| directory.join("i386-windows/avrt.dll"))
        .find(|path| path.is_file())
        .expect("locate Wine's installed i386 avrt.dll")
}

fn spec_arg_name(arg: SpecArg) -> &'static str {
    match arg {
        SpecArg::Long => "long",
        SpecArg::Ptr => "ptr",
        SpecArg::Str => "str",
        SpecArg::Wstr => "wstr",
    }
}

fn expected_spec() -> String {
    let lines = EXPORTS
        .iter()
        .map(|entry| match entry.kind {
            ExportKind::Stub => format!("@ stub {}", entry.name),
            ExportKind::Stdcall => format!(
                "@ stdcall {}({})",
                entry.name,
                entry
                    .args
                    .iter()
                    .copied()
                    .map(spec_arg_name)
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
        })
        .collect::<Vec<_>>();
    format!("{}\n", lines.join("\n"))
}

fn expected_def(target: &str) -> String {
    let i386 = target == "i386-windows";
    let mut output = String::from(
        "; File generated automatically from target/wine/dlls/avrt/avrt.spec; do not edit!\n\nLIBRARY avrt.dll\n\nEXPORTS\n",
    );
    for entry in EXPORTS {
        let stack_bytes = entry
            .args
            .iter()
            .map(|arg| arg.stack_bytes_i386())
            .sum::<u32>();
        let name = if i386 {
            format!("{}@{}", entry.name, stack_bytes)
        } else {
            entry.name.to_string()
        };
        let private = if entry.private { " PRIVATE" } else { "" };
        output.push_str(&format!("  {name} @{}{private}\n", entry.ordinal));
    }
    output
}

fn generated_header() -> String {
    let rows = EXPORTS
        .iter()
        .map(|entry| {
            let kind = if entry.kind == ExportKind::Stub { 1 } else { 0 };
            format!("    {{{}, \"{}\", {kind}}},", entry.ordinal, entry.name)
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "struct export_row {{ unsigned short ordinal; const char *name; int kind; }};\n#define EXPORT_STUB 1\nstatic const struct export_row exports[] = {{\n{rows}\n}};\n"
    )
}

fn expected_probe_output() -> String {
    let mut output = String::new();
    for entry in EXPORTS {
        output.push_str(&format!(
            "ordinal={} name={} named=1 ordinal_present=1 same=1\n",
            entry.ordinal, entry.name
        ));
    }
    for (name, result, error) in [
        ("AvSetMmThreadCharacteristicsW", 0, 1550),
        ("AvSetMmThreadCharacteristicsW", 0, 6),
        ("AvSetMmThreadCharacteristicsW", 0x1234_5678, 5),
        ("AvSetMmThreadCharacteristicsA", 0, 1550),
        ("AvSetMmThreadCharacteristicsA", 0, 6),
        ("AvSetMmThreadCharacteristicsA", 0x1234_5678, 5),
        ("AvSetMmMaxThreadCharacteristicsW", 0, 1550),
        ("AvSetMmMaxThreadCharacteristicsW", 0, 1550),
        ("AvSetMmMaxThreadCharacteristicsW", 0, 6),
        ("AvSetMmMaxThreadCharacteristicsW", 0x1234_5678, 5),
        ("AvSetMmMaxThreadCharacteristicsA", 0, 1550),
        ("AvSetMmMaxThreadCharacteristicsA", 0, 1550),
        ("AvSetMmMaxThreadCharacteristicsA", 0, 6),
        ("AvSetMmMaxThreadCharacteristicsA", 0x1234_5678, 5),
    ] {
        output.push_str(&format!(
            "call name={name} ret={result:08x} last_error={error} index=aabbccdd\n"
        ));
    }
    output.push_str("query ret=0 last_error=5 value=deadbeef\n");
    output.push_str("revert ret=1 last_error=5\n");
    output.push_str("priority ret=1 last_error=5\n");
    for entry in EXPORTS
        .iter()
        .filter(|entry| entry.kind == ExportKind::Stub)
    {
        output.push_str(&format!(
            "stub code={:08x} flags={:08x} count=2 module=avrt.dll function={}\n",
            EXCEPTION_WINE_STUB, EXCEPTION_NONCONTINUABLE, entry.name
        ));
    }
    output
}

#[test]
fn wine_11_22_source_exports_and_runtime_match() {
    let root = repo_root();
    let source = root.join("target/wine/dlls/avrt");
    let crt_main = root.join("target/wine/libs/winecrt0/dll_main.c");
    let work = root.join("target/avrt-live-oracle");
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
        "MODULE    = avrt.dll\nIMPORTLIB = avrt\nIMPORTS   = user32\n\nSOURCES = \\\n\tmain.c\n"
    );
    assert_eq!(
        fs::read_to_string(source.join("avrt.spec")).expect("read Wine spec"),
        expected_spec()
    );
    let c_source = fs::read_to_string(source.join("main.c")).expect("read Wine C source");
    for source_fragment in [
        "MultiByteToWideChar(CP_ACP, 0, src, -1, NULL, 0)",
        "if (!name)",
        "if (!index)",
        "if (!task1 || task2)",
        "SetLastError(ERROR_INVALID_TASK_NAME)",
        "SetLastError(ERROR_INVALID_HANDLE)",
        "SetLastError(ERROR_OUTOFMEMORY)",
        "return (HANDLE)0x12345678",
    ] {
        assert!(
            c_source.contains(source_fragment),
            "Wine main.c missing: {source_fragment}"
        );
    }
    assert_eq!(c_source.matches("FIXME(").count(), 5);
    let dll_main = fs::read_to_string(crt_main).expect("read Wine default DllMain source");
    assert!(
        dll_main.contains("if (reason == DLL_PROCESS_ATTACH) DisableThreadLibraryCalls( inst )")
    );
    assert!(dll_main.contains("return TRUE"));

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
            .arg("target/wine/dlls/avrt/avrt.spec")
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
    fs::write(work.join("exports_generated.h"), generated_header())
        .expect("write generated model header under target/");
    let executable = work.join("avrt-live-probe.exe");
    let compile = Command::new("i686-w64-mingw32-gcc")
        .args(["-std=c11", "-Wall", "-Wextra", "-Werror"])
        .arg(root.join("crates/mpf-avrt/tests/live_probe.c"))
        .arg("-I")
        .arg(&work)
        .arg("-o")
        .arg(&executable)
        .env("TMPDIR", work.join("tmp"))
        .env("TMP", work.join("tmp"))
        .env("TEMP", work.join("tmp"))
        .output()
        .expect("launch i686-w64-mingw32-gcc");
    successful_output(compile, "compile AVRT i386 runtime probe");
    fs::copy(installed_avrt_dll(), work.join("avrt.dll"))
        .expect("copy Wine's reference DLL under target/ for local probing");

    let mut command = Command::new("timeout");
    configure_wine(&mut command, &root, &work);
    let actual = successful_output(
        command
            .args(["45", "wine"])
            .arg(&executable)
            .output()
            .expect("launch bounded Wine runtime probe"),
        "live AVRT export/runtime probe",
    )
    .replace("\r\n", "\n");
    assert_eq!(actual, expected_probe_output());
    fs::write(work.join("live.stdout"), actual).expect("save Wine output under target/");
}
