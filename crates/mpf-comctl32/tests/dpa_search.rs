use std::cmp::Ordering;

use mpf_comctl32::{
    dpa_create, dpa_get_ptr, dpa_insert_ptr, dpa_search, Dpa, DPAS_INSERTAFTER, DPAS_INSERTBEFORE,
    DPAS_SORTED,
};

fn dpa_of(items: &[usize]) -> Box<Dpa> {
    let mut dpa = dpa_create(8, &mut |_| true).expect("DPA allocation succeeds");
    for (index, &item) in items.iter().enumerate() {
        let index = i32::try_from(index).expect("test index fits in i32");
        assert_eq!(
            dpa_insert_ptr(Some(dpa.as_mut()), index, item, &mut |_| true),
            index
        );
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

#[test]
fn sorted_search_finds_match_and_ignores_start() {
    let dpa = dpa_of(&[10, 20, 30, 40]);
    let mut calls = Vec::new();

    let index = dpa_search(
        Some(&dpa),
        30,
        99,
        &mut |find, item| {
            calls.push((find, item));
            by_value(find, item)
        },
        DPAS_SORTED,
    );

    assert_eq!(index, 2);
    assert_eq!(calls, vec![(30, 20), (30, 30)]);
}

#[test]
fn sorted_insert_flags_both_return_the_same_lower_bound_on_a_miss() {
    let dpa = dpa_of(&[10, 20, 30, 40]);

    for (find, expected) in [(5, 0), (25, 2), (50, 4)] {
        assert_eq!(
            dpa_search(
                Some(&dpa),
                find,
                3,
                &mut by_value,
                DPAS_SORTED | DPAS_INSERTBEFORE,
            ),
            expected,
            "INSERTBEFORE lower bound for {find}"
        );
        assert_eq!(
            dpa_search(
                Some(&dpa),
                find,
                -1,
                &mut by_value,
                DPAS_SORTED | DPAS_INSERTAFTER,
            ),
            expected,
            "INSERTAFTER lower bound for {find}"
        );
        assert_eq!(
            dpa_search(
                Some(&dpa),
                find,
                2,
                &mut by_value,
                DPAS_SORTED | DPAS_INSERTBEFORE | DPAS_INSERTAFTER,
            ),
            expected,
            "combined insertion flags lower bound for {find}"
        );
    }

    assert_eq!(
        items_of(&dpa),
        vec![10, 20, 30, 40],
        "search reports an insertion index but does not insert"
    );
}

#[test]
fn sorted_exact_match_wins_over_insertion_flags_and_duplicates_use_binary_midpoint() {
    let dpa = dpa_of(&[1, 2, 2, 2, 3]);

    for flags in [
        DPAS_SORTED,
        DPAS_SORTED | DPAS_INSERTBEFORE,
        DPAS_SORTED | DPAS_INSERTAFTER,
    ] {
        assert_eq!(dpa_search(Some(&dpa), 2, 4, &mut by_value, flags), 2);
    }
}

#[test]
fn insertion_flags_without_sorted_mode_do_not_insert_or_change_linear_search() {
    let dpa = dpa_of(&[5, 2, 8]);
    let mut calls = Vec::new();

    let found = dpa_search(
        Some(&dpa),
        8,
        1,
        &mut |find, item| {
            calls.push((find, item));
            by_value(find, item)
        },
        DPAS_INSERTBEFORE | DPAS_INSERTAFTER,
    );
    assert_eq!(found, 2);
    assert_eq!(calls, vec![(8, 2), (8, 8)]);

    assert_eq!(
        dpa_search(
            Some(&dpa),
            7,
            0,
            &mut by_value,
            DPAS_INSERTBEFORE | DPAS_INSERTAFTER,
        ),
        -1,
        "insertion flags have no insertion effect in linear mode"
    );
    assert_eq!(items_of(&dpa), vec![5, 2, 8]);
}

#[test]
fn linear_search_starts_at_minus_one_as_zero_and_compares_find_first() {
    let dpa = dpa_of(&[5, 2, 8]);
    let mut calls = Vec::new();

    let index = dpa_search(
        Some(&dpa),
        8,
        -1,
        &mut |find, item| {
            calls.push((find, item));
            by_value(find, item)
        },
        0,
    );

    assert_eq!(index, 2);
    assert_eq!(calls, vec![(8, 5), (8, 2), (8, 8)]);
}

#[test]
fn linear_search_at_or_after_end_does_not_compare() {
    let dpa = dpa_of(&[5, 2, 8]);
    let mut calls = Vec::new();
    let index = dpa_search(
        Some(&dpa),
        8,
        3,
        &mut |find, item| {
            calls.push((find, item));
            by_value(find, item)
        },
        0,
    );

    assert_eq!(index, -1);
    assert!(calls.is_empty());
}

#[test]
fn starts_below_minus_one_are_rejected_without_comparing() {
    let dpa = dpa_of(&[5, 2, 8]);
    let mut called = false;
    let index = dpa_search(
        Some(&dpa),
        5,
        -2,
        &mut |_, _| {
            called = true;
            0
        },
        0,
    );

    assert_eq!(index, -1);
    assert!(!called, "negative pointer arithmetic is not emulated");
}

#[test]
fn null_handle_and_null_find_return_minus_one_without_comparing() {
    let mut called = false;
    let mut cmp = |_, _| {
        called = true;
        0
    };

    assert_eq!(dpa_search(None, 5, 0, &mut cmp, DPAS_SORTED), -1);
    let dpa = dpa_of(&[5]);
    assert_eq!(dpa_search(Some(&dpa), 0, 0, &mut cmp, 0), -1);
    assert!(!called);
}

#[test]
fn empty_sorted_array_returns_zero_only_when_insertion_is_requested() {
    let dpa = dpa_of(&[]);

    assert_eq!(
        dpa_search(
            Some(&dpa),
            5,
            10,
            &mut by_value,
            DPAS_SORTED | DPAS_INSERTBEFORE,
        ),
        0
    );
    assert_eq!(
        dpa_search(
            Some(&dpa),
            5,
            -1,
            &mut by_value,
            DPAS_SORTED | DPAS_INSERTAFTER,
        ),
        0
    );
    assert_eq!(dpa_search(Some(&dpa), 5, 0, &mut by_value, DPAS_SORTED), -1);
    assert_eq!(dpa_search(Some(&dpa), 5, 0, &mut by_value, 0), -1);
}

#[test]
fn failed_initial_block_allocation_is_searchable_as_an_empty_array() {
    let mut allocation = 0;
    let dpa = dpa_create(8, &mut |_| {
        allocation += 1;
        allocation == 1
    })
    .expect("the DPA header allocation succeeds");
    assert!(dpa.ptrs.is_empty(), "the pointer block allocation failed");

    let mut called = false;
    assert_eq!(
        dpa_search(
            Some(&dpa),
            5,
            0,
            &mut |_, _| {
                called = true;
                0
            },
            DPAS_SORTED | DPAS_INSERTBEFORE,
        ),
        0
    );
    assert_eq!(dpa_search(Some(&dpa), 5, 0, &mut by_value, DPAS_SORTED), -1);
    assert!(!called, "an empty array does not invoke the comparator");
}

#[test]
fn malformed_public_item_count_is_rejected_without_comparing() {
    let mut dpa = dpa_of(&[5]);
    let mut called = false;
    dpa.item_count = dpa.ptrs.len() as i32 + 1;

    let index = dpa_search(
        Some(&dpa),
        5,
        0,
        &mut |_, _| {
            called = true;
            0
        },
        DPAS_SORTED,
    );

    assert_eq!(index, -1);
    assert!(!called);
}
