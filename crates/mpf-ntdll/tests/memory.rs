//! Conformance tests for safe ntdll memory helpers.

use mpf_ntdll::memory::rtl_fill_memory;

#[test]
fn rtl_fill_memory_repeats_the_value_over_the_entire_destination() {
    let mut destination = [0x00, 0xA5, 0x5A, 0xFF];

    rtl_fill_memory(&mut destination, 0x3C);

    assert_eq!(destination, [0x3C; 4]);
}

#[test]
fn rtl_fill_memory_leaves_an_empty_destination_unchanged() {
    let mut destination: [u8; 0] = [];

    rtl_fill_memory(&mut destination, 0x3C);

    assert_eq!(destination, []);
}
