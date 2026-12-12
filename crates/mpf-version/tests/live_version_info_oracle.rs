//! Opt-in runtime comparison for `GetFileVersionInfoSizeW` and
//! `GetFileVersionInfoExW` against Wine, using a probe that carries its own
//! `VERSIONINFO` resource.
//!
//! Run with `cargo test -p mpf-version --test live_version_info_oracle -- --ignored --nocapture`.
//! All generated artifacts and the Wine prefix stay under workspace `target/`.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use mpf_version::{
    get_file_version_info_ex_w, query_value_a, read_version_resource_pe, version_info_size,
    VersionQueryAnsiCodec, VERSION_SIGNATURE,
};

/// CP1252 for the ASCII text the probe's resource holds.
struct Cp1252;

impl VersionQueryAnsiCodec for Cp1252 {
    fn ansi_to_wide(&self, text: &[u8]) -> Option<Vec<u16>> {
        Some(text.iter().map(|&byte| u16::from(byte)).collect())
    }

    fn wide_to_ansi(&self, text: &[u16]) -> Option<Vec<u8>> {
        Some(text.iter().map(|&unit| unit as u8).collect())
    }
}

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
fn version_info_and_query_value_a_match_wine() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let artifacts = workspace
        .join("target/test-artifacts/version-info-oracle")
        .join(std::process::id().to_string());
    fs::create_dir_all(&artifacts).expect("create artifact directory");

    let data_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    let resource = artifacts.join("version-info-oracle.res.o");
    let mut windres = command_timeout("/usr/bin/x86_64-w64-mingw32-windres", "30s");
    windres
        .arg(data_dir.join("version-info-oracle.rc"))
        .args(["-O", "coff", "-o"])
        .arg(&resource);
    checked(&mut windres);

    let executable = artifacts.join("version-info-oracle.exe");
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
        .arg(data_dir.join("version-info-oracle.c"))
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
    let stdout = String::from_utf8(output.stdout).expect("Wine output is UTF-8");
    let field = |prefix: &str| -> String {
        stdout
            .split_whitespace()
            .find_map(|token| token.strip_prefix(prefix))
            .unwrap_or_else(|| panic!("missing {prefix} in Wine output:\n{stdout}"))
            .to_owned()
    };
    let wine_size: u32 = field("size=").parse().expect("size value");
    let wine_w_length: u16 = field("wLength=").parse().expect("wLength value");
    let wine_sig = field("sig=");

    let image = fs::read(&executable).expect("read probe image");
    let block = read_version_resource_pe(&image, true).expect("probe carries a version resource");

    assert_eq!(
        version_info_size(&block),
        Some(wine_size),
        "GetFileVersionInfoSizeW must match the Rust size model"
    );

    let mut data = vec![0u8; wine_size as usize];
    assert!(get_file_version_info_ex_w(&block, &mut data));
    let w_length = u16::from_le_bytes([data[0], data[1]]);
    assert_eq!(w_length, wine_w_length, "declared wLength must match Wine");
    assert_eq!(
        &data[w_length as usize..w_length as usize + 4],
        &VERSION_SIGNATURE,
        "the FE2X signature must sit at wLength"
    );
    let expected_sig: String = VERSION_SIGNATURE
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(wine_sig, expected_sig, "Wine must write the same signature");

    let w_length = usize::from(wine_w_length);
    let truncation_sizes = [
        2,
        7,
        w_length.saturating_sub(1).max(2),
        w_length,
        w_length + 3,
        w_length + 4,
        wine_size as usize,
    ];
    for (index, &datasize) in truncation_sizes.iter().enumerate() {
        let field_prefix = format!("trunc{index}_");
        let observed_size: usize = field(&format!("{field_prefix}size="))
            .parse()
            .expect("truncated buffer size");
        assert_eq!(observed_size, datasize);
        let wine_ok: u32 = field(&format!("{field_prefix}ok="))
            .parse()
            .expect("truncated call result");
        let wine_data = field(&format!("{field_prefix}data="));

        let mut rust_data = vec![0xa5; datasize];
        let rust_ok = get_file_version_info_ex_w(&block, &mut rust_data);
        assert_eq!(rust_ok, wine_ok != 0, "truncated call result at {datasize}");
        let rust_hex: String = rust_data.iter().map(|byte| format!("{byte:02x}")).collect();
        assert_eq!(rust_hex, wine_data, "truncated output bytes at {datasize}");
    }

    let wine_desc = field("desc=");
    let wine_translation_len: usize = field("translation_len=")
        .parse()
        .expect("translation length");
    let wine_translation = field("translation=");
    let rust_translation = query_value_a(&block, b"\\VarFileInfo\\Translation", &Cp1252)
        .expect("Rust finds translation");
    let rust_translation_bytes: String = rust_translation
        .bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(rust_translation.len, wine_translation_len);
    assert_eq!(rust_translation_bytes, wine_translation);

    let wine_empty_len: usize = field("empty_len=").parse().expect("empty value length");
    let wine_empty = field("empty=");
    let rust_empty = query_value_a(&block, b"\\StringFileInfo\\040904b0\\Empty", &Cp1252)
        .expect("Rust finds empty text value");
    let rust_empty_bytes: String = rust_empty
        .bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(rust_empty.len, wine_empty_len);
    assert_eq!(rust_empty_bytes, wine_empty);

    let value = query_value_a(
        &block,
        b"\\StringFileInfo\\040904b0\\FileDescription",
        &Cp1252,
    )
    .expect("Rust finds the text value");
    let rust_desc: String = value
        .bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(rust_desc, wine_desc, "converted ANSI text must match Wine");
    assert_eq!(
        value.len,
        value.bytes.len(),
        "puLen must be the byte length"
    );
}

#[test]
#[ignore = "requires installed Wine and MinGW"]
fn nonlocalized_lookup_falls_back_when_english_resource_is_missing() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let artifacts = workspace
        .join("target/test-artifacts/version-language-oracle")
        .join(std::process::id().to_string());
    fs::create_dir_all(&artifacts).expect("create artifact directory");

    let data_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    let resource = artifacts.join("version-language-oracle.res.o");
    let mut windres = command_timeout("/usr/bin/x86_64-w64-mingw32-windres", "30s");
    windres
        .arg(data_dir.join("version-language-oracle.rc"))
        .args(["-O", "coff", "-o"])
        .arg(&resource);
    checked(&mut windres);

    let executable = artifacts.join("version-language-oracle.exe");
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
        .arg(data_dir.join("version-language-oracle.c"))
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
    let stdout = String::from_utf8(output.stdout).expect("Wine output is UTF-8");

    let image = fs::read(&executable).expect("read probe image");
    for (flags, localized) in [(0, false), (1, true)] {
        let block = read_version_resource_pe(&image, localized)
            .expect("French-only probe resource should be selected");
        let rust_size = version_info_size(&block).expect("version resource size");
        let translation = query_value_a(&block, b"\\VarFileInfo\\Translation", &Cp1252)
            .expect("Rust finds translation");
        assert_eq!(translation.bytes, [0x0c, 0x04, 0xb0, 0x04]);

        let wine_line = format!("flags={flags} size={rust_size} ok=1 lang=040c codepage=04b0");
        assert!(
            stdout.lines().any(|line| line == wine_line),
            "Wine must select the French resource for flags={flags}; output:\n{stdout}"
        );
    }
}
