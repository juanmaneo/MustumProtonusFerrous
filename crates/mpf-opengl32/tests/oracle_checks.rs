//! Source oracle: Wine 11.22, dlls/opengl32/wgl.c, lines 153-224
//! (`alloc_handle`, `free_handle`, `get_handle_ptr`). The mutable client-data
//! access is used, for example, by `wglMakeContextCurrentARB`, lines 1164-1165.
//! https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/opengl32/wgl.c

use mpf_opengl32::{HandleTable, ERROR_INVALID_HANDLE, ERROR_NOT_ENOUGH_MEMORY, HANDLE_CAPACITY};

#[test]
fn allocates_one_based_slots_with_generation_in_the_high_word() {
    let mut table = HandleTable::default();

    for slot_number in 1_u16..=1024 {
        let expected_handle = 0x0001_0000 | u32::from(slot_number);
        assert_eq!(
            table.allocate(slot_number),
            Ok(expected_handle),
            "fresh slot {slot_number} should have generation one and its one-based index"
        );
        let lookup_handle = 0x0001_0000 | usize::from(slot_number);
        assert_eq!(
            table.get(lookup_handle),
            Ok(Some(&slot_number)),
            "fresh handle {lookup_handle:#x} should resolve to its own data"
        );
    }
    assert_eq!(
        HANDLE_CAPACITY, 1024,
        "Wine has exactly 1024 slots per table"
    );
    assert_eq!(
        table.allocate(0),
        Err(ERROR_NOT_ENOUGH_MEMORY),
        "the 1025th live handle should report Wine's table exhaustion error"
    );
}

#[test]
fn mutable_lookup_changes_owned_data_without_reallocating_the_handle() {
    let mut table = HandleTable::default();
    let handle = table
        .allocate(String::from("client"))
        .expect("the first client value should fit");
    let lookup_handle =
        usize::try_from(handle).expect("a WGL handle should fit the host pointer size");
    assert_eq!(
        table.allocate(String::from("untouched")),
        Ok(0x0001_0002),
        "another value should receive the next slot"
    );

    table
        .get_mut(lookup_handle)
        .expect("mutable lookup should validate a live handle")
        .expect("a live handle should yield mutable client data")
        .push_str(" updated");
    assert_eq!(
        table
            .get(lookup_handle)
            .map(|value| value.map(String::as_str)),
        Ok(Some("client updated")),
        "mutation should be visible through the original handle"
    );
    assert_eq!(
        table
            .get(0x0001_0002)
            .map(|value| value.map(String::as_str)),
        Ok(Some("untouched")),
        "mutating one slot should not affect another"
    );
    assert_eq!(
        table.free(lookup_handle),
        Ok(Some(String::from("client updated"))),
        "free should return ownership of the modified value"
    );
    assert_eq!(
        table.allocate(String::from("replacement")),
        Ok(0x0002_0001),
        "only reuse, not mutation, should advance the generation"
    );
}

#[test]
fn freed_slots_are_reused_lifo_before_any_fresh_slot() {
    let mut table = HandleTable::default();
    for slot_number in 1_u32..=3 {
        assert_eq!(
            table.allocate(slot_number * 10),
            Ok(0x0001_0000 | slot_number),
            "initial allocation should use sequential slots"
        );
    }
    assert_eq!(
        table.free(0x0001_0001),
        Ok(Some(10)),
        "free should return the first value"
    );
    assert_eq!(
        table.free(0x0001_0003),
        Ok(Some(30)),
        "free should return the third value"
    );
    assert_eq!(
        table.allocate(40),
        Ok(0x0002_0003),
        "the most recently freed slot should be reused first"
    );
    assert_eq!(
        table.allocate(50),
        Ok(0x0002_0001),
        "the older free slot should be reused before unused slot four"
    );
    assert_eq!(
        table.allocate(60),
        Ok(0x0001_0004),
        "fresh allocation should resume only after the free list is empty"
    );
    assert_eq!(
        table.get(0x0001_0002),
        Ok(Some(&20)),
        "a slot that was not freed should retain its generation and data"
    );
}

#[test]
fn mutable_lookup_of_a_reused_slot_cannot_use_the_old_generation() {
    let mut table = HandleTable::default();
    assert_eq!(table.allocate(10), Ok(0x0001_0001), "first allocation");
    assert_eq!(table.free(0x0001_0001), Ok(Some(10)), "first release");
    assert_eq!(
        table.get_mut(0x0001_0001),
        Err(ERROR_INVALID_HANDLE),
        "a freed slot should be invalid even before it is reused"
    );
    assert_eq!(table.allocate(20), Ok(0x0002_0001), "slot reuse");
    assert_eq!(
        table.get_mut(0x0001_0001),
        Err(ERROR_INVALID_HANDLE),
        "a stale handle should not provide mutable access to replacement data"
    );
    *table
        .get_mut(0x0002_0001)
        .expect("the replacement generation should validate")
        .expect("the replacement should be occupied") = 30;
    assert_eq!(
        table.free(0x0002_0001),
        Ok(Some(30)),
        "the new generation should allow mutation and release"
    );
}

#[test]
fn handle_kind_is_selected_by_the_table_not_by_encoded_type_bits() {
    // Wine 11.22 declares independent `contexts` and `pbuffers` at wgl.c:173-174.
    // These are only caller-owned payloads; neither table creates a GL object.
    let mut context_data = HandleTable::default();
    let mut pbuffer_data = HandleTable::default();
    assert_eq!(
        context_data.allocate(10),
        Ok(0x0001_0001),
        "first namespace"
    );
    assert_eq!(
        pbuffer_data.get_mut(0x0001_0001),
        Err(ERROR_INVALID_HANDLE),
        "a handle in one namespace should not populate another"
    );
    assert_eq!(
        pbuffer_data.allocate(20),
        Ok(0x0001_0001),
        "different kinds should be allowed to have identical numeric handles"
    );
    *pbuffer_data
        .get_mut(0x0001_0001)
        .expect("the second table should validate its own slot")
        .expect("the second table should have client data") = 25;
    assert_eq!(
        context_data.get(0x0001_0001),
        Ok(Some(&10)),
        "the same numeric handle should still identify the first table's data"
    );
    assert_eq!(
        context_data.free(0x0001_0001),
        Ok(Some(10)),
        "free should affect only the selected namespace"
    );
    assert_eq!(
        context_data.allocate(30),
        Ok(0x0002_0001),
        "first table reuse"
    );
    assert_eq!(
        pbuffer_data.get_mut(0x0002_0001),
        Err(ERROR_INVALID_HANDLE),
        "generation validation should use the selected table's generation"
    );
    assert_eq!(
        pbuffer_data.free(0x0001_0001),
        Ok(Some(25)),
        "freeing and reusing the first table should not invalidate the second"
    );
}

#[test]
fn exhaustion_in_one_namespace_does_not_exhaust_another() {
    let mut full_table = HandleTable::default();
    let mut independent_table = HandleTable::default();
    for slot_number in 1_u32..=1024 {
        assert_eq!(
            full_table.allocate(()),
            Ok(0x0001_0000 | slot_number),
            "the first namespace should allocate all of its slots"
        );
    }
    assert_eq!(
        full_table.allocate(()),
        Err(ERROR_NOT_ENOUGH_MEMORY),
        "the first namespace should now be full"
    );
    assert_eq!(
        independent_table.allocate(()),
        Ok(0x0001_0001),
        "Wine's capacity limit should apply per namespace, not globally"
    );
}
