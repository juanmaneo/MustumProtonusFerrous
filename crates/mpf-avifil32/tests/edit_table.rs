//! Branch expectations from editstream.c FindStreamInTable, RemoveStream and fnCut.
use mpf_avifil32::{AviError, EditPart, EditTable};

#[test]
fn extracted_wine_cut_oracle_rows() {
    // Wine's FindStreamInTable, RemoveStream and fnCut were compiled verbatim with a minimal
    // stream/refcount shim under ASan/UBSan. Rows: start count cut_start cut_len, then parts;
    // after the separator: HRESULT length edit_count decompress count, then resulting parts.
    for row in include_str!("edit_oracle.txt").lines() {
        let (input, expected) = row.split_once(" | ").unwrap();
        let mut values = input.split_whitespace();
        let start = values.next().unwrap().parse::<u32>().unwrap();
        let count = values.next().unwrap().parse::<usize>().unwrap();
        let cut_start = values.next().unwrap().parse::<i32>().unwrap();
        let cut_len = values.next().unwrap().parse::<i32>().unwrap();
        let mut parts = Vec::new();
        for _ in 0..count {
            parts.push(part(
                values.next().unwrap().parse().unwrap(),
                values.next().unwrap().parse().unwrap(),
                values.next().unwrap().parse().unwrap(),
            ));
        }
        let mut table = EditTable::from_parts(start, parts);
        let hr = match table.cut(cut_start, cut_len) {
            Ok(()) => 0,
            Err(err) => u32::from(err),
        };
        let mut actual = format!(
            "{hr:08x} {} {} {} {}",
            table.length(),
            table.edit_count(),
            u8::from(table.needs_decompression()),
            table.parts().len()
        );
        for p in table.parts() {
            actual.push_str(&format!(" {} {} {}", p.stream, p.start, p.length));
        }
        assert_eq!(actual, expected, "{row}");
    }
}

fn part(stream: u8, start: u32, length: u32) -> EditPart<u8> {
    EditPart {
        stream,
        start,
        length,
    }
}

#[test]
fn lookup_translates_positions_and_allows_only_the_exact_end_for_find_sample() {
    let table = EditTable::from_parts(10, vec![part(1, 100, 3), part(2, 40, 2)]);
    assert_eq!(table.length(), 5);
    for (pos, index, stream, sample) in [
        (10, 0, 1, 100),
        (12, 0, 1, 102),
        (13, 1, 2, 40),
        (14, 1, 2, 41),
    ] {
        let found = table.find(pos, false).unwrap();
        assert_eq!(
            (found.index, found.stream, found.position),
            (index, stream, sample)
        );
    }
    assert_eq!(table.find(9, true), Err(AviError::BadParam));
    assert_eq!(table.find(15, false), Err(AviError::BadParam));
    assert_eq!(table.find(15, true).unwrap().position, 42);
    assert_eq!(table.find(16, true), Err(AviError::BadParam));
    assert_eq!(
        EditTable::<u8>::from_parts(0, vec![]).find(0, true),
        Err(AviError::BadParam)
    );
}

#[test]
fn cut_front_marks_decompression_but_does_not_move_the_edit_stream_start() {
    let mut table = EditTable::new(1, 10, 20);
    assert_eq!(table.cut(10, 3), Ok(()));
    assert_eq!(table.parts(), &[part(1, 13, 17)]);
    assert_eq!(table.start(), 10);
    assert_eq!(table.length(), 17);
    assert_eq!(table.edit_count(), 1);
    assert!(table.needs_decompression());
    assert_eq!(table.find(10, false).unwrap().position, 13);
}

#[test]
fn middle_cut_splits_and_tail_cut_truncates_without_setting_decompression() {
    let mut table = EditTable::new(1, 0, 10);
    assert_eq!(table.cut(3, 2), Ok(()));
    assert_eq!(table.parts(), &[part(1, 0, 3), part(1, 5, 5)]);
    assert_eq!(table.length(), 8);
    assert!(!table.needs_decompression());
    assert_eq!(table.cut(6, 2), Ok(()));
    assert_eq!(table.parts(), &[part(1, 0, 3), part(1, 5, 3)]);
    assert_eq!(table.length(), 6);
    assert_eq!(table.edit_count(), 2);
}

#[test]
fn whole_part_removal_merges_contiguous_same_stream_neighbors_but_keeps_wines_stale_length() {
    let mut table = EditTable::from_parts(
        0,
        vec![
            part(1, 100, 3),
            part(2, 50, 2),
            part(1, 103, 4),
            part(1, 107, 1),
        ],
    );
    assert_eq!(table.cut(3, 2), Ok(()));
    assert_eq!(table.parts(), &[part(1, 100, 8)]);
    assert_eq!(table.length(), 10); // Wine never subtracts whole removed parts.
    assert_eq!(table.find(8, false), Err(AviError::BadParam));
    assert_eq!(table.find(8, true).unwrap().position, 108);
    assert!(!table.needs_decompression());
}

#[test]
fn removal_does_not_merge_noncontiguous_or_different_streams() {
    for last in [part(1, 104, 4), part(3, 103, 4)] {
        let mut table =
            EditTable::from_parts(0, vec![part(1, 100, 3), part(2, 50, 2), last.clone()]);
        table.cut(3, 2).unwrap();
        assert_eq!(table.parts(), &[part(1, 100, 3), last]);
    }
}

#[test]
fn cross_part_cut_and_failure_keep_partial_mutations() {
    let mut table = EditTable::from_parts(0, vec![part(1, 100, 5), part(2, 40, 4)]);
    assert_eq!(table.cut(3, 4), Ok(()));
    assert_eq!(table.parts(), &[part(1, 100, 3), part(2, 42, 2)]);
    assert_eq!(table.length(), 5);
    assert!(table.needs_decompression());
    assert_eq!(table.cut(1, 20), Err(AviError::BadParam));
    assert_eq!(table.parts(), &[part(1, 100, 1)]);
    assert_eq!(table.length(), 3); // Partial tail decrement, whole part not decremented.
    assert_eq!(table.edit_count(), 1); // Failed operations don't increment it.
}

#[test]
fn zero_length_cut_counts_as_edit_and_negative_length_is_an_unsigned_count() {
    let mut table = EditTable::new(1, 0, 10);
    assert_eq!(table.cut(-1, 0), Err(AviError::BadParam));
    assert_eq!(table.cut(100, 0), Ok(()));
    assert_eq!(table.edit_count(), 1);
    assert_eq!(table.cut(0, -1), Err(AviError::BadParam));
    assert!(table.parts().is_empty());
    assert_eq!(table.length(), 10);
    assert_eq!(table.edit_count(), 1);
}

#[test]
fn wrapped_source_end_can_delete_more_than_requested_without_panicking() {
    // Extracted Wine fnCut under ASan/UBSan: 8004406a 1 0 0 1 1 4294967293 1.
    let mut table = EditTable::from_parts(0, vec![part(1, u32::MAX - 2, 5)]);
    assert_eq!(table.cut(1, 1), Err(AviError::BadParam));
    assert_eq!(table.parts(), &[part(1, u32::MAX - 2, 1)]);
    assert_eq!(table.length(), 1);
    assert_eq!(table.edit_count(), 0);
    assert!(!table.needs_decompression());
}

#[test]
fn lookup_uses_wrapping_dword_source_positions_and_skips_zero_length_parts() {
    let table = EditTable::from_parts(0, vec![part(1, 0, 0), part(2, u32::MAX, 3)]);
    assert_eq!(table.find(1, false).unwrap().position, 0);
    assert_eq!(table.find(3, true).unwrap().position, 2);
}
