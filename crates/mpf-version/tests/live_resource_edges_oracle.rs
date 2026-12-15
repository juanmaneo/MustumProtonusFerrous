//! Opt-in NE resource retrieval comparison against pinned Wine 11.22.
//!
//! Run with `cargo test -p mpf-version --test live_resource_edges_oracle -- --ignored --nocapture`.
//! The probe, fixtures, logs, temporary files and Wine prefix stay under `target/`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use mpf_version::{get_file_version_info_ex_w, read_version_resource, version_info_size};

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

#[test]
#[ignore = "requires Wine 11.22 and MinGW"]
fn ne_resource_lookup_stops_before_unvisited_names_like_wine() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace directory");
    let artifacts = workspace
        .join("target/test-artifacts/resource-edges-oracle")
        .join(std::process::id().to_string());
    fs::create_dir_all(&artifacts).expect("create artifact directory");
    let runtime = artifacts.join("runtime");
    fs::create_dir_all(&runtime).expect("create runtime directory");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700))
            .expect("private runtime directory");
    }

    let version = checked(command_timeout("/usr/local/bin/wine", "10s").arg("--version"));
    assert_eq!(
        String::from_utf8_lossy(&version.stdout).trim(),
        "wine-11.22"
    );

    let executable = artifacts.join("resource-edges-oracle.exe");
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
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/resource-edges-oracle.c"))
        .arg("-o")
        .arg(&executable)
        .arg("-lversion")
        .env("TMPDIR", &artifacts);
    checked(&mut compiler);

    let mut wine = command_timeout("/usr/local/bin/wine", "60s");
    wine.arg(&executable)
        .current_dir(&artifacts)
        .env("WINEPREFIX", artifacts.join("prefix"))
        .env("WINEARCH", "win64")
        .env("WINEDEBUG", "-all")
        .env("WINEDLLOVERRIDES", "winemenubuilder.exe=d;mscoree,mshtml=")
        .env("TMPDIR", &artifacts)
        .env("XDG_RUNTIME_DIR", runtime)
        .env("XDG_CACHE_HOME", artifacts.join("cache"))
        .env("XDG_CONFIG_HOME", artifacts.join("config"))
        .env("XDG_DATA_HOME", artifacts.join("data"))
        .env("XDG_STATE_HOME", artifacts.join("state"))
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY");
    let output = checked(&mut wine);
    fs::write(artifacts.join("wine.stdout"), &output.stdout).expect("save oracle stdout");
    fs::write(artifacts.join("wine.stderr"), &output.stderr).expect("save oracle stderr");
    let stdout = String::from_utf8(output.stdout).expect("Wine output is UTF-8");
    println!("{stdout}");

    let cases = ["ne-control.ne", "ne-first-match.ne", "ne-second-match.ne"];
    let mut seen = BTreeSet::new();
    for line in stdout.lines() {
        let fields: BTreeMap<_, _> = line
            .split_whitespace()
            .map(|field| field.split_once('=').expect("oracle key=value field"))
            .collect();
        let name = fields["case"];
        let flags: u32 = fields["flags"].parse().expect("flags");
        assert!(cases.contains(&name));
        assert!(flags <= 1);
        assert!(seen.insert((name.to_owned(), flags)), "duplicate case");
        assert_eq!(
            fields["mapped"], "0",
            "NE must use the file-reader fallback"
        );
        assert_eq!(fields["size_error"], "0");
        assert_eq!(fields["handle"], "0");
        assert_eq!(fields["ok"], "1");
        assert_eq!(fields["info_error"], "0");
        let wine_size: u32 = fields["size"].parse().expect("version info size");
        assert_eq!(wine_size, 80);

        let image = fs::read(artifacts.join(name)).expect("read oracle NE fixture");
        let block = read_version_resource(&image, flags != 0);
        let rust_size = block.as_deref().and_then(version_info_size).unwrap_or(0);
        assert_eq!(rust_size, wine_size, "{name}, flags={flags}: resource size");
        let block = block.expect("Wine found the version resource");
        let mut buffer = [0xa5; 80];
        assert!(get_file_version_info_ex_w(&block, &mut buffer));
        let rust_hex: String = buffer.iter().map(|byte| format!("{byte:02x}")).collect();
        assert_eq!(
            rust_hex, fields["data"],
            "{name}, flags={flags}: copied bytes"
        );
    }
    assert_eq!(seen.len(), cases.len() * 2);
}
