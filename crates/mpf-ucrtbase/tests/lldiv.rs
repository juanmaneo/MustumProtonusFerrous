use mpf_ucrtbase::{lldiv, LldivResult};

#[test]
fn matches_wine_ucrtbase_lldiv_cases() {
    // Mirrors dlls/ucrtbase/tests/misc.c::test_lldiv.
    assert_eq!(
        lldiv(0x111_0000_0222, 0x1_0000_0000),
        LldivResult {
            quot: 0x111,
            rem: 0x222,
        }
    );
    assert_eq!(
        lldiv(0x69cf_0012_0033_e78a, 0x30),
        LldivResult {
            quot: 0x0234_5000_6001_14d2,
            rem: 0x2a,
        }
    );
    assert_eq!(
        lldiv(0x243a_5678_9abc_def0, 0x0012_0000_0000_0000),
        LldivResult {
            quot: 0x0203,
            rem: 0x0004_5678_9abc_def0,
        }
    );
}

#[test]
fn truncates_signed_division_toward_zero() {
    assert_eq!(lldiv(-17, 5), LldivResult { quot: -3, rem: -2 });
    assert_eq!(lldiv(17, -5), LldivResult { quot: -3, rem: 2 });
}
