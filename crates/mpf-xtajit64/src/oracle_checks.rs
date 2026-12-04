//! Source-derived conformance rows for Wine 11.22's `cpu.c` feature mask.
//!
//! The referenced `target/canon/xtajit64/ok.txt` artifact is not present in this
//! checkout, so these checks are not evidence of a live C-oracle run.

use crate::is_processor_feature_present;

const SOURCE_ROWS: &[(&str, u32, bool)] = &[
    // feature, expected from Wine's source feature mask
    ("0", 0, true),
    ("1", 1, true),
    ("2", 2, true),
    ("3", 3, true),
    ("4", 4, true),
    ("5", 5, true),
    ("6", 6, true),
    ("7", 7, true),
    ("8", 8, true),
    ("9", 9, true),
    ("10", 10, true),
    ("11", 11, true),
    ("12", 12, true),
    ("13", 13, false),
    ("14", 14, false),
    ("15", 15, false),
    ("31", 31, false),
    ("32", 32, false),
    ("63", 63, false),
    ("64", 64, false),
    ("65", 65, false),
    ("100", 100, false),
    ("4294967295", u32::MAX, false),
];

#[test]
fn source_rows_match_the_wine_feature_mask() {
    for (feature_str, feature, expected) in SOURCE_ROWS {
        let result = is_processor_feature_present(*feature);
        assert_eq!(
            result, *expected,
            "feature {} produced {} but source-derived expectation is {}",
            feature_str, result, expected
        );
    }
}

#[test]
fn every_feature_index_matches_the_wine_mask() {
    const WINE_FEATURE_MASK: u64 = 0x1fff;

    for feature in 0..64 {
        let expected = (WINE_FEATURE_MASK & (1u64 << feature)) != 0;
        assert_eq!(
            is_processor_feature_present(feature),
            expected,
            "unexpected result for feature {feature}"
        );
    }
}
