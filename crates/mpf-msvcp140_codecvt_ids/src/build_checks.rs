use super::*;
use std::fs;
use std::path::{Path, PathBuf};

fn source_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("crate should be under the repository's crates directory")
        .join("target/wine/dlls/msvcp140_codecvt_ids")
}

#[test]
fn makefile_and_c_definitions_match_wine_11_22() {
    let source = source_dir();
    let makefile = fs::read_to_string(source.join("Makefile.in"))
        .expect("Wine Makefile.in should be materialized under target/wine");
    assert!(makefile
        .lines()
        .any(|line| line.trim() == "MODULE = msvcp140_codecvt_ids.dll"));
    assert!(makefile.lines().any(|line| line.trim() == "main.c"));
    assert!(source.join(SOURCES[0]).is_file());

    let spec = fs::read_to_string(source.join(SPEC_FILE))
        .expect("Wine spec should be materialized under target/wine");
    let spec_exports: Vec<_> = spec
        .lines()
        .filter(|line| line.starts_with("@ extern "))
        .collect();
    let expected: Vec<_> = EXPORTS
        .iter()
        .map(|export| format!("@ extern {} {}", export.name, export.symbol))
        .collect();
    assert_eq!(spec_exports, expected);

    let main = fs::read_to_string(source.join("main.c"))
        .expect("Wine C implementation should be materialized under target/wine");
    for export in EXPORTS {
        assert!(
            main.contains(&format!("locale_id {} = {{0}};", export.symbol)),
            "C source does not zero-initialize {}",
            export.symbol
        );
    }
}

#[test]
fn every_spec_entry_is_an_ordinal_data_export() {
    assert_eq!(MODULE_NAME, "msvcp140_codecvt_ids.dll");
    assert_eq!(SOURCES, ["main.c"]);
    assert_eq!(EXPORTS.len(), 4);
    assert!(EXPORTS.iter().all(|export| export.data));
    assert!(EXPORTS
        .iter()
        .enumerate()
        .all(|(index, export)| export.ordinal as usize == index + 1));
    assert!(EXPORTS
        .iter()
        .all(|export| export.initial == LocaleId { id: 0 }));
    assert_eq!(
        EXPORTS
            .iter()
            .map(|export| export.symbol)
            .collect::<std::collections::HashSet<_>>()
            .len(),
        4
    );
}

#[test]
fn generated_def_rows_include_data_aliases_and_ordinals() {
    assert_eq!(
        def_line(&EXPORTS[0], Cpu::I386),
        "  ?id@?$codecvt@_SDU_Mbstatet@@@std@@2V0locale@2@A=codecvt_char16_id @1 DATA"
    );
    assert_eq!(def_file(Cpu::I386), def_file(Cpu::X86_64));
    assert_eq!(def_file(Cpu::I386), def_file(Cpu::Arm));
    assert_eq!(def_file(Cpu::I386), def_file(Cpu::Arm64));
}
