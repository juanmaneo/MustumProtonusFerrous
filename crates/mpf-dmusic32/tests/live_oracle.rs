//! Compares all dmusic32 exports and stub returns with Wine 11.22 on i386.

#![cfg(target_os = "linux")]

use mpf_dmusic32::{
    create_cdirectmusic_emulate_port, create_cdirectmusic_emulate_port_trace, enum_legacy_devices,
    enum_legacy_devices_trace, Export, EXPORTS, FILE_DESCRIPTION, IMPORTS, MODULE_NAME,
    PRODUCT_VERSION, S_OK,
};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("mpf-dmusic32 should be under the repository's crates directory")
        .to_path_buf()
}

fn configure_wine(command: &mut Command, root: &Path, work: &Path) {
    let home = work.join("home");
    let prefix = work.join("prefix");
    let xdg_data = work.join("xdg-data");
    let xdg_config = work.join("xdg-config");
    let xdg_cache = work.join("xdg-cache");
    let xdg_runtime = work.join("xdg-runtime");
    let temp = work.join("tmp");
    for directory in [
        &home,
        &prefix,
        &xdg_data,
        &xdg_config,
        &xdg_cache,
        &xdg_runtime,
        &temp,
    ] {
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
        .env("XDG_DATA_HOME", xdg_data)
        .env("XDG_CONFIG_HOME", xdg_config)
        .env("XDG_CACHE_HOME", xdg_cache)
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

fn expected_def_line(export: &Export) -> String {
    format!(
        "  {}={} @{}\n",
        export.name, export.implementation_name, export.ordinal
    )
}

#[test]
fn wine_spec_and_live_i386_dll_match_all_exports_and_returns() {
    assert_eq!(EXPORTS.len(), 2, "dmusic32.spec has two exports");
    assert_eq!(IMPORTS, &["uuid"], "dmusic32 Makefile imports uuid");

    let root = repo_root();
    let work = root.join("target/dmusic32-live-oracle");
    let _cleanup = WineCleanup {
        root: root.clone(),
        work: work.clone(),
    };
    let source_version = fs::read_to_string(root.join("target/wine/VERSION"))
        .expect("Wine 11.22 source should be present under target/wine");
    assert!(
        source_version.contains("11.22"),
        "unexpected Wine source: {source_version}"
    );
    let makefile = fs::read_to_string(root.join("target/wine/dlls/dmusic32/Makefile.in"))
        .expect("pinned dmusic32 Makefile.in should be present");
    for (key, expected) in [
        ("MODULE", MODULE_NAME.to_string()),
        ("IMPORTS", IMPORTS.join(" ")),
        ("VER_FILEDESCRIPTION_STR", format!("\"{FILE_DESCRIPTION}\"")),
        (
            "VER_PRODUCTVERSION",
            format!(
                "{},{},{},{}",
                PRODUCT_VERSION.0, PRODUCT_VERSION.1, PRODUCT_VERSION.2, PRODUCT_VERSION.3
            ),
        ),
    ] {
        let line = makefile
            .lines()
            .find(|line| {
                line.split_once('=')
                    .is_some_and(|(name, _)| name.trim() == key)
            })
            .unwrap_or_else(|| panic!("Makefile.in has no {key}"));
        assert_eq!(line.split_once('=').unwrap().1.trim(), expected, "{key}");
    }
    assert!(
        makefile.contains("\tdmusic32_main.c"),
        "SOURCES must list dmusic32_main.c"
    );
    let source = fs::read_to_string(root.join("target/wine/dlls/dmusic32/dmusic32_main.c"))
        .expect("pinned dmusic32 C source should be present");
    let create_message = create_cdirectmusic_emulate_port_trace()
        .message
        .replace('\n', "\\n");
    let enum_message = enum_legacy_devices_trace().message.replace('\n', "\\n");
    assert!(source.contains(&create_message));
    assert!(source.contains(&enum_message));
    assert_eq!(source.matches("return S_OK;").count(), 2);

    let def = successful_output(
        Command::new("winebuild")
            .current_dir(&root)
            .args(["--def", "-E", "target/wine/dlls/dmusic32/dmusic32.spec"])
            .output()
            .expect("launch winebuild --def"),
        "winebuild --def",
    );
    let mut expected_def = format!(
        "; File generated automatically from target/wine/dlls/dmusic32/dmusic32.spec; do not edit!\n\nLIBRARY {MODULE_NAME}\n\nEXPORTS\n"
    );
    for export in EXPORTS {
        expected_def.push_str(&expected_def_line(&export));
    }
    assert_eq!(def, expected_def);

    let mut wine_version = Command::new("wine");
    configure_wine(&mut wine_version, &root, &work);
    let version = successful_output(
        wine_version.arg("--version").output().expect("launch Wine"),
        "wine --version",
    );
    assert!(
        version.contains("11.22"),
        "unexpected Wine runtime: {version}"
    );

    let executable = work.join("dmusic32-live-probe.exe");
    let temp = work.join("tmp");
    fs::create_dir_all(&temp).expect("create compiler temp directory under target/");
    let compile = Command::new("i686-w64-mingw32-gcc")
        .args(["-Wall", "-Wextra", "-Werror", "-Wno-cast-function-type"])
        .arg(root.join("crates/mpf-dmusic32/tests/live_probe.c"))
        .arg("-o")
        .arg(&executable)
        .env("TMPDIR", &temp)
        .env("TMP", &temp)
        .env("TEMP", &temp)
        .output()
        .expect("launch i686-w64-mingw32-gcc");
    successful_output(compile, "compile dmusic32 i386 live probe");

    let mut command = Command::new("timeout");
    configure_wine(&mut command, &root, &work);
    command
        .args(["90", "wine"])
        .arg(&executable)
        .env("WINEDEBUG", "+dmusic32");
    let output = command
        .output()
        .expect("launch bounded Wine dmusic32 probe");
    let stderr = output.stderr.clone();
    let stdout = successful_output(output, "live dmusic32 i386 exports").replace("\r\n", "\n");
    let expected = format!(
        "{} ordinal={} calls=3 result=0x{:08x}\n{} ordinal={} calls=3 result=0x{:08x}\n",
        EXPORTS[0].name,
        EXPORTS[0].ordinal,
        create_cdirectmusic_emulate_port(0, 0, 0) as u32,
        EXPORTS[1].name,
        EXPORTS[1].ordinal,
        enum_legacy_devices(0, 0) as u32,
    );
    assert_eq!(S_OK, 0);
    assert_eq!(stdout, expected);

    let actual_traces = String::from_utf8_lossy(&stderr)
        .lines()
        .filter_map(|line| {
            line.split_once(":fixme:dmusic32:")
                .map(|(_, trace)| trace.to_owned())
        })
        .collect::<Vec<_>>();
    let mut expected_traces = Vec::new();
    for trace in [
        create_cdirectmusic_emulate_port_trace(),
        enum_legacy_devices_trace(),
    ] {
        for _ in 0..3 {
            expected_traces.push(format!("{} {}", trace.function, trace.message.trim_end()));
        }
    }
    assert_eq!(actual_traces, expected_traces);

    fs::write(work.join("live.stdout"), stdout).expect("save Wine stdout under target/");
    fs::write(work.join("live.stderr"), stderr).expect("save Wine stderr under target/");
}
