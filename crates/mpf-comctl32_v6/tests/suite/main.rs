//! Conformance checks for the comctl32_v6 names that alias the ported `mpf-comctl32` items.
//! Each test goes through `mpf_comctl32_v6`, so a passing test shows the alias reaches the
//! parent implementation.

use mpf_comctl32_v6::{
    dpa_create, dpa_delete_ptr, dpa_get_ptr, dpa_get_ptr_index, dpa_insert_ptr, dsa_create,
    dsa_get_item, dsa_insert_item, str_get_ptr_a,
};

#[test]
fn dpa_alias_inserts_and_looks_up_items() {
    let mut dpa = dpa_create(8, &mut |_| true).expect("DPA header allocation succeeds");
    assert_eq!(
        dpa_insert_ptr(Some(dpa.as_mut()), 0, 0x10, &mut |_| true),
        0
    );
    assert_eq!(
        dpa_insert_ptr(Some(dpa.as_mut()), 1, 0x20, &mut |_| true),
        1
    );
    assert_eq!(
        dpa_insert_ptr(Some(dpa.as_mut()), 1, 0x30, &mut |_| true),
        1
    );

    let items: Vec<usize> = (0..3).map(|index| dpa_get_ptr(Some(&dpa), index)).collect();
    assert_eq!(
        items,
        [0x10, 0x30, 0x20],
        "insert in the middle shifts later items"
    );
    assert_eq!(
        dpa_get_ptr(Some(&dpa), 3),
        0,
        "an index past the end gives 0"
    );
    assert_eq!(
        dpa_get_ptr_index(Some(&dpa), 0x20),
        2,
        "the item is found at its index"
    );
    assert_eq!(
        dpa_get_ptr_index(Some(&dpa), 0x99),
        -1,
        "a missing item gives -1"
    );
}

#[test]
fn dpa_alias_delete_returns_the_removed_item() {
    let mut dpa = dpa_create(8, &mut |_| true).expect("DPA header allocation succeeds");
    assert_eq!(
        dpa_insert_ptr(Some(dpa.as_mut()), 0, 0x10, &mut |_| true),
        0
    );
    assert_eq!(
        dpa_insert_ptr(Some(dpa.as_mut()), 1, 0x30, &mut |_| true),
        1
    );
    assert_eq!(
        dpa_insert_ptr(Some(dpa.as_mut()), 2, 0x20, &mut |_| true),
        2
    );

    assert_eq!(dpa_delete_ptr(Some(dpa.as_mut()), 1, &mut |_| true), 0x30);
    assert_eq!(dpa_get_ptr(Some(&dpa), 1), 0x20, "later items move down");
    assert_eq!(
        dpa_delete_ptr(Some(dpa.as_mut()), 5, &mut |_| true),
        0,
        "an invalid index gives 0"
    );
}

#[test]
fn dpa_alias_create_fails_when_the_header_allocation_fails() {
    assert!(
        dpa_create(8, &mut |_| false).is_none(),
        "a failed header allocation gives None"
    );
}

#[test]
fn dsa_alias_inserts_at_the_front_and_reads_back() {
    let mut dsa = dsa_create(4, 2, &mut |_| true).expect("DSA header allocation succeeds");
    assert_eq!(
        dsa_insert_item(Some(dsa.as_mut()), 0, &[1, 2, 3, 4], &mut |_| true),
        0
    );
    assert_eq!(
        dsa_insert_item(Some(dsa.as_mut()), 0, &[5, 6, 7, 8], &mut |_| true),
        0
    );

    let mut first = [0_u8; 4];
    let mut second = [0_u8; 4];
    assert!(
        dsa_get_item(Some(&dsa), 0, &mut first),
        "index 0 is in range"
    );
    assert!(
        dsa_get_item(Some(&dsa), 1, &mut second),
        "index 1 is in range"
    );
    assert_eq!(first, [5, 6, 7, 8], "the newest item sits at index 0");
    assert_eq!(second, [1, 2, 3, 4], "the older item moved to index 1");
    assert!(
        !dsa_get_item(Some(&dsa), 2, &mut first),
        "index 2 is out of range"
    );
}

#[test]
fn dsa_alias_insert_into_a_null_handle_fails() {
    assert_eq!(dsa_insert_item(None, 0, &[0, 0, 0, 0], &mut |_| true), -1);
}

#[test]
fn str_alias_copies_and_truncates_to_max_len() {
    let mut dest = [0xff_u8; 8];
    assert_eq!(str_get_ptr_a(Some(b"abc\0"), Some(&mut dest), 8), 4);
    assert_eq!(&dest[..4], b"abc\0", "the copy includes the NUL");

    let mut short = [0xff_u8; 8];
    assert_eq!(str_get_ptr_a(Some(b"abc\0"), Some(&mut short), 3), 3);
    assert_eq!(
        &short[..3],
        b"ab\0",
        "the copy is cut to max_len - 1 characters and a NUL"
    );
}

#[test]
fn str_alias_null_destination_returns_the_length_with_nul() {
    assert_eq!(str_get_ptr_a(Some(b"abc\0"), None, 8), 4);
}
