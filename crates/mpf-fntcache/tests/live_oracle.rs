//! Compares the crate's export model with Wine 11.22's generated spec and live DLL.

#![cfg(target_os = "linux")]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("mpf-fntcache should be under the repository's crates directory")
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

fn successful_output(output: Output, label: &str) -> String {
    assert!(
        output.status.success(),
        "{label} failed with {}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("Wine oracle output should be UTF-8")
}

#[test]
fn wine_spec_and_live_dll_match_the_full_export_model() {
    let root = repo_root();
    let work = root.join("target/fntcache-live-oracle");
    let spec = root.join("target/wine/dlls/fntcache/fntcache.spec");
    let source_version = fs::read_to_string(root.join("target/wine/VERSION"))
        .expect("Wine 11.22 source should be present under target/wine");
    assert!(
        source_version.contains("11.22"),
        "unexpected Wine source: {source_version}"
    );
    assert!(spec.exists(), "missing reference spec: {}", spec.display());

    let mut build_def = Command::new("winebuild");
    let def_output = successful_output(
        build_def
            .current_dir(&root)
            .args(["--def", "-E", "target/wine/dlls/fntcache/fntcache.spec"])
            .output()
            .expect("launch winebuild"),
        "winebuild --def",
    );
    assert_eq!(
        def_output,
        "; File generated automatically from target/wine/dlls/fntcache/fntcache.spec; do not edit!\n\nLIBRARY fntcache.dll\n\nEXPORTS\n  DllRegisterServer @1 PRIVATE\n  DllUnregisterServer @2 PRIVATE\n  ServiceMain @3 PRIVATE\n"
    );

    let mut wine_version = Command::new("wine");
    configure_wine(&mut wine_version, &root, &work);
    let version_output = successful_output(
        wine_version.arg("--version").output().expect("launch Wine"),
        "wine --version",
    );
    assert!(
        version_output.contains("11.22"),
        "unexpected Wine runtime: {version_output}"
    );

    let probe = root.join("crates/mpf-fntcache/tests/live_probe.c");
    let executable = work.join("fntcache-live-probe.exe");
    let temp = work.join("tmp");
    fs::create_dir_all(&temp).expect("create compiler temp directory under target/");
    let compile = Command::new("x86_64-w64-mingw32-gcc")
        .current_dir(&root)
        .args(["-Wall", "-Wextra", "-Werror", "-Wno-cast-function-type"])
        .arg(&probe)
        .arg("-o")
        .arg(&executable)
        .env("TMPDIR", &temp)
        .env("TMP", &temp)
        .env("TEMP", &temp)
        .output()
        .expect("launch x86_64-w64-mingw32-gcc");
    successful_output(compile, "compile Wine DLL probe");

    let mut command = Command::new("timeout");
    configure_wine(&mut command, &root, &work);
    let output = command
        .args(["30", "wine"])
        .arg(&executable)
        .output()
        .expect("launch timeout with the Wine DLL probe");
    cleanup_wineserver(&root, &work);

    fs::write(work.join("live.stdout"), &output.stdout)
        .expect("save live Wine stdout under target/");
    fs::write(work.join("live.stderr"), &output.stderr)
        .expect("save live Wine stderr under target/");
    let stdout = successful_output(output, "live fntcache probe").replace("\r\n", "\n");
    let mut lines = stdout.lines();
    let module = lines.next().expect("DLL path row").to_ascii_lowercase();
    assert!(
        module.ends_with("fntcache.dll"),
        "unexpected loaded module: {module}"
    );
    assert_eq!(
        lines.collect::<Vec<_>>(),
        [
            "export=DllRegisterServer ordinal=1 named=1 ordinal_lookup=1 same=1",
            "export=DllUnregisterServer ordinal=2 named=1 ordinal_lookup=1 same=1",
            "export=ServiceMain ordinal=3 named=1 ordinal_lookup=1 same=1",
            "DllRegisterServer-result=0x00000000",
            "DllUnregisterServer-result=0x00000000",
            "ServiceMain-returned",
        ]
    );
}
