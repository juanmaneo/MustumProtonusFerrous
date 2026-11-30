//! Replays of Wine's oracle rows. The oracle compiles the verbatim ranges of `dlls/concrt140/details.c`
//! in a sanitizer harness with `-fsanitize=address,undefined`, and reports no sanitizer
//! findings for these rows. Each test names the row (`O01` to `O41`) it reproduces, and the expected
//! values are the ones printed by that run.

use super::*;

/// Builds a segment table from a pattern: `N` is `Empty`, `M` is `AllocMarker`, `A` is `Allocated`.
pub(crate) fn table(pattern: &str) -> Vec<Segment> {
    pattern
        .chars()
        .map(|c| match c {
            'N' => Segment::Empty,
            'M' => Segment::AllocMarker,
            _ => Segment::Allocated,
        })
        .collect()
}

#[test]
fn oracle_o01() {
    assert_eq!(segment_index_of(0), 0);
}

#[test]
fn oracle_o02() {
    assert_eq!(segment_index_of(1), 0);
}

#[test]
fn oracle_o03() {
    assert_eq!(segment_index_of(3), 1);
}

#[test]
fn oracle_o04() {
    assert_eq!(segment_index_of(8), 3);
}

#[test]
fn oracle_o05() {
    assert_eq!(segment_index_of(0xffff_ffff), 31);
}

#[test]
fn oracle_o06() {
    assert_eq!(segment_index_of(0x1_0000_0000), 32);
}

#[test]
fn oracle_o07() {
    assert_eq!(segment_index_of(u64::MAX), 63);
}

#[test]
fn oracle_o08() {
    assert_eq!(queue_alloc_count(8), 32);
}

#[test]
fn oracle_o09() {
    assert_eq!(queue_alloc_count(9), 16);
}

#[test]
fn oracle_o10() {
    assert_eq!(queue_alloc_count(64), 4);
}

#[test]
fn oracle_o11() {
    assert_eq!(queue_alloc_count(65), 2);
}

#[test]
fn oracle_o12() {
    assert_eq!(queue_alloc_count(128), 2);
}

#[test]
fn oracle_o13() {
    assert_eq!(queue_alloc_count(129), 1);
}

#[test]
fn oracle_o14() {
    assert_eq!(queue_alloc_count(1000), 1);
}

#[test]
fn oracle_o15() {
    assert!(queue_is_empty(5, 5));
}

#[test]
fn oracle_o16() {
    assert_eq!(queue_size(10, 3), 18_446_744_073_709_551_609);
}

#[test]
fn oracle_o17() {
    assert_eq!(vector_capacity(&table("AAA"), true), 8);
}

#[test]
fn oracle_o18() {
    assert_eq!(vector_capacity(&table("ANA"), true), 2);
}

#[test]
fn oracle_o19() {
    assert_eq!(vector_capacity(&table("NAA"), true), 0);
}

#[test]
fn oracle_o20() {
    assert_eq!(vector_capacity(&table("AAM"), true), 4);
}

#[test]
fn oracle_o21() {
    assert_eq!(vector_capacity(&table("AAANAAAAAAA"), false), 8);
}

#[test]
fn oracle_o22() {
    assert_eq!(byte_reverse(0x01), 0x80);
}

#[test]
fn oracle_o23() {
    assert_eq!(byte_reverse(0x5a), 0x5a);
}

#[test]
fn oracle_o24() {
    assert_eq!(byte_reverse(0xff), 0xff);
}

#[test]
fn oracle_o25() {
    assert_eq!(queue_route(8), (0, 1));
}

#[test]
fn oracle_o26() {
    assert_eq!(queue_route(100), (4, 12));
}

#[test]
fn oracle_o27() {
    assert_eq!(queue_route(255), (7, 31));
}

#[test]
fn oracle_o28() {
    assert_eq!(queue_route(u64::MAX), (7, 2_305_843_009_213_693_951));
}

#[test]
fn oracle_o29() {
    // alloc_count 2, local id 1: same page, slot 1, last slot of the page.
    assert_eq!(queue_page_id(1, 2), 0);
    assert!(!queue_starts_page(1, 2));
    assert_eq!(queue_slot_mask(1, 2), 2);
    assert!(queue_ends_page(1, 2));
}

#[test]
fn oracle_o30() {
    // alloc_count 8, local id 7: page 0, slot 7 (mask bit 7), page end.
    assert_eq!(queue_page_id(7, 8), 0);
    assert!(!queue_starts_page(7, 8));
    assert_eq!(queue_slot_mask(7, 8), 128);
    assert!(queue_ends_page(7, 8));
}

#[test]
fn oracle_o31() {
    // alloc_count 16, local id 31: page 16, slot 15, page end.
    assert_eq!(queue_page_id(31, 16), 16);
    assert_eq!(queue_slot_mask(31, 16), 32_768);
    assert!(queue_ends_page(31, 16));
}

#[test]
fn oracle_o32() {
    // alloc_count 32, local id 31: page 0, slot 31, page end.
    assert_eq!(queue_page_id(31, 32), 0);
    assert_eq!(queue_slot_mask(31, 32), 1 << 31);
    assert!(queue_ends_page(31, 32));
}

#[test]
fn oracle_o33() {
    // alloc_count 4, local id 3: page 0, slot 3, page end.
    assert_eq!(queue_page_id(3, 4), 0);
    assert_eq!(queue_slot_mask(3, 4), 8);
    assert!(queue_ends_page(3, 4));
}

#[test]
fn oracle_o34() {
    // alloc_count 1: every local id starts and ends its own page, slot 0.
    assert_eq!(queue_page_id(12, 1), 12);
    assert!(queue_starts_page(12, 1));
    assert_eq!(queue_slot_mask(12, 1), 1);
    assert!(queue_ends_page(12, 1));
}

#[test]
fn oracle_o35() {
    // alloc_count 2, local id 2305843009213693951 (SIZE_MAX / 8): page id is local - 1, slot 1.
    let local = 2_305_843_009_213_693_951u64;
    assert_eq!(queue_page_id(local, 2), local - 1);
    assert!(!queue_starts_page(local, 2));
    assert_eq!(queue_slot_mask(local, 2), 2);
    assert!(queue_ends_page(local, 2));
}

#[test]
fn oracle_o36() {
    // alloc_count 32, local id 125: page 96, slot 29, not the page end.
    assert_eq!(queue_page_id(125, 32), 96);
    assert!(!queue_starts_page(125, 32));
    assert_eq!(queue_slot_mask(125, 32), 1 << 29);
    assert!(!queue_ends_page(125, 32));
}

#[test]
fn oracle_o37() {
    // alloc_count 8, local id 12: page 8, slot 4, not the page end.
    assert_eq!(queue_page_id(12, 8), 8);
    assert_eq!(queue_slot_mask(12, 8), 16);
    assert!(!queue_ends_page(12, 8));
}

#[test]
fn oracle_o38() {
    // alloc_count 16, local id 0: the first item allocates page 0.
    assert_eq!(queue_page_id(0, 16), 0);
    assert!(queue_starts_page(0, 16));
    assert_eq!(queue_slot_mask(0, 16), 1);
    assert!(!queue_ends_page(0, 16));
}

#[test]
fn oracle_o39() {
    // alloc_count 2, local id 0: page 0 starts, but the page holds 2 slots, so no end yet.
    assert!(queue_starts_page(0, 2));
    assert!(!queue_ends_page(0, 2));
}

#[test]
fn oracle_o40() {
    // alloc_count 4, local id 2305843009213693951 (SIZE_MAX / 8): page id is local - 3.
    let local = 2_305_843_009_213_693_951u64;
    assert_eq!(queue_page_id(local, 4), local - 3);
    assert_eq!(queue_slot_mask(local, 4), 8);
    assert!(queue_ends_page(local, 4));
}

#[test]
fn oracle_o41() {
    // alloc_count 8, local id 2305843009213693951 (SIZE_MAX / 8): page id is local - 7.
    let local = 2_305_843_009_213_693_951u64;
    assert_eq!(queue_page_id(local, 8), local - 7);
    assert_eq!(queue_slot_mask(local, 8), 128);
    assert!(queue_ends_page(local, 8));
}
