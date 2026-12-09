//! Integration tests for `mpf_ntdll::wow64`.
//!
//! Tests named `test_nt_wow64_*` port one case from Wine's
//! `dlls/ntdll/tests/wow64.c`. Tests named `ours_*` check behaviour of the port
//! that no Wine case reaches.
//!
//! # Ported Wine cases
//!
//! - `test_cross_process_work_list` (lines 1947-2080) is
//!   `test_nt_wow64_cross_process_work_list`. The C raw `next` writes
//!   (`ptr->next = 0xdead`) are replaced by the list's own links, see the
//!   deviations below.
//! - `test_cpu_area` in the 64-bit branch (lines 2083-2135) is
//!   `test_nt_wow64_cpu_area`. The `broken()` check on line 2121 is not
//!   reproduced.
//!
//! # Skipped Wine cases
//!
//! The 64-bit branch of `START_TEST(wow64)` (lines 3447-3472) also runs the
//! following cases, which are not ported:
//!
//! - `init` (lines 106-200), which sets up the test process and its checks.
//! - `test_process_architecture`, `test_process_machine` and
//!   `test_query_architectures` (lines 221-454). They query a live process.
//! - `test_cross_process_notifications` (lines 551-838) and
//!   `test_notifications` (lines 1638-1944). They need a shared section and a
//!   mapped work list.
//! - `test_wow64_shared_info` and `test_amd64_shared_info` (lines 839-922).
//! - `test_peb_teb` (lines 923-1144). It reads the PEB and TEB of a live
//!   process.
//! - `test_selectors` (lines 1197-1364). It reads x86 segment selectors.
//! - `test_image_mappings` (lines 1367-1637). It maps real modules.
//! - `test_exception_dispatcher` (lines 2137-2179). It needs a live exception.
//! - `test_xtajit64` (lines 2180-2259) and `test_memory_notifications`
//!   (lines 2260-2280). They need a live process and the emulator.
//! - `test_arm64ec` and `test_suspend_doorbell` (lines 3216-3444). They need
//!   ARM64EC processes.
//!
//! The 32-bit branch (lines 2281-3214) is not compiled for an x86-64 target.
//! That includes the second `test_cpu_area` (line 3150). It reads the 32-bit
//! `WOW64_CPU_AREA_INFO`, which this port does not model.
//!
//! # Deviations from Wine
//!
//! - Entry links are not written into raw entry bytes. The port keeps them in
//!   the list, so the C `next` word is not checked. Positions are checked
//!   through [`ListHead`] headers: `entry_position` below is the C layout
//!   (`CROSS_PROCESS_LIST_ENTRY`), and the free and work lists differ by 8.
//! - Error paths that C does not have are tested here as `ours_*` cases.

use mpf_ntdll::ntstatus::STATUS_INVALID_PARAMETER;
use mpf_ntdll::wow64::{
    cpu_area_info, CrossProcessWorkList, ListHead, ListHeader, WorkEntry, Wow64Error, MAX_ENTRIES,
};

/// `CROSS_PROCESS_LIST_FLUSH` from `include/winternl.h`.
const FLUSH: u32 = 0x8000_0000;
/// `offsetof(CROSS_PROCESS_WORK_LIST, entries)`: two headers and `unknown[4]`.
const HEADER_LEN: u32 = 48;
/// `sizeof(CROSS_PROCESS_WORK_ENTRY)`.
const ENTRY_LEN: u32 = 40;

const I386: u16 = 0x014c;
const AMD64: u16 = 0x8664;
const ARM: u16 = 0x01c0;
const THUMB: u16 = 0x01c2;
const ARMNT: u16 = 0x01c4;
const ARM64: u16 = 0xaa64;

/// Position of entry `index` as `CROSS_PROCESS_LIST_ENTRY` sees it: relative to
/// a header at `head_offset` inside `CROSS_PROCESS_WORK_LIST`.
fn entry_position(head_offset: u32, index: u32) -> u32 {
    HEADER_LEN + ENTRY_LEN * index - head_offset
}

/// `ALIGN(addr, align)` from `wow64.c`.
fn align_up(addr: usize, align: usize) -> usize {
    (addr + align - 1) & !(align - 1)
}

/// The `WOW64_CPURESERVED` bytes for `machine`, with `Flags` zero.
fn reserved(machine: u16) -> [u8; 4] {
    let [lo, hi] = machine.to_le_bytes();
    [0, 0, lo, hi]
}

fn link(list: &CrossProcessWorkList, index: u32) -> Option<u32> {
    list.next_of(index).expect("entry index is in range")
}

fn entry_at(list: &CrossProcessWorkList, index: u32) -> WorkEntry {
    list.entry(index).expect("entry index is in range")
}

fn set_entry(list: &mut CrossProcessWorkList, index: u32, entry: WorkEntry) {
    list.set_entry(index, entry)
        .expect("entry index is in range");
}

fn push_free(list: &mut CrossProcessWorkList, index: u32) {
    list.push_free(index).expect("entry index is in range");
}

fn push_work(list: &mut CrossProcessWorkList, index: u32) {
    list.push_work(index).expect("entry index is in range");
}

fn describe(error: &dyn std::error::Error) -> String {
    error.to_string()
}

#[test]
fn test_nt_wow64_cross_process_work_list() {
    let count: u32 = 10;
    let mut list = CrossProcessWorkList::new(count).expect("10 entries are within the limit");

    for index in 0..count {
        push_free(&mut list, index);
    }
    let free = list.header(ListHead::Free);
    assert_eq!(free.counter, count, "wrong free counter after the pushes");
    assert_eq!(
        free.first,
        entry_position(0, count - 1),
        "the free list should start at the last pushed entry"
    );
    for index in 1..count {
        assert_eq!(
            link(&list, index),
            Some(index - 1),
            "{index}: wrong link in the free list"
        );
    }
    assert_eq!(
        link(&list, 0),
        None,
        "the last free entry should be unlinked"
    );

    let next = link(&list, count - 1).expect("the free list has more than one entry");
    assert_eq!(
        list.pop_free(),
        Some(count - 1),
        "the free list should pop the last pushed entry"
    );
    assert_eq!(
        link(&list, count - 1),
        None,
        "the popped link should be reset"
    );
    assert_eq!(
        list.header(ListHead::Free).first,
        entry_position(0, next),
        "the free list should start at the next entry"
    );
    assert_eq!(
        list.header(ListHead::Free).counter,
        count + 1,
        "wrong free counter after a pop"
    );

    let first_work = WorkEntry {
        id: 3,
        addr: 0xdead_beef,
        size: 0x1000,
        args: [7, 0, 0, 0],
    };
    set_entry(&mut list, count - 1, first_work);
    push_work(&mut list, count - 1);
    let work = list.header(ListHead::Work);
    assert_eq!(work.counter, 1, "wrong work counter after one push");
    assert_eq!(
        work.first,
        entry_position(8, count - 1),
        "the work list should start at the pushed entry"
    );
    assert_eq!(
        link(&list, count - 1),
        None,
        "the first work entry should be unlinked"
    );

    let work_before_second = work.first;
    let second = list.pop_free().expect("the free list still has entries");
    assert_eq!(
        second,
        count - 2,
        "the second pop should return the next entry"
    );
    assert_eq!(
        list.header(ListHead::Free).counter,
        count + 2,
        "wrong free counter after the second pop"
    );
    set_entry(
        &mut list,
        second,
        WorkEntry {
            id: 20,
            addr: 0x123456,
            size: 0x2345,
            args: [0; 4],
        },
    );
    push_work(&mut list, second);
    let work = list.header(ListHead::Work);
    assert_eq!(work.counter, 2, "wrong work counter after two pushes");
    assert_eq!(
        work.first,
        entry_position(8, second),
        "the work list should start at the second entry"
    );
    assert_eq!(
        link(&list, second),
        Some(count - 1),
        "the second work entry should link to the first"
    );
    assert_eq!(
        work_before_second,
        entry_position(8, count - 1),
        "the first work entry should have been the head before the second push"
    );

    let batch = list.pop_all_work();
    assert!(!batch.flush, "no heavy flush was requested");
    assert_eq!(
        list.header(ListHead::Work).counter,
        3,
        "wrong work counter after pop_all"
    );
    assert_eq!(
        list.header(ListHead::Work).first,
        0,
        "the work list should be empty after pop_all"
    );
    let head = batch.head.expect("pop_all returns the pushed entries");
    assert_eq!(
        head,
        count - 1,
        "pop_all should return the oldest entry first"
    );
    assert_eq!(
        entry_at(&list, head).addr,
        0xdead_beef,
        "wrong addr of the first entry"
    );
    assert_eq!(
        entry_at(&list, head).size,
        0x1000,
        "wrong size of the first entry"
    );
    let tail = link(&list, head).expect("the batch has a second entry");
    assert_eq!(
        tail, second,
        "the batch should link the second entry after the first"
    );
    assert_eq!(
        entry_at(&list, tail).addr,
        0x123456,
        "wrong addr of the second entry"
    );
    assert_eq!(
        entry_at(&list, tail).size,
        0x2345,
        "wrong size of the second entry"
    );
    assert_eq!(link(&list, tail), None, "the batch should be terminated");

    push_work(&mut list, tail);
    assert_eq!(
        list.header(ListHead::Work).counter,
        4,
        "wrong work counter after the third push"
    );

    list.request_heavy_flush();
    let flushing = list.header(ListHead::Work);
    assert_eq!(
        flushing.counter, 5,
        "wrong work counter after a heavy flush"
    );
    assert_ne!(
        flushing.first & FLUSH,
        0,
        "the flush flag should be set in the work list"
    );
    assert_eq!(
        flushing.first & !FLUSH,
        entry_position(8, tail),
        "the flush should keep the work list's head"
    );

    let batch = list.pop_all_work();
    assert!(batch.flush, "pop_all should report the pending flush");
    assert_eq!(
        list.header(ListHead::Work).counter,
        6,
        "wrong work counter after pop_all with flush"
    );
    assert_eq!(
        list.header(ListHead::Work).first,
        0,
        "the work list should be empty"
    );
    let only = batch.head.expect("pop_all returns the pushed entry");
    assert_eq!(only, tail, "pop_all should return the re-pushed entry");
    assert_eq!(
        entry_at(&list, only).addr,
        0x123456,
        "wrong addr after flush"
    );
    assert_eq!(entry_at(&list, only).size, 0x2345, "wrong size after flush");
    assert_eq!(link(&list, only), None, "next not set after flush");

    let batch = list.pop_all_work();
    assert!(!batch.flush, "pop_all should not report a flush twice");
    assert_eq!(
        list.header(ListHead::Work).counter,
        6,
        "an empty pop_all should not change the counter"
    );
    assert_eq!(
        list.header(ListHead::Work).first,
        0,
        "the work list should be empty"
    );
    assert_eq!(batch.head, None, "an empty pop_all should return no entry");

    list.request_heavy_flush();
    let flushing = list.header(ListHead::Work);
    assert_eq!(
        flushing.counter, 7,
        "wrong work counter after a flush on an empty list"
    );
    assert_ne!(flushing.first & FLUSH, 0, "the flush flag should be set");

    list.request_heavy_flush();
    let flushing = list.header(ListHead::Work);
    assert_eq!(
        flushing.counter, 8,
        "wrong work counter after a second flush"
    );
    assert_ne!(flushing.first & FLUSH, 0, "the flush flag should stay set");

    let batch = list.pop_all_work();
    assert!(
        batch.flush,
        "pop_all should report a flush on an empty list"
    );
    assert_eq!(
        list.header(ListHead::Work).counter,
        9,
        "wrong work counter after the flush-only pop"
    );
    assert_eq!(
        list.header(ListHead::Work).first,
        0,
        "the work list should be empty"
    );
    assert_eq!(batch.head, None, "a flush-only pop should return no entry");

    let mut drained = 0;
    while list.pop_free().is_some() {
        drained += 1;
        assert_eq!(
            list.header(ListHead::Free).counter,
            count + 2 + drained,
            "wrong free counter after {drained} drained entries"
        );
    }
    assert_eq!(
        drained, 8,
        "the free list should hold the 8 entries not yet popped"
    );
    assert_eq!(
        list.header(ListHead::Free).counter,
        count + 2 + drained,
        "wrong free counter after the drain"
    );
    assert_eq!(
        list.header(ListHead::Free).first,
        0,
        "the free list should be empty"
    );
}

struct CpuCase {
    machine: u16,
    align: usize,
    size: usize,
    offset: usize,
    flag: u32,
}

const CPU_CASES: [CpuCase; 4] = [
    CpuCase {
        machine: I386,
        align: 4,
        size: 0x2cc,
        offset: 0x00,
        flag: 0x0001_0000,
    },
    CpuCase {
        machine: AMD64,
        align: 16,
        size: 0x4d0,
        offset: 0x30,
        flag: 0x0010_0000,
    },
    CpuCase {
        machine: ARMNT,
        align: 8,
        size: 0x1a0,
        offset: 0x00,
        flag: 0x0020_0000,
    },
    CpuCase {
        machine: ARM64,
        align: 16,
        size: 0x390,
        offset: 0x00,
        flag: 0x0040_0000,
    },
];

#[test]
fn test_nt_wow64_cpu_area() {
    for case in &CPU_CASES {
        for j in 0..8usize {
            let cpu = 0x1000_0000 + 2 * j;
            let info =
                cpu_area_info(cpu, &reserved(case.machine)).expect("this machine has a CPU area");
            let context = align_up(cpu + 4, case.align);
            assert_eq!(
                info.context, context,
                "machine {:#06x} at {j}: wrong context",
                case.machine
            );
            assert_eq!(
                info.context_ex,
                align_up(context + case.size, 8),
                "machine {:#06x} at {j}: wrong extended context",
                case.machine
            );
            assert_eq!(
                info.context_flags_location,
                context + case.offset,
                "machine {:#06x} at {j}: wrong flags location",
                case.machine
            );
            assert_eq!(
                info.cpu_reserved, cpu,
                "machine {:#06x} at {j}: wrong cpu",
                case.machine
            );
            assert_eq!(
                info.context_flag, case.flag,
                "machine {:#06x} at {j}: wrong context flag",
                case.machine
            );
            assert_eq!(
                info.machine, case.machine,
                "machine {:#06x} at {j}: wrong machine",
                case.machine
            );
        }
    }

    for machine in [ARM, THUMB] {
        for j in 0..8usize {
            let cpu = 0x1000_0000 + 2 * j;
            let error = cpu_area_info(cpu, &reserved(machine))
                .expect_err("ARM and THUMB have no CPU area in process.c");
            assert_eq!(
                error,
                Wow64Error::UnknownMachine { machine },
                "machine {machine:#06x} at {j}: wrong error"
            );
            assert_eq!(
                error.status(),
                STATUS_INVALID_PARAMETER,
                "machine {machine:#06x} at {j}: wrong status"
            );
        }
    }
}

#[test]
fn ours_push_free_out_of_range() {
    let mut list = CrossProcessWorkList::new(3).expect("3 entries are within the limit");
    assert_eq!(
        list.push_free(3),
        Err(Wow64Error::EntryOutOfRange { index: 3, count: 3 }),
        "an index past the end should be rejected"
    );
    assert_eq!(
        list.header(ListHead::Free),
        ListHeader {
            first: 0,
            counter: 0
        },
        "a rejected push should leave the free list unchanged"
    );
}

#[test]
fn ours_push_work_out_of_range() {
    let mut list = CrossProcessWorkList::new(3).expect("3 entries are within the limit");
    assert_eq!(
        list.push_work(3),
        Err(Wow64Error::EntryOutOfRange { index: 3, count: 3 }),
        "an index past the end should be rejected"
    );
    assert_eq!(
        list.header(ListHead::Work),
        ListHeader {
            first: 0,
            counter: 0
        },
        "a rejected push should leave the work list unchanged"
    );
}

#[test]
fn ours_entry_access_out_of_range() {
    let mut list = CrossProcessWorkList::new(3).expect("3 entries are within the limit");
    assert_eq!(
        list.entry(3),
        Err(Wow64Error::EntryOutOfRange { index: 3, count: 3 }),
        "entry() past the end should be rejected"
    );
    assert_eq!(
        list.set_entry(3, WorkEntry::default()),
        Err(Wow64Error::EntryOutOfRange { index: 3, count: 3 }),
        "set_entry() past the end should be rejected"
    );
    assert_eq!(
        list.next_of(3),
        Err(Wow64Error::EntryOutOfRange { index: 3, count: 3 }),
        "next_of() past the end should be rejected"
    );
}

#[test]
fn ours_new_rejects_too_many_entries() {
    assert_eq!(
        MAX_ENTRIES, 53_687_089,
        "MAX_ENTRIES should keep every position below the flush bit"
    );
    let error = CrossProcessWorkList::new(MAX_ENTRIES + 1)
        .expect_err("one entry past the limit should be rejected");
    assert_eq!(
        error,
        Wow64Error::TooLarge {
            entries: MAX_ENTRIES + 1
        }
    );
    let error =
        CrossProcessWorkList::new(u32::MAX).expect_err("the largest count should be rejected");
    assert_eq!(error, Wow64Error::TooLarge { entries: u32::MAX });
}

#[test]
fn ours_new_zero_is_empty() {
    let mut list = CrossProcessWorkList::new(0).expect("an empty list is allowed");
    assert_eq!(list.entry_count(), 0, "wrong entry count");
    assert_eq!(
        list.pop_free(),
        None,
        "an empty free list should pop nothing"
    );
    assert_eq!(
        list.header(ListHead::Free),
        ListHeader {
            first: 0,
            counter: 0
        },
        "an empty pop should not change the counter"
    );
    let batch = list.pop_all_work();
    assert!(!batch.flush, "an empty work list should not report a flush");
    assert_eq!(
        batch.head, None,
        "an empty work list should return no entry"
    );
    assert_eq!(
        list.header(ListHead::Work).counter,
        0,
        "an empty pop_all should not change the counter"
    );
}

#[test]
fn ours_push_work_keeps_flush_pending() {
    let mut list = CrossProcessWorkList::new(2).expect("2 entries are within the limit");
    push_free(&mut list, 0);
    assert_eq!(list.pop_free(), Some(0), "the free list should pop entry 0");
    list.request_heavy_flush();
    push_work(&mut list, 0);
    assert_eq!(
        list.header(ListHead::Work).first,
        FLUSH | entry_position(8, 0),
        "a push should keep the pending flush flag"
    );
    let batch = list.pop_all_work();
    assert!(
        batch.flush,
        "the pending flush should be reported by pop_all"
    );
    assert_eq!(batch.head, Some(0), "the pushed entry should be returned");
}

#[test]
fn ours_set_entry_keeps_link() {
    let mut list = CrossProcessWorkList::new(2).expect("2 entries are within the limit");
    push_free(&mut list, 0);
    push_free(&mut list, 1);
    assert_eq!(link(&list, 1), Some(0), "entry 1 should link to entry 0");
    let entry = WorkEntry {
        id: 9,
        addr: 0x1000,
        size: 0x20,
        args: [1, 2, 3, 4],
    };
    set_entry(&mut list, 1, entry);
    assert_eq!(
        entry_at(&list, 1),
        entry,
        "set_entry should store the fields"
    );
    assert_eq!(link(&list, 1), Some(0), "set_entry should keep the link");
}

#[test]
fn ours_error_status_is_invalid_parameter() {
    let errors = [
        Wow64Error::EntryOutOfRange { index: 1, count: 1 },
        Wow64Error::TooLarge { entries: u32::MAX },
        Wow64Error::UnknownMachine { machine: ARM },
        Wow64Error::AddressOverflow { cpu_addr: 1 },
        Wow64Error::ShortCpuReserved { len: 0 },
    ];
    for error in errors {
        assert_eq!(
            error.status(),
            STATUS_INVALID_PARAMETER,
            "{error:?} should map to STATUS_INVALID_PARAMETER"
        );
    }
}

#[test]
fn ours_error_display_texts() {
    assert_eq!(
        describe(&Wow64Error::EntryOutOfRange { index: 3, count: 3 }),
        "list entry 3 is out of range for 3 entries"
    );
    assert_eq!(
        describe(&Wow64Error::TooLarge { entries: 60 }),
        "60 list entries exceed the limit of 53687089"
    );
    assert_eq!(
        describe(&Wow64Error::UnknownMachine { machine: ARM }),
        "machine 0x01c0 has no WOW64 CPU area"
    );
    assert_eq!(
        describe(&Wow64Error::AddressOverflow { cpu_addr: 0x1000 }),
        "CPU area of the block at 0x1000 overflows"
    );
    assert_eq!(
        describe(&Wow64Error::ShortCpuReserved { len: 3 }),
        "WOW64_CPURESERVED needs 4 bytes, got 3"
    );
}

#[test]
fn ours_cpu_area_short_reserved() {
    assert_eq!(
        cpu_area_info(0x1000, &[]),
        Err(Wow64Error::ShortCpuReserved { len: 0 }),
        "an empty reserved block should be rejected"
    );
    assert_eq!(
        cpu_area_info(0x1000, &[0x00, 0x00, 0x4c]),
        Err(Wow64Error::ShortCpuReserved { len: 3 }),
        "a 3-byte reserved block should be rejected"
    );
}

#[test]
fn ours_cpu_area_ignores_flags() {
    let plain = cpu_area_info(0x1000, &reserved(AMD64)).expect("AMD64 has a CPU area");
    let flagged = cpu_area_info(0x1000, &[0xff, 0xff, 0x64, 0x86])
        .expect("the Flags halfword should be ignored");
    assert_eq!(
        flagged, plain,
        "the Flags halfword should not change the result"
    );
}

#[test]
fn ours_cpu_area_overflow_cpu_plus_four() {
    let cpu = usize::MAX - 2;
    assert_eq!(
        cpu_area_info(cpu, &reserved(I386)),
        Err(Wow64Error::AddressOverflow { cpu_addr: cpu }),
        "the reserved block should not wrap past the address space"
    );
}

#[test]
fn ours_cpu_area_overflow_align() {
    let cpu = usize::MAX - 4;
    assert_eq!(
        cpu_area_info(cpu, &reserved(AMD64)),
        Err(Wow64Error::AddressOverflow { cpu_addr: cpu }),
        "aligning the context to 16 should not wrap"
    );
}

#[test]
fn ours_cpu_area_overflow_context_size() {
    let cpu = usize::MAX - 0x104;
    assert_eq!(
        cpu_area_info(cpu, &reserved(I386)),
        Err(Wow64Error::AddressOverflow { cpu_addr: cpu }),
        "the context end should not wrap"
    );
}

#[test]
fn ours_cpu_area_overflow_context_ex() {
    let cpu = usize::MAX - 0x2d3;
    assert_eq!(
        cpu_area_info(cpu, &reserved(I386)),
        Err(Wow64Error::AddressOverflow { cpu_addr: cpu }),
        "aligning the extended context should not wrap"
    );
}
