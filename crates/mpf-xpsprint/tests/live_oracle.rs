//! Compare public lookups with records captured from the built Wine oracle.

#[path = "../src/edge_checks.rs"]
mod edge_checks;
#[path = "../src/oracle_checks.rs"]
mod oracle_checks;

use mpf_xpsprint::{resolve_export, resolve_ordinal, StubFunction};

#[test]
fn stub_records_match_live_wine() {
    for function in oracle_checks::ROWS {
        let actual = match function {
            StubFunction::Name(name) => resolve_export(name),
            StubFunction::Ordinal(ordinal) => resolve_ordinal(ordinal),
        };
        assert_eq!(
            actual,
            Some(oracle_checks::expected(function)),
            "{function:?} should match the Wine exception record"
        );
    }
}
