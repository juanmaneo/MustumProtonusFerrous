//! Integration tests for `mpf_ntdll::bitmap`, ported from Wine's
//! `dlls/ntdll/tests/rtlbitmap.c`.
//!
//! Wine's `buff[256]` is 2048 bits, which is 64 words here. Byte expectations from the C
//! tests become word masks in Wine's little-endian bit order: bit `i` is bit `i % 32` of
//! word `i / 32`.

use mpf_ntdll::bitmap::{
    find_least_significant_bit, find_most_significant_bit, rtl_are_bits_clear, rtl_are_bits_set,
    rtl_clear_all_bits, rtl_clear_bits, rtl_find_clear_bits, rtl_find_clear_bits_and_set,
    rtl_find_clear_runs, rtl_find_last_backward_run_clear, rtl_find_last_backward_run_set,
    rtl_find_least_significant_bit, rtl_find_longest_run_clear, rtl_find_longest_run_set,
    rtl_find_most_significant_bit, rtl_find_next_forward_run_clear, rtl_find_next_forward_run_set,
    rtl_find_set_bits, rtl_find_set_bits_and_clear, rtl_find_set_runs, rtl_initialize_bitmap,
    rtl_number_of_clear_bits, rtl_number_of_set_bits, rtl_set_all_bits, rtl_set_bits, BitmapError,
    RtlBitMap, RtlBitmapRun,
};

/// Bitmap size used by Wine's `buff[256]` tests.
const WINE_BITS: u32 = 2048;

fn word_len(size: u32) -> usize {
    usize::try_from(size.div_ceil(32)).expect("word count fits in usize")
}

fn bitmap(size: u32, words: Vec<u32>) -> RtlBitMap {
    RtlBitMap::initialize(words, size).expect("buffer holds enough words for the size")
}

fn zeroed(size: u32) -> RtlBitMap {
    bitmap(size, vec![0; word_len(size)])
}

fn filled(size: u32) -> RtlBitMap {
    bitmap(size, vec![u32::MAX; word_len(size)])
}

fn run(starting_index: u32, number_of_bits: u32) -> RtlBitmapRun {
    RtlBitmapRun {
        starting_index,
        number_of_bits,
    }
}

/// Sorts found runs by starting index, for checks that do not depend on Wine's ordering.
fn by_start(runs: Option<Vec<RtlBitmapRun>>) -> Option<Vec<RtlBitmapRun>> {
    runs.map(|mut found| {
        found.sort_by_key(|r| r.starting_index);
        found
    })
}

/// Three runs of set bits: 7..26, 101..104 and 1877..1910.
fn three_set_runs() -> RtlBitMap {
    let mut bm = zeroed(WINE_BITS);
    bm.set_bits(7, 19);
    bm.set_bits(101, 3);
    bm.set_bits(1877, 33);
    bm
}

/// Three runs of clear bits at the same positions as [`three_set_runs`].
fn three_clear_runs() -> RtlBitMap {
    let mut bm = filled(WINE_BITS);
    bm.clear_bits(7, 19);
    bm.clear_bits(101, 3);
    bm.clear_bits(1877, 33);
    bm
}

// RtlInitializeBitMap

#[test]
fn initialize_keeps_size_and_buffer_contents() {
    let mut words = vec![0_u32; 25];
    words[0] = 77;
    words[19] = 77;
    let bm = RtlBitMap::initialize(words, 800).expect("25 words hold 800 bits");
    assert_eq!(bm.size(), 800, "size should be the 800 bits requested");
    assert_eq!(
        bm.buffer().len(),
        25,
        "buffer should keep the 25 words passed in"
    );
    assert_eq!(bm.buffer()[0], 77, "initialize should not overwrite word 0");
    assert_eq!(
        bm.buffer()[19],
        77,
        "initialize should not overwrite word 19"
    );
}

#[test]
fn initialize_accepts_exact_word_count() {
    assert_eq!(
        RtlBitMap::initialize(vec![0], 32).map(|bm| bm.size()),
        Ok(32),
        "one word should hold exactly 32 bits"
    );
}

#[test]
fn initialize_rejects_buffer_one_word_short() {
    assert_eq!(
        RtlBitMap::initialize(vec![0], 33).map(|bm| bm.size()),
        Err(BitmapError::BufferTooSmall {
            required_words: 2,
            provided_words: 1,
        }),
        "33 bits need two words, so a one-word buffer should be rejected"
    );
}

#[test]
fn initialize_accepts_zero_size_with_empty_buffer() {
    assert_eq!(
        RtlBitMap::initialize(Vec::new(), 0).map(|bm| bm.size()),
        Ok(0),
        "a zero-size bitmap should need no words"
    );
}

#[test]
fn rtl_initialize_bitmap_export_preserves_size_and_buffer_contents() {
    let mut words = vec![0_u32; 25];
    words[0] = 77;
    words[19] = 77;
    let bitmap = rtl_initialize_bitmap(words, 800).expect("25 words hold 800 bits");

    assert_eq!(bitmap.size(), 800, "size should be the 800 bits requested");
    assert_eq!(bitmap.buffer().len(), 25, "all buffer words should be kept");
    assert_eq!(
        bitmap.buffer()[0],
        77,
        "initialization should preserve word 0"
    );
    assert_eq!(
        bitmap.buffer()[19],
        77,
        "initialization should preserve word 19"
    );
}

#[test]
fn rtl_initialize_bitmap_export_rejects_undersized_buffer() {
    assert_eq!(
        rtl_initialize_bitmap(vec![0], 33).map(|bitmap| bitmap.size()),
        Err(BitmapError::BufferTooSmall {
            required_words: 2,
            provided_words: 1,
        }),
        "33 bits need two words, so a one-word buffer should be rejected"
    );
}

// RtlSetAllBits / RtlClearAllBits

#[test]
fn set_all_bits_rounds_size_up_to_whole_word() {
    let mut bm = bitmap(1, vec![0, 0]);
    bm.set_all_bits();
    assert_eq!(
        bm.buffer(),
        [u32::MAX, 0],
        "a 1-bit bitmap should set its whole first word and leave the second alone"
    );
}

#[test]
fn set_all_bits_counts_only_bits_within_size() {
    let mut bm = bitmap(1, vec![0]);
    bm.set_all_bits();
    assert_eq!(
        bm.number_of_set_bits(),
        1,
        "setting all bits of a 1-bit bitmap should count one set bit, not the padding"
    );
}

#[test]
fn set_all_bits_fills_every_word_of_multiword_bitmap() {
    let mut bm = bitmap(65, vec![0; 4]);
    bm.set_all_bits();
    assert_eq!(
        bm.buffer(),
        [u32::MAX, u32::MAX, u32::MAX, 0],
        "65 bits span three words, which should all be set, and the fourth word should stay clear"
    );
}

#[test]
fn set_all_bits_on_zero_size_writes_nothing() {
    let mut bm = bitmap(0, vec![0]);
    bm.set_all_bits();
    assert_eq!(
        bm.buffer(),
        [0],
        "a zero-size bitmap should not write any word"
    );
}

#[test]
fn rtl_set_all_bits_export_rounds_size_and_preserves_extra_words() {
    let mut bitmap = bitmap(33, vec![0; 3]);
    rtl_set_all_bits(&mut bitmap);
    assert_eq!(
        bitmap.buffer(),
        [u32::MAX, u32::MAX, 0],
        "the exported operation should round 33 bits to two words without touching the third"
    );
}

#[test]
fn rtl_set_all_bits_export_leaves_zero_size_storage_unchanged() {
    let mut bitmap = bitmap(0, vec![0xA5A5_A5A5]);
    rtl_set_all_bits(&mut bitmap);
    assert_eq!(
        bitmap.buffer(),
        [0xA5A5_A5A5],
        "a zero-size bitmap should not write any word"
    );
}

#[test]
fn clear_all_bits_rounds_size_up_to_whole_word() {
    let mut bm = bitmap(1, vec![u32::MAX, u32::MAX]);
    bm.clear_all_bits();
    assert_eq!(
        bm.buffer(),
        [0, u32::MAX],
        "a 1-bit bitmap should clear its whole first word and leave the second alone"
    );
}

#[test]
fn clear_all_bits_clears_every_word_of_multiword_bitmap() {
    let mut bm = bitmap(65, vec![u32::MAX; 4]);
    bm.clear_all_bits();
    assert_eq!(
        bm.buffer(),
        [0, 0, 0, u32::MAX],
        "65 bits span three words, which should all be cleared, and the fourth word should stay set"
    );
}

#[test]
fn clear_all_bits_on_zero_size_writes_nothing() {
    let mut bm = bitmap(0, vec![u32::MAX]);
    bm.clear_all_bits();
    assert_eq!(
        bm.buffer(),
        [u32::MAX],
        "a zero-size bitmap should not write any word"
    );
}

#[test]
fn rtl_clear_all_bits_export_rounds_size_and_preserves_extra_words() {
    let mut bitmap = bitmap(33, vec![u32::MAX; 3]);
    rtl_clear_all_bits(&mut bitmap);
    assert_eq!(
        bitmap.buffer(),
        [0, 0, u32::MAX],
        "the exported operation should round 33 bits to two words without touching the third"
    );
}

#[test]
fn rtl_clear_all_bits_export_leaves_zero_size_storage_unchanged() {
    let mut bitmap = bitmap(0, vec![0xA5A5_A5A5]);
    rtl_clear_all_bits(&mut bitmap);
    assert_eq!(
        bitmap.buffer(),
        [0xA5A5_A5A5],
        "a zero-size bitmap should not write any word"
    );
}

#[test]
fn bitmap_clone_is_independent_of_original() {
    let mut original = zeroed(64);
    let copy = original.clone();
    original.set_bits(0, 1);
    assert_eq!(
        copy.number_of_set_bits(),
        0,
        "a clone should not see bits set on the original afterwards"
    );
}

#[test]
fn bitmap_debug_shows_size() {
    let bm = zeroed(64);
    assert!(
        format!("{bm:?}").contains("size: 64"),
        "Debug output should show the bitmap size"
    );
}

// RtlSetBits

#[test]
fn set_bits_sets_first_bit() {
    let mut bm = zeroed(WINE_BITS);
    bm.set_bits(0, 1);
    assert_eq!(bm.buffer()[0], 1, "set_bits(0, 1) should set only bit 0");
}

#[test]
fn set_bits_spans_byte_with_short_length() {
    let mut bm = zeroed(WINE_BITS);
    bm.set_bits(7, 2);
    assert_eq!(
        bm.buffer()[0],
        0x180,
        "set_bits(7, 2) should set bits 7 and 8, across a byte boundary"
    );
}

#[test]
fn set_bits_spans_bytes_with_long_length() {
    let mut bm = zeroed(WINE_BITS);
    bm.set_bits(7, 10);
    assert_eq!(
        bm.buffer()[0],
        0x0001_FF80,
        "set_bits(7, 10) should set bits 7 through 16"
    );
}

#[test]
fn set_bits_sets_whole_first_byte() {
    let mut bm = zeroed(WINE_BITS);
    bm.set_bits(0, 8);
    assert_eq!(
        bm.buffer()[0],
        0xFF,
        "set_bits(0, 8) should set exactly the first byte"
    );
}

#[test]
fn set_bits_sets_last_bit() {
    let mut bm = zeroed(WINE_BITS);
    bm.set_bits(WINE_BITS - 1, 1);
    assert_eq!(
        bm.buffer()[63],
        0x8000_0000,
        "set_bits on the last bit should set bit 31 of the last word"
    );
}

#[test]
fn set_bits_crosses_word_boundary() {
    let mut bm = zeroed(WINE_BITS);
    bm.set_bits(17, 33);
    assert_eq!(
        [bm.buffer()[0], bm.buffer()[1]],
        [0xFFFE_0000, 0x0003_FFFF],
        "set_bits(17, 33) should set bits 17 through 49, across the word boundary at 32"
    );
}

#[test]
fn set_bits_keeps_previously_set_bits() {
    let mut bm = zeroed(64);
    bm.set_bits(0, 2);
    bm.set_bits(4, 2);
    assert_eq!(
        bm.buffer()[0],
        0x33,
        "a second set_bits should leave the earlier bits set"
    );
}

#[test]
fn set_bits_zero_count_writes_nothing() {
    let mut bm = zeroed(64);
    bm.set_bits(5, 0);
    assert_eq!(
        bm.buffer(),
        [0, 0],
        "set_bits with count 0 should write nothing"
    );
}

#[test]
fn set_bits_start_at_size_writes_nothing() {
    let mut bm = zeroed(64);
    bm.set_bits(64, 1);
    assert_eq!(
        bm.buffer(),
        [0, 0],
        "set_bits starting at the size should write nothing"
    );
}

#[test]
fn set_bits_range_past_size_writes_nothing() {
    let mut bm = zeroed(64);
    bm.set_bits(60, 5);
    assert_eq!(
        bm.buffer(),
        [0, 0],
        "set_bits whose range passes the size should write nothing, not even the in-range bits"
    );
}

#[test]
fn rtl_set_bits_export_sets_exact_cross_word_span() {
    let mut bitmap = zeroed(96);
    rtl_set_bits(&mut bitmap, 30, 35);
    assert_eq!(
        bitmap.buffer(),
        [0xC000_0000, u32::MAX, 1],
        "the exported operation should set exactly bits 30 through 64"
    );
}

#[test]
fn rtl_set_bits_export_ignores_zero_and_out_of_range_spans() {
    let mut bitmap = zeroed(64);
    let original = bitmap.buffer().to_vec();
    rtl_set_bits(&mut bitmap, 5, 0);
    rtl_set_bits(&mut bitmap, 64, 1);
    rtl_set_bits(&mut bitmap, 60, 5);
    rtl_set_bits(&mut bitmap, u32::MAX, 1);
    assert_eq!(
        bitmap.buffer(),
        original.as_slice(),
        "invalid or empty spans should not mutate the bitmap"
    );
}

// RtlClearBits

#[test]
fn clear_bits_clears_first_bit() {
    let mut bm = filled(WINE_BITS);
    bm.clear_bits(0, 1);
    assert_eq!(
        bm.buffer()[0],
        0xFFFF_FFFE,
        "clear_bits(0, 1) should clear only bit 0"
    );
}

#[test]
fn clear_bits_clears_span_with_short_length() {
    let mut bm = filled(WINE_BITS);
    bm.clear_bits(7, 2);
    assert_eq!(
        bm.buffer()[0],
        0xFFFF_FE7F,
        "clear_bits(7, 2) should clear bits 7 and 8, across a byte boundary"
    );
}

#[test]
fn clear_bits_clears_span_with_long_length() {
    let mut bm = filled(WINE_BITS);
    bm.clear_bits(7, 10);
    assert_eq!(
        bm.buffer()[0],
        0xFFFE_007F,
        "clear_bits(7, 10) should clear bits 7 through 16"
    );
}

#[test]
fn clear_bits_clears_whole_first_byte() {
    let mut bm = filled(WINE_BITS);
    bm.clear_bits(0, 8);
    assert_eq!(
        bm.buffer()[0],
        0xFFFF_FF00,
        "clear_bits(0, 8) should clear exactly the first byte"
    );
}

#[test]
fn clear_bits_clears_last_bit() {
    let mut bm = filled(WINE_BITS);
    bm.clear_bits(WINE_BITS - 1, 1);
    assert_eq!(
        bm.buffer()[63],
        0x7FFF_FFFF,
        "clear_bits on the last bit should clear bit 31 of the last word"
    );
}

#[test]
fn clear_bits_crosses_word_boundary() {
    let mut bm = filled(WINE_BITS);
    bm.clear_bits(17, 33);
    assert_eq!(
        [bm.buffer()[0], bm.buffer()[1]],
        [0x0001_FFFF, 0xFFFC_0000],
        "clear_bits(17, 33) should clear bits 17 through 49, across the word boundary at 32"
    );
}

#[test]
fn clear_bits_zero_count_writes_nothing() {
    let mut bm = filled(64);
    bm.clear_bits(5, 0);
    assert_eq!(
        bm.buffer(),
        [u32::MAX, u32::MAX],
        "clear_bits with count 0 should write nothing"
    );
}

#[test]
fn clear_bits_start_at_size_writes_nothing() {
    let mut bm = filled(64);
    bm.clear_bits(64, 1);
    assert_eq!(
        bm.buffer(),
        [u32::MAX, u32::MAX],
        "clear_bits starting at the size should write nothing"
    );
}

#[test]
fn clear_bits_range_past_size_writes_nothing() {
    let mut bm = filled(64);
    bm.clear_bits(60, 5);
    assert_eq!(
        bm.buffer(),
        [u32::MAX, u32::MAX],
        "clear_bits whose range passes the size should write nothing, not even the in-range bits"
    );
}

#[test]
fn rtl_clear_bits_export_clears_exact_cross_word_span() {
    let mut bitmap = filled(96);
    rtl_clear_bits(&mut bitmap, 30, 35);
    assert_eq!(
        bitmap.buffer(),
        [0x3FFF_FFFF, 0, 0xFFFF_FFFE],
        "the exported operation should clear exactly bits 30 through 64"
    );
}

#[test]
fn rtl_clear_bits_export_ignores_zero_and_out_of_range_spans() {
    let mut bitmap = filled(64);
    let original = bitmap.buffer().to_vec();
    rtl_clear_bits(&mut bitmap, 5, 0);
    rtl_clear_bits(&mut bitmap, 64, 1);
    rtl_clear_bits(&mut bitmap, 60, 5);
    rtl_clear_bits(&mut bitmap, u32::MAX, 1);
    assert_eq!(
        bitmap.buffer(),
        original.as_slice(),
        "invalid or empty spans should not mutate the bitmap"
    );
}

// RtlCheckBit

#[test]
fn test_bit_reports_set_bits() {
    let mut bm = zeroed(WINE_BITS);
    bm.set_bits(0, 1);
    bm.set_bits(7, 2);
    bm.set_bits(WINE_BITS - 1, 1);
    for index in [0, 7, 8, WINE_BITS - 1] {
        assert_eq!(
            bm.test_bit(index),
            Ok(true),
            "bit {index} was set, so test_bit should report true"
        );
    }
}

#[test]
fn test_bit_reports_clear_bits() {
    let mut bm = zeroed(WINE_BITS);
    bm.set_bits(0, 1);
    bm.set_bits(7, 2);
    bm.set_bits(WINE_BITS - 1, 1);
    for index in [1, WINE_BITS - 2] {
        assert_eq!(
            bm.test_bit(index),
            Ok(false),
            "bit {index} was not set, so test_bit should report false"
        );
    }
}

#[test]
fn test_bit_index_at_size_is_error() {
    assert_eq!(
        zeroed(64).test_bit(64),
        Err(BitmapError::IndexOutOfRange {
            index: 64,
            size: 64,
        }),
        "an index equal to the size should be rejected"
    );
}

#[test]
fn test_bit_index_in_padding_is_error() {
    assert_eq!(
        filled(60).test_bit(60),
        Err(BitmapError::IndexOutOfRange {
            index: 60,
            size: 60,
        }),
        "an index in the padding past the size should be rejected even if the padding is set"
    );
}

#[test]
fn test_bit_reads_last_valid_bit_despite_set_padding() {
    let bm = bitmap(60, vec![0, 0x0800_0000 | 0x8000_0000]);
    assert_eq!(
        bm.test_bit(59),
        Ok(true),
        "bit 59 is the last valid bit and is set, so test_bit should report true"
    );
}

// RtlAreBitsSet

#[test]
fn are_bits_set_false_on_cleared_bitmap() {
    assert!(
        !zeroed(WINE_BITS).are_bits_set(0, 1),
        "a bit that was never set should not count as set"
    );
}

#[test]
fn are_bits_set_true_for_set_bit() {
    let mut bm = zeroed(WINE_BITS);
    bm.set_bits(0, 1);
    assert!(bm.are_bits_set(0, 1), "a set bit should be reported as set");
}

#[test]
fn are_bits_set_true_for_exact_span_inside_byte() {
    let mut bm = zeroed(WINE_BITS);
    bm.set_bits(7, 2);
    assert!(
        bm.are_bits_set(7, 2),
        "a span of bits that are all set should be reported as set"
    );
}

#[test]
fn are_bits_set_false_when_span_has_clear_neighbour() {
    let mut bm = zeroed(WINE_BITS);
    bm.set_bits(7, 2);
    assert!(
        !bm.are_bits_set(6, 3),
        "a span with a clear bit before the set run should not be reported as set"
    );
    assert!(
        !bm.are_bits_set(7, 3),
        "a span with a clear bit after the set run should not be reported as set"
    );
}

#[test]
fn are_bits_set_true_for_span_across_bytes() {
    let mut bm = zeroed(WINE_BITS);
    bm.set_bits(7, 10);
    assert!(
        bm.are_bits_set(7, 10),
        "a span across a byte boundary that is all set should be reported as set"
    );
}

#[test]
fn are_bits_set_false_when_span_across_bytes_has_clear_neighbour() {
    let mut bm = zeroed(WINE_BITS);
    bm.set_bits(7, 10);
    assert!(
        !bm.are_bits_set(6, 11),
        "a span across bytes with a clear bit before the run should not be reported as set"
    );
    assert!(
        !bm.are_bits_set(7, 11),
        "a span across bytes with a clear bit after the run should not be reported as set"
    );
}

#[test]
fn are_bits_set_true_for_whole_byte() {
    let mut bm = zeroed(WINE_BITS);
    bm.set_bits(0, 8);
    assert!(
        bm.are_bits_set(0, 8),
        "a whole set byte should be reported as set"
    );
}

#[test]
fn are_bits_set_true_for_last_bit() {
    let mut bm = zeroed(WINE_BITS);
    bm.set_bits(WINE_BITS - 1, 1);
    assert!(
        bm.are_bits_set(WINE_BITS - 1, 1),
        "the last bit should be reported as set when it is set"
    );
}

#[test]
fn are_bits_set_false_when_hole_in_middle_word() {
    let mut bm = filled(96);
    bm.clear_bits(40, 1);
    assert!(
        !bm.are_bits_set(0, 96),
        "a span across three words with one clear bit in the middle word should not be all set"
    );
    assert!(
        bm.are_bits_set(41, 55),
        "a span after the hole should still be reported as set"
    );
}

#[test]
fn are_bits_set_false_for_zero_count() {
    assert!(
        !filled(64).are_bits_set(0, 0),
        "a zero-length span should not be reported as set"
    );
}

#[test]
fn are_bits_set_false_when_start_at_size() {
    assert!(
        !filled(64).are_bits_set(64, 1),
        "a span starting at the size should not be reported as set"
    );
}

#[test]
fn are_bits_set_false_when_range_past_size() {
    assert!(
        !filled(64).are_bits_set(60, 5),
        "a span that runs past the size should not be reported as set"
    );
}

#[test]
fn rtl_are_bits_set_export_checks_ranges_without_mutating_bitmap() {
    let mut bitmap = zeroed(96);
    bitmap.set_bits(30, 35);
    let before_query = bitmap.buffer().to_vec();
    assert!(
        rtl_are_bits_set(&bitmap, 30, 35),
        "a completely set range spanning words should be reported as set"
    );
    assert!(
        !rtl_are_bits_set(&bitmap, 29, 37),
        "a range containing a clear neighboring bit should be reported as not set"
    );
    assert_eq!(
        bitmap.buffer(),
        before_query.as_slice(),
        "querying set bits must not mutate the bitmap"
    );

    bitmap.clear_bits(45, 1);
    let after_clear = bitmap.buffer().to_vec();
    assert!(
        !rtl_are_bits_set(&bitmap, 30, 35),
        "a clear bit inside the requested range should make it not fully set"
    );
    assert_eq!(
        bitmap.buffer(),
        after_clear.as_slice(),
        "querying a range with a cleared bit must not mutate the bitmap"
    );
}

#[test]
fn rtl_are_bits_set_export_rejects_zero_and_out_of_range_spans() {
    let bitmap = filled(64);
    assert!(
        !rtl_are_bits_set(&bitmap, 0, 0),
        "zero-length ranges should be reported as not set"
    );
    assert!(
        rtl_are_bits_set(&bitmap, 63, 1),
        "the last valid set bit should be reported as set"
    );
    assert!(
        !rtl_are_bits_set(&bitmap, 64, 1),
        "a range starting at the bitmap size should be rejected"
    );
    assert!(
        !rtl_are_bits_set(&bitmap, 60, 5),
        "a range extending past the bitmap should be rejected"
    );
    assert!(
        !rtl_are_bits_set(&bitmap, u32::MAX, 1),
        "an overflowing start index should be rejected"
    );
}

// RtlAreBitsClear

#[test]
fn are_bits_clear_false_on_set_bitmap() {
    assert!(
        !filled(WINE_BITS).are_bits_clear(0, 1),
        "a bit that is set should not count as clear"
    );
}

#[test]
fn are_bits_clear_true_for_cleared_bit() {
    let mut bm = filled(WINE_BITS);
    bm.clear_bits(0, 1);
    assert!(
        bm.are_bits_clear(0, 1),
        "a cleared bit should be reported as clear"
    );
}

#[test]
fn are_bits_clear_true_for_exact_span_inside_byte() {
    let mut bm = filled(WINE_BITS);
    bm.clear_bits(7, 2);
    assert!(
        bm.are_bits_clear(7, 2),
        "a span of bits that are all clear should be reported as clear"
    );
}

#[test]
fn are_bits_clear_false_when_span_has_set_neighbour() {
    let mut bm = filled(WINE_BITS);
    bm.clear_bits(7, 2);
    assert!(
        !bm.are_bits_clear(6, 3),
        "a span with a set bit before the clear run should not be reported as clear"
    );
    assert!(
        !bm.are_bits_clear(7, 3),
        "a span with a set bit after the clear run should not be reported as clear"
    );
}

#[test]
fn are_bits_clear_true_for_span_across_bytes() {
    let mut bm = filled(WINE_BITS);
    bm.clear_bits(7, 10);
    assert!(
        bm.are_bits_clear(7, 10),
        "a span across a byte boundary that is all clear should be reported as clear"
    );
}

#[test]
fn are_bits_clear_false_when_span_across_bytes_has_set_neighbour() {
    let mut bm = filled(WINE_BITS);
    bm.clear_bits(7, 10);
    assert!(
        !bm.are_bits_clear(6, 11),
        "a span across bytes with a set bit before the run should not be reported as clear"
    );
    assert!(
        !bm.are_bits_clear(7, 11),
        "a span across bytes with a set bit after the run should not be reported as clear"
    );
}

#[test]
fn are_bits_clear_true_for_whole_byte() {
    let mut bm = filled(WINE_BITS);
    bm.clear_bits(0, 8);
    assert!(
        bm.are_bits_clear(0, 8),
        "a whole cleared byte should be reported as clear"
    );
}

#[test]
fn are_bits_clear_true_for_last_bit() {
    let mut bm = filled(WINE_BITS);
    bm.clear_bits(WINE_BITS - 1, 1);
    assert!(
        bm.are_bits_clear(WINE_BITS - 1, 1),
        "the last bit should be reported as clear when it is cleared"
    );
}

#[test]
fn are_bits_clear_false_when_hole_in_middle_word() {
    let mut bm = zeroed(96);
    bm.set_bits(40, 1);
    assert!(
        !bm.are_bits_clear(0, 96),
        "a span across three words with one set bit in the middle word should not be all clear"
    );
    assert!(
        bm.are_bits_clear(41, 55),
        "a span after the set bit should still be reported as clear"
    );
}

#[test]
fn are_bits_clear_false_for_zero_count() {
    assert!(
        !zeroed(64).are_bits_clear(0, 0),
        "a zero-length span should not be reported as clear"
    );
}

#[test]
fn are_bits_clear_false_when_start_at_size() {
    assert!(
        !zeroed(64).are_bits_clear(64, 1),
        "a span starting at the size should not be reported as clear"
    );
}

#[test]
fn are_bits_clear_false_when_range_past_size() {
    assert!(
        !zeroed(64).are_bits_clear(60, 5),
        "a span that runs past the size should not be reported as clear"
    );
}

#[test]
fn rtl_are_bits_clear_export_checks_ranges_without_mutating_bitmap() {
    let mut bitmap = filled(96);
    bitmap.clear_bits(30, 35);
    let before_query = bitmap.buffer().to_vec();
    assert!(
        rtl_are_bits_clear(&bitmap, 30, 35),
        "a completely clear range spanning words should be reported as clear"
    );
    assert!(
        !rtl_are_bits_clear(&bitmap, 29, 37),
        "a range containing set neighboring bits should be reported as not clear"
    );
    assert_eq!(
        bitmap.buffer(),
        before_query.as_slice(),
        "querying clear bits must not mutate the bitmap"
    );

    bitmap.set_bits(45, 1);
    let after_set = bitmap.buffer().to_vec();
    assert!(
        !rtl_are_bits_clear(&bitmap, 30, 35),
        "a set bit inside the requested range should make it not fully clear"
    );
    assert_eq!(
        bitmap.buffer(),
        after_set.as_slice(),
        "querying a range with a set bit must not mutate the bitmap"
    );
}

#[test]
fn rtl_are_bits_clear_export_rejects_zero_and_out_of_range_spans() {
    let bitmap = zeroed(64);
    assert!(
        !rtl_are_bits_clear(&bitmap, 0, 0),
        "zero-length ranges should be reported as not clear"
    );
    assert!(
        rtl_are_bits_clear(&bitmap, 63, 1),
        "the last valid clear bit should be reported as clear"
    );
    assert!(
        !rtl_are_bits_clear(&bitmap, 64, 1),
        "a range starting at the bitmap size should be rejected"
    );
    assert!(
        !rtl_are_bits_clear(&bitmap, 60, 5),
        "a range extending past the bitmap should be rejected"
    );
    assert!(
        !rtl_are_bits_clear(&bitmap, u32::MAX, 1),
        "an overflowing start index should be rejected"
    );
}

// RtlNumberOfSetBits / RtlNumberOfClearBits

#[test]
fn number_of_set_bits_zero_after_init() {
    assert_eq!(
        zeroed(WINE_BITS).number_of_set_bits(),
        0,
        "a freshly cleared bitmap should have no set bits"
    );
}

#[test]
fn number_of_set_bits_counts_wine_sequence() {
    let mut bm = zeroed(WINE_BITS);
    bm.set_bits(0, 1);
    assert_eq!(bm.number_of_set_bits(), 1, "one bit was set");
    bm.set_bits(7, 8);
    assert_eq!(
        bm.number_of_set_bits(),
        9,
        "eight more bits across bytes 0 and 1 should give nine"
    );
    bm.set_bits(17, 33);
    assert_eq!(
        bm.number_of_set_bits(),
        42,
        "33 more bits across the word boundary should give 42"
    );
    bm.set_bits(WINE_BITS - 1, 1);
    assert_eq!(
        bm.number_of_set_bits(),
        43,
        "the last bit should bring the count to 43"
    );
}

#[test]
fn number_of_set_bits_ignores_padding() {
    assert_eq!(
        bitmap(60, vec![0, 0xF000_0000]).number_of_set_bits(),
        0,
        "set padding bits past the size should not be counted"
    );
    assert_eq!(
        filled(60).number_of_set_bits(),
        60,
        "a full 60-bit bitmap should count 60 set bits, not the 64 in its words"
    );
}

#[test]
fn number_of_set_bits_zero_size_is_zero() {
    assert_eq!(
        zeroed(0).number_of_set_bits(),
        0,
        "a zero-size bitmap should have no set bits"
    );
}

#[test]
fn rtl_number_of_set_bits_export_counts_wine_sequence() {
    let mut bitmap = zeroed(WINE_BITS);
    bitmap.set_bits(0, 1);
    bitmap.set_bits(7, 8);
    bitmap.set_bits(17, 33);
    bitmap.set_bits(WINE_BITS - 1, 1);
    assert_eq!(
        rtl_number_of_set_bits(&bitmap),
        43,
        "the exported count should include a range crossing a word boundary and the last bit"
    );
}

#[test]
fn rtl_number_of_set_bits_export_ignores_padding() {
    assert_eq!(
        rtl_number_of_set_bits(&bitmap(60, vec![0, 0xF000_0000])),
        0,
        "set padding bits past the size should not be counted"
    );
    assert_eq!(
        rtl_number_of_set_bits(&filled(60)),
        60,
        "a full 60-bit bitmap should count 60 set bits, not the 64 in its words"
    );
    assert_eq!(
        rtl_number_of_set_bits(&zeroed(0)),
        0,
        "a zero-size bitmap should have no set bits"
    );
}

#[test]
fn number_of_clear_bits_zero_after_fill() {
    assert_eq!(
        filled(WINE_BITS).number_of_clear_bits(),
        0,
        "a fully set bitmap should have no clear bits"
    );
}

#[test]
fn rtl_number_of_clear_bits_export_counts_wine_sequence() {
    let mut bitmap = filled(WINE_BITS);
    bitmap.clear_bits(0, 1);
    bitmap.clear_bits(7, 8);
    bitmap.clear_bits(17, 33);
    bitmap.clear_bits(WINE_BITS - 1, 1);
    assert_eq!(
        rtl_number_of_clear_bits(&bitmap),
        43,
        "the exported count should include a range crossing a word boundary and the last bit"
    );
}

#[test]
fn rtl_number_of_clear_bits_export_ignores_padding() {
    assert_eq!(
        rtl_number_of_clear_bits(&bitmap(60, vec![0, 0xF000_0000])),
        60,
        "clear bits within the 60-bit range should be counted, and padding should be ignored"
    );
    assert_eq!(
        rtl_number_of_clear_bits(&filled(60)),
        0,
        "a full 60-bit bitmap should have no clear bits"
    );
    assert_eq!(
        rtl_number_of_clear_bits(&zeroed(0)),
        0,
        "a zero-size bitmap should have no clear bits"
    );
}

#[test]
fn number_of_clear_bits_counts_wine_sequence() {
    let mut bm = filled(WINE_BITS);
    bm.clear_bits(0, 1);
    assert_eq!(bm.number_of_clear_bits(), 1, "one bit was cleared");
    bm.clear_bits(7, 8);
    assert_eq!(
        bm.number_of_clear_bits(),
        9,
        "eight more bits across bytes 0 and 1 should give nine"
    );
    bm.clear_bits(17, 33);
    assert_eq!(
        bm.number_of_clear_bits(),
        42,
        "33 more bits across the word boundary should give 42"
    );
    bm.clear_bits(WINE_BITS - 1, 1);
    assert_eq!(
        bm.number_of_clear_bits(),
        43,
        "the last bit should bring the count to 43"
    );
}

#[test]
fn number_of_clear_bits_ignores_padding() {
    assert_eq!(
        bitmap(60, vec![0, 0xF000_0000]).number_of_clear_bits(),
        60,
        "clear bits in the 60-bit range should be counted, and padding should not be"
    );
}

#[test]
fn number_of_clear_bits_zero_size_is_zero() {
    assert_eq!(
        zeroed(0).number_of_clear_bits(),
        0,
        "a zero-size bitmap should have no clear bits"
    );
}

// RtlFindSetBitsAndClear / RtlFindSetBits

#[test]
fn find_set_bits_and_clear_finds_block_at_start() {
    let mut bm = zeroed(WINE_BITS);
    bm.set_bits(0, 32);
    assert_eq!(
        bm.find_set_bits_and_clear(32, 0),
        Some(0),
        "32 set bits at the start should be found at index 0"
    );
    assert!(
        bm.are_bits_clear(0, 32),
        "the block that was found should be cleared"
    );
}

#[test]
fn find_set_bits_and_clear_finds_block_in_middle() {
    let mut bm = zeroed(WINE_BITS);
    bm.set_bits(40, 77);
    assert_eq!(
        bm.find_set_bits_and_clear(77, 0),
        Some(40),
        "a block of 77 set bits starting at 40 should be found at 40"
    );
    assert!(
        bm.are_bits_clear(40, 77),
        "the block that was found should be cleared"
    );
}

#[test]
fn find_set_bits_and_clear_on_all_set_bitmap_clears_first_block() {
    // Wine's test_RtlFindClearBitsAndSet opens with a call to pRtlFindSetBitsAndClear.
    // This port keeps that step so the sequence matches the C test.
    let mut bm = filled(WINE_BITS);
    assert_eq!(
        bm.find_set_bits_and_clear(32, 0),
        Some(0),
        "an all-set bitmap should yield a 32-bit block at index 0"
    );
    assert!(
        bm.are_bits_clear(0, 32),
        "the block at index 0 should be cleared after it was found"
    );
}

#[test]
fn find_set_bits_and_clear_none_leaves_bitmap_unchanged() {
    let mut bm = zeroed(64);
    bm.set_bits(0, 4);
    let before = bm.buffer().to_vec();
    assert_eq!(
        bm.find_set_bits_and_clear(8, 0),
        None,
        "no block of 8 set bits exists, so the search should return None"
    );
    assert_eq!(
        bm.buffer(),
        before.as_slice(),
        "a failed search should leave the bitmap unchanged"
    );
}

#[test]
fn find_set_bits_finds_block_across_word_boundary() {
    let mut bm = zeroed(64);
    bm.set_bits(30, 4);
    assert_eq!(
        bm.find_set_bits(4, 0),
        Some(30),
        "a block of 4 set bits across the word boundary at 32 should be found at 30"
    );
}

#[test]
fn find_set_bits_skips_earlier_block_when_hint_is_past_it() {
    let mut bm = zeroed(64);
    bm.set_bits(0, 4);
    bm.set_bits(20, 4);
    assert_eq!(
        bm.find_set_bits(4, 5),
        Some(20),
        "a hint past the first block should find the next block"
    );
}

#[test]
fn find_set_bits_wraps_to_start_when_hint_is_late() {
    let mut bm = zeroed(64);
    bm.set_bits(0, 4);
    assert_eq!(
        bm.find_set_bits(4, 10),
        Some(0),
        "with no block after the hint, the search should wrap to the start and find index 0"
    );
}

#[test]
fn find_set_bits_wraps_when_hint_is_last_bit() {
    let mut bm = zeroed(64);
    bm.set_bits(0, 1);
    assert_eq!(
        bm.find_set_bits(1, 63),
        Some(0),
        "a hint on the last bit should wrap to the start and find index 0"
    );
}

#[test]
fn find_set_bits_restarts_at_zero_when_hint_plus_count_passes_size() {
    let mut bm = zeroed(64);
    bm.set_bits(0, 4);
    assert_eq!(
        bm.find_set_bits(4, 62),
        Some(0),
        "a hint whose block would pass the size should restart the search at 0"
    );
}

#[test]
fn find_set_bits_hint_wrapping_u32_sum_finds_nothing() {
    // Wine computes hint + count in ULONG arithmetic. Here the sum wraps to 1, which does
    // not exceed the size, so the hint is kept and the search range is empty. The C code
    // does the same.
    let mut bm = zeroed(64);
    bm.set_bits(0, 4);
    assert_eq!(
        bm.find_set_bits(2, u32::MAX),
        None,
        "a hint whose sum with count wraps around u32 should leave nothing to search"
    );
}

#[test]
fn find_set_bits_zero_count_is_none() {
    let mut bm = zeroed(64);
    bm.set_bits(0, 4);
    assert_eq!(
        bm.find_set_bits(0, 0),
        None,
        "a request for zero bits should return None"
    );
}

#[test]
fn find_set_bits_count_above_size_is_none() {
    assert_eq!(
        filled(64).find_set_bits(65, 0),
        None,
        "a block larger than the bitmap should return None"
    );
}

#[test]
fn find_set_bits_exact_size_block_fits() {
    assert_eq!(
        filled(62).find_set_bits(62, 0),
        Some(0),
        "a block as large as the whole bitmap should be found at 0"
    );
}

#[test]
fn find_set_bits_none_when_no_set_bits() {
    assert_eq!(
        zeroed(64).find_set_bits(1, 0),
        None,
        "a bitmap with no set bits should return None"
    );
}

#[test]
fn find_set_bits_ignores_padding_bits() {
    assert_eq!(
        bitmap(60, vec![0, 0xF000_0000]).find_set_bits(1, 0),
        None,
        "set bits in the padding past the size should not be found"
    );
}

#[test]
fn rtl_find_set_bits_export_honors_hint_and_does_not_mutate() {
    let mut bitmap = zeroed(64);
    bitmap.set_bits(0, 4);
    bitmap.set_bits(20, 4);
    let before_search = bitmap.buffer().to_vec();
    assert_eq!(
        rtl_find_set_bits(&bitmap, 4, 5),
        Some(20),
        "the exported search should find the next matching block after its hint"
    );
    assert_eq!(
        rtl_find_set_bits(&bitmap, 4, 30),
        Some(0),
        "the exported search should wrap to an earlier matching block"
    );
    assert_eq!(
        bitmap.buffer(),
        before_search.as_slice(),
        "finding a block should not mutate the bitmap"
    );
}

#[test]
fn rtl_find_set_bits_export_maps_not_found_to_none() {
    let mut bitmap = zeroed(64);
    bitmap.set_bits(0, 4);
    assert_eq!(
        rtl_find_set_bits(&bitmap, 0, 0),
        None,
        "a zero-length search should map to None"
    );
    assert_eq!(
        rtl_find_set_bits(&bitmap, 2, u32::MAX),
        None,
        "Wine's wrapping hint arithmetic with no searchable range should map to None"
    );
    assert_eq!(
        rtl_find_set_bits(&zeroed(64), 1, 0),
        None,
        "a search with no matching block should map Wine's sentinel to None"
    );
}

#[test]
fn rtl_find_set_bits_and_clear_export_clears_only_the_found_block() {
    let mut bitmap = zeroed(128);
    bitmap.set_bits(0, 5);
    bitmap.set_bits(40, 77);
    assert_eq!(
        rtl_find_set_bits_and_clear(&mut bitmap, 77, 0),
        Some(40),
        "the exported operation should find the 77-bit block at index 40"
    );
    assert_eq!(
        bitmap.buffer(),
        [0x1F, 0, 0, 0],
        "the exported operation should clear the found span and preserve other bits"
    );
}

#[test]
fn rtl_find_set_bits_and_clear_export_leaves_bitmap_unchanged_when_not_found() {
    let mut bitmap = zeroed(64);
    bitmap.set_bits(0, 4);
    let before_search = bitmap.buffer().to_vec();
    assert_eq!(
        rtl_find_set_bits_and_clear(&mut bitmap, 5, 0),
        None,
        "a missing block should map to None"
    );
    assert_eq!(
        bitmap.buffer(),
        before_search.as_slice(),
        "a failed find-and-clear operation should not mutate the bitmap"
    );
}

// RtlFindClearBitsAndSet / RtlFindClearBits

#[test]
fn find_clear_bits_and_set_wraps_to_earlier_gap() {
    let mut bm = filled(WINE_BITS);
    bm.clear_bits(40, 77);
    assert_eq!(
        bm.find_clear_bits_and_set(77, 50),
        Some(40),
        "a hint past the gap should wrap to find the gap of 77 clear bits at 40"
    );
    assert!(
        bm.are_bits_set(40, 77),
        "the gap that was found should be set"
    );
}

#[test]
fn find_clear_bits_and_set_none_leaves_bitmap_unchanged() {
    let mut bm = filled(64);
    bm.clear_bits(0, 4);
    let before = bm.buffer().to_vec();
    assert_eq!(
        bm.find_clear_bits_and_set(8, 0),
        None,
        "no block of 8 clear bits exists, so the search should return None"
    );
    assert_eq!(
        bm.buffer(),
        before.as_slice(),
        "a failed search should leave the bitmap unchanged"
    );
}

#[test]
fn find_clear_bits_wraps_when_hint_is_late() {
    let mut bm = filled(64);
    bm.clear_bits(0, 4);
    assert_eq!(
        bm.find_clear_bits(4, 10),
        Some(0),
        "with no clear block after the hint, the search should wrap to the start"
    );
}

#[test]
fn find_clear_bits_zero_count_is_none() {
    assert_eq!(
        zeroed(64).find_clear_bits(0, 0),
        None,
        "a request for zero bits should return None"
    );
}

#[test]
fn find_clear_bits_count_above_size_is_none() {
    assert_eq!(
        zeroed(64).find_clear_bits(65, 0),
        None,
        "a block larger than the bitmap should return None"
    );
}

#[test]
fn find_clear_bits_none_when_all_set() {
    assert_eq!(
        filled(64).find_clear_bits(1, 0),
        None,
        "a bitmap with no clear bits should return None"
    );
}

#[test]
fn find_clear_bits_ignores_padding_bits() {
    assert_eq!(
        bitmap(60, vec![u32::MAX, 0x0FFF_FFFF]).find_clear_bits(1, 0),
        None,
        "clear bits in the padding past the size should not be found"
    );
}

#[test]
fn rtl_find_clear_bits_and_set_export_wraps_and_sets_found_block() {
    let mut bitmap = filled(128);
    bitmap.clear_bits(40, 77);
    assert_eq!(
        rtl_find_clear_bits_and_set(&mut bitmap, 77, 50),
        Some(40),
        "the exported operation should wrap to the 77-bit gap at index 40"
    );
    assert_eq!(
        bitmap.buffer(),
        [u32::MAX; 4],
        "the exported operation should set the found gap without changing other bits"
    );
}

#[test]
fn rtl_find_clear_bits_and_set_export_leaves_bitmap_unchanged_when_not_found() {
    let mut bitmap = filled(64);
    bitmap.clear_bits(0, 4);
    let before_search = bitmap.buffer().to_vec();
    assert_eq!(
        rtl_find_clear_bits_and_set(&mut bitmap, 8, 0),
        None,
        "a missing clear block should map to None"
    );
    assert_eq!(
        bitmap.buffer(),
        before_search.as_slice(),
        "a failed find-and-set operation should not mutate the bitmap"
    );
}

#[test]
fn rtl_find_clear_bits_export_honors_hint_and_does_not_mutate() {
    let mut bitmap = filled(64);
    bitmap.clear_bits(0, 4);
    bitmap.clear_bits(20, 4);
    let before_search = bitmap.buffer().to_vec();
    assert_eq!(
        rtl_find_clear_bits(&bitmap, 4, 5),
        Some(20),
        "the exported search should find the next clear block after its hint"
    );
    assert_eq!(
        rtl_find_clear_bits(&bitmap, 4, 30),
        Some(0),
        "the exported search should wrap to an earlier clear block"
    );
    assert_eq!(
        bitmap.buffer(),
        before_search.as_slice(),
        "finding a clear block should not mutate the bitmap"
    );
}

#[test]
fn rtl_find_clear_bits_export_maps_not_found_to_none() {
    assert_eq!(
        rtl_find_clear_bits(&filled(64), 1, 0),
        None,
        "a search with no matching clear block should map Wine's sentinel to None"
    );
    assert_eq!(
        rtl_find_clear_bits(&zeroed(64), 0, 0),
        None,
        "a zero-length search should map to None"
    );
}

// RtlFindMostSignificantBit / RtlFindLeastSignificantBit

#[test]
fn find_most_significant_bit_finds_single_bit() {
    for bit in 0_u8..64 {
        assert_eq!(
            find_most_significant_bit(1_u64 << bit),
            Some(bit),
            "the most significant bit of 1 << {bit} should be {bit}"
        );
    }
}

#[test]
fn find_most_significant_bit_ignores_lower_set_bits() {
    for bit in 0_u8..64 {
        let lower_bits = (1_u64 << bit) - 1;
        assert_eq!(
            find_most_significant_bit((1_u64 << bit) | lower_bits),
            Some(bit),
            "with bits 0 through {bit} set, the most significant bit should be {bit}"
        );
    }
}

#[test]
fn find_most_significant_bit_none_for_zero() {
    assert_eq!(
        find_most_significant_bit(0),
        None,
        "zero has no set bit, so the result should be None"
    );
}

#[test]
fn rtl_find_most_significant_bit_export_matches_wine_contract() {
    for bit in 0_u8..64 {
        assert_eq!(
            rtl_find_most_significant_bit(1_u64 << bit),
            Some(bit),
            "the exported result for 1 << {bit} should be {bit}"
        );
        let lower_bits = (1_u64 << bit) - 1;
        assert_eq!(
            rtl_find_most_significant_bit((1_u64 << bit) | lower_bits),
            Some(bit),
            "lower set bits should not change the exported most significant position"
        );
    }
    assert_eq!(
        rtl_find_most_significant_bit(0),
        None,
        "zero should map to Wine's -1 sentinel"
    );
}

#[test]
fn find_least_significant_bit_finds_single_bit() {
    for bit in 0_u8..64 {
        assert_eq!(
            find_least_significant_bit(1_u64 << bit),
            Some(bit),
            "the least significant bit of 1 << {bit} should be {bit}"
        );
    }
}

#[test]
fn find_least_significant_bit_ignores_higher_set_bits() {
    for bit in 0_u8..64 {
        assert_eq!(
            find_least_significant_bit(u64::MAX << bit),
            Some(bit),
            "with bits {bit} through 63 set, the least significant bit should be {bit}"
        );
    }
}

#[test]
fn find_least_significant_bit_finds_lowest_of_mixed_bits() {
    assert_eq!(
        find_least_significant_bit(0b1010_0000),
        Some(5),
        "the lowest set bit of 0b1010_0000 is bit 5"
    );
}

#[test]
fn find_least_significant_bit_none_for_zero() {
    assert_eq!(
        find_least_significant_bit(0),
        None,
        "zero has no set bit, so the result should be None"
    );
}

#[test]
fn rtl_find_least_significant_bit_export_matches_wine_contract() {
    for bit in 0_u8..64 {
        assert_eq!(
            rtl_find_least_significant_bit(1_u64 << bit),
            Some(bit),
            "the exported result for 1 << {bit} should be {bit}"
        );
        assert_eq!(
            rtl_find_least_significant_bit(u64::MAX << bit),
            Some(bit),
            "higher set bits should not change the exported least significant position"
        );
    }
    assert_eq!(
        rtl_find_least_significant_bit(0),
        None,
        "zero should map to Wine's -1 sentinel"
    );
}

// RtlFindSetRuns / RtlFindLongestRunSet

#[test]
fn find_set_runs_zero_count_is_none() {
    assert_eq!(
        zeroed(64).find_set_runs(0, true),
        None,
        "a request for zero runs should return None, which is ~0 in C"
    );
}

#[test]
fn find_set_runs_empty_bitmap_finds_no_runs() {
    assert_eq!(
        zeroed(WINE_BITS).find_set_runs(16, true),
        Some(vec![]),
        "a bitmap with no set bits should report no runs"
    );
}

#[test]
fn find_set_runs_full_bitmap_finds_one_run() {
    assert_eq!(
        filled(WINE_BITS).find_set_runs(16, true),
        Some(vec![run(0, WINE_BITS)]),
        "a fully set bitmap should report one run covering every bit"
    );
}

#[test]
fn find_set_runs_clips_last_run_to_size() {
    assert_eq!(
        filled(60).find_set_runs(1, true),
        Some(vec![run(0, 60)]),
        "a run that reaches the size should be clipped to the size, not the padding"
    );
}

#[test]
fn find_set_runs_ignores_padding_bits() {
    assert_eq!(
        bitmap(60, vec![0, 0xF000_0000]).find_set_runs(4, false),
        Some(vec![]),
        "set padding bits past the size should not form a run"
    );
}

#[test]
fn find_set_runs_zero_size_bitmap_finds_no_runs() {
    assert_eq!(
        zeroed(0).find_set_runs(1, true),
        Some(vec![]),
        "a zero-size bitmap should report no runs"
    );
}

#[test]
fn find_set_runs_in_bit_order_when_not_longest() {
    assert_eq!(
        three_set_runs().find_set_runs(2, false),
        Some(vec![run(7, 19), run(101, 3)]),
        "without longest, the first two runs in bit order should be returned"
    );
}

#[test]
fn find_set_runs_returns_all_runs_when_count_exceeds_runs() {
    assert_eq!(
        three_set_runs().find_set_runs(16, false),
        Some(vec![run(7, 19), run(101, 3), run(1877, 33)]),
        "when count is larger than the number of runs, every run should be returned"
    );
}

#[test]
fn find_set_runs_longest_two_keeps_two_longest() {
    assert_eq!(
        by_start(three_set_runs().find_set_runs(2, true)),
        Some(vec![run(7, 19), run(1877, 33)]),
        "the two longest runs, 19 and 33 bits, should be kept"
    );
}

#[test]
fn find_set_runs_longest_three_keeps_all_runs() {
    assert_eq!(
        by_start(three_set_runs().find_set_runs(3, true)),
        Some(vec![run(7, 19), run(101, 3), run(1877, 33)]),
        "with count 3 and three runs, every run should be kept"
    );
}

#[test]
fn find_set_runs_longest_tie_keeps_earlier_run() {
    let mut bm = zeroed(64);
    bm.set_bits(0, 5);
    bm.set_bits(10, 5);
    bm.set_bits(20, 5);
    assert_eq!(
        bm.find_set_runs(2, true),
        Some(vec![run(0, 5), run(10, 5)]),
        "a later run of equal length should not replace an earlier kept run"
    );
}

#[test]
fn find_set_runs_longest_replaces_shortest_kept_run() {
    let mut bm = zeroed(64);
    bm.set_bits(0, 5);
    bm.set_bits(10, 5);
    bm.set_bits(20, 9);
    assert_eq!(
        by_start(bm.find_set_runs(2, true)),
        Some(vec![run(0, 5), run(20, 9)]),
        "a longer later run should replace the shortest kept run"
    );
}

#[test]
fn find_set_runs_longest_result_sorted_longest_first() {
    let mut bm = zeroed(64);
    bm.set_bits(0, 1);
    bm.set_bits(10, 5);
    bm.set_bits(20, 9);
    bm.set_bits(30, 2);
    assert_eq!(
        bm.find_set_runs(2, true),
        Some(vec![run(20, 9), run(10, 5)]),
        "after a replacement the kept runs should be sorted longest first"
    );
}

#[test]
fn find_set_runs_longest_skips_sort_when_order_is_kept() {
    let mut bm = zeroed(64);
    bm.set_bits(0, 9);
    bm.set_bits(10, 1);
    bm.set_bits(20, 2);
    bm.set_bits(30, 3);
    assert_eq!(
        bm.find_set_runs(2, true),
        Some(vec![run(0, 9), run(30, 3)]),
        "the kept runs should stay in order when a replacement does not need a sort"
    );
}

#[test]
fn find_set_runs_resumes_after_run_end_mid_word() {
    let mut bm = zeroed(32);
    bm.set_bits(3, 1);
    bm.set_bits(9, 1);
    assert_eq!(
        bm.find_set_runs(2, false),
        Some(vec![run(3, 1), run(9, 1)]),
        "the scan after a run inside one word should find the next run in the same word"
    );
}

#[test]
fn find_set_runs_huge_count_returns_found_runs() {
    let mut bm = zeroed(64);
    bm.set_bits(0, 4);
    assert_eq!(
        bm.find_set_runs(u32::MAX, true),
        Some(vec![run(0, 4)]),
        "a count larger than the number of runs should return the runs found without preallocating"
    );
}

#[test]
fn rtl_find_set_runs_export_matches_wine_selection_modes() {
    let bitmap = three_set_runs();
    assert_eq!(
        rtl_find_set_runs(&bitmap, 16, false),
        Some(vec![run(7, 19), run(101, 3), run(1877, 33)]),
        "without longest, the exported operation should return runs in bit order"
    );
    assert_eq!(
        by_start(rtl_find_set_runs(&bitmap, 2, true)),
        Some(vec![run(7, 19), run(1877, 33)]),
        "with longest, the exported operation should keep the two longest runs"
    );
    assert_eq!(
        rtl_find_set_runs(&bitmap, 0, true),
        None,
        "a zero count should map Wine's sentinel to None"
    );
    assert_eq!(
        rtl_find_set_runs(&zeroed(64), 1, false),
        Some(vec![]),
        "a valid search with no set runs should return an empty vector"
    );
}

#[test]
fn find_longest_run_set_returns_longest_of_three() {
    assert_eq!(
        three_set_runs().find_longest_run_set(),
        Some(run(1877, 33)),
        "the longest of the three set runs is the 33-bit run at 1877"
    );
}

#[test]
fn find_longest_run_set_none_when_no_set_bits() {
    assert_eq!(
        zeroed(WINE_BITS).find_longest_run_set(),
        None,
        "a bitmap with no set bits should have no longest run"
    );
}

#[test]
fn rtl_find_longest_run_set_export_matches_wine_sequence() {
    let bitmap = three_set_runs();
    assert_eq!(
        rtl_find_longest_run_set(&bitmap),
        Some(run(1877, 33)),
        "the exported longest run should start at 1877 and contain 33 set bits"
    );
}

#[test]
fn rtl_find_longest_run_set_export_returns_none_when_empty() {
    assert_eq!(
        rtl_find_longest_run_set(&zeroed(WINE_BITS)),
        None,
        "a bitmap without set bits should map Wine's zero-length result to None"
    );
}

// RtlFindClearRuns / RtlFindLongestRunClear

#[test]
fn find_clear_runs_zero_count_is_none() {
    assert_eq!(
        filled(64).find_clear_runs(0, false),
        None,
        "a request for zero runs should return None, which is ~0 in C"
    );
}

#[test]
fn find_clear_runs_full_bitmap_finds_no_runs() {
    assert_eq!(
        filled(WINE_BITS).find_clear_runs(16, true),
        Some(vec![]),
        "a fully set bitmap should report no clear runs"
    );
}

#[test]
fn find_clear_runs_empty_bitmap_finds_one_run() {
    assert_eq!(
        zeroed(WINE_BITS).find_clear_runs(16, true),
        Some(vec![run(0, WINE_BITS)]),
        "a cleared bitmap should report one run covering every bit"
    );
}

#[test]
fn find_clear_runs_clips_last_run_to_size() {
    assert_eq!(
        zeroed(60).find_clear_runs(1, true),
        Some(vec![run(0, 60)]),
        "a clear run that reaches the size should be clipped to the size, not the padding"
    );
}

#[test]
fn find_clear_runs_ignores_padding_bits() {
    assert_eq!(
        bitmap(60, vec![u32::MAX, 0x0FFF_FFFF]).find_clear_runs(4, false),
        Some(vec![]),
        "clear padding bits past the size should not form a run"
    );
}

#[test]
fn find_clear_runs_in_bit_order_when_not_longest() {
    assert_eq!(
        three_clear_runs().find_clear_runs(2, false),
        Some(vec![run(7, 19), run(101, 3)]),
        "without longest, the first two clear runs in bit order should be returned"
    );
}

#[test]
fn find_clear_runs_longest_two_keeps_two_longest() {
    assert_eq!(
        by_start(three_clear_runs().find_clear_runs(2, true)),
        Some(vec![run(7, 19), run(1877, 33)]),
        "the two longest clear runs, 19 and 33 bits, should be kept"
    );
}

#[test]
fn find_clear_runs_longest_three_keeps_all_runs() {
    assert_eq!(
        by_start(three_clear_runs().find_clear_runs(3, true)),
        Some(vec![run(7, 19), run(101, 3), run(1877, 33)]),
        "with count 3 and three clear runs, every run should be kept"
    );
}

#[test]
fn rtl_find_clear_runs_export_matches_wine_selection_modes() {
    let bitmap = three_clear_runs();
    assert_eq!(
        rtl_find_clear_runs(&bitmap, 16, false),
        Some(vec![run(7, 19), run(101, 3), run(1877, 33)]),
        "without longest, the exported operation should return runs in bit order"
    );
    assert_eq!(
        by_start(rtl_find_clear_runs(&bitmap, 2, true)),
        Some(vec![run(7, 19), run(1877, 33)]),
        "with longest, the exported operation should keep the two longest runs"
    );
    assert_eq!(
        rtl_find_clear_runs(&bitmap, 0, true),
        None,
        "a zero count should map Wine's sentinel to None"
    );
    assert_eq!(
        rtl_find_clear_runs(&filled(WINE_BITS), 1, false),
        Some(vec![]),
        "a valid search with no clear runs should return an empty vector"
    );
}

#[test]
fn find_longest_run_clear_returns_longest_of_three() {
    assert_eq!(
        three_clear_runs().find_longest_run_clear(),
        Some(run(1877, 33)),
        "the longest of the three clear runs is the 33-bit run at 1877"
    );
}

#[test]
fn find_longest_run_clear_none_when_no_clear_bits() {
    assert_eq!(
        filled(WINE_BITS).find_longest_run_clear(),
        None,
        "a bitmap with no clear bits should have no longest run"
    );
}

#[test]
fn find_longest_run_clear_whole_bitmap() {
    assert_eq!(
        zeroed(60).find_longest_run_clear(),
        Some(run(0, 60)),
        "a cleared 60-bit bitmap should have one longest run of 60 bits"
    );
}

#[test]
fn rtl_find_longest_run_clear_export_matches_wine_sequence() {
    assert_eq!(
        rtl_find_longest_run_clear(&three_clear_runs()),
        Some(run(1877, 33)),
        "the exported longest run should start at 1877 and contain 33 clear bits"
    );
    assert_eq!(
        rtl_find_longest_run_clear(&zeroed(60)),
        Some(run(0, 60)),
        "an entirely clear bitmap should report its full size as the longest run"
    );
}

#[test]
fn rtl_find_longest_run_clear_export_returns_none_when_full() {
    assert_eq!(
        rtl_find_longest_run_clear(&filled(WINE_BITS)),
        None,
        "a bitmap without clear bits should map Wine's zero-length result to None"
    );
}

// RtlFindNextForwardRunSet / RtlFindNextForwardRunClear

#[test]
fn find_next_forward_run_set_clipped_to_size() {
    let bm = bitmap(62, vec![0, 0xFF00_0000]);
    assert_eq!(
        bm.find_next_forward_run_set(0),
        Some(run(56, 6)),
        "the set run at 56 should be reported as 6 bits, clipped to the 62-bit size"
    );
}

#[test]
fn find_next_forward_run_clear_clipped_to_size() {
    let bm = bitmap(62, vec![0xFFFF_FFFF, 0x00FF_FFFF]);
    assert_eq!(
        bm.find_next_forward_run_clear(0),
        Some(run(56, 6)),
        "the clear run at 56 should be reported as 6 bits, clipped to the 62-bit size"
    );
}

#[test]
fn find_next_forward_run_set_starts_mid_run() {
    let mut bm = zeroed(64);
    bm.set_bits(10, 5);
    assert_eq!(
        bm.find_next_forward_run_set(12),
        Some(run(12, 3)),
        "a search starting inside a set run should report the rest of that run"
    );
}

#[test]
fn find_next_forward_run_set_skips_to_next_run() {
    let mut bm = zeroed(64);
    bm.set_bits(10, 5);
    bm.set_bits(30, 2);
    assert_eq!(
        bm.find_next_forward_run_set(15),
        Some(run(30, 2)),
        "a search starting after one run should report the next set run"
    );
}

#[test]
fn find_next_forward_run_set_none_when_no_set_bits() {
    assert_eq!(
        zeroed(64).find_next_forward_run_set(0),
        None,
        "a bitmap with no set bits should report no run"
    );
}

#[test]
fn find_next_forward_run_set_none_when_start_at_size() {
    assert_eq!(
        filled(64).find_next_forward_run_set(64),
        None,
        "a start at the size should report no run"
    );
}

#[test]
fn find_next_forward_run_set_runs_to_size() {
    assert_eq!(
        filled(64).find_next_forward_run_set(60),
        Some(run(60, 4)),
        "a set run that reaches the size should end at the size"
    );
}

#[test]
fn find_next_forward_run_set_crosses_word_boundary() {
    let mut bm = zeroed(64);
    bm.set_bits(31, 3);
    assert_eq!(
        bm.find_next_forward_run_set(0),
        Some(run(31, 3)),
        "a set run across the word boundary at 32 should be reported whole"
    );
}

#[test]
fn find_next_forward_run_set_ignores_padding() {
    assert_eq!(
        bitmap(60, vec![0, 0xF000_0000]).find_next_forward_run_set(0),
        None,
        "set padding bits past the size should not form a run"
    );
}

#[test]
fn find_next_forward_run_set_mid_byte_start_reports_true_index() {
    // Wine's byte scanner adds the in-byte offset to the start position a second time and
    // reports 8 here. This port reports the real index, 5. See the module docs.
    let mut bm = zeroed(64);
    bm.set_bits(5, 2);
    assert_eq!(
        bm.find_next_forward_run_set(3),
        Some(run(5, 2)),
        "a run found from a start inside a byte should be reported at its true index"
    );
}

#[test]
fn find_next_forward_run_clear_ends_at_next_set_bit() {
    let mut bm = filled(64);
    bm.clear_bits(5, 4);
    assert_eq!(
        bm.find_next_forward_run_clear(0),
        Some(run(5, 4)),
        "a clear run should end where the next set bit begins"
    );
}

#[test]
fn find_next_forward_run_clear_none_when_no_clear_bits() {
    assert_eq!(
        filled(64).find_next_forward_run_clear(0),
        None,
        "a bitmap with no clear bits should report no run"
    );
}

#[test]
fn find_next_forward_run_clear_none_when_start_at_size() {
    assert_eq!(
        zeroed(64).find_next_forward_run_clear(64),
        None,
        "a start at the size should report no run"
    );
}

#[test]
fn find_next_forward_run_clear_ignores_padding() {
    assert_eq!(
        bitmap(60, vec![u32::MAX, 0x0FFF_FFFF]).find_next_forward_run_clear(0),
        None,
        "clear padding bits past the size should not form a run"
    );
}

#[test]
fn rtl_find_next_forward_run_set_export_reports_clipped_and_mid_byte_runs() {
    let bitmap = bitmap(62, vec![0, 0xFF00_0000]);
    assert_eq!(
        rtl_find_next_forward_run_set(&bitmap, 0),
        Some(run(56, 6)),
        "the exported run should be clipped to the declared bitmap size"
    );

    let mut bitmap = zeroed(64);
    bitmap.set_bits(5, 2);
    let before_search = bitmap.buffer().to_vec();
    assert_eq!(
        rtl_find_next_forward_run_set(&bitmap, 3),
        Some(run(5, 2)),
        "a run found from an unaligned start should report its true index"
    );
    assert_eq!(
        bitmap.buffer(),
        before_search.as_slice(),
        "finding a run should not mutate the bitmap"
    );
    assert_eq!(
        rtl_find_next_forward_run_set(&zeroed(64), 0),
        None,
        "a bitmap without set bits should return None"
    );
}

#[test]
fn rtl_find_next_forward_run_clear_export_reports_clipped_and_mid_run_runs() {
    let bitmap = bitmap(62, vec![u32::MAX, 0x00FF_FFFF]);
    assert_eq!(
        rtl_find_next_forward_run_clear(&bitmap, 0),
        Some(run(56, 6)),
        "the exported clear run should be clipped to the declared bitmap size"
    );

    let mut bitmap = filled(64);
    bitmap.clear_bits(5, 4);
    let before_search = bitmap.buffer().to_vec();
    assert_eq!(
        rtl_find_next_forward_run_clear(&bitmap, 6),
        Some(run(6, 3)),
        "a search inside a clear run should report the remaining run"
    );
    assert_eq!(
        bitmap.buffer(),
        before_search.as_slice(),
        "finding a clear run should not mutate the bitmap"
    );
    assert_eq!(
        rtl_find_next_forward_run_clear(&filled(64), 0),
        None,
        "a bitmap without clear bits should return None"
    );
}

// RtlFindLastBackwardRunSet / RtlFindLastBackwardRunClear

#[test]
fn find_last_backward_run_set_is_stub_returning_none() {
    assert_eq!(
        filled(64).find_last_backward_run_set(63),
        None,
        "Wine's RtlFindLastBackwardRunSet is a stub that always reports no run"
    );
}

#[test]
fn rtl_find_last_backward_run_set_export_matches_wine_stub() {
    assert_eq!(
        rtl_find_last_backward_run_set(&filled(64), 63),
        None,
        "the exported operation should preserve Wine's always-empty stub"
    );
}

#[test]
fn find_last_backward_run_clear_is_stub_returning_none() {
    assert_eq!(
        zeroed(64).find_last_backward_run_clear(63),
        None,
        "Wine's RtlFindLastBackwardRunClear is a stub that always reports no run"
    );
}

#[test]
fn rtl_find_last_backward_run_clear_export_matches_wine_stub() {
    assert_eq!(
        rtl_find_last_backward_run_clear(&zeroed(64), 63),
        None,
        "the exported operation should preserve Wine's always-empty stub"
    );
}

// Errors and run values

#[test]
fn bitmap_error_buffer_too_small_display_names_both_counts() {
    let error = BitmapError::BufferTooSmall {
        required_words: 2,
        provided_words: 1,
    };
    assert_eq!(
        error.to_string(),
        "bitmap buffer holds 1 words but 2 are required",
        "the message should give the words provided and the words required"
    );
}

#[test]
fn bitmap_error_index_out_of_range_display_names_index_and_size() {
    let error = BitmapError::IndexOutOfRange {
        index: 64,
        size: 64,
    };
    assert_eq!(
        error.to_string(),
        "bit index 64 is outside a bitmap of 64 bits",
        "the message should give the index and the bitmap size"
    );
}

#[test]
fn bitmap_error_debug_names_variant() {
    let error = BitmapError::IndexOutOfRange {
        index: 64,
        size: 64,
    };
    assert!(
        format!("{error:?}").contains("IndexOutOfRange"),
        "Debug output should name the error variant"
    );
}

#[test]
fn rtl_bitmap_run_debug_shows_fields() {
    assert!(
        format!("{:?}", run(1, 2)).contains("starting_index: 1"),
        "Debug output should show the run's starting index"
    );
}
