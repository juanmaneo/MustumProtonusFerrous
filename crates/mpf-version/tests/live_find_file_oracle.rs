//! Opt-in runtime comparison for `VerFindFileA/W`.
//!
//! The probe builds a tree under a host directory (reached through Wine's `Z:`
//! drive) and places a file or directory in the app, windows and system
//! directories per scenario. This test replays the same placement on the host
//! and compares its `ver_find_file_a_fs` / `ver_find_file_w_fs` results with
//! the probe's output. Wine paths are mapped to host paths before comparing.
//!
//! Run with `cargo test -p mpf-version --test live_find_file_oracle -- --ignored --nocapture`.
//! All generated artifacts and the Wine prefix stay under workspace `target/`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use mpf_version::{ver_find_file_a_fs, ver_find_file_w_fs, StdFs};

const MAX_PATH: usize = 260;
const FILE_NAME: &str = "oracle.dll";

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

/// The value of `key=...` in a whitespace-separated line. Keys match a whole
/// token prefix, so `cur` does not match `curlen`.
fn field<'a>(line: &'a str, key: &str) -> &'a str {
    for part in line.split_whitespace() {
        if let Some(rest) = part
            .strip_prefix(key)
            .and_then(|rest| rest.strip_prefix('='))
        {
            return rest;
        }
    }
    panic!("missing {key} in: {line}");
}

/// A bracketed value, or `None` for the literal `NULL`.
fn unbracket(value: &str) -> Option<&str> {
    if value == "NULL" {
        None
    } else {
        Some(
            value
                .strip_prefix('[')
                .and_then(|inner| inner.strip_suffix(']'))
                .unwrap_or(value),
        )
    }
}

/// Maps a Wine path to the host path it names under `prefix`. `Z:` is the
/// host root; any other drive is the prefix's `drive_c`.
fn wine_to_host(prefix: &Path, wine: &str) -> PathBuf {
    let bytes = wine.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' {
        let drive = bytes[0].to_ascii_lowercase();
        let rest = wine[2..].trim_start_matches(['\\', '/']).replace('\\', "/");
        if drive == b'z' {
            PathBuf::from(format!("/{rest}"))
        } else {
            prefix.join("drive_c").join(rest)
        }
    } else {
        PathBuf::from(wine)
    }
}

fn to_host(prefix: &Path, wine: &str) -> String {
    wine_to_host(prefix, wine).to_string_lossy().into_owned()
}

fn to_wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn nul_terminated(bytes: &[u8]) -> String {
    let len = bytes
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..len]).into_owned()
}

fn nul_terminated_w(units: &[u16]) -> String {
    let len = units
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(units.len());
    String::from_utf16_lossy(&units[..len])
}

/// The buffer content `lstrcpynA/W` leaves for `full` at capacity `cap`: at most
/// `cap - 1` units followed by a NUL, or nothing when `cap` is zero.
fn expected_buffer(full: &str, cap: u32) -> String {
    if cap == 0 {
        return String::new();
    }
    let n = (cap as usize - 1).min(full.len());
    full[..n].to_owned()
}

/// The full (untruncated) directories the probe's `Afull`/`Wfull` call returned.
#[derive(Default)]
struct Full {
    cur: String,
    dest: String,
}

/// One capped call: flags, the buffers (`None` for a NULL caller buffer) and
/// the required lengths.
#[derive(Default)]
struct Call {
    flags: u32,
    cur: Option<String>,
    curlen: u32,
    dest: Option<String>,
    destlen: u32,
}

struct Scenario {
    name: String,
    flags: u32,
    has_file: bool,
    has_app: bool,
    kind: u32,
    in_app: bool,
    in_win: bool,
    in_sys: bool,
    curcap: u32,
    destcap: u32,
    null_cur: bool,
    null_dest: bool,
    a_full: Full,
    a: Call,
    w_full: Full,
    w: Call,
}

fn parse_full(rest: &str) -> Full {
    Full {
        cur: unbracket(field(rest, "cur"))
            .expect("full cur is not NULL")
            .to_owned(),
        dest: unbracket(field(rest, "dest"))
            .expect("full dest is not NULL")
            .to_owned(),
    }
}

fn parse_call(rest: &str) -> Call {
    Call {
        flags: u32::from_str_radix(field(rest, "flags"), 16).expect("flags are hex"),
        cur: unbracket(field(rest, "cur")).map(str::to_owned),
        curlen: field(rest, "curlen").parse().expect("curlen is decimal"),
        dest: unbracket(field(rest, "dest")).map(str::to_owned),
        destlen: field(rest, "destlen").parse().expect("destlen is decimal"),
    }
}

fn parse_scenario(rest: &str) -> Scenario {
    Scenario {
        name: field(rest, "name").to_owned(),
        flags: u32::from_str_radix(field(rest, "flags"), 16).expect("flags are hex"),
        has_file: field(rest, "file") == "1",
        has_app: field(rest, "app") == "1",
        kind: field(rest, "kind").parse().expect("kind is decimal"),
        in_app: field(rest, "in_app") == "1",
        in_win: field(rest, "in_win") == "1",
        in_sys: field(rest, "in_sys") == "1",
        curcap: field(rest, "curcap").parse().expect("curcap is decimal"),
        destcap: field(rest, "destcap").parse().expect("destcap is decimal"),
        null_cur: field(rest, "null_cur") == "1",
        null_dest: field(rest, "null_dest") == "1",
        a_full: Full::default(),
        a: Call::default(),
        w_full: Full::default(),
        w: Call::default(),
    }
}

/// Parses the probe output into its header paths and scenarios.
fn parse(stdout: &str) -> (String, String, Vec<Scenario>) {
    let mut windir = String::new();
    let mut sysdir = String::new();
    let mut scenarios: Vec<Scenario> = Vec::new();

    for line in stdout.lines() {
        if let Some(rest) = line.strip_prefix("windir=") {
            windir = unbracket(rest).expect("windir is not NULL").to_owned();
        } else if let Some(rest) = line.strip_prefix("sysdir=") {
            sysdir = unbracket(rest).expect("sysdir is not NULL").to_owned();
        } else if let Some(rest) = line.strip_prefix("scenario ") {
            scenarios.push(parse_scenario(rest));
        } else if let Some(rest) = line.strip_prefix("Afull ") {
            let scenario = scenarios.last_mut().expect("Afull follows a scenario");
            scenario.a_full = parse_full(rest);
        } else if let Some(rest) = line.strip_prefix("Wfull ") {
            let scenario = scenarios.last_mut().expect("Wfull follows a scenario");
            scenario.w_full = parse_full(rest);
        } else if let Some(rest) = line.strip_prefix("A ") {
            let scenario = scenarios.last_mut().expect("A follows a scenario");
            scenario.a = parse_call(rest);
        } else if let Some(rest) = line.strip_prefix("W ") {
            let scenario = scenarios.last_mut().expect("W follows a scenario");
            scenario.w = parse_call(rest);
        }
    }

    (windir, sysdir, scenarios)
}

fn clear_file(dirs: &[&Path]) {
    for dir in dirs {
        let path = dir.join(FILE_NAME);
        let _ = fs::remove_file(&path);
        let _ = fs::remove_dir(&path);
    }
}

fn place(dir: &Path, kind: u32) {
    let path = dir.join(FILE_NAME);
    match kind {
        1 => fs::write(&path, b"x").expect("create file"),
        2 => fs::create_dir(&path).expect("create directory"),
        _ => {}
    }
}

#[test]
#[ignore = "requires installed Wine and MinGW"]
fn ver_find_file_matches_wine() {
    let workspace = fs::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .expect("canonicalize workspace");
    let artifacts = workspace
        .join("target/test-artifacts/find-file-oracle")
        .join(std::process::id().to_string());
    fs::create_dir_all(&artifacts).expect("create artifact directory");

    let probe = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/find-file-oracle.c");
    let executable = artifacts.join("find-file-oracle.exe");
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

    let base = artifacts.join("base");
    fs::create_dir_all(&base).expect("create base directory");
    let base_wine = format!("Z:{}", base.to_string_lossy().replace('/', "\\"));

    let prefix = artifacts.join("prefix");
    let mut wine = command_timeout("/usr/local/bin/wine", "60s");
    wine.arg(&executable)
        .arg(&base_wine)
        .env("WINEPREFIX", &prefix)
        .env("WINEARCH", "win64")
        .env("WINEDEBUG", "-all")
        .env("WINEDLLOVERRIDES", "winemenubuilder.exe=d;mscoree,mshtml=")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY");
    let output = checked(&mut wine);
    let stdout = String::from_utf8(output.stdout).expect("Wine output is UTF-8");

    let (windir, sysdir, scenarios) = parse(&stdout);
    assert!(!scenarios.is_empty(), "probe reported no scenarios");

    let host_app = base.join("app");
    let host_win = wine_to_host(&prefix, &windir);
    let host_sys = wine_to_host(&prefix, &sysdir);
    let app_text = host_app.to_string_lossy().into_owned();
    let win_text = host_win.to_string_lossy().into_owned();
    let sys_text = host_sys.to_string_lossy().into_owned();
    let app_wide = to_wide(&app_text);
    let win_wide = to_wide(&win_text);
    let sys_wide = to_wide(&sys_text);
    let dirs: [&Path; 3] = [&host_app, &host_win, &host_sys];

    for scenario in &scenarios {
        let name = &scenario.name;
        clear_file(&dirs);
        for (dir, present) in [
            (&host_app, scenario.in_app),
            (&host_win, scenario.in_win),
            (&host_sys, scenario.in_sys),
        ] {
            if present {
                place(dir, scenario.kind);
            }
        }

        let filename = scenario.has_file.then_some(FILE_NAME.as_bytes());
        let app = scenario.has_app.then_some(app_text.as_bytes());

        let mut cur = vec![0u8; MAX_PATH];
        let mut dest = vec![0u8; MAX_PATH];
        let mut curlen = scenario.curcap;
        let mut destlen = scenario.destcap;
        let result = ver_find_file_a_fs(
            &mut StdFs,
            scenario.flags,
            filename,
            win_text.as_bytes(),
            sys_text.as_bytes(),
            app,
            (!scenario.null_cur).then_some(cur.as_mut_slice()),
            &mut curlen,
            (!scenario.null_dest).then_some(dest.as_mut_slice()),
            &mut destlen,
        );
        let host_cur = to_host(&prefix, &scenario.a_full.cur);
        let host_dest = to_host(&prefix, &scenario.a_full.dest);
        assert_eq!(
            String::from_utf8_lossy(&result.current_dir),
            host_cur,
            "A current directory for {name}"
        );
        assert_eq!(
            String::from_utf8_lossy(&result.destination_dir),
            host_dest,
            "A destination directory for {name}"
        );
        assert_eq!(
            result.flags, scenario.a.flags,
            "A flags for {name}: rust={:#010x} wine={:#010x}",
            result.flags, scenario.a.flags
        );
        match &scenario.a.cur {
            Some(_) => {
                assert_eq!(
                    scenario.a.curlen as usize,
                    scenario.a_full.cur.len() + 1,
                    "probe A curlen for {name}"
                );
                assert_eq!(
                    nul_terminated(&cur),
                    expected_buffer(&host_cur, scenario.curcap),
                    "A cur buffer for {name}"
                );
                assert_eq!(curlen, host_cur.len() as u32 + 1, "A curlen for {name}");
            }
            None => assert_eq!(
                curlen, scenario.curcap,
                "A curlen with NULL buffer for {name}"
            ),
        }
        match &scenario.a.dest {
            Some(_) => {
                assert_eq!(
                    scenario.a.destlen as usize,
                    scenario.a_full.dest.len() + 1,
                    "probe A destlen for {name}"
                );
                assert_eq!(
                    nul_terminated(&dest),
                    expected_buffer(&host_dest, scenario.destcap),
                    "A dest buffer for {name}"
                );
                assert_eq!(destlen, host_dest.len() as u32 + 1, "A destlen for {name}");
            }
            None => assert_eq!(
                destlen, scenario.destcap,
                "A destlen with NULL buffer for {name}"
            ),
        }

        let filename_w = scenario.has_file.then(|| to_wide(FILE_NAME));
        let app_w = scenario.has_app.then_some(app_wide.as_slice());
        let mut cur_w = vec![0u16; MAX_PATH];
        let mut dest_w = vec![0u16; MAX_PATH];
        let mut curlen_w = scenario.curcap;
        let mut destlen_w = scenario.destcap;
        let result_w = ver_find_file_w_fs(
            &mut StdFs,
            scenario.flags,
            filename_w.as_deref(),
            &win_wide,
            &sys_wide,
            app_w,
            (!scenario.null_cur).then_some(cur_w.as_mut_slice()),
            &mut curlen_w,
            (!scenario.null_dest).then_some(dest_w.as_mut_slice()),
            &mut destlen_w,
        );
        let host_cur_w = to_host(&prefix, &scenario.w_full.cur);
        let host_dest_w = to_host(&prefix, &scenario.w_full.dest);
        assert_eq!(
            String::from_utf8_lossy(&result_w.current_dir),
            host_cur_w,
            "W current directory for {name}"
        );
        assert_eq!(
            String::from_utf8_lossy(&result_w.destination_dir),
            host_dest_w,
            "W destination directory for {name}"
        );
        assert_eq!(
            result_w.flags, scenario.w.flags,
            "W flags for {name}: rust={:#010x} wine={:#010x}",
            result_w.flags, scenario.w.flags
        );
        match &scenario.w.cur {
            Some(_) => {
                assert_eq!(
                    scenario.w.curlen as usize,
                    scenario.w_full.cur.len() + 1,
                    "probe W curlen for {name}"
                );
                assert_eq!(
                    nul_terminated_w(&cur_w),
                    expected_buffer(&host_cur_w, scenario.curcap),
                    "W cur buffer for {name}"
                );
                assert_eq!(curlen_w, host_cur_w.len() as u32 + 1, "W curlen for {name}");
            }
            None => assert_eq!(
                curlen_w, scenario.curcap,
                "W curlen with NULL buffer for {name}"
            ),
        }
        match &scenario.w.dest {
            Some(_) => {
                assert_eq!(
                    scenario.w.destlen as usize,
                    scenario.w_full.dest.len() + 1,
                    "probe W destlen for {name}"
                );
                assert_eq!(
                    nul_terminated_w(&dest_w),
                    expected_buffer(&host_dest_w, scenario.destcap),
                    "W dest buffer for {name}"
                );
                assert_eq!(
                    destlen_w,
                    host_dest_w.len() as u32 + 1,
                    "W destlen for {name}"
                );
            }
            None => assert_eq!(
                destlen_w, scenario.destcap,
                "W destlen with NULL buffer for {name}"
            ),
        }
    }
}
