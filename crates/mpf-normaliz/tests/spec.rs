//! Checks the export table against the pinned `target/wine/dlls/normaliz/normaliz.spec`.

use mpf_normaliz::{ordinal, ArgKind, EXPORTS};

const SPEC_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../target/wine/dlls/normaliz/normaliz.spec"
);

fn arg_kind(token: &str) -> ArgKind {
    match token {
        "long" => ArgKind::Long,
        "ptr" => ArgKind::Ptr,
        "wstr" => ArgKind::Wstr,
        other => panic!("normaliz.spec uses unmodelled argument type {other}"),
    }
}

#[test]
fn export_table_matches_pinned_spec_lines() {
    let spec = std::fs::read_to_string(SPEC_PATH).expect("pinned normaliz.spec must be readable");
    let lines: Vec<&str> = spec.lines().filter(|l| !l.trim().is_empty()).collect();
    assert_eq!(
        lines.len(),
        EXPORTS.len(),
        "spec and table export counts differ"
    );

    for (line, export) in lines.iter().zip(EXPORTS) {
        let rest = line
            .strip_prefix("@ stdcall ")
            .unwrap_or_else(|| panic!("unexpected spec line: {line}"));
        let (name, rest) = rest.split_once('(').expect("opening parenthesis");
        let (args, target) = rest.split_once(')').expect("closing parenthesis");
        let args: Vec<ArgKind> = args.split_whitespace().map(arg_kind).collect();
        let (module, function) = target.trim().split_once('.').expect("forward target");

        assert_eq!(name, export.name, "name in spec order");
        assert_eq!(args, export.args, "arguments of {name}");
        assert_eq!(module, export.forward_module, "forward module of {name}");
        assert_eq!(function, export.forward_name, "forward name of {name}");
        assert!(ordinal(name).is_some(), "{name} must have an ordinal");
    }
}
