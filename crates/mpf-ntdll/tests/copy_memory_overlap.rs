//! Public conformance tests for overlapping `RtlCopyMemory` ranges.

use mpf_ntdll::memory::rtl_copy_memory_within;

#[test]
fn rtl_copy_memory_within_handles_overlap_in_both_directions() {
    let mut moving_left = [0, 1, 2, 3, 4];
    assert_eq!(rtl_copy_memory_within(&mut moving_left, 0, 1, 4), Some(()));
    assert_eq!(moving_left, [1, 2, 3, 4, 4]);

    let mut moving_right = [0, 1, 2, 3, 4];
    assert_eq!(rtl_copy_memory_within(&mut moving_right, 1, 0, 4), Some(()));
    assert_eq!(moving_right, [0, 0, 1, 2, 3]);
}

#[test]
fn rtl_copy_memory_within_copies_identical_and_adjacent_ranges() {
    let mut identical = [0, 1, 2, 3];
    assert_eq!(rtl_copy_memory_within(&mut identical, 1, 1, 3), Some(()));
    assert_eq!(identical, [0, 1, 2, 3]);

    let mut source_at_start = [0, 1, 2, 3, 4, 5];
    assert_eq!(
        rtl_copy_memory_within(&mut source_at_start, 3, 0, 3),
        Some(())
    );
    assert_eq!(source_at_start, [0, 1, 2, 0, 1, 2]);

    let mut source_at_end = [0, 1, 2, 3, 4, 5];
    assert_eq!(
        rtl_copy_memory_within(&mut source_at_end, 0, 3, 3),
        Some(())
    );
    assert_eq!(source_at_end, [3, 4, 5, 3, 4, 5]);
}

#[test]
fn rtl_copy_memory_within_rejects_invalid_ranges_without_writing() {
    let mut buffer = [0, 1, 2, 3];
    let invalid_ranges = [
        (0, usize::MAX, 2), // source end overflows
        (usize::MAX, 0, 2), // destination end overflows
        (0, 3, 2),          // source range extends past the buffer
        (3, 0, 2),          // destination range extends past the buffer
        (0, 4, 1),          // source starts at the end of the buffer
        (4, 0, 1),          // destination starts at the end of the buffer
    ];

    for (destination_start, source_start, length) in invalid_ranges {
        assert_eq!(
            rtl_copy_memory_within(&mut buffer, destination_start, source_start, length),
            None,
            "destination_start={destination_start}, source_start={source_start}, length={length}"
        );
        assert_eq!(buffer, [0, 1, 2, 3]);
    }
}

#[test]
fn rtl_copy_memory_within_treats_zero_length_as_a_no_op() {
    let mut buffer = [0, 1, 2, 3];

    assert_eq!(
        rtl_copy_memory_within(&mut buffer, usize::MAX, usize::MAX, 0),
        Some(())
    );
    assert_eq!(buffer, [0, 1, 2, 3]);

    let mut empty = [];
    assert_eq!(rtl_copy_memory_within(&mut empty, 0, 0, 0), Some(()));
}
