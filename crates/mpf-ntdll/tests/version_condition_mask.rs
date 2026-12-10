//! Source-derived cases for Wine 11.22 `dlls/ntdll/version.c`.

use mpf_ntdll::version::ver_set_condition_mask;

#[test]
fn sets_each_version_field_at_its_three_bit_offset() {
    for (type_mask, shift) in [
        (1, 0),
        (2, 3),
        (4, 6),
        (8, 9),
        (16, 12),
        (32, 15),
        (64, 18),
        (128, 21),
    ] {
        assert_eq!(
            ver_set_condition_mask(0, type_mask, 5),
            5_u64 << shift,
            "field {type_mask} should occupy its Wine bit position"
        );
    }
}

#[test]
fn chooses_highest_priority_field_when_multiple_types_are_set() {
    assert_eq!(
        ver_set_condition_mask(0, 0xff, 3),
        3 << 21,
        "product type should take priority"
    );
}

#[test]
fn preserves_existing_bits_and_masks_condition_to_three_bits() {
    assert_eq!(
        ver_set_condition_mask(0x4000_0008, 2, 0xfc),
        0x4000_0028,
        "condition should be ORed rather than replacing existing bits"
    );
}

#[test]
fn ignores_unknown_or_empty_type_masks() {
    for type_mask in [0, 0x100, 0x8000_0000] {
        assert_eq!(
            ver_set_condition_mask(123, type_mask, 7),
            123,
            "unknown type bits should leave the mask unchanged"
        );
    }
}
