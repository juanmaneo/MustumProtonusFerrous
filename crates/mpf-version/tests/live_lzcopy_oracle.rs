//! Opt-in runtime comparison for `LZCopy` behavior through `VerInstallFileA`.
//!
//! Run with `cargo test -p mpf-version --test live_lzcopy_oracle -- --ignored --nocapture`.
//! All generated artifacts and the Wine prefix stay under workspace `target/`.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use mpf_version::{ver_install_file_a_paths, ver_install_file_w_paths, StdFs};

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

fn command_timeout(executable: &str, duration: &str) -> Command {
    let mut command = Command::new("/usr/bin/timeout");
    command.args(["--kill-after=3s", duration, executable]);
    command
}

fn wine_path(path: &Path) -> String {
    format!("Z:{}", path.to_string_lossy().replace('/', "\\"))
}

fn szdd_literal(data: &[u8]) -> Vec<u8> {
    assert!(data.len() <= 8);
    let mut compressed = b"SZDD\x88\xf0\x27\x33Al".to_vec();
    compressed.extend_from_slice(&(data.len() as u32).to_le_bytes());
    compressed.push((1u16.checked_shl(data.len() as u32).unwrap_or(0) - 1) as u8);
    compressed.extend_from_slice(data);
    compressed
}

#[test]
#[ignore = "requires installed Wine and MinGW"]
fn ver_install_file_expands_szdd_twin_like_wine_lzcopy() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let artifacts = workspace
        .join("target/test-artifacts/version-lzcopy-oracle")
        .join(std::process::id().to_string());
    let source_dir = artifacts.join("source");
    let rust_dest_dir = artifacts.join("rust-destination");
    let rust_wide_dest_dir = artifacts.join("rust-wide-destination");
    let wine_dest_dir = artifacts.join("wine-destination");
    let wine_wide_dest_dir = artifacts.join("wine-wide-destination");
    fs::create_dir_all(&source_dir).expect("create source directory");
    fs::create_dir_all(&rust_dest_dir).expect("create Rust destination directory");
    fs::create_dir_all(&rust_wide_dest_dir).expect("create Rust wide destination directory");
    fs::create_dir_all(&wine_dest_dir).expect("create Wine destination directory");
    fs::create_dir_all(&wine_wide_dest_dir).expect("create Wine wide destination directory");
    fs::write(source_dir.join("fixture.dl_"), szdd_literal(b"abc"))
        .expect("write compressed source twin");

    let source = source_dir.to_string_lossy().into_owned().into_bytes();
    let rust_dest = rust_dest_dir.to_string_lossy().into_owned().into_bytes();
    let rust_result = ver_install_file_a_paths(
        &mut StdFs,
        0,
        Some(&source),
        Some(b"fixture.dll"),
        b"fixture.dll",
        Some(&rust_dest),
        None,
        b"",
        260,
    );
    assert_eq!(rust_result.xret, 0);
    assert_eq!(fs::read(rust_dest_dir.join("fixture.dll")).unwrap(), b"abc");

    let source_wide: Vec<u16> = source_dir.to_string_lossy().encode_utf16().collect();
    let rust_wide_dest: Vec<u16> = rust_wide_dest_dir
        .to_string_lossy()
        .encode_utf16()
        .collect();
    let filename_wide: Vec<u16> = "fixture.dll".encode_utf16().collect();
    let rust_wide_result = ver_install_file_w_paths(
        &mut StdFs,
        0,
        Some(&source_wide),
        Some(&filename_wide),
        &filename_wide,
        Some(&rust_wide_dest),
        None,
        &[],
        260,
    );
    assert_eq!(rust_wide_result.xret, 0);
    assert_eq!(
        fs::read(rust_wide_dest_dir.join("fixture.dll")).unwrap(),
        b"abc"
    );

    let probe = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/lzcopy-oracle.c");
    let executable = artifacts.join("lzcopy-oracle.exe");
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
        .arg(&probe)
        .arg("-o")
        .arg(&executable)
        .arg("-lversion");
    checked(&mut compiler);

    let prefix = artifacts.join("prefix");
    let mut wine = command_timeout("/usr/local/bin/wine", "60s");
    wine.arg(&executable)
        .arg(wine_path(&source_dir))
        .arg(wine_path(&wine_dest_dir))
        .arg(wine_path(&wine_wide_dest_dir))
        .env("WINEPREFIX", prefix)
        .env("WINEARCH", "win64")
        .env("WINEDEBUG", "-all")
        .env("WINEDLLOVERRIDES", "winemenubuilder.exe=d;mscoree,mshtml=")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY");
    let output = checked(&mut wine);
    assert_eq!(
        String::from_utf8(output.stdout)
            .expect("Wine output is UTF-8")
            .replace("\r\n", "\n")
            .trim(),
        "installA=0 data=616263\ninstallW=0 data=616263"
    );
}
