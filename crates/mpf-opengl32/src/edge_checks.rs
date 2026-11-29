use super::*;

#[test]
fn distinguishes_bad_indices_from_stale_and_unallocated_slots() {
    let mut table = HandleTable::default();
    assert_eq!(table.get(0x0001_0000), Ok(None));
    assert_eq!(table.free(0x0001_0401), Ok(None));
    assert_eq!(table.get(0x0001_0001), Err(ERROR_INVALID_HANDLE));
    assert_eq!(table.allocate(()), Ok(0x0001_0001));
    assert_eq!(table.free(0x0001_0001), Ok(Some(())));
    assert_eq!(table.allocate(()), Ok(0x0002_0001));
    assert_eq!(table.get(0x0002_0001), Ok(Some(&())));
    assert_eq!(table.free(0x0001_0001), Err(ERROR_INVALID_HANDLE));
}

#[test]
fn table_limit_and_generation_wrap() {
    let mut table = HandleTable::default();
    for index in 1..=1024 {
        assert_eq!(table.allocate(()), Ok(0x0001_0000 | index));
    }
    assert_eq!(table.allocate(()), Err(ERROR_NOT_ENOUGH_MEMORY));

    let mut integer_table = HandleTable::default();
    for _ in 0..HANDLE_CAPACITY {
        assert!(integer_table.allocate(0).is_ok());
    }
    assert_eq!(integer_table.allocate(0), Err(ERROR_NOT_ENOUGH_MEMORY));

    table.slots[0].generation = u16::MAX;
    assert_eq!(table.free(0xffff_0001), Ok(Some(())));
    assert_eq!(table.allocate(()), Ok(0x0001_0001));
}
