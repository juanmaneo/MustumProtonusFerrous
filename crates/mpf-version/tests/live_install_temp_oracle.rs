//! Live Wine comparison of version-mismatch temp names, capacity, and reuse.
//!
//! Run with `cargo test -p mpf-version --test live_install_temp_oracle -- --ignored --nocapture`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use mpf_version::{ver_install_file_a_paths, StdFs, VIFF_FORCEINSTALL, VIF_TEMPFILE};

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

fn temp_shape(name: &[u8]) -> bool {
    (9..=12).contains(&name.len())
        && name.starts_with(b"\\ver")
        && name.ends_with(b".tmp")
        && name[4..name.len() - 4]
            .iter()
            .all(|byte| byte.is_ascii_digit() || (b'A'..=b'F').contains(byte))
}

fn temp_count(dir: &Path) -> usize {
    fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("ver") && name.ends_with(".tmp"))
        .count()
}

fn rust_trace(root: &Path, fixture: &Path) -> Vec<String> {
    let source_dir = root.join("source");
    fs::create_dir_all(&source_dir).unwrap();
    let source_path = source_dir.join("fixture.dll");
    let source_bytes = source_dir.to_string_lossy().as_bytes().to_vec();
    let mut lines = Vec::new();
    for capacity in [0, 8, 13, 260] {
        let dest_dir = root.join(format!("cap{capacity}"));
        fs::create_dir_all(&dest_dir).unwrap();
        let dest_path = dest_dir.join("fixture.dll");
        fs::copy(fixture, &dest_path).unwrap();
        fs::write(&source_path, b"retained payload").unwrap();
        let dest_bytes = dest_dir.to_string_lossy().as_bytes().to_vec();
        let result = ver_install_file_a_paths(
            &mut StdFs,
            0,
            Some(&source_bytes),
            Some(b"fixture.dll"),
            b"fixture.dll",
            Some(&dest_bytes),
            None,
            &[],
            capacity,
        );
        let name = result.temp_name.as_deref().unwrap_or_default();
        let kept = result.xret & VIF_TEMPFILE != 0;
        let name_without_slash = name.strip_prefix(b"\\").unwrap_or(name);
        let temp_path = dest_dir.join(String::from_utf8_lossy(name_without_slash).as_ref());
        let retained = kept && fs::read(&temp_path).is_ok_and(|bytes| bytes == b"retained payload");
        let length_ok = if kept {
            result.tmpfilelen as usize == name.len() + 1
        } else {
            result.tmpfilelen == capacity
        };
        lines.push(format!(
            "cap{capacity} result={} shape={} length_ok={} retained={} temps={} destination_versioned={}",
            result.xret,
            u8::from(kept && temp_shape(name)),
            u8::from(length_ok),
            u8::from(retained),
            temp_count(&dest_dir),
            u8::from(fs::read(&dest_path).unwrap() == fs::read(fixture).unwrap())
        ));
        if kept {
            fs::write(&source_path, b"changed source").unwrap();
            let force = ver_install_file_a_paths(
                &mut StdFs,
                VIFF_FORCEINSTALL,
                Some(&source_bytes),
                Some(b"fixture.dll"),
                b"fixture.dll",
                Some(&dest_bytes),
                None,
                name,
                result.tmpfilelen,
            );
            let reused = fs::read(&dest_path).is_ok_and(|bytes| bytes == b"retained payload");
            lines.push(format!(
                "force{capacity} result={} reused={} temps={}",
                force.xret,
                u8::from(reused),
                temp_count(&dest_dir)
            ));
        }
    }
    lines
}

#[test]
#[ignore = "requires installed Wine and MinGW"]
fn install_temp_names_and_force_reuse_match_wine() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let artifacts = workspace
        .join("target/test-artifacts/version-install-temp-oracle")
        .join(std::process::id().to_string());
    let rust_root = artifacts.join("rust");
    let wine_root = artifacts.join("wine");
    fs::create_dir_all(&rust_root).unwrap();
    fs::create_dir_all(&wine_root).unwrap();
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../mpf-kernelbase/tests/data/version-fixture.dll");
    let probe = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/install-temp-oracle.c");
    let executable = artifacts.join("install-temp-oracle.exe");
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
        .arg(probe)
        .arg("-o")
        .arg(&executable)
        .arg("-lversion");
    checked(&mut compiler);

    let mut wine = command_timeout("/usr/local/bin/wine", "60s");
    wine.arg(&executable)
        .arg(wine_path(&fs::canonicalize(&wine_root).unwrap()))
        .arg(wine_path(&fs::canonicalize(&fixture).unwrap()))
        .env("WINEPREFIX", artifacts.join("prefix"))
        .env("WINEARCH", "win64")
        .env("WINEDEBUG", "-all")
        .env("WINEDLLOVERRIDES", "winemenubuilder.exe=d;mscoree,mshtml=")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY");
    let output = checked(&mut wine);
    let wine_trace = String::from_utf8(output.stdout)
        .unwrap()
        .replace("\r\n", "\n");
    let rust_trace = rust_trace(&rust_root, &fixture).join("\n");
    println!("Wine:\n{wine_trace}Rust:\n{rust_trace}");
    assert_eq!(rust_trace, wine_trace.trim());
}
