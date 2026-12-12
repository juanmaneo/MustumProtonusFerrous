//! Opt-in live comparison against the installed Wine `version.dll`.
//!
//! Run with `cargo test -p mpf-kernelbase --test live_version_oracle -- --ignored --nocapture`.
//! All probes, binaries, traces, and the Wine prefix are under workspace `target/`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use mpf_kernelbase::{
    get_file_version_info_ex_a, get_file_version_info_ex_w, get_file_version_info_size_a,
    get_file_version_info_size_ex_a, get_file_version_info_size_ex_w, get_file_version_info_size_w,
    ver_find_file_a, ver_find_file_w, ver_language_name_a, ver_language_name_w,
    ver_query_value_a_export, ver_query_value_w_export, FILE_VER_GET_LOCALISED,
};
use mpf_version::{ver_install_file_a_paths, ver_install_file_w_paths, StdFs, EXPORTS};

fn checked(command: &mut Command) -> Output {
    let output = command.output().expect("start bounded process");
    assert!(
        output.status.success(),
        "command failed: {command:?}\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn command_timeout(executable: &str, seconds: &str) -> Command {
    let mut command = Command::new("/usr/bin/timeout");
    command.args(["--kill-after=3s", seconds, executable]);
    command
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn nul_terminated_wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn rust_trace(
    fixture: &Path,
    app_dir: &Path,
    src_dir: &Path,
    dest_a_dir: &Path,
    dest_w_dir: &Path,
) -> String {
    let utf8_path = fixture.to_string_lossy().into_owned();
    let wide_path = nul_terminated_wide(&utf8_path);
    let path_a = utf8_path.as_bytes();
    let size_w = get_file_version_info_size_ex_w(
        FILE_VER_GET_LOCALISED,
        Some(&wide_path[..wide_path.len() - 1]),
        None,
    )
    .expect("size W");
    let size_a = get_file_version_info_size_ex_a(FILE_VER_GET_LOCALISED, Some(path_a), None)
        .expect("size A");
    let size_default_w =
        get_file_version_info_size_w(Some(&wide_path[..wide_path.len() - 1]), None)
            .expect("default size W");
    let size_default_a = get_file_version_info_size_a(Some(path_a), None).expect("default size A");
    let mut data_w = vec![0u8; size_w as usize];
    let mut data_a = vec![0u8; size_a as usize];
    let ok_w = get_file_version_info_ex_w(
        FILE_VER_GET_LOCALISED,
        Some(&wide_path[..wide_path.len() - 1]),
        0,
        data_w.len(),
        Some(&mut data_w),
    )
    .expect("get info W");
    let ok_a = get_file_version_info_ex_a(
        FILE_VER_GET_LOCALISED,
        Some(path_a),
        0,
        data_a.len(),
        Some(&mut data_a),
    )
    .expect("get info A");

    let sub_block_w = nul_terminated_wide("\\StringFileInfo\\040904E4\\FileDescription");
    let query_w = ver_query_value_w_export(Some(&data_w), Some(&sub_block_w)).expect("query W");
    let text_w_units: Vec<u16> = query_w
        .value
        .chunks_exact(2)
        .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
        .collect();
    let text_w = String::from_utf16_lossy(&text_w_units);
    let text_w = text_w.trim_end_matches('\0');

    let query_a = ver_query_value_a_export(
        Some(&data_a),
        Some(b"\\StringFileInfo\\040904E4\\FileDescription\0"),
    )
    .expect("query A");
    let text_a = String::from_utf8_lossy(&query_a.0);
    let text_a = text_a.trim_end_matches('\0');

    let null_size = get_file_version_info_size_ex_w(0, None, None).unwrap_err();
    let empty_size = get_file_version_info_size_ex_w(0, Some(&[]), None).unwrap_err();
    let null_data =
        get_file_version_info_ex_w(0, Some(&wide_path[..wide_path.len() - 1]), 0, 0, None)
            .unwrap_err();

    let mut lang_a = [0u8; 64];
    let lang_a_len = ver_language_name_a(0x0414, Some(&mut lang_a), 64).expect("language A");
    let mut lang_w = [0u16; 64];
    let lang_w_len = ver_language_name_w(0x0414, Some(&mut lang_w), 64).expect("language W");
    let language_w = String::from_utf16_lossy(&lang_w[..lang_w_len as usize - 1]);

    let mut fs = StdFs::default();
    let app_bytes = app_dir.to_string_lossy().into_owned().into_bytes();
    let mut cur_a = [0u8; 1024];
    let mut dest_a = [0u8; 1024];
    let mut cur_len_a = cur_a.len() as u32;
    let mut dest_len_a = dest_a.len() as u32;
    let find_a = ver_find_file_a(
        &mut fs,
        0,
        Some(b"fixture.dll"),
        b"",
        b"",
        Some(&app_bytes),
        Some(&mut cur_a),
        &mut cur_len_a,
        Some(&mut dest_a),
        &mut dest_len_a,
    );
    let app_w: Vec<u16> = app_dir.to_string_lossy().encode_utf16().collect();
    let file_w = nul_terminated_wide("fixture.dll");
    let mut cur_w = [0u16; 1024];
    let mut dest_w = [0u16; 1024];
    let mut cur_len_w = cur_w.len() as u32;
    let mut dest_len_w = dest_w.len() as u32;
    let find_w = ver_find_file_w(
        &mut fs,
        0,
        Some(&file_w),
        &[],
        &[],
        Some(&app_w),
        Some(&mut cur_w),
        &mut cur_len_w,
        Some(&mut dest_w),
        &mut dest_len_w,
    );
    let find_a_cur = String::from_utf8_lossy(&find_a.current_dir);
    let find_a_dest = String::from_utf8_lossy(&find_a.destination_dir);
    let find_w_cur = String::from_utf8_lossy(&find_w.current_dir);
    let find_w_dest = String::from_utf8_lossy(&find_w.destination_dir);

    let mut fs = StdFs::default();
    let src_bytes = src_dir.to_string_lossy().into_owned().into_bytes();
    let dest_a_bytes = dest_a_dir.to_string_lossy().into_owned().into_bytes();
    let install_a = ver_install_file_a_paths(
        &mut fs,
        0,
        Some(&src_bytes),
        Some(b"fixture.dll"),
        b"fixture.dll",
        Some(&dest_a_bytes),
        None,
        &[],
        0,
    );
    let install_a_exists = dest_a_dir.join("fixture.dll").exists();
    let src_w: Vec<u16> = src_dir.to_string_lossy().encode_utf16().collect();
    let dest_w_dir_w: Vec<u16> = dest_w_dir.to_string_lossy().encode_utf16().collect();
    let install_w = ver_install_file_w_paths(
        &mut fs,
        0,
        Some(&src_w),
        Some(&file_w),
        &file_w,
        Some(&dest_w_dir_w),
        None,
        &[],
        0,
    );
    let install_w_exists = dest_w_dir.join("fixture.dll").exists();

    let exports = EXPORTS
        .iter()
        .map(|(name, _)| format!("export={name}:1\n"))
        .collect::<String>();
    format!(
        "{exports}findA={} cur={find_a_cur} dest={find_a_dest}\nfindW={} cur={find_w_cur} dest={find_w_dest}\ninstallA={} exists={}\ninstallW={} exists={}\nsizeW={size_w} err=0\nsizeA={size_a} err=0\nsizeWDefault={size_default_w} err=0\nsizeADefault={size_default_a} err=0\ninfoW={} err=0\nqueryW=1 len={} value={text_w}\ninfoA={} err=0\nqueryA=1 len={} value={text_a}\nnullSize=0 err={null_size}\nemptySize=0 err={empty_size}\nnullData=0 err={null_data}\nlanguageA={lang_a_len} bytes={}\nlanguageW={lang_w_len} value={language_w}\n",
        find_a.flags,
        find_w.flags,
        install_a.xret,
        u8::from(install_a_exists),
        install_w.xret,
        u8::from(install_w_exists),
        u8::from(ok_w),
        query_w.len,
        u8::from(ok_a),
        query_a.1,
        hex(&lang_a[..lang_a_len as usize - 1]),
    )
}

#[test]
#[ignore = "requires installed Wine and MinGW; run explicitly with --ignored --nocapture"]
fn wine_version_exports_match_rust() {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let artifacts = workspace.join("target/live-version-oracle");
    std::fs::create_dir_all(&artifacts).expect("create target artifact directory");
    let prefix = artifacts.join("prefix");
    let executable = artifacts.join("version-api-oracle.exe");
    let source = workspace.join("target/fixtures/version-api-oracle.c");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/version-fixture.dll");
    let app_dir = artifacts.join("find-app");
    let src_dir = artifacts.join("install-src");
    let dest_a_dir = artifacts.join("install-dest-a");
    let dest_w_dir = artifacts.join("install-dest-w");
    for dir in [&app_dir, &src_dir, &dest_a_dir, &dest_w_dir] {
        std::fs::create_dir_all(dir).expect("create oracle input directory");
    }
    std::fs::copy(&fixture, app_dir.join("fixture.dll")).expect("seed app file");
    std::fs::copy(&fixture, src_dir.join("fixture.dll")).expect("seed install source");
    let _ = std::fs::remove_file(dest_a_dir.join("fixture.dll"));
    let _ = std::fs::remove_file(dest_w_dir.join("fixture.dll"));

    let mut compiler = command_timeout("/usr/bin/x86_64-w64-mingw32-gcc", "30s");
    compiler
        .args([
            "-std=c11",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-Wshadow",
            "-Wstrict-prototypes",
            "-Wmissing-prototypes",
        ])
        .arg(&source)
        .arg("-o")
        .arg(&executable)
        .arg("-lversion");
    checked(&mut compiler);

    let wine_path = format!("Z:{}", fixture.to_string_lossy().replace('/', "\\"));
    let wine_app_path = format!("Z:{}", app_dir.to_string_lossy().replace('/', "\\"));
    let wine_src_path = format!("Z:{}", src_dir.to_string_lossy().replace('/', "\\"));
    let wine_dest_a_path = format!("Z:{}", dest_a_dir.to_string_lossy().replace('/', "\\"));
    let wine_dest_w_path = format!("Z:{}", dest_w_dir.to_string_lossy().replace('/', "\\"));
    let mut wine = command_timeout("/usr/local/bin/wine", "60s");
    wine.arg(&executable)
        .arg(wine_path)
        .arg(&wine_app_path)
        .arg(&wine_src_path)
        .arg(&wine_dest_a_path)
        .arg(&wine_dest_w_path)
        .env("WINEPREFIX", &prefix)
        .env("WINEARCH", "win64")
        .env("WINEDEBUG", "-all")
        .env("WINEDLLOVERRIDES", "winemenubuilder.exe=d;mscoree,mshtml=")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY");
    let native = checked(&mut wine);
    let native_raw = String::from_utf8(native.stdout).expect("Wine trace is UTF-8");
    let native_trace = native_raw.replace(&wine_app_path, &app_dir.to_string_lossy());
    std::fs::write(artifacts.join("wine.trace"), &native_trace).expect("retain Wine trace");

    let _ = std::fs::remove_file(dest_a_dir.join("fixture.dll"));
    let _ = std::fs::remove_file(dest_w_dir.join("fixture.dll"));
    let expected = rust_trace(&fixture, &app_dir, &src_dir, &dest_a_dir, &dest_w_dir);
    std::fs::write(artifacts.join("rust.trace"), &expected).expect("retain Rust trace");
    print!("{native_trace}");
    assert_eq!(
        native_trace.lines().collect::<Vec<_>>(),
        expected.lines().collect::<Vec<_>>(),
        "compare target/live-version-oracle/wine.trace and rust.trace"
    );
}
