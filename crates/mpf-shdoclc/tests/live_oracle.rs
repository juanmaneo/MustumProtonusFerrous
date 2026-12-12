//! Compares the shdoclc resources and data-only build metadata with Wine 11.22.

#![cfg(target_os = "linux")]

use mpf_shdoclc::{
    DATA_ONLY, ERROR_HTM, EXTRA_DLL_FLAGS, IDS_MESSAGE_BOX_TITLE, IDS_PRINT_FOOTER_TEMPLATE,
    IDS_PRINT_HEADER_TEMPLATE, LANG_ID, MODULE_NAME, RT_HTML, RT_MENU, RT_STRING, SOURCES,
};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("mpf-shdoclc should be under the repository's crates directory")
        .to_path_buf()
}

fn configure_wine(command: &mut Command, root: &Path, work: &Path) {
    let home = work.join("home");
    let prefix = work.join("prefix");
    let xdg_runtime = work.join("xdg-runtime");
    let temp = work.join("tmp");
    for directory in [&home, &prefix, &xdg_runtime, &temp] {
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

#[test]
fn live_wine_resources_and_data_only_metadata_match_the_port() {
    let root = repo_root();
    let source = root.join("target/wine/dlls/shdoclc");
    let work = root.join("target/shdoclc-live-oracle");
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
    const { assert!(DATA_ONLY) };
    assert_eq!(MODULE_NAME, "shdoclc.dll");
    assert_eq!(EXTRA_DLL_FLAGS, ["-Wb,--data-only"]);
    assert_eq!(SOURCES, ["shdoclc.rc"]);
    assert_eq!(LANG_ID, 0x0409);
    assert_eq!(RT_MENU, 4);
    assert_eq!(RT_STRING, 6);
    assert_eq!(RT_HTML, 23);
    assert_eq!(
        fs::read_to_string(source.join("ERROR.HTM")).expect("Wine ERROR.HTM source"),
        ERROR_HTM
    );

    let makefile = fs::read_to_string(source.join("Makefile.in"))
        .expect("Wine Makefile.in should be present under target/wine");
    for (key, expected) in [
        ("MODULE", MODULE_NAME.to_string()),
        ("EXTRADLLFLAGS", EXTRA_DLL_FLAGS.join(" ")),
    ] {
        let line = makefile
            .lines()
            .find(|line| {
                line.split_once('=')
                    .is_some_and(|(name, _)| name.trim() == key)
            })
            .unwrap_or_else(|| panic!("Makefile.in has no {key}"));
        assert_eq!(line.split_once('=').unwrap().1.trim(), expected);
    }
    assert!(makefile.contains(&format!("SOURCES = \\\n\t{}", SOURCES.join(" "))));

    let mut wine_version = Command::new("wine");
    configure_wine(&mut wine_version, &root, &work);
    let wine_version = successful_output(
        wine_version.arg("--version").output().expect("launch Wine"),
        "wine --version",
    );
    assert!(
        wine_version.contains("11.22"),
        "unexpected Wine runtime: {wine_version}"
    );

    let temp = work.join("tmp");
    fs::create_dir_all(&temp).expect("create compiler temp directory under target/");
    let executable = work.join("shdoclc-live-probe.exe");
    let compile = Command::new("i686-w64-mingw32-gcc")
        .args(["-Wall", "-Wextra", "-Werror"])
        .arg(root.join("crates/mpf-shdoclc/tests/live_probe.c"))
        .arg("-o")
        .arg(&executable)
        .env("TMPDIR", &temp)
        .env("TMP", &temp)
        .env("TEMP", &temp)
        .output()
        .expect("launch i686-w64-mingw32-gcc");
    successful_output(compile, "compile shdoclc i386 resource probe");

    let mut command = Command::new("timeout");
    configure_wine(&mut command, &root, &work);
    let stdout = successful_output(
        command
            .args(["90", "wine"])
            .arg(&executable)
            .output()
            .expect("launch bounded Wine shdoclc probe"),
        "live shdoclc i386 resources",
    )
    .replace("\r\n", "\n");

    let strings = [
        (IDS_MESSAGE_BOX_TITLE, "Wine Internet Explorer"),
        (IDS_PRINT_HEADER_TEMPLATE, "&w&bPage &p"),
        (IDS_PRINT_FOOTER_TEMPLATE, "&u&b&d"),
    ];
    let mut expected = String::new();
    for (id, text) in strings {
        expected.push_str(&format!("string={id} len={} text={text}\n", text.len()));
    }
    expected.push_str("html=ERROR.HTM lang=0409 size=452 fnv=f022c65d\n");
    expected.push_str("menu-count=12\n");
    let menu_rows: [(usize, u32); 12] = [
        (21, 0x771ba74c),
        (21, 0xcc1590c7),
        (8, 0xafd33358),
        (4, 0x0470e618),
        (6, 0x8ac42eea),
        (13, 0xf146f655),
        (1, 0xae7cd5b6),
        (20, 0x9bb859a7),
        (22, 0x5da83054),
        (16, 0xd0b2c27b),
        (10, 0x5c190a8b),
        (10, 0x437579c5),
    ];
    for (index, (items, hash)) in menu_rows.into_iter().enumerate() {
        expected.push_str(&format!("menu={index} items={items} fnv={hash:08x}\n"));
    }
    assert_eq!(stdout, expected);
    fs::write(work.join("live.stdout"), stdout).expect("save Wine output under target/");
}
