//! Compares every hrtfapo export with Wine 11.22, including live stub exceptions on i386.

#![cfg(target_os = "linux")]

use mpf_hrtfapo::{
    create_hrtf_apo, create_hrtf_apo_with_dataset_type, create_hrtf_engine_factory, export_kind,
    get_hrtf_engine_min_frame_count, is_hrtf_apo_available, ExportKind, StubException, EXPORTS,
    E_NOTIMPL,
};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("mpf-hrtfapo should be under the repository's crates directory")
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

fn expected_record(name: &str, ordinal: usize, stub: StubException) -> String {
    format!(
        "{name} ordinal={ordinal} code=0x{:08x} flags=0x{:x} n={} module=[{}] function=[{}]",
        stub.code, stub.flags, stub.number_parameters, stub.module, stub.function
    )
}

#[test]
fn wine_spec_and_live_i386_dll_match_all_exports_and_behavior() {
    assert_eq!(EXPORTS.len(), 5, "hrtfapo.spec has five named exports");

    let root = repo_root();
    let work = root.join("target/hrtfapo-live-oracle");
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

    let def = successful_output(
        Command::new("winebuild")
            .current_dir(&root)
            .args(["--def", "-E", "target/wine/dlls/hrtfapo/hrtfapo.spec"])
            .output()
            .expect("launch winebuild --def"),
        "winebuild --def",
    );
    let mut expected_def = String::from(
        "; File generated automatically from target/wine/dlls/hrtfapo/hrtfapo.spec; do not edit!\n\nLIBRARY hrtfapo.dll\n\nEXPORTS\n",
    );
    for (ordinal, (name, kind)) in EXPORTS.iter().enumerate() {
        let private = if *kind == ExportKind::Stub {
            " PRIVATE"
        } else {
            ""
        };
        expected_def.push_str(&format!("  {name} @{}{private}\n", ordinal + 1));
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

    let executable = work.join("hrtfapo-live-probe.exe");
    let temp = work.join("tmp");
    fs::create_dir_all(&temp).expect("create compiler temp directory under target/");
    let compile = Command::new("i686-w64-mingw32-gcc")
        .args(["-Wall", "-Wextra", "-Werror", "-Wno-cast-function-type"])
        .arg(root.join("crates/mpf-hrtfapo/tests/live_probe.c"))
        .arg("-o")
        .arg(&executable)
        .env("TMPDIR", &temp)
        .env("TMP", &temp)
        .env("TEMP", &temp)
        .output()
        .expect("launch i686-w64-mingw32-gcc");
    successful_output(compile, "compile hrtfapo i386 live probe");

    let mut command = Command::new("timeout");
    configure_wine(&mut command, &root, &work);
    command.args(["90", "wine"]).arg(&executable);
    for (ordinal, (name, _)) in EXPORTS.iter().enumerate().skip(1) {
        command.arg(name).arg((ordinal + 1).to_string());
    }
    let output = command.output().expect("launch bounded Wine hrtfapo probe");
    let stderr = output.stderr.clone();
    let stdout = successful_output(output, "live hrtfapo i386 exports").replace("\r\n", "\n");

    let mut expected = format!(
        "CreateHrtfApo ordinal=1 calls=3 result=0x{:08x}\n",
        create_hrtf_apo::<u8, u32>(None, None)
    );
    assert_eq!(export_kind("CreateHrtfApo"), Some(ExportKind::Stdcall));
    assert_eq!(E_NOTIMPL, 0x8000_4001);
    for (ordinal, (name, kind)) in EXPORTS.iter().enumerate().skip(1) {
        assert_eq!(export_kind(name), Some(*kind));
        let stub = match *name {
            "CreateHrtfApoWithDatasetType" => create_hrtf_apo_with_dataset_type(),
            "CreateHrtfEngineFactory" => create_hrtf_engine_factory(),
            "IsHrtfApoAvailable" => is_hrtf_apo_available(),
            "GetHrtfEngineMinFrameCount" => get_hrtf_engine_min_frame_count(),
            _ => panic!("unmodeled hrtfapo stub {name}"),
        };
        expected.push_str(&expected_record(name, ordinal + 1, stub));
        expected.push('\n');
    }
    assert_eq!(stdout, expected);

    fs::write(work.join("live.stdout"), stdout).expect("save Wine stdout under target/");
    fs::write(work.join("live.stderr"), stderr).expect("save Wine stderr under target/");
}
