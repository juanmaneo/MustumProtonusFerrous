//! Tests for the spec-line parsing, cross-checked against the real `comm.drv16.spec`.

use super::*;

#[test]
fn active_stub_lines_parse() {
    // Not oracle-derived: the export-line shape of dlls/comm.drv16/comm.drv16.spec.
    assert_eq!(parse_stub_export("1 stub INICOM"), Some((1, "INICOM")));
    assert_eq!(parse_stub_export(" 15 stub GETDCB"), Some((15, "GETDCB")));
    assert_eq!(
        parse_stub_export("101 stub ordinal_only__win31"),
        Some((101, "ordinal_only__win31"))
    );
}

#[test]
fn comments_are_skipped() {
    // Oracle-derived: `#16 stub WEP` is a whole-line comment in the spec, so it is not an
    // export; `17 stub SUSPENDOPENCOMMPORTS # win3.1` keeps only the part before the `#`.
    assert_eq!(parse_stub_export("#16 stub WEP"), None);
    assert_eq!(parse_stub_export("   # 16 stub WEP"), None);
    assert_eq!(
        parse_stub_export(" 17 stub SUSPENDOPENCOMMPORTS # win3.1"),
        Some((17, "SUSPENDOPENCOMMPORTS"))
    );
    assert_eq!(parse_stub_export("#"), None);
    assert_eq!(parse_stub_export(""), None);
    assert_eq!(parse_stub_export("   "), None);
}

#[test]
fn malformed_lines_are_not_exports() {
    // Not oracle-derived: winebuild rejects a line that is not exactly `<ordinal> stub <NAME>`.
    assert_eq!(parse_stub_export("stub INICOM"), None);
    assert_eq!(parse_stub_export("1 INICOM"), None);
    assert_eq!(parse_stub_export("1 stub"), None);
    assert_eq!(parse_stub_export("1 stub INICOM extra"), None);
    assert_eq!(parse_stub_export("x stub INICOM"), None);
    assert_eq!(parse_stub_export("70000 stub INICOM"), None);
}

#[test]
fn parsed_spec_file_matches_export_table() {
    // Oracle-derived: parsing the verbatim dlls/comm.drv16/comm.drv16.spec yields exactly the
    // EXPORTS table, in order, with the commented-out WEP absent.
    let spec_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../target/wine/dlls/comm.drv16/comm.drv16.spec"
    );
    let contents = std::fs::read_to_string(spec_path).expect("comm.drv16.spec is in the repo");
    let parsed = parse_spec(&contents);
    assert_eq!(parsed.len(), EXPORTS.len());
    for (parsed, &(ordinal, name)) in parsed.iter().zip(EXPORTS.iter()) {
        assert_eq!(*parsed, (ordinal, name));
    }
}
