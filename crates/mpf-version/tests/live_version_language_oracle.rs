//! Opt-in resource-language selection comparison with Wine.
//!
//! Run with `cargo test -p mpf-version --test live_version_language_oracle -- --ignored --nocapture`.
//! Build artifacts stay under the workspace `target/` directory.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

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
#[ignore = "requires installed Wine and MinGW"]
fn localized_resource_selection_prefers_the_thread_locale() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let artifacts = workspace
        .join("target/test-artifacts/version-language-choice-oracle")
        .join(std::process::id().to_string());
    fs::create_dir_all(&artifacts).expect("create artifact directory");

    let data_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    let resource = artifacts.join("version-language-choice-oracle.res.o");
    let mut windres = command_timeout("/usr/bin/x86_64-w64-mingw32-windres", "30s");
    windres
        .arg(data_dir.join("version-language-choice-oracle.rc"))
        .args(["-O", "coff", "-o"])
        .arg(&resource);
    checked(&mut windres);

    let executable = artifacts.join("version-language-choice-oracle.exe");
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
        .arg(data_dir.join("version-language-choice-oracle.c"))
        .arg(&resource)
        .arg("-o")
        .arg(&executable)
        .arg("-lversion");
    checked(&mut compiler);

    let prefix = artifacts.join("prefix");
    let mut wine = command_timeout("/usr/local/bin/wine", "60s");
    wine.arg(&executable)
        .env("WINEPREFIX", prefix)
        .env("WINEARCH", "win64")
        .env("WINEDEBUG", "-all")
        .env("WINEDLLOVERRIDES", "winemenubuilder.exe=d;mscoree,mshtml=")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY");
    let output = checked(&mut wine);
    let wine_output = String::from_utf8(output.stdout).expect("Wine output is UTF-8");
    let wine_output = wine_output.replace("\r\n", "\n");
    let mut wine_lines = wine_output.lines();
    let preferences = wine_lines
        .next()
        .and_then(|line| line.strip_prefix("prefs="))
        .expect("Wine language preferences");
    let preferences: Vec<u16> = preferences
        .split(',')
        .map(|language| u16::from_str_radix(language, 16).expect("language ID"))
        .collect();
    let [current_language, user_default_language, system_default_language] = preferences.as_slice()
    else {
        panic!("expected three Wine language preferences, got {preferences:?}");
    };
    let preferred_languages = mpf_version::localized_language_candidates(
        *current_language,
        *user_default_language,
        *system_default_language,
    );
    let image = fs::read(&executable).expect("read compiled oracle image");
    let translation_language = |localised, preferred_languages: &[u16]| {
        let block = mpf_version::read_version_resource_pe_with_language_candidates(
            &image,
            localised,
            preferred_languages,
        )
        .expect("select version resource");
        let path: Vec<u16> = "\\VarFileInfo\\Translation".encode_utf16().collect();
        let value = mpf_version::query_value_w(&block, &path).expect("query translation");
        u16::from_le_bytes(block[value.offset..value.offset + 2].try_into().unwrap())
    };
    let default_language = translation_language(false, &[]);
    let thread_language = translation_language(true, &preferred_languages);
    assert_eq!(default_language, 0x0409);
    assert_eq!(thread_language, 0x040c);
    assert_eq!(translation_language(true, &[0x0411]), 0x0409);
    assert_eq!(
        wine_lines.collect::<Vec<_>>().join("\n").trim(),
        format!("flags=0 lang={default_language:04x}\nflags=1 lang={thread_language:04x}")
    );
}
