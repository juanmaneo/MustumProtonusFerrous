use super::*;
use std::fs;
use std::path::Path;

fn source_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("crate should be under the repository's crates directory")
        .join("target/wine/dlls/d3dx11_42")
}

fn assignment<'a>(text: &'a str, key: &str) -> &'a str {
    text.lines()
        .find_map(|line| {
            let (name, value) = line.split_once('=')?;
            (name.trim() == key).then_some(value.trim())
        })
        .unwrap_or_else(|| panic!("Makefile.in has no {key} assignment"))
}

#[test]
fn makefile_metadata_matches_wine_11_22() {
    let source_dir = source_dir();
    let makefile = fs::read_to_string(source_dir.join("Makefile.in"))
        .expect("Wine Makefile.in should be materialized under target/wine");
    assert_eq!(assignment(&makefile, "MODULE"), MODULE_NAME);
    assert_eq!(assignment(&makefile, "IMPORTLIB"), IMPORT_LIB);
    assert_eq!(assignment(&makefile, "IMPORTS"), IMPORTS.join(" "));
    assert_eq!(assignment(&makefile, "EXTRADEFS"), EXTRA_DEFINES.join(" "));
    assert_eq!(
        assignment(&makefile, "VER_FILEDESCRIPTION_STR"),
        "\"Wine D3DX11\""
    );
    assert_eq!(assignment(&makefile, "VER_PRODUCTVERSION"), "9,27,952,3022");
    assert!(SOURCES
        .iter()
        .all(|source| source_dir.join(source).is_file()));
    assert!(source_dir.join(SPEC_FILE).is_file());
}

#[test]
fn spec_exports_partition_into_implementation_imports_and_stubs() {
    assert_eq!(EXPORTS.len(), 44);
    assert_eq!(EXPORTS[0].name, "D3DX11CheckVersion");
    assert_eq!(EXPORTS[0].arguments, "long long");
    assert_eq!(EXPORTS[0].kind, ExportKind::Implementation);

    let imports: Vec<_> = EXPORTS
        .iter()
        .filter_map(|export| match export.kind {
            ExportKind::Import { .. } => Some(export.name),
            ExportKind::Implementation | ExportKind::Stub => None,
        })
        .collect();
    assert_eq!(imports, IMPORT_EXPORTS);
    assert_eq!(IMPORT_EXPORTS.len(), 24);
    assert_eq!(EXPORTS.iter().filter(|export| export.private).count(), 19);
    assert_eq!(
        EXPORTS
            .iter()
            .filter(|export| export.kind == ExportKind::Stub)
            .count(),
        19
    );
    assert!(EXPORTS
        .iter()
        .enumerate()
        .all(|(index, export)| export.ordinal as usize == index + 1));
}

#[test]
fn i386_definition_rows_match_winebuild_decoration_rules() {
    assert_eq!(EXPORTS[0].stack_bytes(), 8);
    assert_eq!(EXPORTS[1].stack_bytes(), 44);
    assert_eq!(EXPORTS[4].stack_bytes(), 0);
    assert_eq!(EXPORTS[19].stack_bytes(), 28);
    assert_eq!(EXPORTS[43].stack_bytes(), 20);
    assert_eq!(
        def_line(&EXPORTS[0], Cpu::I386),
        "  D3DX11CheckVersion@8 @1"
    );
    assert_eq!(
        def_line(&EXPORTS[1], Cpu::I386),
        "  D3DX11CompileFromFileA@44 @2"
    );
    assert_eq!(
        def_line(&EXPORTS[4], Cpu::I386),
        "  D3DX11CompileFromResourceA@0 @5 PRIVATE"
    );
    assert_eq!(
        def_line(&EXPORTS[1], Cpu::X86_64),
        "  D3DX11CompileFromFileA @2"
    );
}

#[test]
fn stub_exception_model_matches_wine_unimplemented_stub_record() {
    assert_eq!(EXCEPTION_WINE_STUB, 0x8000_0100);
    assert_eq!(EXCEPTION_NONCONTINUABLE, 1);
    for export in EXPORTS
        .iter()
        .filter(|export| export.kind == ExportKind::Stub)
    {
        assert_eq!(
            stub_exception(export.name),
            StubException {
                code: EXCEPTION_WINE_STUB,
                flags: EXCEPTION_NONCONTINUABLE,
                number_parameters: 2,
                module: MODULE_NAME,
                function: export.name,
            }
        );
    }
}
