//! Conformance tests for safe ntdll memory helpers.

use mpf_ntdll::memory::{
    rtl_compare_memory, rtl_compare_memory_ulong, rtl_copy_memory, rtl_copy_memory_non_temporal,
    rtl_fill_memory, rtl_fill_memory_ulong, rtl_move_memory, rtl_zero_memory,
};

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

#[test]
fn rtl_compare_memory_returns_the_matching_prefix_length() {
    let first = [0x11, 0x22, 0x33, 0x44];
    let second = [0x11, 0x22, 0x99, 0x44];

    assert_eq!(rtl_compare_memory(&first, &second, 4), Some(2));
    assert_eq!(rtl_compare_memory(&first, &first, 4), Some(4));
    assert_eq!(rtl_compare_memory(&first, &second, 0), Some(0));
}

#[test]
fn rtl_compare_memory_rejects_a_length_outside_either_slice() {
    let first = [0x11, 0x22, 0x33];
    let second = [0x11, 0x22];

    assert_eq!(rtl_compare_memory(&first, &second, 3), None);
    assert_eq!(rtl_compare_memory(&first, &second, 4), None);
}

#[test]
fn rtl_compare_memory_ulong_counts_matching_full_words_in_bytes() {
    let source = [0x23, 0x01, 0x00, 0x00, 0x67, 0x45, 0x00, 0x00];

    assert_eq!(rtl_compare_memory_ulong(&source, 0, 0x0123), Some(0));
    assert_eq!(rtl_compare_memory_ulong(&source, 3, 0x0123), Some(0));
    assert_eq!(rtl_compare_memory_ulong(&source, 5, 0x0123), Some(4));
    assert_eq!(rtl_compare_memory_ulong(&source, 8, 0x0123), Some(4));
    assert_eq!(rtl_compare_memory_ulong(&source, 4, 0x0127), Some(0));
}

#[test]
fn rtl_compare_memory_ulong_rejects_missing_complete_words_only() {
    let source = [0x23, 0x01, 0x00, 0x00];

    assert_eq!(rtl_compare_memory_ulong(&source, 5, 0x0123), Some(4));
    assert_eq!(rtl_compare_memory_ulong(&source, 8, 0x0123), None);
}

#[test]
fn rtl_fill_memory_ulong_writes_only_complete_words() {
    let original = *b"This is a test!\0";

    for (length, bytes_written) in [(0, 0), (1, 0), (3, 0), (4, 4), (5, 4), (8, 8), (9, 8)] {
        let mut destination = original;
        let mut expected = original;
        expected[..bytes_written].fill(b'x');

        rtl_fill_memory_ulong(&mut destination[..length], 0x7878_7878);

        assert_eq!(destination, expected, "length {length}");
    }
}

#[test]
fn rtl_fill_memory_ulong_stores_words_little_endian() {
    let mut destination = [0; 4];

    rtl_fill_memory_ulong(&mut destination, 0x0102_0304);

    assert_eq!(destination, [0x04, 0x03, 0x02, 0x01]);
}

#[test]
fn rtl_move_memory_preserves_overlapping_moves_in_both_directions() {
    let mut moving_left = [0, 1, 2, 3, 4];
    assert_eq!(rtl_move_memory(&mut moving_left, 0, 1, 4), Some(()));
    assert_eq!(moving_left, [1, 2, 3, 4, 4]);

    let mut moving_right = [0, 1, 2, 3, 4];
    assert_eq!(rtl_move_memory(&mut moving_right, 1, 0, 4), Some(()));
    assert_eq!(moving_right, [0, 0, 1, 2, 3]);
}

#[test]
fn rtl_move_memory_handles_zero_length_and_rejects_invalid_ranges() {
    let mut buffer = [0, 1, 2, 3];

    assert_eq!(
        rtl_move_memory(&mut buffer, usize::MAX, usize::MAX, 0),
        Some(())
    );
    assert_eq!(buffer, [0, 1, 2, 3]);
    assert_eq!(rtl_move_memory(&mut buffer, 3, 0, 2), None);
    assert_eq!(rtl_move_memory(&mut buffer, 0, usize::MAX, 2), None);
    assert_eq!(buffer, [0, 1, 2, 3]);
}

#[test]
fn rtl_copy_memory_copies_only_the_requested_prefix() {
    let source = [0x11, 0x22, 0x33, 0x44];
    let mut destination = [0xAA; 5];

    assert_eq!(rtl_copy_memory(&mut destination, &source, 3), Some(()));
    assert_eq!(destination, [0x11, 0x22, 0x33, 0xAA, 0xAA]);
}

#[test]
fn rtl_copy_memory_rejects_short_buffers_without_writing() {
    let short_source = [0x11, 0x22];
    let mut destination_after_short_source = [0xAA; 3];
    assert_eq!(
        rtl_copy_memory(&mut destination_after_short_source, &short_source, 3),
        None
    );
    assert_eq!(destination_after_short_source, [0xAA; 3]);

    let source_for_short_destination = [0x11, 0x22, 0x33];
    let mut short_destination = [0xAA; 2];
    assert_eq!(
        rtl_copy_memory(&mut short_destination, &source_for_short_destination, 3),
        None
    );
    assert_eq!(short_destination, [0xAA; 2]);
}

#[test]
fn rtl_copy_memory_non_temporal_matches_the_copy_memory_alias() {
    let source = [0x11, 0x22, 0x33, 0x44];
    let mut destination = [0xAA; 5];

    assert_eq!(
        rtl_copy_memory_non_temporal(&mut destination, &source, 3),
        Some(())
    );
    assert_eq!(destination, [0x11, 0x22, 0x33, 0xAA, 0xAA]);

    let mut short_destination = [0xAA; 2];
    assert_eq!(
        rtl_copy_memory_non_temporal(&mut short_destination, &source, 3),
        None
    );
    assert_eq!(short_destination, [0xAA; 2]);
}

#[test]
fn rtl_zero_memory_clears_the_entire_destination() {
    let mut destination = [0x00, 0xA5, 0x5A, 0xFF];

    rtl_zero_memory(&mut destination);

    assert_eq!(destination, [0; 4]);
}

#[test]
fn rtl_zero_memory_leaves_an_empty_destination_unchanged() {
    let mut destination: [u8; 0] = [];

    rtl_zero_memory(&mut destination);

    assert_eq!(destination, []);
}
