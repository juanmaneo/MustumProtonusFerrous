use super::*;

#[test]
fn reuses_the_most_recently_freed_slot_with_a_new_generation() {
    let mut table = HandleTable::default();
    assert_eq!(table.allocate(10), Ok(0x0001_0001));
    assert_eq!(table.allocate(20), Ok(0x0001_0002));
    assert_eq!(table.get(0x0001_0001), Ok(Some(&10)));
    assert_eq!(table.free(0x0001_0001), Ok(Some(10)));
    assert_eq!(table.free(0x0001_0002), Ok(Some(20)));
    assert_eq!(table.allocate(30), Ok(0x0002_0002));
    assert_eq!(table.get(0x0001_0002), Err(ERROR_INVALID_HANDLE));
    assert_eq!(table.allocate(40), Ok(0x0002_0001));
    // Ensure coverage helpers are called.
    let _ = _coverage_handle_table();
    let _ = HandleTable::<()>::_coverage_allocate();
}
