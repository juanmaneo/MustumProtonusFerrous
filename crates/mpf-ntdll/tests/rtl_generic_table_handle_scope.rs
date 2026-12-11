use std::cmp::Ordering;

use mpf_ntdll::rtl::GenericTable;

fn byte_table() -> GenericTable<impl Fn(&[u8], &[u8]) -> Ordering> {
    GenericTable::new(|existing: &[u8], query: &[u8]| existing.cmp(query))
}

#[test]
fn element_ids_are_scoped_to_the_table_that_issued_them() {
    let mut first = byte_table();
    let mut second = byte_table();

    let (first_id, first_inserted) = first.insert_element(b"shared");
    let (second_id, second_inserted) = second.insert_element(b"shared");
    assert!(first_inserted);
    assert!(second_inserted);
    assert_ne!(
        first_id, second_id,
        "distinct tables issue distinct handles"
    );

    assert_eq!(first.element(first_id), Some(&b"shared"[..]));
    assert_eq!(second.element(second_id), Some(&b"shared"[..]));
    assert_eq!(
        first.enumerate_without_splaying(None),
        Some(first_id),
        "the owning table can enumerate its element"
    );
    assert_eq!(
        second.enumerate_without_splaying(None),
        Some(second_id),
        "the other table can enumerate its own element"
    );

    assert_eq!(first.element(second_id), None);
    assert_eq!(second.element(first_id), None);
    assert_eq!(first.enumerate_without_splaying(Some(second_id)), None);
    assert_eq!(second.enumerate_without_splaying(Some(first_id)), None);
    assert_eq!(first.number_elements(), 1);
    assert_eq!(second.number_elements(), 1);
}
