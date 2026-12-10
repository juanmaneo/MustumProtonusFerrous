//! Integration tests for `mpf_ntdll::image::ldr_process_relocation_block`.
//!
//! Tests named `test_ldr_process_relocation_block_*` port one block of Wine's
//! `test_LdrProcessRelocationBlock` in `dlls/ntdll/tests/rtl.c`. Tests named
//! `ours_*` check behaviour that the Wine test does not reach. Each test passes
//! a byte slice in place of the page, so no image is mapped.
//!
//! # Skipped Wine cases
//!
//! - None. All three blocks of `test_LdrProcessRelocationBlock`, lines 815-839,
//!   are ported.
//!
//! # Deviations from Wine
//!
//! - `IMAGE_REL_BASED_THUMB_MOV32` (type 7) is an error. Wine applies it only in
//!   its 32-bit ARM build, and its 64-bit build has no case for it.
//! - Every write is checked against the page slice. Wine writes at
//!   `page + offset` without a check.
//! - A `count` larger than the entries supplied is an error. Wine would read
//!   past the end of the table.
//! - An unknown type is an error instead of Wine's `NULL` return. Entries before
//!   the failing one stay applied, as in Wine.
//! - The next-block pointer is the remaining slice of `relocs`, not a raw
//!   pointer.

use mpf_ntdll::image::{ldr_process_relocation_block, RelocationError};

const IMAGE_REL_BASED_ABSOLUTE: u16 = 0;
const IMAGE_REL_BASED_HIGH: u16 = 1;
const IMAGE_REL_BASED_LOW: u16 = 2;
const IMAGE_REL_BASED_HIGHLOW: u16 = 3;
const IMAGE_REL_BASED_THUMB_MOV32: u16 = 7;
const IMAGE_REL_BASED_DIR64: u16 = 10;

/// Packs an entry with the type in bits 12 to 15 and the page offset in bits 0 to 11.
fn entry(kind: u16, offset: u16) -> u16 {
    (kind << 12) | offset
}

/// Port of Wine's `test_LdrProcessRelocationBlock` HIGHLOW block, lines 822-826.
#[test]
fn test_ldr_process_relocation_block_highlow() {
    let mut page = 0x0005_0005_u32.to_le_bytes();
    let relocs = [entry(IMAGE_REL_BASED_HIGHLOW, 0)];

    let next_block = ldr_process_relocation_block(&mut page, 1, &relocs, 0x0050_0050)
        .expect("a HIGHLOW entry at offset 0 of a 4-byte page should apply");

    assert!(
        next_block.is_empty(),
        "the next block should start just past the one entry"
    );
    assert_eq!(
        u32::from_le_bytes(page),
        0x0055_0055,
        "HIGHLOW should add the whole 32-bit delta to the word at offset 0"
    );
}

/// Port of Wine's `test_LdrProcessRelocationBlock` HIGH block, lines 828-832.
#[test]
fn test_ldr_process_relocation_block_high() {
    let mut page = 0x0505_u16.to_le_bytes();
    let relocs = [entry(IMAGE_REL_BASED_HIGH, 0)];

    let next_block = ldr_process_relocation_block(&mut page, 1, &relocs, 0x0050_0060)
        .expect("a HIGH entry at offset 0 of a 2-byte page should apply");

    assert!(
        next_block.is_empty(),
        "the next block should start just past the one entry"
    );
    assert_eq!(
        u16::from_le_bytes(page),
        0x0555,
        "HIGH should add the high half of the delta, 0x0050, to the word"
    );
}

/// Port of Wine's `test_LdrProcessRelocationBlock` LOW block, lines 834-838.
#[test]
fn test_ldr_process_relocation_block_low() {
    let mut page = 0x0505_u16.to_le_bytes();
    let relocs = [entry(IMAGE_REL_BASED_LOW, 0)];

    let next_block = ldr_process_relocation_block(&mut page, 1, &relocs, 0x0050_0060)
        .expect("a LOW entry at offset 0 of a 2-byte page should apply");

    assert!(
        next_block.is_empty(),
        "the next block should start just past the one entry"
    );
    assert_eq!(
        u16::from_le_bytes(page),
        0x0565,
        "LOW should add the low half of the delta, 0x0060, to the word"
    );
}

#[test]
fn ours_ldr_process_relocation_block_dir64_adds_the_full_delta() {
    let mut page = 0x0000_0001_FFFF_FFFF_u64.to_le_bytes();
    let relocs = [entry(IMAGE_REL_BASED_DIR64, 0)];

    ldr_process_relocation_block(&mut page, 1, &relocs, 1)
        .expect("a DIR64 entry at offset 0 of an 8-byte page should apply");

    assert_eq!(
        u64::from_le_bytes(page),
        0x0000_0002_0000_0000,
        "DIR64 should add all 64 bits of the delta, so the carry reaches the upper dword"
    );
}

#[test]
fn ours_ldr_process_relocation_block_highlow_wraps_inside_its_dword() {
    let mut page: [u8; 8] = [0xFF, 0xFF, 0xFF, 0xFF, 0, 0, 0, 0];
    let relocs = [entry(IMAGE_REL_BASED_HIGHLOW, 0)];

    ldr_process_relocation_block(&mut page, 1, &relocs, 1)
        .expect("a HIGHLOW entry at offset 0 of an 8-byte page should apply");

    assert_eq!(
        page, [0_u8; 8],
        "HIGHLOW should wrap at 32 bits, so no carry reaches the next dword"
    );
}

#[test]
fn ours_ldr_process_relocation_block_high_wraps_inside_its_word() {
    let mut page: [u8; 4] = [0xFF, 0xFF, 0, 0];
    let relocs = [entry(IMAGE_REL_BASED_HIGH, 0)];

    ldr_process_relocation_block(&mut page, 1, &relocs, 0x0001_0000)
        .expect("a HIGH entry at offset 0 of a 4-byte page should apply");

    assert_eq!(
        page, [0_u8; 4],
        "HIGH should wrap at 16 bits, so no carry reaches the next word"
    );
}

#[test]
fn ours_ldr_process_relocation_block_high_uses_bits_16_to_31_of_delta() {
    let mut page = 0x0000_u16.to_le_bytes();
    let relocs = [entry(IMAGE_REL_BASED_HIGH, 0)];

    ldr_process_relocation_block(&mut page, 1, &relocs, 0x0001_0050_0060)
        .expect("a HIGH entry at offset 0 of a 2-byte page should apply");

    assert_eq!(
        u16::from_le_bytes(page),
        0x0050,
        "HIGH should add only bits 16 to 31 of the delta, not bits 32 to 47"
    );
}

#[test]
fn ours_ldr_process_relocation_block_low_uses_bits_0_to_15_of_delta() {
    let mut page = 0x0000_u16.to_le_bytes();
    let relocs = [entry(IMAGE_REL_BASED_LOW, 0)];

    ldr_process_relocation_block(&mut page, 1, &relocs, 0x1234_5678)
        .expect("a LOW entry at offset 0 of a 2-byte page should apply");

    assert_eq!(
        u16::from_le_bytes(page),
        0x5678,
        "LOW should add only bits 0 to 15 of the delta, not bits 16 to 31"
    );
}

#[test]
fn ours_ldr_process_relocation_block_highlow_uses_bits_0_to_31_of_delta() {
    let mut page = 0_u32.to_le_bytes();
    let relocs = [entry(IMAGE_REL_BASED_HIGHLOW, 0)];

    ldr_process_relocation_block(&mut page, 1, &relocs, 0x0001_0000_0010)
        .expect("a HIGHLOW entry at offset 0 of a 4-byte page should apply");

    assert_eq!(
        u32::from_le_bytes(page),
        0x0000_0010,
        "HIGHLOW should add only bits 0 to 31 of the delta, not bits 32 to 63"
    );
}

#[test]
fn ours_ldr_process_relocation_block_applies_a_negative_delta_by_wrapping() {
    let mut page = 0x0000_0010_u32.to_le_bytes();
    let relocs = [entry(IMAGE_REL_BASED_HIGHLOW, 0)];

    ldr_process_relocation_block(&mut page, 1, &relocs, -1)
        .expect("a HIGHLOW entry at offset 0 of a 4-byte page should apply");

    assert_eq!(
        u32::from_le_bytes(page),
        0x0000_000F,
        "a delta of -1 should subtract 1 from the word"
    );
}

#[test]
fn ours_ldr_process_relocation_block_absolute_entries_change_nothing() {
    let mut page: [u8; 4] = [1, 2, 3, 4];
    let relocs = [entry(IMAGE_REL_BASED_ABSOLUTE, 0xFFF)];

    let next_block = ldr_process_relocation_block(&mut page, 1, &relocs, 0x1000)
        .expect("an ABSOLUTE entry should not be checked against the page");

    assert!(
        next_block.is_empty(),
        "the ABSOLUTE entry should be consumed"
    );
    assert_eq!(
        page,
        [1, 2, 3, 4],
        "ABSOLUTE is padding and should leave the page unchanged"
    );
}

#[test]
fn ours_ldr_process_relocation_block_patches_at_the_entry_offset() {
    let mut page = [0_u8; 8];
    let relocs = [entry(IMAGE_REL_BASED_HIGHLOW, 4)];

    ldr_process_relocation_block(&mut page, 1, &relocs, 7)
        .expect("a HIGHLOW entry at offset 4 of an 8-byte page should apply");

    assert_eq!(
        page,
        [0, 0, 0, 0, 7, 0, 0, 0],
        "the entry offset should select the bytes that are patched"
    );
}

#[test]
fn ours_ldr_process_relocation_block_applies_count_entries_and_returns_the_rest() {
    let mut page = [0_u8; 8];
    let relocs = [
        entry(IMAGE_REL_BASED_HIGHLOW, 0),
        entry(IMAGE_REL_BASED_HIGHLOW, 4),
    ];

    let next_block = ldr_process_relocation_block(&mut page, 1, &relocs, 1)
        .expect("the first HIGHLOW entry should apply");

    assert_eq!(
        next_block,
        &relocs[1..],
        "the returned slice should start at the first entry that was not consumed"
    );
    assert_eq!(
        page,
        [1, 0, 0, 0, 0, 0, 0, 0],
        "only the first of the two entries should apply"
    );
}

#[test]
fn ours_ldr_process_relocation_block_zero_count_returns_every_entry() {
    let mut page = [0_u8; 4];
    let relocs = [entry(IMAGE_REL_BASED_HIGHLOW, 0)];

    let next_block = ldr_process_relocation_block(&mut page, 0, &relocs, 1)
        .expect("a zero count should consume no entries");

    assert_eq!(
        next_block,
        &relocs[..],
        "a zero count should return the whole table"
    );
    assert_eq!(
        page, [0_u8; 4],
        "a zero count should leave the page unchanged"
    );
}

#[test]
fn ours_ldr_process_relocation_block_rejects_a_count_beyond_the_entries() {
    let mut page = [0_u8; 4];
    let relocs = [entry(IMAGE_REL_BASED_HIGHLOW, 0)];

    let result = ldr_process_relocation_block(&mut page, 2, &relocs, 1);

    assert_eq!(
        result,
        Err(RelocationError::CountExceedsEntries {
            count: 2,
            entries: 1,
        }),
        "a count larger than the table should be rejected"
    );
    assert_eq!(
        page, [0_u8; 4],
        "the count should be checked before any entry is applied"
    );
}

#[test]
fn ours_ldr_process_relocation_block_rejects_thumb_mov32() {
    let mut page = [0_u8; 4];
    let relocs = [
        entry(IMAGE_REL_BASED_HIGHLOW, 0),
        entry(IMAGE_REL_BASED_THUMB_MOV32, 0),
    ];

    let result = ldr_process_relocation_block(&mut page, 2, &relocs, 1);

    assert_eq!(
        result,
        Err(RelocationError::UnsupportedType {
            entry_index: 1,
            kind: IMAGE_REL_BASED_THUMB_MOV32,
        }),
        "THUMB_MOV32 should be rejected as an unsupported type at its entry index"
    );
}

#[test]
fn ours_ldr_process_relocation_block_keeps_entries_applied_before_an_error() {
    let mut page = [0_u8; 4];
    let relocs = [
        entry(IMAGE_REL_BASED_HIGHLOW, 0),
        entry(IMAGE_REL_BASED_THUMB_MOV32, 0),
    ];

    let result = ldr_process_relocation_block(&mut page, 2, &relocs, 1);

    assert!(
        matches!(result, Err(RelocationError::UnsupportedType { .. })),
        "the THUMB_MOV32 entry should stop the block with an error"
    );
    assert_eq!(
        page,
        [1, 0, 0, 0],
        "the HIGHLOW entry before the failing one should stay applied, as in Wine"
    );
}

#[test]
fn ours_ldr_process_relocation_block_rejects_a_write_past_the_page_end() {
    let mut page = [0_u8; 4];
    let relocs = [entry(IMAGE_REL_BASED_HIGHLOW, 1)];

    let result = ldr_process_relocation_block(&mut page, 1, &relocs, 1);

    assert_eq!(
        result,
        Err(RelocationError::OffsetOutOfPage {
            entry_index: 0,
            offset: 1,
            width: 4,
            page_len: 4,
        }),
        "a 4-byte write at offset 1 should not fit in a 4-byte page"
    );
    assert_eq!(
        page, [0_u8; 4],
        "a rejected write should leave the page unchanged"
    );
}

#[test]
fn ours_ldr_process_relocation_block_rejects_an_offset_beyond_the_page() {
    let mut page = [0_u8; 2];
    let relocs = [entry(IMAGE_REL_BASED_HIGH, 0xFFF)];

    let result = ldr_process_relocation_block(&mut page, 1, &relocs, 1);

    assert_eq!(
        result,
        Err(RelocationError::OffsetOutOfPage {
            entry_index: 0,
            offset: 0xFFF,
            width: 2,
            page_len: 2,
        }),
        "an offset past the end of a 2-byte page should be rejected"
    );
}

#[test]
fn ours_ldr_process_relocation_block_accepts_a_write_that_ends_at_the_page_end() {
    let mut page = [0_u8; 3];
    let relocs = [entry(IMAGE_REL_BASED_HIGH, 1)];

    ldr_process_relocation_block(&mut page, 1, &relocs, 0x0001_0000)
        .expect("a 2-byte write that ends exactly at the page end should apply");

    assert_eq!(
        page,
        [0, 1, 0],
        "HIGH should patch the last two bytes of the page"
    );
}

#[test]
fn ours_relocation_error_display_names_the_count_and_the_entries() {
    let error = RelocationError::CountExceedsEntries {
        count: 2,
        entries: 1,
    };

    assert_eq!(
        error.to_string(),
        "relocation count 2 exceeds the 1 entries supplied",
        "the message should give both the requested count and the supplied entries"
    );
}

#[test]
fn ours_relocation_error_display_names_the_entry_and_its_type() {
    let error = RelocationError::UnsupportedType {
        entry_index: 1,
        kind: 7,
    };

    assert_eq!(
        error.to_string(),
        "relocation entry 1 has unsupported type 7",
        "the message should give the entry index and its type"
    );
}

#[test]
fn ours_relocation_error_display_names_the_offset_width_and_page_length() {
    let error = RelocationError::OffsetOutOfPage {
        entry_index: 0,
        offset: 0xFFE,
        width: 4,
        page_len: 4096,
    };

    assert_eq!(
        error.to_string(),
        "relocation entry 0 writes 4 bytes at page offset 0xffe, past the 4096-byte page",
        "the message should give the write's offset, its width, and the page length"
    );
}
