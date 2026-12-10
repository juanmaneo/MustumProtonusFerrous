//! Boundaries derived from Wine 11.22's `get_handle_ptr` / `alloc_handle`.
//! Upstream tests/opengl.c:403-407 and 3211-3215 also require rejection of
//! repeated pbuffer/context destruction. No GL context or driver is needed here.
//! https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/opengl32/tests/opengl.c

use std::cell::Cell;

use mpf_opengl32::{HandleTable, ERROR_INVALID_HANDLE, ERROR_NOT_ENOUGH_MEMORY, HANDLE_CAPACITY};

#[test]
fn every_out_of_range_low_word_preserves_the_no_last_error_result() {
    let mut table = HandleTable::default();
    assert_eq!(table.allocate(10), Ok(0x0001_0001), "seed a live slot");
    for low_word in 0..=u16::MAX {
        if (1..=HANDLE_CAPACITY).contains(&usize::from(low_word)) {
            continue;
        }
        let handle = 0x0001_0000 | usize::from(low_word);
        assert_eq!(
            table.get(handle),
            Ok(None),
            "out-of-range handle {handle:#x} should not set a Win32 error"
        );
        assert_eq!(
            table.get_mut(handle),
            Ok(None),
            "mutable lookup of out-of-range handle {handle:#x} should not set an error"
        );
        assert_eq!(
            table.free(handle),
            Ok(None),
            "free of out-of-range handle {handle:#x} should not change the free list"
        );
    }
    for handle in [0, usize::MAX, usize::MAX & !0xffff] {
        assert_eq!(
            table.get(handle),
            Ok(None),
            "out-of-range lookup {handle:#x}"
        );
        assert_eq!(
            table.get_mut(handle),
            Ok(None),
            "out-of-range mutation {handle:#x}"
        );
        assert_eq!(
            table.free(handle),
            Ok(None),
            "out-of-range free {handle:#x}"
        );
    }
    assert_eq!(
        table.get(0x0001_0001),
        Ok(Some(&10)),
        "out-of-range calls should leave the live slot unchanged"
    );
    assert_eq!(
        table.allocate(20),
        Ok(0x0001_0002),
        "out-of-range frees should not enqueue any slot for reuse"
    );
}

#[test]
fn in_range_slots_must_have_been_allocated_even_with_generation_zero() {
    let mut table: HandleTable<u32> = HandleTable::default();
    for handle in [1, 0x0001_0001, 1024, 0x0001_0400] {
        assert_eq!(
            table.get(handle),
            Err(ERROR_INVALID_HANDLE),
            "unallocated lookup {handle:#x}"
        );
        assert_eq!(
            table.get_mut(handle),
            Err(ERROR_INVALID_HANDLE),
            "unallocated mutation {handle:#x}"
        );
        assert_eq!(
            table.free(handle),
            Err(ERROR_INVALID_HANDLE),
            "unallocated free {handle:#x}"
        );
    }
    assert_eq!(
        table.allocate(10),
        Ok(0x0001_0001),
        "failed accesses should not consume a fresh slot or advance its generation"
    );
    for handle in [2, 0x0001_0002, 0x0001_0400] {
        assert_eq!(
            table.get(handle),
            Err(ERROR_INVALID_HANDLE),
            "unused slot lookup {handle:#x}"
        );
        assert_eq!(
            table.get_mut(handle),
            Err(ERROR_INVALID_HANDLE),
            "unused slot mutation {handle:#x}"
        );
        assert_eq!(
            table.free(handle),
            Err(ERROR_INVALID_HANDLE),
            "unused slot free {handle:#x}"
        );
    }
    assert_eq!(
        table.get(0x0001_0001),
        Ok(Some(&10)),
        "the populated slot should remain live"
    );
}

#[test]
fn generation_mismatches_cannot_read_mutate_or_free_a_live_slot() {
    let mut table = HandleTable::default();
    assert_eq!(table.allocate(10), Ok(0x0001_0001), "seed a live slot");
    for handle in [1, 0x0002_0001, 0x8001_0001, 0xffff_0001] {
        assert_eq!(
            table.get(handle),
            Err(ERROR_INVALID_HANDLE),
            "mismatched lookup {handle:#x}"
        );
        assert_eq!(
            table.get_mut(handle),
            Err(ERROR_INVALID_HANDLE),
            "mismatched mutation {handle:#x}"
        );
        assert_eq!(
            table.free(handle),
            Err(ERROR_INVALID_HANDLE),
            "mismatched free {handle:#x}"
        );
    }
    assert_eq!(
        table.get(0x0001_0001),
        Ok(Some(&10)),
        "failed validation should preserve the data"
    );
    assert_eq!(
        table.allocate(20),
        Ok(0x0001_0002),
        "failed frees should not create a free-list entry"
    );
}

#[cfg(target_pointer_width = "64")]
#[test]
fn pointer_sized_handles_must_match_all_bits_not_just_the_low_32() {
    let mut table = HandleTable::default();
    assert_eq!(table.allocate(10), Ok(0x0001_0001), "seed a live slot");
    for handle in [
        0x0000_0001_0001_0001,
        0xffff_ffff_0001_0001,
        0x8000_0000_0001_0001,
    ] {
        assert_eq!(
            table.get(handle),
            Err(ERROR_INVALID_HANDLE),
            "upper-bit lookup {handle:#x}"
        );
        assert_eq!(
            table.get_mut(handle),
            Err(ERROR_INVALID_HANDLE),
            "upper-bit mutation {handle:#x}"
        );
        assert_eq!(
            table.free(handle),
            Err(ERROR_INVALID_HANDLE),
            "upper-bit free {handle:#x}"
        );
    }
    assert_eq!(
        table.get(0x0001_0001),
        Ok(Some(&10)),
        "invalid upper bits should not change the valid handle"
    );
    assert_eq!(
        table.get_mut(0xffff_ffff_0001_0401),
        Ok(None),
        "the low-word bounds check should precede full-width identity validation"
    );
}

#[test]
fn double_free_and_stale_free_do_not_duplicate_free_list_entries() {
    let mut table = HandleTable::default();
    assert_eq!(table.allocate(10), Ok(0x0001_0001), "seed the first slot");
    assert_eq!(
        table.free(0x0001_0001),
        Ok(Some(10)),
        "release the first slot"
    );
    assert_eq!(
        table.get(0x0001_0001),
        Err(ERROR_INVALID_HANDLE),
        "a freed value cannot be read"
    );
    assert_eq!(
        table.get_mut(0x0001_0001),
        Err(ERROR_INVALID_HANDLE),
        "a freed value cannot be mutated"
    );
    assert_eq!(
        table.free(0x0001_0001),
        Err(ERROR_INVALID_HANDLE),
        "repeated destruction should fail"
    );
    assert_eq!(
        table.allocate(20),
        Ok(0x0002_0001),
        "the freed slot should be reused once"
    );
    assert_eq!(
        table.free(0x0001_0001),
        Err(ERROR_INVALID_HANDLE),
        "stale destruction should fail"
    );
    assert_eq!(
        table.allocate(30),
        Ok(0x0001_0002),
        "an invalid free must not enqueue the occupied slot"
    );
    assert_eq!(
        table.get(0x0002_0001),
        Ok(Some(&20)),
        "the replacement value should remain intact"
    );
}

#[test]
fn a_full_table_allows_mutation_and_recovers_capacity_after_a_valid_free() {
    let mut table = HandleTable::default();
    for slot_number in 1_u16..=1024 {
        assert_eq!(
            table.allocate(slot_number),
            Ok(0x0001_0000 | u32::from(slot_number)),
            "fill every slot, including the final valid slot"
        );
    }
    assert_eq!(
        table.allocate(0),
        Err(ERROR_NOT_ENOUGH_MEMORY),
        "a full table cannot allocate"
    );
    *table
        .get_mut(0x0001_0400)
        .expect("the final valid slot should validate")
        .expect("the final slot should contain data") = 42;
    assert_eq!(
        table.free(0x0002_0400),
        Err(ERROR_INVALID_HANDLE),
        "a wrong generation should not release capacity"
    );
    assert_eq!(
        table.free(0x0001_0401),
        Ok(None),
        "a slot beyond capacity should be out of range"
    );
    assert_eq!(
        table.allocate(0),
        Err(ERROR_NOT_ENOUGH_MEMORY),
        "invalid frees must leave the table full"
    );
    assert_eq!(
        table.free(0x0001_0400),
        Ok(Some(42)),
        "free should return modified data from the last slot"
    );
    assert_eq!(
        table.allocate(99),
        Ok(0x0002_0400),
        "freeing one slot should restore exactly one allocation"
    );
    assert_eq!(
        table.get_mut(0x0001_0400),
        Err(ERROR_INVALID_HANDLE),
        "the old last-slot handle should be stale"
    );
    assert_eq!(
        table.allocate(0),
        Err(ERROR_NOT_ENOUGH_MEMORY),
        "the table should be full again after reuse"
    );
    assert_eq!(
        table.get(0x0002_0400),
        Ok(Some(&99)),
        "failed allocation should preserve reused data"
    );
    assert_eq!(
        table.get(0x0001_0001),
        Ok(Some(&1)),
        "exhaustion and recovery should not affect other slots"
    );
}

#[test]
fn a_complete_generation_cycle_skips_zero_and_eventually_aliases_old_handles() {
    let mut table = HandleTable::default();
    for generation in 1..=u16::MAX {
        let handle = (usize::from(generation) << 16) | 1;
        let encoded_handle = (u32::from(generation) << 16) | 1;
        assert_eq!(
            table.allocate(generation),
            Ok(encoded_handle),
            "generation {generation} should retain slot one"
        );
        *table
            .get_mut(handle)
            .expect(
                "every allocated generation, including the high-bit generations, should validate",
            )
            .expect("every allocated generation should contain data") = 0;
        assert_eq!(
            table.get(handle),
            Ok(Some(&0)),
            "generation {generation} should resolve after mutation"
        );
        assert_eq!(
            table.free(handle),
            Ok(Some(0)),
            "generation {generation} should release its value"
        );
    }
    assert_eq!(
        table.get_mut(0xffff_0001),
        Err(ERROR_INVALID_HANDLE),
        "the final generation should be invalid as soon as it is freed"
    );
    assert_eq!(
        table.allocate(7),
        Ok(0x0001_0001),
        "the generation must wrap directly to one, not zero"
    );
    assert_eq!(
        table.get_mut(1),
        Err(ERROR_INVALID_HANDLE),
        "generation zero must never identify a live slot"
    );
    assert_eq!(
        table.get_mut(0xffff_0001),
        Err(ERROR_INVALID_HANDLE),
        "the generation before wrap must remain stale"
    );
    assert_eq!(
        table.get(0x0001_0001),
        Ok(Some(&7)),
        "a complete 16-bit generation cycle permits the original numeric handle again"
    );
    assert_eq!(
        table.allocate(8),
        Ok(0x0001_0002),
        "reusing slot one must not advance the fresh-slot counter"
    );
}

#[derive(Debug)]
struct DropCount<'a>(&'a Cell<usize>);

impl Drop for DropCount<'_> {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

#[test]
fn freeing_modified_data_transfers_ownership_instead_of_dropping_it() {
    let original_drops = Cell::new(0);
    let replacement_drops = Cell::new(0);
    let mut table = HandleTable::default();
    assert_eq!(
        table.allocate(DropCount(&original_drops)),
        Ok(0x0001_0001),
        "store an owned payload"
    );
    *table
        .get_mut(0x0001_0001)
        .expect("the owned payload should validate")
        .expect("the owned payload should be present") = DropCount(&replacement_drops);
    assert_eq!(
        original_drops.get(),
        1,
        "replacing through mutable access should drop the previous payload once"
    );
    let released = table
        .free(0x0001_0001)
        .expect("free should validate the original handle after mutation")
        .expect("free should transfer ownership of the replacement payload");
    drop(table);
    assert_eq!(
        replacement_drops.get(),
        0,
        "the table must not drop a transferred payload"
    );
    drop(released);
    assert_eq!(
        replacement_drops.get(),
        1,
        "the caller should own and drop the transferred payload exactly once"
    );
}

#[test]
fn allocation_failure_drops_only_the_rejected_value() {
    let stored_drops = Cell::new(0);
    let rejected_drops = Cell::new(0);
    let mut table = HandleTable::default();
    for slot_number in 1_u32..=1024 {
        assert_eq!(
            table.allocate(DropCount(&stored_drops)),
            Ok(0x0001_0000 | slot_number),
            "fill the table with owned values"
        );
    }
    assert_eq!(
        table.allocate(DropCount(&rejected_drops)),
        Err(ERROR_NOT_ENOUGH_MEMORY),
        "allocation should fail when every slot is occupied"
    );
    assert_eq!(
        rejected_drops.get(),
        1,
        "failed allocation should drop its input exactly once"
    );
    assert_eq!(
        stored_drops.get(),
        0,
        "failed allocation should not drop any existing value"
    );
    drop(table);
    assert_eq!(
        stored_drops.get(),
        HANDLE_CAPACITY,
        "dropping the table should drop each remaining live payload once"
    );
}
