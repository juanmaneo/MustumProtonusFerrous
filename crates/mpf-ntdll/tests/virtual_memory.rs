//! Integration tests for `mpf_ntdll::virtual_memory`.
//!
//! Tests named `test_nt_virtual_*` port one case from Wine's
//! `dlls/ntdll/tests/virtual.c`. Tests named `ours_*` check behaviour of the
//! port that no Wine case reaches. Every test runs on the in-memory
//! `AddressSpace` model, so no real memory is mapped.
//!
//! # Skipped Wine cases
//!
//! - Lines 352-840 and 843-1115: `NtAllocateVirtualMemoryEx` and its
//!   placeholder paths. The port has no Ex entry point, and placeholder
//!   types are rejected (see the deviations below).
//! - Lines 1116-1537: stack guard pages. The model has no thread stacks.
//! - Lines 1538-2233: mapped sections and `NtMapViewOfSection`.
//! - Lines 2234-2348: `USER_SHARED_DATA` protection.
//! - Lines 2349-2729: direct syscall paths.
//! - Lines 2742 and 2831: NULL process handles. The model has no process.
//! - Lines 2833-2834: NULL `old_prot` output. The model returns the old
//!   protection in `ProtectOutcome` and has no output pointer.
//! - Lines 2765-2766 and 2774: writes through the returned memory. The model
//!   stores no bytes.
//! - Lines 2887-3009: `NtPrefetchVirtualMemory`.
//! - Lines 3026-3034: partial buffer reads and writes.
//! - Lines 3136-3138: buffer fill checks.
//! - Lines 3140-3254: committing a mapped section.
//! - Lines 3256-3497: image sections.
//! - Lines 3498-3812: writes to executable memory.
//!
//! # Deviations from Wine
//!
//! - `zero_bits` of 32 and of `0xffff` and above are 64-bit masks. They give
//!   `NoMemory` because no free gap fits. The C check at line 215 rejects them
//!   only on 32-bit builds.
//! - `zero_bits` of 21 gives `NoMemory`. Wine accepts `NO_MEMORY` or
//!   `INVALID_PARAMETER` (lines 175-180).
//! - `AT_ROUND_TO_PAGE` gives `InvalidParameter`. Wine accepts
//!   `INVALID_PARAMETER_5` or `INVALID_PARAMETER` (line 238).
//! - `MEM_RESERVE_PLACEHOLDER` is rejected with `InvalidParameter`. Wine
//!   checks only that the call fails (line 292).
//! - A NULL base in `protect` gives `InvalidParameter`. Wine marks that result
//!   `todo_wine` on win64.

//! - A partial release splits the view, so the rest keeps its base.

use mpf_ntdll::ntstatus::{
    STATUS_CONFLICTING_ADDRESSES, STATUS_FREE_VM_NOT_AT_BASE, STATUS_INVALID_ADDRESS,
    STATUS_INVALID_PAGE_PROTECTION, STATUS_INVALID_PARAMETER, STATUS_INVALID_PARAMETER_3,
    STATUS_INVALID_PARAMETER_4, STATUS_MEMORY_NOT_ALLOCATED, STATUS_NOT_COMMITTED,
    STATUS_NOT_MAPPED_VIEW, STATUS_NOT_SUPPORTED, STATUS_NO_MEMORY, STATUS_UNABLE_TO_FREE_VM,
};
use mpf_ntdll::virtual_memory::{
    AddressSpace, MemoryBasicInfo, MemoryRegionInfo, MemoryState, ProtectOutcome, VmError, VmRange,
    ALLOCATION_GRANULARITY, MEM_COALESCE_PLACEHOLDERS, MEM_COMMIT, MEM_DECOMMIT, MEM_LARGE_PAGES,
    MEM_PHYSICAL, MEM_PRIVATE, MEM_RELEASE, MEM_RESERVE, MEM_RESET, MEM_TOP_DOWN, MEM_WRITE_WATCH,
    PAGE_EXECUTE, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE, PAGE_GUARD, PAGE_NOACCESS,
    PAGE_NOCACHE, PAGE_READONLY, PAGE_READWRITE, PAGE_SIZE, USER_SPACE_LIMIT,
};

const PAGE_WRITECOPY: u32 = 0x08;
const PAGE_WRITECOMBINE: u32 = 0x400;
const MEM_PRESERVE_PLACEHOLDER: u32 = 0x2;
const MEM_RESERVE_PLACEHOLDER: u32 = 0x4_0000;
const AT_ROUND_TO_PAGE: u32 = 0x4000_0000;

/// Queries the region that contains `addr`, which must be mapped to a page.
fn basic(space: &AddressSpace, addr: u64) -> MemoryBasicInfo {
    space
        .query_basic(addr)
        .expect("query_basic should succeed for an address below the user limit")
}

/// Reserves and commits `size` bytes at a system-chosen base, with read-write
/// access.
fn reserve_commit(space: &mut AddressSpace, size: u64) -> VmRange {
    space
        .allocate(0, 0, size, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE)
        .expect("reserve and commit should succeed")
}

/// Checks the `RegionSize` that the query reports for `addr`.
fn check_region_size(space: &AddressSpace, addr: u64, expected: u64) {
    assert_eq!(basic(space, addr).region_size, expected);
}

#[test]
fn test_nt_virtual_allocate_simple() {
    let mut space = AddressSpace::default();
    let range = reserve_commit(&mut space, ALLOCATION_GRANULARITY);
    assert_eq!(range.size, ALLOCATION_GRANULARITY);
    assert_eq!(range.base % ALLOCATION_GRANULARITY, 0);
    let info = basic(&space, range.base);
    assert_eq!(info.state, MemoryState::Committed);
    assert_eq!(info.protect, PAGE_READWRITE);
    assert_eq!(info.allocation_protect, PAGE_READWRITE);
    assert_eq!(info.allocation_base, range.base);
    assert_eq!(info.region_size, ALLOCATION_GRANULARITY);
    assert_eq!(space.free(range.base, 0, MEM_RELEASE), Ok(range));
    assert_eq!(basic(&space, range.base).state, MemoryState::Free);
}

#[test]
fn test_nt_virtual_allocate_64k_conflict() {
    let mut space = AddressSpace::default();
    let base = reserve_commit(&mut space, ALLOCATION_GRANULARITY).base;
    assert_eq!(
        space.allocate(
            base + PAGE_SIZE,
            0,
            ALLOCATION_GRANULARITY,
            MEM_RESERVE | MEM_COMMIT,
            PAGE_READWRITE,
        ),
        Err(VmError::ConflictingAddresses)
    );
}

#[test]
fn test_nt_virtual_allocate_conflict_with_zero_bits() {
    let mut space = AddressSpace::default();
    let base = reserve_commit(&mut space, ALLOCATION_GRANULARITY).base;
    assert_eq!(
        space.allocate(
            base + PAGE_SIZE,
            12,
            ALLOCATION_GRANULARITY,
            MEM_RESERVE | MEM_COMMIT,
            PAGE_READWRITE,
        ),
        Err(VmError::ConflictingAddresses)
    );
}

#[test]
fn test_nt_virtual_allocate_zero_bits_1() {
    let mut space = AddressSpace::default();
    let range = space
        .allocate(
            0,
            1,
            ALLOCATION_GRANULARITY,
            MEM_RESERVE | MEM_COMMIT | MEM_TOP_DOWN,
            PAGE_READWRITE,
        )
        .expect("a window below 2^31 holds one granule");
    assert!(range.end() <= 1u64 << 31);
}

#[test]
fn test_nt_virtual_allocate_zero_bits_2_to_20() {
    for zero_bits in 2..=20u64 {
        let mut space = AddressSpace::default();
        let result = space.allocate(
            0,
            zero_bits,
            ALLOCATION_GRANULARITY,
            MEM_RESERVE | MEM_COMMIT,
            PAGE_READWRITE,
        );
        if zero_bits <= 15 {
            let range = result.expect("a window of 2^(32 - zero_bits) bytes holds one granule");
            assert!(range.end() <= 1u64 << (32 - zero_bits));
        } else {
            assert_eq!(result, Err(VmError::NoMemory));
        }
    }
}

#[test]
fn test_nt_virtual_allocate_zero_bits_21() {
    let mut space = AddressSpace::default();
    assert_eq!(
        space.allocate(
            0,
            21,
            ALLOCATION_GRANULARITY,
            MEM_RESERVE | MEM_COMMIT,
            PAGE_READWRITE,
        ),
        Err(VmError::NoMemory)
    );
}

#[test]
fn test_nt_virtual_allocate_zero_bits_22() {
    let mut space = AddressSpace::default();
    assert_eq!(
        space.allocate(
            0,
            22,
            ALLOCATION_GRANULARITY,
            MEM_RESERVE | MEM_COMMIT,
            PAGE_READWRITE,
        ),
        Err(VmError::InvalidParameter3)
    );
}

#[test]
fn test_nt_virtual_allocate_zero_bits_mask() {
    let mut space = AddressSpace::default();
    let range = space
        .allocate(
            0,
            0x1aaa_aaaa,
            ALLOCATION_GRANULARITY,
            MEM_RESERVE | MEM_COMMIT | MEM_TOP_DOWN,
            PAGE_READWRITE,
        )
        .expect("a 64-bit zero-bits mask leaves room for one granule");
    assert!(range.end() <= 0x2000_0000);
}

#[test]
fn test_nt_virtual_allocate_at_round_to_page() {
    let mut space = AddressSpace::default();
    assert_eq!(
        space.allocate(
            0,
            0,
            PAGE_SIZE,
            MEM_RESERVE | MEM_COMMIT | AT_ROUND_TO_PAGE,
            PAGE_READWRITE,
        ),
        Err(VmError::InvalidParameter)
    );
}

#[test]
fn test_nt_virtual_allocate_placeholder_not_success() {
    let mut space = AddressSpace::default();
    assert_eq!(
        space.allocate(
            0,
            0,
            ALLOCATION_GRANULARITY,
            MEM_RESERVE | MEM_RESERVE_PLACEHOLDER,
            PAGE_READWRITE,
        ),
        Err(VmError::InvalidParameter)
    );
}

#[test]
fn test_nt_virtual_allocate_top_down_at_limit() {
    let mut space = AddressSpace::default();
    let range = space
        .allocate(
            0,
            0,
            PAGE_SIZE,
            MEM_RESERVE | MEM_COMMIT | MEM_TOP_DOWN,
            PAGE_READWRITE,
        )
        .expect("a top-down allocation below the user limit should succeed");
    assert!(range.end() <= USER_SPACE_LIMIT);
}

#[test]
fn test_nt_virtual_allocate_hint_above_limit() {
    let mut space = AddressSpace::default();
    let hint = USER_SPACE_LIMIT + ALLOCATION_GRANULARITY;
    assert_eq!(
        space.allocate(hint, 0, PAGE_SIZE, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE),
        Err(VmError::InvalidParameter)
    );
}

#[test]
fn test_nt_virtual_allocate_hint_end_above_limit() {
    let mut space = AddressSpace::default();
    let hint = USER_SPACE_LIMIT - ALLOCATION_GRANULARITY;
    assert_eq!(
        space.allocate(
            hint,
            0,
            2 * ALLOCATION_GRANULARITY,
            MEM_RESERVE | MEM_COMMIT,
            PAGE_READWRITE,
        ),
        Err(VmError::InvalidParameter)
    );
}

#[test]
fn test_nt_virtual_free_decommit_rounds_range() {
    let mut space = AddressSpace::default();
    let base = reserve_commit(&mut space, ALLOCATION_GRANULARITY).base;
    assert_eq!(
        space.free(base + PAGE_SIZE + 0xfff, 2, MEM_DECOMMIT),
        Ok(VmRange {
            base: base + PAGE_SIZE,
            size: 2 * PAGE_SIZE,
        })
    );
    assert_eq!(basic(&space, base).state, MemoryState::Committed);
    assert_eq!(basic(&space, base).region_size, PAGE_SIZE);
    let decommitted = basic(&space, base + PAGE_SIZE);
    assert_eq!(decommitted.state, MemoryState::Reserved);
    assert_eq!(decommitted.region_size, 2 * PAGE_SIZE);
    assert_eq!(
        basic(&space, base + 3 * PAGE_SIZE).region_size,
        ALLOCATION_GRANULARITY - 3 * PAGE_SIZE
    );
}

#[test]
fn test_nt_virtual_free_not_at_base() {
    let mut space = AddressSpace::default();
    let base = reserve_commit(&mut space, ALLOCATION_GRANULARITY).base;
    assert_eq!(
        space.free(base + PAGE_SIZE + 1, 0, MEM_RELEASE),
        Err(VmError::FreeVmNotAtBase)
    );
    assert_eq!(
        space.free(base + PAGE_SIZE + 1, 0, MEM_DECOMMIT),
        Err(VmError::FreeVmNotAtBase)
    );
    check_region_size(&space, base, ALLOCATION_GRANULARITY);
}

#[test]
fn test_nt_virtual_free_decommit_size_zero_at_base() {
    let mut space = AddressSpace::default();
    let base = reserve_commit(&mut space, ALLOCATION_GRANULARITY).base;
    assert_eq!(
        space.free(base + PAGE_SIZE - 2, 0, MEM_DECOMMIT),
        Ok(VmRange { base, size: 0 })
    );

    let decommitted = basic(&space, base);
    assert_eq!(decommitted.state, MemoryState::Reserved);
    assert_eq!(decommitted.region_size, ALLOCATION_GRANULARITY);
    let region_info = space
        .query_region(base)
        .expect("query_region should find the decommitted view");
    assert_eq!(region_info.commit_size, 0);

    assert_eq!(
        space.free(base + PAGE_SIZE + 1, 0, MEM_DECOMMIT),
        Err(VmError::FreeVmNotAtBase)
    );
    let retained = basic(&space, base);
    assert_eq!(retained.state, MemoryState::Reserved);
    assert_eq!(retained.region_size, ALLOCATION_GRANULARITY);
}

#[test]
fn test_nt_virtual_free_release_rounds_size() {
    let mut space = AddressSpace::default();
    let base = reserve_commit(&mut space, ALLOCATION_GRANULARITY).base;
    assert_eq!(
        space.free(base + PAGE_SIZE - 1, 0, MEM_RELEASE),
        Ok(VmRange {
            base,
            size: ALLOCATION_GRANULARITY,
        })
    );
    assert_eq!(basic(&space, base).state, MemoryState::Free);
}

#[test]
fn test_nt_virtual_free_unable_to_free_past_view() {
    let mut space = AddressSpace::default();
    let base = reserve_commit(&mut space, ALLOCATION_GRANULARITY).base;
    assert_eq!(
        space.free(base, ALLOCATION_GRANULARITY + PAGE_SIZE, MEM_RELEASE),
        Err(VmError::UnableToFreeVm)
    );
    assert_eq!(
        space.free(base + PAGE_SIZE + 1, 0xffff, MEM_RELEASE),
        Err(VmError::UnableToFreeVm)
    );
    check_region_size(&space, base, ALLOCATION_GRANULARITY);
}

#[test]
fn test_nt_virtual_free_partial_release_then_reuse() {
    let mut space = AddressSpace::default();
    let base = reserve_commit(&mut space, ALLOCATION_GRANULARITY).base;
    assert_eq!(
        space.free(base, PAGE_SIZE, MEM_RELEASE),
        Ok(VmRange {
            base,
            size: PAGE_SIZE,
        })
    );
    assert_eq!(basic(&space, base).state, MemoryState::Free);
    assert_eq!(basic(&space, base).region_size, PAGE_SIZE);
    assert_eq!(
        space.allocate(base, 0, PAGE_SIZE, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE),
        Ok(VmRange {
            base,
            size: PAGE_SIZE,
        })
    );
    assert_eq!(basic(&space, base).state, MemoryState::Committed);
    assert_eq!(basic(&space, base).region_size, PAGE_SIZE);
    assert_eq!(
        basic(&space, base + PAGE_SIZE).allocation_base,
        base + PAGE_SIZE
    );
}

#[test]
fn test_nt_virtual_free_after_partial_release() {
    let mut space = AddressSpace::default();
    let base = reserve_commit(&mut space, ALLOCATION_GRANULARITY).base;
    space
        .free(base, PAGE_SIZE, MEM_RELEASE)
        .expect("releasing the first page should succeed");
    let rest = base + PAGE_SIZE;
    assert_eq!(
        space.free(rest, 0, MEM_RELEASE),
        Ok(VmRange {
            base: rest,
            size: ALLOCATION_GRANULARITY - PAGE_SIZE,
        })
    );
    assert_eq!(basic(&space, rest).state, MemoryState::Free);
    assert_eq!(
        space.free(rest, 0, MEM_RELEASE),
        Err(VmError::MemoryNotAllocated)
    );
}

#[test]
fn ours_partial_release_at_view_end_keeps_the_prefix() {
    let mut space = AddressSpace::default();
    let allocation = space
        .allocate(
            0,
            0,
            ALLOCATION_GRANULARITY,
            MEM_RESERVE | MEM_COMMIT,
            PAGE_READWRITE | PAGE_NOCACHE,
        )
        .expect("a non-cached allocation should succeed");
    let released_range = VmRange {
        base: allocation.end() - PAGE_SIZE,
        size: PAGE_SIZE,
    };
    assert_eq!(
        space.free(released_range.base, released_range.size, MEM_RELEASE),
        Ok(released_range),
        "releasing the final page should release exactly that page"
    );

    let retained_prefix = basic(&space, allocation.base);
    assert_eq!(
        retained_prefix.state,
        MemoryState::Committed,
        "the pages before the released suffix should remain committed"
    );
    assert_eq!(
        retained_prefix.allocation_base, allocation.base,
        "the retained prefix should keep the original allocation base"
    );
    assert_eq!(
        retained_prefix.region_size,
        allocation.size - PAGE_SIZE,
        "the retained prefix should cover every page before the released suffix"
    );
    assert_eq!(
        retained_prefix.protect,
        PAGE_READWRITE | PAGE_NOCACHE,
        "the retained prefix should keep PAGE_NOCACHE"
    );
    assert_eq!(
        retained_prefix.allocation_protect,
        PAGE_READWRITE | PAGE_NOCACHE,
        "the retained prefix should keep its allocation cache attribute"
    );
    assert_eq!(
        basic(&space, released_range.base).state,
        MemoryState::Free,
        "the released suffix should be reported as free"
    );
}

#[test]
fn ours_restoring_protection_merges_adjacent_equal_runs() {
    let mut space = AddressSpace::default();
    let allocation = reserve_commit(&mut space, 3 * PAGE_SIZE);
    let middle_page = allocation.base + PAGE_SIZE;

    space
        .protect(middle_page, PAGE_SIZE, PAGE_READONLY)
        .expect("the middle page should accept a distinct protection");
    assert_eq!(
        basic(&space, allocation.base).region_size,
        PAGE_SIZE,
        "a changed middle page should split the original run"
    );

    let restored = space
        .protect(middle_page, PAGE_SIZE, PAGE_READWRITE)
        .expect("the middle page should accept its original protection again");
    assert_eq!(
        restored.old_protect, PAGE_READONLY,
        "the second protection change should report the prior read-only state"
    );
    let merged = basic(&space, allocation.base);
    assert_eq!(
        merged.region_size, allocation.size,
        "adjacent pages with equal protection should merge into one region"
    );
    assert_eq!(
        merged.protect, PAGE_READWRITE,
        "the merged run should retain the common read-write protection"
    );
}

#[test]
fn test_nt_virtual_protect_changes_range_and_reports_old() {
    let mut space = AddressSpace::default();
    let base = reserve_commit(&mut space, ALLOCATION_GRANULARITY).base;
    assert_eq!(
        space.protect(base, ALLOCATION_GRANULARITY, PAGE_READONLY),
        Ok(ProtectOutcome {
            range: VmRange {
                base,
                size: ALLOCATION_GRANULARITY,
            },
            old_protect: PAGE_READWRITE,
        })
    );
    assert_eq!(basic(&space, base).protect, PAGE_READONLY);
    assert_eq!(
        space.protect(base, 8 * PAGE_SIZE, PAGE_READWRITE),
        Ok(ProtectOutcome {
            range: VmRange {
                base,
                size: 8 * PAGE_SIZE,
            },
            old_protect: PAGE_READONLY,
        })
    );
    assert_eq!(basic(&space, base).protect, PAGE_READWRITE);
    assert_eq!(basic(&space, base).region_size, 8 * PAGE_SIZE);
    let second_half = basic(&space, base + 8 * PAGE_SIZE);
    assert_eq!(second_half.protect, PAGE_READONLY);
    assert_eq!(second_half.region_size, 8 * PAGE_SIZE);
}

#[test]
fn ours_executable_protections_round_trip_through_queries() {
    for protection in [PAGE_EXECUTE, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE] {
        let mut space = AddressSpace::default();
        let range = space
            .allocate(0, 0, PAGE_SIZE, MEM_RESERVE | MEM_COMMIT, protection)
            .expect("an executable protection should be accepted for allocation");

        let initial_info = basic(&space, range.base);
        assert_eq!(
            initial_info.protect, protection,
            "the committed query should report protection {protection:#x}"
        );
        assert_eq!(
            initial_info.allocation_protect, protection,
            "the allocation query should retain protection {protection:#x}"
        );

        let changed = space
            .protect(range.base, PAGE_SIZE, PAGE_NOACCESS)
            .expect("an executable page should accept a new protection");
        assert_eq!(
            changed.old_protect, protection,
            "protection should report the prior executable value {protection:#x}"
        );
        assert_eq!(
            basic(&space, range.base).protect,
            PAGE_NOACCESS,
            "the query should report the replacement no-access protection"
        );
    }
}

#[test]
fn test_nt_virtual_protect_unmapped_fails() {
    let mut space = AddressSpace::default();
    assert_eq!(
        space.protect(0, PAGE_SIZE, PAGE_READWRITE),
        Err(VmError::InvalidParameter)
    );
    let base = reserve_commit(&mut space, ALLOCATION_GRANULARITY).base;
    assert_eq!(
        space.protect(base + ALLOCATION_GRANULARITY, PAGE_SIZE, PAGE_READWRITE),
        Err(VmError::InvalidParameter)
    );
}

#[test]
fn test_nt_virtual_protect_reserved_not_committed() {
    let mut space = AddressSpace::default();
    let base = space
        .allocate(0, 0, ALLOCATION_GRANULARITY, MEM_RESERVE, PAGE_READWRITE)
        .expect("reserve should succeed")
        .base;
    assert_eq!(
        space.protect(base, PAGE_SIZE, PAGE_READONLY),
        Err(VmError::NotCommitted)
    );
    assert_eq!(basic(&space, base).state, MemoryState::Reserved);
    space
        .allocate(base, 0, ALLOCATION_GRANULARITY, MEM_COMMIT, PAGE_READWRITE)
        .expect("committing the reserved range should succeed");
    assert_eq!(
        space.protect(base, PAGE_SIZE, PAGE_READONLY),
        Ok(ProtectOutcome {
            range: VmRange {
                base,
                size: PAGE_SIZE,
            },
            old_protect: PAGE_READWRITE,
        })
    );
}

#[test]
fn test_nt_virtual_protect_partial_page() {
    let mut space = AddressSpace::default();
    let base = reserve_commit(&mut space, ALLOCATION_GRANULARITY).base;
    assert_eq!(
        space.protect(base + 1, 1, PAGE_READONLY),
        Ok(ProtectOutcome {
            range: VmRange {
                base,
                size: PAGE_SIZE,
            },
            old_protect: PAGE_READWRITE,
        })
    );
    assert_eq!(basic(&space, base).protect, PAGE_READONLY);
    assert_eq!(basic(&space, base).region_size, PAGE_SIZE);
    let rest = basic(&space, base + PAGE_SIZE);
    assert_eq!(rest.protect, PAGE_READWRITE);
    assert_eq!(rest.region_size, ALLOCATION_GRANULARITY - PAGE_SIZE);
}

#[test]
fn test_nt_virtual_query_region_information() {
    let mut space = AddressSpace::default();
    let base = space
        .allocate(0, 0, ALLOCATION_GRANULARITY, MEM_RESERVE, PAGE_READWRITE)
        .expect("reserve should succeed")
        .base;
    assert_eq!(
        space.query_region(base),
        Ok(MemoryRegionInfo {
            allocation_base: base,
            allocation_protect: PAGE_READWRITE,
            region_size: ALLOCATION_GRANULARITY,
            commit_size: 0,
        })
    );
    space
        .allocate(base, 0, ALLOCATION_GRANULARITY, MEM_COMMIT, PAGE_READWRITE)
        .expect("committing the reserved range should succeed");
    let committed = space
        .query_region(base)
        .expect("the view should still exist");
    assert_eq!(committed.commit_size, ALLOCATION_GRANULARITY);
    space
        .protect(base + PAGE_SIZE, PAGE_SIZE, PAGE_NOACCESS)
        .expect("protecting a committed page should succeed");
    let protected = space
        .query_region(base + PAGE_SIZE)
        .expect("the view should still exist");
    assert_eq!(protected.allocation_base, base);
    assert_eq!(protected.region_size, ALLOCATION_GRANULARITY);
    assert_eq!(protected.commit_size, ALLOCATION_GRANULARITY);
    assert_eq!(
        space.free(base, 0, MEM_RELEASE),
        Ok(VmRange {
            base,
            size: ALLOCATION_GRANULARITY,
        })
    );
    assert_eq!(space.query_region(base), Err(VmError::InvalidAddress));
}

#[test]
fn test_nt_virtual_check_region_size() {
    let mut space = AddressSpace::default();
    let base = reserve_commit(&mut space, ALLOCATION_GRANULARITY).base;
    check_region_size(&space, base, ALLOCATION_GRANULARITY);
    space
        .protect(base, PAGE_SIZE, PAGE_READONLY)
        .expect("protecting the first page should succeed");
    check_region_size(&space, base, PAGE_SIZE);
    check_region_size(&space, base + PAGE_SIZE, ALLOCATION_GRANULARITY - PAGE_SIZE);
}

#[test]
fn ours_allocate_zero_size() {
    let mut space = AddressSpace::default();
    assert_eq!(
        space.allocate(0, 0, 0, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE),
        Err(VmError::InvalidParameter)
    );
}

#[test]
fn ours_allocate_zero_bits_gap() {
    let cases = [
        (22, VmError::InvalidParameter3),
        (31, VmError::InvalidParameter3),
        (33, VmError::InvalidParameter3),
        (0xfffe, VmError::InvalidParameter3),
        (32, VmError::NoMemory),
        (0xffff, VmError::NoMemory),
    ];
    for (zero_bits, expected) in cases {
        let mut space = AddressSpace::default();
        assert_eq!(
            space.allocate(
                0,
                zero_bits,
                ALLOCATION_GRANULARITY,
                MEM_RESERVE | MEM_COMMIT,
                PAGE_READWRITE,
            ),
            Err(expected),
            "zero_bits {zero_bits:#x}"
        );
    }
}

#[test]
fn ours_allocate_unknown_type_bits() {
    let mut space = AddressSpace::default();
    assert_eq!(
        space.allocate(0, 0, PAGE_SIZE, MEM_COMMIT | MEM_DECOMMIT, PAGE_READWRITE),
        Err(VmError::InvalidParameter)
    );
    assert_eq!(
        space.allocate(0, 0, PAGE_SIZE, MEM_RELEASE, PAGE_READWRITE),
        Err(VmError::InvalidParameter)
    );
}

#[test]
fn ours_allocate_size_above_limit() {
    let mut space = AddressSpace::default();
    assert_eq!(
        space.allocate(
            0,
            0,
            USER_SPACE_LIMIT + 1,
            MEM_RESERVE | MEM_COMMIT,
            PAGE_READWRITE,
        ),
        Err(VmError::InvalidParameter)
    );
}

#[test]
fn ours_allocate_hint_overflow() {
    let mut space = AddressSpace::default();
    assert_eq!(
        space.allocate(u64::MAX - 0xfff, 0, 0x2000, MEM_RESERVE, PAGE_READWRITE),
        Err(VmError::InvalidParameter)
    );
}

#[test]
fn ours_allocate_round_up_overflow() {
    let mut space = AddressSpace::default();
    assert_eq!(
        space.allocate(
            u64::MAX - 0x1f,
            0,
            0x10,
            MEM_RESERVE | MEM_COMMIT,
            PAGE_READWRITE,
        ),
        Err(VmError::InvalidParameter)
    );
}

#[test]
fn ours_allocate_hint_below_granularity() {
    let mut space = AddressSpace::default();
    assert_eq!(
        space.allocate(
            0xffff,
            0,
            PAGE_SIZE,
            MEM_RESERVE | MEM_COMMIT,
            PAGE_READWRITE
        ),
        Err(VmError::InvalidParameter)
    );
}

#[test]
fn ours_allocate_hint_up_to_limit() {
    let mut space = AddressSpace::default();
    let base = USER_SPACE_LIMIT - ALLOCATION_GRANULARITY;
    assert_eq!(
        space.allocate(
            base,
            0,
            ALLOCATION_GRANULARITY,
            MEM_RESERVE | MEM_COMMIT,
            PAGE_READWRITE,
        ),
        Ok(VmRange {
            base,
            size: ALLOCATION_GRANULARITY,
        })
    );
}

#[test]
fn ours_allocate_hint_ignores_zero_bits() {
    let mut space = AddressSpace::default();
    let hint = 0x1_0000_0000;
    assert_eq!(
        space.allocate(
            hint,
            1,
            ALLOCATION_GRANULARITY,
            MEM_RESERVE | MEM_COMMIT,
            PAGE_READWRITE,
        ),
        Ok(VmRange {
            base: hint,
            size: ALLOCATION_GRANULARITY,
        })
    );
}

#[test]
fn ours_allocate_top_down_alone_fails() {
    let mut space = AddressSpace::default();
    assert_eq!(
        space.allocate(0, 0, PAGE_SIZE, MEM_TOP_DOWN, PAGE_READWRITE),
        Err(VmError::InvalidParameter)
    );
    assert_eq!(
        space.allocate(
            ALLOCATION_GRANULARITY,
            0,
            PAGE_SIZE,
            MEM_TOP_DOWN,
            PAGE_READWRITE,
        ),
        Err(VmError::InvalidParameter)
    );
    assert_eq!(
        basic(&space, ALLOCATION_GRANULARITY).state,
        MemoryState::Free
    );
}

#[test]
fn ours_allocate_unsupported_features() {
    for flag in [MEM_PHYSICAL, MEM_LARGE_PAGES, MEM_WRITE_WATCH] {
        let mut space = AddressSpace::default();
        let expected_error = if flag == MEM_LARGE_PAGES {
            VmError::InvalidParameter
        } else {
            VmError::NotSupported
        };
        assert_eq!(
            space.allocate(
                0,
                0,
                ALLOCATION_GRANULARITY,
                MEM_RESERVE | flag,
                PAGE_READWRITE,
            ),
            Err(expected_error),
            "flag {flag:#x}"
        );
        assert_eq!(
            space.query_region(ALLOCATION_GRANULARITY),
            Err(VmError::InvalidAddress)
        );
    }
}

#[test]
fn ours_allocate_physical_alone() {
    let mut space = AddressSpace::default();
    assert_eq!(
        space.allocate(0, 0, PAGE_SIZE, MEM_PHYSICAL, PAGE_READWRITE),
        Err(VmError::InvalidParameter)
    );
}

#[test]
fn ours_allocate_bad_protect_null_hint() {
    let mut space = AddressSpace::default();
    assert_eq!(
        space.allocate(0, 0, PAGE_SIZE, MEM_RESERVE | MEM_COMMIT, 0),
        Err(VmError::InvalidPageProtection)
    );
    assert_eq!(
        basic(&space, ALLOCATION_GRANULARITY).state,
        MemoryState::Free
    );
}

#[test]
fn ours_allocate_bad_protect_reserve_branch() {
    let mut space = AddressSpace::default();
    assert_eq!(
        space.allocate(
            ALLOCATION_GRANULARITY,
            0,
            PAGE_SIZE,
            MEM_RESERVE,
            PAGE_WRITECOPY,
        ),
        Err(VmError::InvalidPageProtection)
    );
    assert_eq!(
        basic(&space, ALLOCATION_GRANULARITY).state,
        MemoryState::Free
    );
}

#[test]
fn ours_allocate_bad_protect_commit_branch() {
    let mut space = AddressSpace::default();
    let base = space
        .allocate(0, 0, ALLOCATION_GRANULARITY, MEM_RESERVE, PAGE_READWRITE)
        .expect("reserve should succeed")
        .base;
    assert_eq!(
        space.allocate(base, 0, PAGE_SIZE, MEM_COMMIT, 0),
        Err(VmError::InvalidPageProtection)
    );
    assert_eq!(basic(&space, base).state, MemoryState::Reserved);
}

#[test]
fn ours_allocate_commit_unmapped() {
    let mut space = AddressSpace::default();
    assert_eq!(
        space.allocate(
            ALLOCATION_GRANULARITY,
            0,
            PAGE_SIZE,
            MEM_COMMIT,
            PAGE_READWRITE,
        ),
        Err(VmError::NotMappedView)
    );
}

#[test]
fn ours_allocate_reset_unmapped() {
    let mut space = AddressSpace::default();
    assert_eq!(
        space.allocate(ALLOCATION_GRANULARITY, 0, PAGE_SIZE, MEM_RESET, 0),
        Err(VmError::NotMappedView)
    );
}

#[test]
fn ours_allocate_reset_ignores_protect() {
    let mut space = AddressSpace::default();
    let base = reserve_commit(&mut space, ALLOCATION_GRANULARITY).base;
    assert_eq!(
        space.allocate(base, 0, PAGE_SIZE, MEM_RESET, 0),
        Ok(VmRange {
            base,
            size: PAGE_SIZE,
        })
    );
    let info = basic(&space, base);
    assert_eq!(info.state, MemoryState::Committed);
    assert_eq!(info.protect, PAGE_READWRITE);
}

#[test]
fn ours_allocate_size_rounds_to_page() {
    let mut space = AddressSpace::default();
    let range = space
        .allocate(
            0,
            0,
            PAGE_SIZE + 1,
            MEM_RESERVE | MEM_COMMIT,
            PAGE_READWRITE,
        )
        .expect("a size just above one page should round up to two pages");
    assert_eq!(range.size, 2 * PAGE_SIZE);
}

#[test]
fn ours_allocate_top_down_monotonic() {
    let mut space = AddressSpace::default();
    let first = space
        .allocate(
            0,
            0,
            ALLOCATION_GRANULARITY,
            MEM_RESERVE | MEM_COMMIT | MEM_TOP_DOWN,
            PAGE_READWRITE,
        )
        .expect("the first top-down allocation should succeed");
    let second = space
        .allocate(
            0,
            0,
            ALLOCATION_GRANULARITY,
            MEM_RESERVE | MEM_COMMIT | MEM_TOP_DOWN,
            PAGE_READWRITE,
        )
        .expect("the second top-down allocation should succeed");
    assert!(second.base < first.base);
    assert!(second.end() <= first.base);
}

#[test]
fn ours_allocate_freed_gap_reused() {
    let mut space = AddressSpace::default();
    let first = reserve_commit(&mut space, ALLOCATION_GRANULARITY);
    let second = reserve_commit(&mut space, ALLOCATION_GRANULARITY);
    assert!(second.base > first.base);
    space
        .free(first.base, 0, MEM_RELEASE)
        .expect("releasing the first view should succeed");
    let third = reserve_commit(&mut space, ALLOCATION_GRANULARITY);
    assert_eq!(third.base, first.base);
}

#[test]
fn ours_nocache_is_retained_across_reserve_commit_and_protect() {
    let mut space = AddressSpace::default();
    let range = space
        .allocate(
            0,
            0,
            PAGE_SIZE,
            MEM_RESERVE,
            PAGE_READWRITE | PAGE_NOCACHE | PAGE_WRITECOMBINE,
        )
        .expect("a non-cached reservation should succeed");
    let reserved = basic(&space, range.base);
    assert_eq!(
        reserved.state,
        MemoryState::Reserved,
        "the initial allocation should remain reserved"
    );
    assert_eq!(
        reserved.allocation_protect,
        PAGE_READWRITE | PAGE_NOCACHE,
        "allocation protection should retain PAGE_NOCACHE but ignore PAGE_WRITECOMBINE"
    );

    let committed_range = space
        .allocate(range.base, 0, PAGE_SIZE, MEM_COMMIT, PAGE_READWRITE)
        .expect("the reserved page should commit");
    assert_eq!(
        committed_range, range,
        "the commit should stay in the reservation"
    );
    let committed = basic(&space, range.base);
    assert_eq!(
        committed.protect,
        PAGE_READWRITE | PAGE_NOCACHE,
        "committed protection should include the view's PAGE_NOCACHE attribute"
    );
    assert_eq!(
        committed.allocation_protect,
        PAGE_READWRITE | PAGE_NOCACHE,
        "committing should not lose the allocation's PAGE_NOCACHE attribute"
    );

    let changed = space
        .protect(range.base, PAGE_SIZE, PAGE_READONLY)
        .expect("the committed page should accept read-only protection");
    assert_eq!(
        changed.old_protect,
        PAGE_READWRITE | PAGE_NOCACHE,
        "the old protection should include the view's PAGE_NOCACHE attribute"
    );
    let protected = basic(&space, range.base);
    assert_eq!(
        protected.protect,
        PAGE_READONLY | PAGE_NOCACHE,
        "changing access should keep the view's PAGE_NOCACHE attribute"
    );
    assert_eq!(
        protected.allocation_protect,
        PAGE_READWRITE | PAGE_NOCACHE,
        "changing access should not alter the allocation protection"
    );
    let region_info = space
        .query_region(range.base)
        .expect("the view should still be queryable after protection changes");
    assert_eq!(
        region_info.allocation_protect,
        PAGE_READWRITE | PAGE_NOCACHE,
        "region information should retain the allocation's PAGE_NOCACHE attribute"
    );
}

#[test]
fn ours_guard_round_trip() {
    let mut space = AddressSpace::default();
    let base = space
        .allocate(
            0,
            0,
            ALLOCATION_GRANULARITY,
            MEM_RESERVE | MEM_COMMIT,
            PAGE_READWRITE | PAGE_GUARD,
        )
        .expect("a guarded allocation should succeed")
        .base;
    let info = basic(&space, base);
    assert_eq!(info.protect, PAGE_READWRITE | PAGE_GUARD);
    assert_eq!(info.allocation_protect, PAGE_READWRITE | PAGE_GUARD);
    assert_eq!(
        space.protect(base, PAGE_SIZE, PAGE_READWRITE),
        Ok(ProtectOutcome {
            range: VmRange {
                base,
                size: PAGE_SIZE,
            },
            old_protect: PAGE_READWRITE | PAGE_GUARD,
        })
    );
    assert_eq!(basic(&space, base).protect, PAGE_READWRITE);
}

#[test]
fn ours_adjacent_reservations_not_merged() {
    let mut space = AddressSpace::default();
    let low = 0x10_0000;
    let high = low + ALLOCATION_GRANULARITY;
    space
        .allocate(low, 0, ALLOCATION_GRANULARITY, MEM_RESERVE, PAGE_READWRITE)
        .expect("the first reservation should succeed");
    space
        .allocate(high, 0, ALLOCATION_GRANULARITY, MEM_RESERVE, PAGE_READWRITE)
        .expect("the adjacent reservation should succeed");
    let low_info = space
        .query_region(low)
        .expect("the first view should exist");
    assert_eq!(low_info.allocation_base, low);
    assert_eq!(low_info.region_size, ALLOCATION_GRANULARITY);
    let high_info = space
        .query_region(high)
        .expect("the second view should exist");
    assert_eq!(high_info.allocation_base, high);
}

#[test]
fn ours_commit_spanning_two_views() {
    let mut space = AddressSpace::default();
    let low = 0x10_0000;
    let high = low + ALLOCATION_GRANULARITY;
    space
        .allocate(low, 0, ALLOCATION_GRANULARITY, MEM_RESERVE, PAGE_READWRITE)
        .expect("the first reservation should succeed");
    space
        .allocate(high, 0, ALLOCATION_GRANULARITY, MEM_RESERVE, PAGE_READWRITE)
        .expect("the adjacent reservation should succeed");
    assert_eq!(
        space.allocate(
            low,
            0,
            2 * ALLOCATION_GRANULARITY,
            MEM_COMMIT,
            PAGE_READWRITE,
        ),
        Err(VmError::NotMappedView)
    );
    assert_eq!(basic(&space, low).state, MemoryState::Reserved);
}

#[test]
fn ours_free_overflowing_size() {
    let mut space = AddressSpace::default();
    let base = reserve_commit(&mut space, ALLOCATION_GRANULARITY).base;
    assert_eq!(
        space.free(base + PAGE_SIZE, u64::MAX, MEM_RELEASE),
        Err(VmError::InvalidParameter)
    );
}

#[test]
fn ours_free_base_zero() {
    let mut space = AddressSpace::default();
    assert_eq!(
        space.free(0, PAGE_SIZE, MEM_RELEASE),
        Err(VmError::InvalidParameter)
    );
    assert_eq!(
        space.free(PAGE_SIZE - 1, 0, MEM_RELEASE),
        Err(VmError::InvalidParameter)
    );
}

#[test]
fn ours_free_unallocated() {
    let mut space = AddressSpace::default();
    assert_eq!(
        space.free(ALLOCATION_GRANULARITY, PAGE_SIZE, MEM_RELEASE),
        Err(VmError::MemoryNotAllocated)
    );
}

#[test]
fn ours_free_coalesce_alone_fails() {
    let mut space = AddressSpace::default();
    let base = reserve_commit(&mut space, ALLOCATION_GRANULARITY).base;
    assert_eq!(
        space.free(base, PAGE_SIZE, MEM_COALESCE_PLACEHOLDERS),
        Err(VmError::InvalidParameter4)
    );
    check_region_size(&space, base, ALLOCATION_GRANULARITY);
}

#[test]
fn ours_free_coalescing_overrun_is_not_supported_without_mutating_the_view() {
    let mut space = AddressSpace::default();
    let allocation = reserve_commit(&mut space, ALLOCATION_GRANULARITY);
    assert_eq!(
        space.free(
            allocation.base,
            allocation.size + PAGE_SIZE,
            MEM_RELEASE | MEM_COALESCE_PLACEHOLDERS,
        ),
        Err(VmError::NotSupported),
        "placeholder coalescing should be reported as unsupported even for an overrun"
    );
    let retained = basic(&space, allocation.base);
    assert_eq!(
        retained.state,
        MemoryState::Committed,
        "a rejected coalescing release should leave the view committed"
    );
    assert_eq!(
        retained.region_size, allocation.size,
        "a rejected coalescing release should leave the view size unchanged"
    );
}

#[test]
fn ours_free_placeholder_release_not_supported() {
    let mut space = AddressSpace::default();
    let base = reserve_commit(&mut space, ALLOCATION_GRANULARITY).base;
    assert_eq!(
        space.free(base, 0, MEM_RELEASE | MEM_PRESERVE_PLACEHOLDER),
        Err(VmError::NotSupported)
    );
    assert_eq!(
        space.free(base, 0, MEM_RELEASE | MEM_COALESCE_PLACEHOLDERS),
        Err(VmError::NotSupported)
    );
    check_region_size(&space, base, ALLOCATION_GRANULARITY);
}

#[test]
fn ours_free_invalid_type() {
    let mut space = AddressSpace::default();
    let base = reserve_commit(&mut space, ALLOCATION_GRANULARITY).base;
    assert_eq!(
        space.free(base, PAGE_SIZE, 0),
        Err(VmError::InvalidParameter)
    );
    assert_eq!(
        space.free(base, PAGE_SIZE, MEM_DECOMMIT | MEM_RELEASE),
        Err(VmError::InvalidParameter)
    );
    check_region_size(&space, base, ALLOCATION_GRANULARITY);
}

#[test]
fn ours_protect_zero_size() {
    let mut space = AddressSpace::default();
    let base = reserve_commit(&mut space, ALLOCATION_GRANULARITY).base;
    assert_eq!(
        space.protect(base, 0, PAGE_READONLY),
        Err(VmError::InvalidParameter)
    );
}

#[test]
fn ours_protect_range_overflow() {
    let mut space = AddressSpace::default();
    let base = reserve_commit(&mut space, ALLOCATION_GRANULARITY).base;
    assert_eq!(
        space.protect(base + PAGE_SIZE, u64::MAX, PAGE_READONLY),
        Err(VmError::InvalidParameter)
    );
}

#[test]
fn ours_protect_copy_on_write() {
    let mut space = AddressSpace::default();
    let base = reserve_commit(&mut space, ALLOCATION_GRANULARITY).base;
    assert_eq!(
        space.protect(base, PAGE_SIZE, PAGE_WRITECOPY),
        Err(VmError::InvalidPageProtection)
    );
    assert_eq!(basic(&space, base).protect, PAGE_READWRITE);
}

#[test]
fn ours_protect_partial_commit() {
    let mut space = AddressSpace::default();
    let base = space
        .allocate(0, 0, ALLOCATION_GRANULARITY, MEM_RESERVE, PAGE_READWRITE)
        .expect("reserve should succeed")
        .base;
    space
        .allocate(base, 0, PAGE_SIZE, MEM_COMMIT, PAGE_READWRITE)
        .expect("committing the first page should succeed");
    assert_eq!(
        space.protect(base, ALLOCATION_GRANULARITY, PAGE_READONLY),
        Err(VmError::NotCommitted)
    );
    let info = basic(&space, base);
    assert_eq!(info.state, MemoryState::Committed);
    assert_eq!(info.protect, PAGE_READWRITE);
    assert_eq!(info.region_size, PAGE_SIZE);
}

#[test]
fn ours_protect_across_views() {
    let mut space = AddressSpace::default();
    let low = 0x10_0000;
    let high = low + ALLOCATION_GRANULARITY;
    space
        .allocate(
            low,
            0,
            ALLOCATION_GRANULARITY,
            MEM_RESERVE | MEM_COMMIT,
            PAGE_READWRITE,
        )
        .expect("the first view should succeed");
    space
        .allocate(
            high,
            0,
            ALLOCATION_GRANULARITY,
            MEM_RESERVE | MEM_COMMIT,
            PAGE_READWRITE,
        )
        .expect("the second view should succeed");
    assert_eq!(
        space.protect(low, 2 * ALLOCATION_GRANULARITY, PAGE_READONLY),
        Err(VmError::InvalidParameter)
    );
}

#[test]
fn ours_query_basic_free_region() {
    let mut space = AddressSpace::default();
    let low = 0x10_0000;
    let end = low + ALLOCATION_GRANULARITY;
    space
        .allocate(low, 0, ALLOCATION_GRANULARITY, MEM_RESERVE, PAGE_READWRITE)
        .expect("reserve should succeed");
    let after = basic(&space, end);
    assert_eq!(after.base, end);
    assert_eq!(after.state, MemoryState::Free);
    assert_eq!(after.region_size, USER_SPACE_LIMIT - end);
    assert_eq!(after.protect, PAGE_NOACCESS);
    assert_eq!(after.allocation_base, 0);
    assert_eq!(after.allocation_protect, 0);
    assert_eq!(after.mem_type, 0);
    assert_eq!(basic(&space, 0).region_size, low);
}

#[test]
fn ours_query_basic_reserved_state() {
    let mut space = AddressSpace::default();
    let low = 0x10_0000;
    space
        .allocate(low, 0, ALLOCATION_GRANULARITY, MEM_RESERVE, PAGE_READWRITE)
        .expect("reserve should succeed");
    let info = basic(&space, low);
    assert_eq!(info.state, MemoryState::Reserved);
    assert_eq!(info.protect, 0);
    assert_eq!(info.allocation_base, low);
    assert_eq!(info.allocation_protect, PAGE_READWRITE);
    assert_eq!(info.region_size, ALLOCATION_GRANULARITY);
    assert_eq!(info.mem_type, MEM_PRIVATE);
}

#[test]
fn ours_query_basic_rounds_down() {
    let mut space = AddressSpace::default();
    let low = 0x10_0000;
    space
        .allocate(low, 0, ALLOCATION_GRANULARITY, MEM_RESERVE, PAGE_READWRITE)
        .expect("reserve should succeed");
    let info = basic(&space, low + 0x123);
    assert_eq!(info.base, low);
    assert_eq!(info.region_size, ALLOCATION_GRANULARITY);
}

#[test]
fn ours_query_basic_splits_on_protect() {
    let mut space = AddressSpace::default();
    let base = reserve_commit(&mut space, ALLOCATION_GRANULARITY).base;
    space
        .protect(base, PAGE_SIZE, PAGE_READONLY)
        .expect("protecting the first page should succeed");
    let first = basic(&space, base);
    assert_eq!(first.state, MemoryState::Committed);
    assert_eq!(first.protect, PAGE_READONLY);
    assert_eq!(first.region_size, PAGE_SIZE);
    assert_eq!(first.allocation_protect, PAGE_READWRITE);
    assert_eq!(
        basic(&space, base + PAGE_SIZE).region_size,
        ALLOCATION_GRANULARITY - PAGE_SIZE
    );
}

#[test]
fn ours_query_past_limit() {
    let space = AddressSpace::default();
    assert_eq!(
        space.query_basic(USER_SPACE_LIMIT).err(),
        Some(VmError::InvalidParameter)
    );
    assert_eq!(
        space.query_region(USER_SPACE_LIMIT),
        Err(VmError::InvalidParameter)
    );
    assert_eq!(
        space.query_region(ALLOCATION_GRANULARITY),
        Err(VmError::InvalidAddress)
    );
}

#[test]
fn ours_error_status_table() {
    let cases = [
        (VmError::InvalidParameter, STATUS_INVALID_PARAMETER),
        (VmError::InvalidParameter3, STATUS_INVALID_PARAMETER_3),
        (VmError::InvalidParameter4, STATUS_INVALID_PARAMETER_4),
        (
            VmError::InvalidPageProtection,
            STATUS_INVALID_PAGE_PROTECTION,
        ),
        (VmError::ConflictingAddresses, STATUS_CONFLICTING_ADDRESSES),
        (VmError::NoMemory, STATUS_NO_MEMORY),
        (VmError::NotMappedView, STATUS_NOT_MAPPED_VIEW),
        (VmError::MemoryNotAllocated, STATUS_MEMORY_NOT_ALLOCATED),
        (VmError::FreeVmNotAtBase, STATUS_FREE_VM_NOT_AT_BASE),
        (VmError::UnableToFreeVm, STATUS_UNABLE_TO_FREE_VM),
        (VmError::NotCommitted, STATUS_NOT_COMMITTED),
        (VmError::InvalidAddress, STATUS_INVALID_ADDRESS),
        (VmError::NotSupported, STATUS_NOT_SUPPORTED),
    ];
    for (error, status) in cases {
        assert_eq!(error.status(), status, "{error}");
    }
}

#[test]
fn ours_error_display_messages() {
    let cases = [
        (VmError::InvalidParameter, "invalid parameter"),
        (
            VmError::InvalidParameter3,
            "invalid parameter 3 (zero bits)",
        ),
        (
            VmError::InvalidParameter4,
            "invalid parameter 4 (free type)",
        ),
        (VmError::InvalidPageProtection, "invalid page protection"),
        (VmError::ConflictingAddresses, "conflicting addresses"),
        (VmError::NoMemory, "no memory in the requested range"),
        (
            VmError::NotMappedView,
            "range is not inside one mapped view",
        ),
        (VmError::MemoryNotAllocated, "memory is not allocated"),
        (
            VmError::FreeVmNotAtBase,
            "free is not at the base of the allocation",
        ),
        (VmError::UnableToFreeVm, "unable to free the range"),
        (VmError::NotCommitted, "range is not committed"),
        (VmError::InvalidAddress, "invalid address"),
        (VmError::NotSupported, "operation is not supported"),
    ];
    for (error, message) in cases {
        assert_eq!(error.to_string(), message);
    }
}

#[test]
fn ours_error_is_boxed_error() {
    let boxed: Box<dyn std::error::Error> = Box::new(VmError::NoMemory);
    assert_eq!(boxed.to_string(), "no memory in the requested range");
}

#[test]
fn ours_range_end() {
    let range = VmRange {
        base: 0x1000,
        size: 0x2000,
    };
    assert_eq!(range.end(), 0x3000);
}

#[test]
fn ours_clone_is_independent() {
    let mut original = AddressSpace::default();
    let base = reserve_commit(&mut original, ALLOCATION_GRANULARITY).base;
    let mut copy = original.clone();
    assert_eq!(
        copy.free(base, 0, MEM_RELEASE),
        Ok(VmRange {
            base,
            size: ALLOCATION_GRANULARITY,
        })
    );
    assert_eq!(basic(&copy, base).state, MemoryState::Free);
    assert_eq!(basic(&original, base).state, MemoryState::Committed);
}

#[test]
fn ours_spaces_are_separate() {
    let mut first = AddressSpace::default();
    let mut second = AddressSpace::default();
    let first_range = reserve_commit(&mut first, ALLOCATION_GRANULARITY);
    let second_range = reserve_commit(&mut second, ALLOCATION_GRANULARITY);
    assert_eq!(first_range, second_range);
}
