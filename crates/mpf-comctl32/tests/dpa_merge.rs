use std::cmp::Ordering;

use mpf_comctl32::{
    dpa_create, dpa_get_ptr, dpa_insert_ptr, dpa_merge, Dpa, MergeOp, DPAM_INTERSECT, DPAM_SORTED,
    DPAM_UNION,
};

type Log = Vec<(MergeOp, usize, usize)>;

fn dpa_of(items: &[usize]) -> Box<Dpa> {
    let mut dpa = dpa_create(8, &mut |_| true).expect("DPA header allocation succeeds");
    for (index, &item) in items.iter().enumerate() {
        let index = i32::try_from(index).expect("test index fits in i32");
        let used = dpa_insert_ptr(Some(dpa.as_mut()), index, item, &mut |_| true);
        assert_eq!(used, index, "inserting at the end returns the index");
    }
    dpa
}

fn items_of(dpa: &Dpa) -> Vec<usize> {
    (0..dpa.item_count)
        .map(|index| dpa_get_ptr(Some(dpa), index as isize))
        .collect()
}

fn by_value(a: usize, b: usize) -> i32 {
    match a.cmp(&b) {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

/// Records each merge callback and returns its first argument, as the test
/// callbacks in Wine's `dlls/comctl32/tests/dpa.c` do.
fn recorder(log: &mut Log) -> impl FnMut(MergeOp, usize, usize) -> usize + '_ {
    move |op: MergeOp, p1: usize, p2: usize| {
        log.push((op, p1, p2));
        p1
    }
}

#[test]
fn union_of_sorted_arrays_inserts_missing_items_in_order() {
    let mut dpa1 = dpa_of(&[1, 3, 5]);
    let mut dpa2 = dpa_of(&[2, 4, 6]);
    let mut log = Log::new();

    let ok = dpa_merge(
        Some(dpa1.as_mut()),
        Some(dpa2.as_mut()),
        DPAM_UNION | DPAM_SORTED,
        &mut by_value,
        &mut recorder(&mut log),
        &mut |_| true,
    );

    assert!(ok, "union of two valid arrays succeeds");
    assert_eq!(items_of(&dpa1), vec![1, 2, 3, 4, 5, 6]);
    assert_eq!(
        items_of(&dpa2),
        vec![2, 4, 6],
        "second array is left unchanged"
    );
    assert_eq!(
        log,
        vec![
            (MergeOp::Insert, 6, 0),
            (MergeOp::Insert, 4, 0),
            (MergeOp::Insert, 2, 0),
        ],
        "each item only in the second array is inserted once, from the top down"
    );
}

#[test]
fn union_without_sorted_flag_sorts_both_arrays_first() {
    let mut dpa1 = dpa_of(&[5, 1, 3]);
    let mut dpa2 = dpa_of(&[6, 2, 4]);
    let mut log = Log::new();

    let ok = dpa_merge(
        Some(dpa1.as_mut()),
        Some(dpa2.as_mut()),
        DPAM_UNION,
        &mut by_value,
        &mut recorder(&mut log),
        &mut |_| true,
    );

    assert!(ok, "union of unsorted arrays succeeds");
    assert_eq!(items_of(&dpa1), vec![1, 2, 3, 4, 5, 6]);
    assert_eq!(
        items_of(&dpa2),
        vec![2, 4, 6],
        "second array is sorted in place"
    );
    assert_eq!(
        log.len(),
        3,
        "three items are inserted into the first array"
    );
}

#[test]
fn union_into_empty_array_inserts_every_item_in_order() {
    let mut dpa1 = dpa_of(&[]);
    let mut dpa2 = dpa_of(&[1, 2, 3]);
    let mut log = Log::new();

    let ok = dpa_merge(
        Some(dpa1.as_mut()),
        Some(dpa2.as_mut()),
        DPAM_UNION | DPAM_SORTED,
        &mut by_value,
        &mut recorder(&mut log),
        &mut |_| true,
    );

    assert!(ok, "union into an empty array succeeds");
    assert_eq!(
        items_of(&dpa1),
        vec![1, 2, 3],
        "all items are inserted in ascending order"
    );
    assert_eq!(log.len(), 3, "one insert callback per item");
}

#[test]
fn intersect_keeps_common_items_and_deletes_the_rest() {
    let mut dpa1 = dpa_of(&[1, 2, 3, 4, 5, 6]);
    let mut dpa2 = dpa_of(&[1, 3, 5]);
    let mut log = Log::new();

    let ok = dpa_merge(
        Some(dpa1.as_mut()),
        Some(dpa2.as_mut()),
        DPAM_INTERSECT | DPAM_SORTED,
        &mut by_value,
        &mut recorder(&mut log),
        &mut |_| true,
    );

    assert!(ok, "intersection succeeds");
    assert_eq!(
        items_of(&dpa1),
        vec![1, 3, 5],
        "only items present in both arrays remain"
    );
    let deletes: Vec<usize> = log
        .iter()
        .filter(|(op, _, _)| *op == MergeOp::Delete)
        .map(|&(_, p1, _)| p1)
        .collect();
    assert_eq!(
        deletes,
        vec![6, 4, 2],
        "deleted items are reported from the top down"
    );
}

#[test]
fn intersect_stops_once_second_array_is_exhausted() {
    let mut dpa1 = dpa_of(&[1, 2, 3]);
    let mut dpa2 = dpa_of(&[3]);
    let mut log = Log::new();

    let ok = dpa_merge(
        Some(dpa1.as_mut()),
        Some(dpa2.as_mut()),
        DPAM_INTERSECT | DPAM_SORTED,
        &mut by_value,
        &mut recorder(&mut log),
        &mut |_| true,
    );

    assert!(ok, "intersection succeeds");
    assert_eq!(
        items_of(&dpa1),
        vec![1, 2, 3],
        "Wine stops once the second array is exhausted, so items below the last match are kept"
    );
    assert_eq!(
        log,
        vec![(MergeOp::Merge, 3, 3)],
        "only the one match is merged"
    );
}

#[test]
fn empty_second_array_leaves_first_untouched_and_calls_nothing() {
    let mut dpa1 = dpa_of(&[1, 2]);
    let mut dpa2 = dpa_of(&[]);
    let mut log = Log::new();

    let ok = dpa_merge(
        Some(dpa1.as_mut()),
        Some(dpa2.as_mut()),
        DPAM_UNION | DPAM_INTERSECT,
        &mut by_value,
        &mut recorder(&mut log),
        &mut |_| true,
    );

    assert!(ok, "an empty second array is a successful no-op");
    assert_eq!(items_of(&dpa1), vec![1, 2]);
    assert!(
        log.is_empty(),
        "no merge callbacks for an empty second array"
    );
}

#[test]
fn null_first_handle_returns_false_without_callbacks() {
    let mut dpa2 = dpa_of(&[1]);
    let mut log = Log::new();

    let ok = dpa_merge(
        None,
        Some(dpa2.as_mut()),
        DPAM_UNION,
        &mut by_value,
        &mut recorder(&mut log),
        &mut |_| true,
    );

    assert!(!ok, "a NULL first handle must return false");
    assert!(log.is_empty(), "no callbacks run for a NULL handle");
}

#[test]
fn null_second_handle_returns_false_without_callbacks() {
    let mut dpa1 = dpa_of(&[1]);
    let mut log = Log::new();

    let ok = dpa_merge(
        Some(dpa1.as_mut()),
        None,
        DPAM_UNION,
        &mut by_value,
        &mut recorder(&mut log),
        &mut |_| true,
    );

    assert!(!ok, "a NULL second handle must return false");
    assert!(log.is_empty(), "no callbacks run for a NULL handle");
}

#[test]
fn null_result_from_merge_callback_fails_the_merge() {
    let mut dpa1 = dpa_of(&[1, 2]);
    let mut dpa2 = dpa_of(&[2]);

    let ok = dpa_merge(
        Some(dpa1.as_mut()),
        Some(dpa2.as_mut()),
        DPAM_SORTED,
        &mut by_value,
        &mut |_, _, _| 0,
        &mut |_| true,
    );

    assert!(
        !ok,
        "a NULL result from the merge callback for a match must return false"
    );
}

#[test]
fn null_result_from_insert_callback_fails_the_merge() {
    let mut dpa1 = dpa_of(&[2]);
    let mut dpa2 = dpa_of(&[1]);

    let ok = dpa_merge(
        Some(dpa1.as_mut()),
        Some(dpa2.as_mut()),
        DPAM_UNION | DPAM_SORTED,
        &mut by_value,
        &mut |_, _, _| 0,
        &mut |_| true,
    );

    assert!(
        !ok,
        "a NULL result from the merge callback for an insert must return false"
    );
}

#[test]
fn failed_insert_allocation_is_ignored_and_the_item_is_dropped() {
    let items: Vec<usize> = (1..=16).collect();
    let mut dpa1 = dpa_of(&items);
    let mut dpa2 = dpa_of(&[100]);
    let mut log = Log::new();

    let ok = dpa_merge(
        Some(dpa1.as_mut()),
        Some(dpa2.as_mut()),
        DPAM_UNION | DPAM_SORTED,
        &mut by_value,
        &mut recorder(&mut log),
        &mut |_| false,
    );

    assert!(
        ok,
        "Wine ignores the DPA_InsertPtr result, so the merge still returns TRUE"
    );
    assert_eq!(
        items_of(&dpa1),
        items,
        "the item that could not be inserted is not stored"
    );
    assert_eq!(
        log,
        vec![(MergeOp::Insert, 100, 0)],
        "the insert callback still ran once"
    );
}

#[test]
fn failed_shrink_during_intersect_reports_null_for_each_removed_item() {
    let mut dpa1 = dpa_of(&[1, 2, 3, 4, 5, 6, 7, 8, 9]);
    let mut dpa2 = dpa_of(&[5]);
    let mut log = Log::new();

    let ok = dpa_merge(
        Some(dpa1.as_mut()),
        Some(dpa2.as_mut()),
        DPAM_INTERSECT | DPAM_SORTED,
        &mut by_value,
        &mut recorder(&mut log),
        &mut |_| false,
    );

    assert!(ok, "a failed shrink during delete does not fail the merge");
    let deletes: Vec<(MergeOp, usize, usize)> = log
        .iter()
        .filter(|(op, _, _)| *op == MergeOp::Delete)
        .copied()
        .collect();
    assert_eq!(
        deletes,
        vec![(MergeOp::Delete, 0, 0); 4],
        "DPA_DeletePtr returns NULL when its shrink fails, so the callback receives NULL"
    );
    assert_eq!(
        items_of(&dpa1),
        vec![1, 2, 3, 4, 5],
        "removed items are still removed"
    );
}
