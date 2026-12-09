//! Conformance tests for the pure access-mask helpers in `dlls/ntdll/sec.c`.

use mpf_ntdll::security::{rtl_are_all_accesses_granted, rtl_are_any_accesses_granted};

#[test]
fn rtl_are_all_accesses_granted_matches_wine_cases() {
    let cases = [
        (0xFEDC_BA76, 0xFEDC_BA76, true),
        (0x0000_0000, 0xFEDC_BA76, false),
        (0xFEDC_BA76, 0x0000_0000, true),
        (0x0000_0000, 0x0000_0000, true),
        (0xFEDC_BA76, 0xFEDC_BA70, true),
        (0xFEDC_BA70, 0xFEDC_BA76, false),
        (0xFEDC_BA76, 0xFEDC_8A76, true),
        (0xFEDC_8A76, 0xFEDC_BA76, false),
        (0xFEDC_BA76, 0xC8C4_B242, true),
        (0xC8C4_B242, 0xFEDC_BA76, false),
    ];

    for (case_index, (granted, desired, expected)) in cases.into_iter().enumerate() {
        assert_eq!(
            rtl_are_all_accesses_granted(granted, desired),
            expected,
            "Wine RtlAreAllAccessesGranted case {case_index} should match its conformance result"
        );
    }
}

#[test]
fn rtl_are_any_accesses_granted_matches_wine_cases() {
    let cases = [
        (0xFEDC_BA76, 0xFEDC_BA76, true),
        (0x0000_0000, 0xFEDC_BA76, false),
        (0xFEDC_BA76, 0x0000_0000, false),
        (0x0000_0000, 0x0000_0000, false),
        (0xFEDC_BA76, 0x0123_4589, false),
        (0x0004_0000, 0xFEDC_BA76, true),
        (0x0004_0000, 0xFED8_BA76, false),
        (0xFEDC_BA76, 0x0004_0000, true),
        (0xFED8_BA76, 0x0004_0000, false),
    ];

    for (case_index, (granted, desired, expected)) in cases.into_iter().enumerate() {
        assert_eq!(
            rtl_are_any_accesses_granted(granted, desired),
            expected,
            "Wine RtlAreAnyAccessesGranted case {case_index} should match its conformance result"
        );
    }
}
