//! Compares `EXPORTS` with the pinned `target/wine/dlls/wkscli/wkscli.spec`.

use mpf_wkscli::{ExportKind, EXPORTS};

const SPEC_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../target/wine/dlls/wkscli/wkscli.spec"
);

fn parse_spec(text: &str) -> Result<Vec<(String, ExportKind)>, String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let mut words = line.split_whitespace();
            let (Some("@"), Some(kind), Some(name)) = (words.next(), words.next(), words.next())
            else {
                return Err(format!("unparsable spec line: {line}"));
            };
            let kind = match kind {
                "stdcall" => ExportKind::Stdcall,
                "stub" => ExportKind::Stub,
                other => return Err(format!("unexpected export kind {other} in: {line}")),
            };
            let name = name.split('(').next().unwrap_or(name);
            Ok((name.to_owned(), kind))
        })
        .collect()
}

#[test]
fn exports_match_the_pinned_wine_spec() -> Result<(), Box<dyn std::error::Error>> {
    let text = std::fs::read_to_string(SPEC_PATH)?;
    let parsed = parse_spec(&text)?;
    let table: Vec<(String, ExportKind)> = EXPORTS
        .iter()
        .map(|&(name, kind)| (name.to_owned(), kind))
        .collect();
    assert_eq!(table, parsed, "EXPORTS must equal wkscli.spec in order");
    Ok(())
}
