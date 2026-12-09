//! Conformance tests for the pure access-mask helpers in `dlls/ntdll/sec.c`.

use mpf_ntdll::security::{
    rtl_are_all_accesses_granted, rtl_are_any_accesses_granted, rtl_copy_luid, rtl_equal_luid,
    rtl_map_generic_mask, GenericMapping, Luid, GENERIC_ALL, GENERIC_EXECUTE, GENERIC_READ,
    GENERIC_WRITE,
};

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

#[test]
fn ours_map_generic_mask_replaces_all_generic_bits() {
    let mapping = GenericMapping {
        generic_read: 0x1,
        generic_write: 0x2,
        generic_execute: 0x4,
        generic_all: 0x8,
    };
    let mut mask = GENERIC_READ | GENERIC_WRITE | GENERIC_EXECUTE | GENERIC_ALL | 0x10;

    rtl_map_generic_mask(&mut mask, &mapping);

    assert_eq!(
        mask, 0x1F,
        "generic bits should be replaced with all four mappings while specific bits remain"
    );
}

#[test]
fn ours_map_generic_mask_preserves_non_generic_access() {
    let mapping = GenericMapping {
        generic_read: 0x1,
        generic_write: 0x2,
        generic_execute: 0x4,
        generic_all: 0x8,
    };
    let mut mask = 0xA5;

    rtl_map_generic_mask(&mut mask, &mapping);

    assert_eq!(
        mask, 0xA5,
        "a mask without generic bits should be left unchanged"
    );
}

#[test]
fn ours_map_generic_mask_applies_mappings_in_wine_order() {
    let mapping = GenericMapping {
        generic_read: GENERIC_WRITE,
        generic_write: 0x4,
        generic_execute: 0x8,
        generic_all: 0x10,
    };
    let mut mask = GENERIC_READ;

    rtl_map_generic_mask(&mut mask, &mapping);

    assert_eq!(
        mask, 0x4,
        "a generic bit added by the read mapping should be processed by the later write mapping"
    );
}

#[test]
fn ours_copy_luid_copies_both_fields() {
    let source = Luid {
        low_part: 0xFEDC_BA98,
        high_part: -0x1234,
    };
    let mut destination = Luid {
        low_part: 0,
        high_part: 0,
    };

    rtl_copy_luid(&mut destination, &source);

    assert_eq!(
        destination, source,
        "RtlCopyLuid should copy both the unsigned low part and signed high part"
    );
}

#[test]
fn ours_equal_luid_compares_both_fields() {
    let source = Luid {
        low_part: 0xFEDC_BA98,
        high_part: -0x1234,
    };
    let same = source;
    let different_low = Luid {
        low_part: 0xFEDC_BA99,
        high_part: -0x1234,
    };
    let different_high = Luid {
        low_part: 0xFEDC_BA98,
        high_part: 0x1234,
    };

    assert!(
        rtl_equal_luid(&source, &same),
        "LUIDs with equal low and high parts should compare equal"
    );
    assert!(
        !rtl_equal_luid(&source, &different_low),
        "a different low part should make LUIDs unequal"
    );
    assert!(
        !rtl_equal_luid(&source, &different_high),
        "a different high part should make LUIDs unequal"
    );
}

#[test]
fn ours_security_types_have_windows_c_layouts() {
    assert_eq!(
        std::mem::size_of::<GenericMapping>(),
        16,
        "GENERIC_MAPPING should contain four DWORD fields"
    );
    assert_eq!(
        std::mem::align_of::<GenericMapping>(),
        4,
        "GENERIC_MAPPING should have DWORD alignment"
    );
    assert_eq!(
        std::mem::size_of::<Luid>(),
        8,
        "LUID should contain two 32-bit fields"
    );
    assert_eq!(
        std::mem::align_of::<Luid>(),
        4,
        "LUID should have DWORD alignment"
    );
}
