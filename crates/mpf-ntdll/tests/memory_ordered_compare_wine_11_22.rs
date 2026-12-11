//! Conformance tests for Wine 11.22's ordered `memcmp` behavior.

use mpf_ntdll::memory::rtl_compare_memory_ordered;
use std::cmp::Ordering;

#[test]
fn ordered_memory_comparison_uses_the_first_differing_unsigned_byte() {
    let prefix = [0x10, 0x20, 0x30];

    assert_eq!(
        rtl_compare_memory_ordered(&[0x10, 0x20, 0x7F], &prefix, 3),
        Some(Ordering::Greater)
    );
    assert_eq!(
        rtl_compare_memory_ordered(&prefix, &[0x10, 0x20, 0x7F], 3),
        Some(Ordering::Less)
    );
    assert_eq!(
        rtl_compare_memory_ordered(&[0x80], &[0x7F], 1),
        Some(Ordering::Greater)
    );
}

#[test]
fn ordered_memory_comparison_handles_equal_and_zero_length_prefixes() {
    assert_eq!(
        rtl_compare_memory_ordered(&[1, 2, 3], &[1, 2, 3, 4], 3),
        Some(Ordering::Equal)
    );
    assert_eq!(
        rtl_compare_memory_ordered(&[], &[0xFF], 0),
        Some(Ordering::Equal)
    );
}

#[test]
fn ordered_memory_comparison_rejects_short_slices() {
    assert_eq!(rtl_compare_memory_ordered(&[1, 2], &[1, 2, 3], 3), None);
    assert_eq!(rtl_compare_memory_ordered(&[1, 2, 3], &[1, 2], 3), None);
}
