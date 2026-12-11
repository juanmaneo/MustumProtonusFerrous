//! Safe model of the pure parts of Wine `dlls/ntdll/virtual.c`, as used by
//! `NtAllocateVirtualMemory`, `NtFreeVirtualMemory`, `NtProtectVirtualMemory`
//! and `NtQueryVirtualMemory` in `dlls/ntdll/unix/virtual.c`.
//!
//! Port notes:
//! - The C `file_view` list is the owned [`AddressSpace`]: a `Vec` of views
//!   sorted by base address, with no two views overlapping. There are no
//!   globals, so each space is independent.
//! - A view holds runs. A run is a page count with one state: reserved, or
//!   committed with one protection. Equal neighbours are merged, which gives
//!   the region sizes that Wine's `get_region_size` reports.
//! - Placement follows `alloc_free_area`: the first free gap whose 64 KiB
//!   aligned start fits the size, or the last such gap with `MEM_TOP_DOWN`.
//!   The search stops at the zero-bits limit.
//! - Zero bits follow `get_zero_bits_limit`. A value below 32 is a count of
//!   high bits. A value of 32 or more is a mask, and its highest set bit gives
//!   the limit.
//! - Protection words follow `get_vprot_flags`. The low byte selects the
//!   access, and `PAGE_GUARD` is kept as a flag. `PAGE_NOCACHE` is stored on its
//!   view and reported in queries; `PAGE_WRITECOMBINE` is accepted but ignored.
//! - The NTSTATUS codes come from [`VmError::status`].
//!
//! # Deviations
//!
//! - A size above [`USER_SPACE_LIMIT`] returns `InvalidParameter`. C returns
//!   `STATUS_WORKING_SET_LIMIT_RANGE`, which needs a working-set limit that this
//!   model does not have.
//! - `MEM_PHYSICAL` and `MEM_WRITE_WATCH` return `NotSupported` from
//!   [`AddressSpace::allocate`]. Large-page allocations validate the commit flag
//!   and rounded size; valid requests return `PrivilegeNotHeld` because the
//!   model does not hold the required privilege.
//! - [`AddressSpace::free`] returns `InvalidParameter` when the range overflows
//!   the address space. C wraps the size around.
//! - [`AddressSpace::protect`] rejects `size == 0` with `InvalidParameter`. In C
//!   the result depends on a `vprot` that is never set.
//! - [`AddressSpace::protect`] does not write the old protection on failure. C
//!   writes `PAGE_NOACCESS` to that out-parameter, and here the error is
//!   returned instead.

//! - Placement is decided by this model, not by the host address space, so the
//!   chosen addresses can differ from Wine's.
//!
//! # Out of scope
//!
//! - Placeholders and the Ex API: `MEM_RESERVE_PLACEHOLDER`,
//!   `MEM_REPLACE_PLACEHOLDER`, `AT_ROUND_TO_PAGE`, placeholder coalescing and
//!   `NtAllocateVirtualMemoryEx`. Placeholder free types return `NotSupported`
//!   or `InvalidParameter4` as described on [`AddressSpace::free`].
//! - DOS memory (a hint of 1 with size `0x110000`). Such a hint is rejected.
//! - Mapped sections (`NtMapViewOfSection`) and file-backed views.
//! - The host address space: `mmap`, `mprotect`, reserved areas and the
//!   working-set limit.
//! - Cross-process allocation, which needs a process handle other than the
//!   current process and the wineserver APC.
//! - Stack and guard-page allocation, image views, execution writes and write
//!   watch.
//! - The length checks of `NtQueryVirtualMemory` for partial buffers.
//! - A NULL old-protection pointer. Rust returns the old protection in `Ok`.

use std::fmt;

use crate::ntstatus::{
    NtStatus, STATUS_CONFLICTING_ADDRESSES, STATUS_FREE_VM_NOT_AT_BASE, STATUS_INVALID_ADDRESS,
    STATUS_INVALID_PAGE_PROTECTION, STATUS_INVALID_PARAMETER, STATUS_INVALID_PARAMETER_3,
    STATUS_INVALID_PARAMETER_4, STATUS_MEMORY_NOT_ALLOCATED, STATUS_NOT_COMMITTED,
    STATUS_NOT_MAPPED_VIEW, STATUS_NOT_SUPPORTED, STATUS_NO_MEMORY, STATUS_PRIVILEGE_NOT_HELD,
    STATUS_UNABLE_TO_FREE_VM,
};

/// An address in the simulated user address space.
pub type Address = u64;

/// Page size, `PAGE_SIZE` in `winnt.h` for the targets Wine supports.
pub const PAGE_SIZE: u64 = 0x1000;
/// Allocation granularity. A region that is not placed by the caller starts on
/// a boundary of this size.
pub const ALLOCATION_GRANULARITY: u64 = 0x10000;
/// First address past the user address space, Wine's `user_space_limit`.
pub const USER_SPACE_LIMIT: u64 = 0x7fff_ffff_0000;

/// `PAGE_NOACCESS`.
pub const PAGE_NOACCESS: u32 = 0x01;
/// `PAGE_READONLY`.
pub const PAGE_READONLY: u32 = 0x02;
/// `PAGE_READWRITE`.
pub const PAGE_READWRITE: u32 = 0x04;
/// `PAGE_EXECUTE`.
pub const PAGE_EXECUTE: u32 = 0x10;
/// `PAGE_EXECUTE_READ`.
pub const PAGE_EXECUTE_READ: u32 = 0x20;
/// `PAGE_EXECUTE_READWRITE`.
pub const PAGE_EXECUTE_READWRITE: u32 = 0x40;
/// `PAGE_GUARD`, a flag that can be combined with an access value.
pub const PAGE_GUARD: u32 = 0x100;
/// `PAGE_NOCACHE`, retained as a view attribute and reported by protection queries.
pub const PAGE_NOCACHE: u32 = 0x200;

/// `MEM_COMMIT`.
pub const MEM_COMMIT: u32 = 0x1000;
/// `MEM_RESERVE`.
pub const MEM_RESERVE: u32 = 0x2000;
/// `MEM_DECOMMIT`.
pub const MEM_DECOMMIT: u32 = 0x4000;
/// `MEM_RELEASE`.
pub const MEM_RELEASE: u32 = 0x8000;
/// `MEM_RESET`.
pub const MEM_RESET: u32 = 0x80000;
/// `MEM_TOP_DOWN`.
pub const MEM_TOP_DOWN: u32 = 0x100000;
/// `MEM_WRITE_WATCH`.
pub const MEM_WRITE_WATCH: u32 = 0x200000;
/// `MEM_PHYSICAL`.
pub const MEM_PHYSICAL: u32 = 0x400000;
/// `MEM_LARGE_PAGES`.
pub const MEM_LARGE_PAGES: u32 = 0x2000_0000;
/// `MEM_COALESCE_PLACEHOLDERS`.
pub const MEM_COALESCE_PLACEHOLDERS: u32 = 0x1;
/// `MEM_PRESERVE_PLACEHOLDER`.
pub const MEM_PRESERVE_PLACEHOLDER: u32 = 0x2;
/// `MEM_PRIVATE`, the `Type` reported by [`AddressSpace::query_basic`].
pub const MEM_PRIVATE: u32 = 0x20000;

/// Allocation types accepted by the non-Ex `NtAllocateVirtualMemory`.
const ALLOC_TYPE_MASK: u32 = MEM_COMMIT
    | MEM_RESERVE
    | MEM_RESET
    | MEM_TOP_DOWN
    | MEM_PHYSICAL
    | MEM_LARGE_PAGES
    | MEM_WRITE_WATCH;
/// Allocation types that the model does not implement.
const ALLOC_UNSUPPORTED: u32 = MEM_PHYSICAL | MEM_WRITE_WATCH;
const LARGE_PAGE_MINIMUM: u64 = 2 * 1024 * 1024;
const RELEASE_PRESERVE: u32 = MEM_RELEASE | MEM_PRESERVE_PLACEHOLDER;
const RELEASE_COALESCE: u32 = MEM_RELEASE | MEM_COALESCE_PLACEHOLDERS;
const GRANULARITY_MASK: u64 = ALLOCATION_GRANULARITY - 1;

/// A contiguous range of whole pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VmRange {
    /// First address of the range, page aligned.
    pub base: Address,
    /// Length in bytes, a multiple of [`PAGE_SIZE`].
    pub size: u64,
}

impl VmRange {
    /// Returns the first address past the range.
    pub fn end(self) -> Address {
        self.base + self.size
    }
}

/// Result of [`AddressSpace::protect`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProtectOutcome {
    /// The range that was changed, after page rounding.
    pub range: VmRange,
    /// The `PAGE_*` protection of the first page before the change.
    pub old_protect: u32,
}

/// State of the first page of a region, as in `MEMORY_BASIC_INFORMATION`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryState {
    /// `MEM_FREE`: no view covers the address.
    Free,
    /// `MEM_RESERVE`: the pages belong to a view but are not committed.
    Reserved,
    /// `MEM_COMMIT`: the pages are committed with one protection.
    Committed,
}

/// Data reported by [`AddressSpace::query_basic`], the model of
/// `MEMORY_BASIC_INFORMATION`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryBasicInfo {
    /// Page-aligned address that was queried.
    pub base: Address,
    /// Base of the view that contains `base`, or `0` for a free region.
    pub allocation_base: Address,
    /// Protection given when the view was allocated, or `0` for a free region.
    pub allocation_protect: u32,
    /// Length of the region that starts at `base`, in bytes.
    pub region_size: u64,
    /// State of the region.
    pub state: MemoryState,
    /// `PAGE_*` protection of the region. `0` unless the region is committed.
    pub protect: u32,
    /// `MEM_PRIVATE` for a view, or `0` for a free region.
    pub mem_type: u32,
}

/// Data reported by [`AddressSpace::query_region`], the model of
/// `MEMORY_REGION_INFORMATION`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryRegionInfo {
    /// Base of the view that contains the address.
    pub allocation_base: Address,
    /// Protection given when the view was allocated.
    pub allocation_protect: u32,
    /// Length of the whole view, in bytes.
    pub region_size: u64,
    /// Number of committed bytes in the whole view.
    pub commit_size: u64,
}

/// Failure of an address space call. [`VmError::status`] gives the NTSTATUS
/// that Wine returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum VmError {
    /// `STATUS_INVALID_PARAMETER`.
    InvalidParameter,
    /// `STATUS_INVALID_PARAMETER_3`: `zero_bits` is outside the accepted ranges.
    InvalidParameter3,
    /// `STATUS_INVALID_PARAMETER_4`: `MEM_COALESCE_PLACEHOLDERS` on its own.
    InvalidParameter4,
    /// `STATUS_INVALID_PAGE_PROTECTION`: the protection is not a valid
    /// non-copy-on-write access value.
    InvalidPageProtection,
    /// `STATUS_CONFLICTING_ADDRESSES`: the requested range overlaps a view.
    ConflictingAddresses,
    /// `STATUS_NO_MEMORY`: no free gap fits the size under the zero-bits limit.
    NoMemory,
    /// `STATUS_NOT_MAPPED_VIEW`: the range is not inside one view.
    NotMappedView,
    /// `STATUS_MEMORY_NOT_ALLOCATED`: no view contains the address.
    MemoryNotAllocated,
    /// `STATUS_FREE_VM_NOT_AT_BASE`: a zero-size release was not at the view base.
    FreeVmNotAtBase,
    /// `STATUS_UNABLE_TO_FREE_VM`: the range extends past its view.
    UnableToFreeVm,
    /// `STATUS_NOT_COMMITTED`: part of the range is not committed.
    NotCommitted,
    /// `STATUS_INVALID_ADDRESS`: no view contains the address.
    InvalidAddress,
    /// `STATUS_NOT_SUPPORTED`: the request needs a feature this model lacks.
    NotSupported,
    /// `STATUS_PRIVILEGE_NOT_HELD`: a valid large-page allocation needs a privilege this model lacks.
    PrivilegeNotHeld,
}

impl VmError {
    /// Returns the NTSTATUS code for this error.
    pub fn status(self) -> NtStatus {
        match self {
            Self::InvalidParameter => STATUS_INVALID_PARAMETER,
            Self::InvalidParameter3 => STATUS_INVALID_PARAMETER_3,
            Self::InvalidParameter4 => STATUS_INVALID_PARAMETER_4,
            Self::InvalidPageProtection => STATUS_INVALID_PAGE_PROTECTION,
            Self::ConflictingAddresses => STATUS_CONFLICTING_ADDRESSES,
            Self::NoMemory => STATUS_NO_MEMORY,
            Self::NotMappedView => STATUS_NOT_MAPPED_VIEW,
            Self::MemoryNotAllocated => STATUS_MEMORY_NOT_ALLOCATED,
            Self::FreeVmNotAtBase => STATUS_FREE_VM_NOT_AT_BASE,
            Self::UnableToFreeVm => STATUS_UNABLE_TO_FREE_VM,
            Self::NotCommitted => STATUS_NOT_COMMITTED,
            Self::InvalidAddress => STATUS_INVALID_ADDRESS,
            Self::NotSupported => STATUS_NOT_SUPPORTED,
            Self::PrivilegeNotHeld => STATUS_PRIVILEGE_NOT_HELD,
        }
    }
}

impl fmt::Display for VmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameter => f.write_str("invalid parameter"),
            Self::InvalidParameter3 => f.write_str("invalid parameter 3 (zero bits)"),
            Self::InvalidParameter4 => f.write_str("invalid parameter 4 (free type)"),
            Self::InvalidPageProtection => f.write_str("invalid page protection"),
            Self::ConflictingAddresses => f.write_str("conflicting addresses"),
            Self::NoMemory => f.write_str("no memory in the requested range"),
            Self::NotMappedView => f.write_str("range is not inside one mapped view"),
            Self::MemoryNotAllocated => f.write_str("memory is not allocated"),
            Self::FreeVmNotAtBase => f.write_str("free is not at the base of the allocation"),
            Self::UnableToFreeVm => f.write_str("unable to free the range"),
            Self::NotCommitted => f.write_str("range is not committed"),
            Self::InvalidAddress => f.write_str("invalid address"),
            Self::NotSupported => f.write_str("operation is not supported"),
            Self::PrivilegeNotHeld => f.write_str("large-page allocation privilege is not held"),
        }
    }
}

impl std::error::Error for VmError {}

/// Access part of a page protection, without the guard flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Access {
    Inaccessible,
    ReadOnly,
    ReadWrite,
    Execute,
    ExecuteRead,
    ExecuteReadWrite,
}

/// A committed page protection: the access and whether `PAGE_GUARD` is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PageProtect {
    access: Access,
    guard: bool,
}

impl PageProtect {
    /// Reads the access and guard bits of a Win32 protection word as
    /// `get_vprot_flags` does, rejecting copy-on-write access. `PAGE_NOCACHE` is
    /// stored by its view.
    fn from_win32(protect: u32) -> Result<Self, VmError> {
        let access = match protect & 0xff {
            PAGE_NOACCESS => Access::Inaccessible,
            PAGE_READONLY => Access::ReadOnly,
            PAGE_READWRITE => Access::ReadWrite,
            PAGE_EXECUTE => Access::Execute,
            PAGE_EXECUTE_READ => Access::ExecuteRead,
            PAGE_EXECUTE_READWRITE => Access::ExecuteReadWrite,
            _ => return Err(VmError::InvalidPageProtection),
        };
        Ok(Self {
            access,
            guard: protect & PAGE_GUARD != 0,
        })
    }

    fn to_win32(self) -> u32 {
        let access = match self.access {
            Access::Inaccessible => PAGE_NOACCESS,
            Access::ReadOnly => PAGE_READONLY,
            Access::ReadWrite => PAGE_READWRITE,
            Access::Execute => PAGE_EXECUTE,
            Access::ExecuteRead => PAGE_EXECUTE_READ,
            Access::ExecuteReadWrite => PAGE_EXECUTE_READWRITE,
        };
        if self.guard {
            access | PAGE_GUARD
        } else {
            access
        }
    }
}

/// A run of pages that share one state. `None` is reserved, `Some` is
/// committed with that protection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Run {
    pages: u64,
    state: Option<PageProtect>,
}

/// One allocation: the model of `struct file_view`. Its runs cover it from
/// `base` to its end without gaps.
#[derive(Debug, Clone)]
struct View {
    base: Address,
    alloc_protect: PageProtect,
    no_cache: bool,
    runs: Vec<Run>,
}

impl View {
    fn size(&self) -> u64 {
        self.runs.iter().map(|run| run.pages).sum::<u64>() * PAGE_SIZE
    }

    fn end(&self) -> Address {
        self.base + self.size()
    }

    fn contains(&self, addr: Address) -> bool {
        self.base <= addr && addr < self.end()
    }

    fn covers(&self, range: VmRange) -> bool {
        self.base <= range.base && range.end() <= self.end()
    }

    fn committed_size(&self) -> u64 {
        self.runs
            .iter()
            .filter(|run| run.state.is_some())
            .map(|run| run.pages)
            .sum::<u64>()
            * PAGE_SIZE
    }

    /// Returns the runs from `start` to `end` as a view of their own.
    fn part(&self, start: Address, end: Address) -> View {
        let (_, from_start) = split_runs(&self.runs, (start - self.base) / PAGE_SIZE);
        let (runs, _) = split_runs(&from_start, (end - start) / PAGE_SIZE);
        View {
            base: start,
            alloc_protect: self.alloc_protect,
            no_cache: self.no_cache,
            runs,
        }
    }

    fn win32_protection(&self, page_protect: PageProtect) -> u32 {
        let protection = page_protect.to_win32();
        if self.no_cache {
            protection | PAGE_NOCACHE
        } else {
            protection
        }
    }

    fn set_state(&mut self, range: VmRange, state: Option<PageProtect>) {
        let start = (range.base - self.base) / PAGE_SIZE;
        self.runs = overwrite_runs(&self.runs, start, range.size / PAGE_SIZE, state);
    }

    /// Returns the protection of the first page when the whole range is
    /// committed, and `None` otherwise.
    fn committed_protect(&self, range: VmRange) -> Option<PageProtect> {
        let part = self.part(range.base, range.end());
        let all_committed = part.runs.iter().all(|run| run.state.is_some());
        part.runs
            .first()
            .and_then(|run| run.state)
            .filter(|_| all_committed)
    }

    /// Returns the bytes from `addr` to the end of its run, and the run state.
    /// The caller has checked that `addr` lies in this view, so one run matches.
    fn run_at(&self, addr: Address) -> (u64, Option<PageProtect>) {
        let mut start = self.base;
        let mut found = (0, None);
        for run in &self.runs {
            let end = start + run.pages * PAGE_SIZE;
            if start <= addr && addr < end {
                found = (end - addr, run.state);
            }
            start = end;
        }
        found
    }
}

/// Splits `runs` at page `at`. A run that crosses `at` is cut in two.
fn split_runs(runs: &[Run], at: u64) -> (Vec<Run>, Vec<Run>) {
    let mut head = Vec::new();
    let mut tail = Vec::new();
    let mut offset = 0;
    for run in runs {
        let end = offset + run.pages;
        if end <= at {
            head.push(*run);
        } else if offset >= at {
            tail.push(*run);
        } else {
            let split = at - offset;
            head.push(Run {
                pages: split,
                state: run.state,
            });
            tail.push(Run {
                pages: run.pages - split,
                state: run.state,
            });
        }
        offset = end;
    }
    (head, tail)
}

/// Replaces `pages` pages from page `start` with one run of `state`.
fn overwrite_runs(runs: &[Run], start: u64, pages: u64, state: Option<PageProtect>) -> Vec<Run> {
    let (mut merged, from_start) = split_runs(runs, start);
    let (_, tail) = split_runs(&from_start, pages);
    merged.push(Run { pages, state });
    merged.extend(tail);
    normalize(merged)
}

/// Drops empty runs and merges adjacent runs that have the same state.
fn normalize(runs: Vec<Run>) -> Vec<Run> {
    let mut merged: Vec<Run> = Vec::with_capacity(runs.len());
    for run in runs {
        if run.pages == 0 {
            continue;
        }
        match merged.last_mut() {
            Some(last) if last.state == run.state => last.pages += run.pages,
            _ => merged.push(run),
        }
    }
    merged
}

fn round_down(addr: Address, align: u64) -> Address {
    addr & !(align - 1)
}

/// Returns the end of `addr + size` rounded up to a page. Overflow of either
/// addition is an invalid parameter.
fn end_of(addr: Address, size: u64) -> Result<Address, VmError> {
    addr.checked_add(size)
        .and_then(|end| end.checked_next_multiple_of(PAGE_SIZE))
        .ok_or(VmError::InvalidParameter)
}

/// Rounds `addr` down and `addr + size` up to whole pages, as `ROUND_SIZE`
/// does in C.
fn page_span(addr: Address, size: u64) -> Result<VmRange, VmError> {
    let base = round_down(addr, PAGE_SIZE);
    let end = end_of(addr, size)?;
    Ok(VmRange {
        base,
        size: end - base,
    })
}

/// Returns the range a hinted allocation occupies. A reservation starts on a
/// 64 KiB boundary and any other request on a page boundary.
fn hinted_range(hint: Address, requested_size: u64, alloc_type: u32) -> Result<VmRange, VmError> {
    let base = if alloc_type & MEM_RESERVE != 0 {
        round_down(hint, ALLOCATION_GRANULARITY)
    } else {
        round_down(hint, PAGE_SIZE)
    };
    let end = end_of(hint, requested_size)?;
    let range = VmRange {
        base,
        size: end - base,
    };
    if range.base < ALLOCATION_GRANULARITY || range.end() > USER_SPACE_LIMIT {
        return Err(VmError::InvalidParameter);
    }
    Ok(range)
}

/// Returns the exclusive end of the placement window for `zero_bits`.
/// `get_zero_bits_limit` gives an inclusive limit, and zero means no limit.
fn placement_end(zero_bits: u64) -> Address {
    let limit = if zero_bits == 0 {
        USER_SPACE_LIMIT
    } else if zero_bits < 32 {
        u64::MAX >> (32 + zero_bits)
    } else {
        u64::MAX >> zero_bits.leading_zeros()
    };
    if zero_bits == 0 {
        limit
    } else {
        limit.saturating_add(1).min(USER_SPACE_LIMIT)
    }
}

/// The region table of one process: the model of the C `file_view` list.
#[derive(Debug, Clone, Default)]
pub struct AddressSpace {
    views: Vec<View>,
}

impl AddressSpace {
    /// Allocates or commits memory, as `NtAllocateVirtualMemory` does for the
    /// current process. A `hint` of `0` is a NULL base, and `zero_bits` only
    /// applies in that case.
    ///
    /// `MEM_RESERVE` or a NULL hint creates a view. `MEM_RESET` on a mapped
    /// range is accepted without changing it. Otherwise `MEM_COMMIT` commits
    /// a mapped range.
    ///
    /// # Errors
    ///
    /// Returns `InvalidParameter` for a zero size, a size above
    /// [`USER_SPACE_LIMIT`], a hint below the granularity or past the limit,
    /// an overflowing hint range, a type with none of `MEM_COMMIT`,
    /// `MEM_RESERVE` or `MEM_RESET`, or a type bit outside the non-Ex mask.
    /// Returns `InvalidParameter3` when `zero_bits` is 22 to 31 or 33 to
    /// `0xfffe`. Large-page requests without `MEM_COMMIT` or with an effective
    /// size not divisible by 2 MiB return `InvalidParameter`; a valid large-page
    /// request returns `PrivilegeNotHeld`. Returns `NotSupported` for
    /// `MEM_PHYSICAL` and `MEM_WRITE_WATCH`. Returns `InvalidPageProtection` for
    /// a protection that is not a valid non-copy-on-write access. Returns `NoMemory` when no
    /// gap fits. Returns `ConflictingAddresses` when a reserved hint overlaps a
    /// view. Returns `NotMappedView` when a hinted range without `MEM_RESERVE`
    /// is not inside one view.
    pub fn allocate(
        &mut self,
        hint: Address,
        zero_bits: u64,
        requested_size: u64,
        alloc_type: u32,
        protect: u32,
    ) -> Result<VmRange, VmError> {
        if requested_size == 0 {
            return Err(VmError::InvalidParameter);
        }
        // Wine rejects 22..=31 and 33..=0xfffe. A value of 32 or of 0xffff and
        // above is a mask, so it is valid.
        if (22..32).contains(&zero_bits) || (33..GRANULARITY_MASK).contains(&zero_bits) {
            return Err(VmError::InvalidParameter3);
        }
        if alloc_type & !ALLOC_TYPE_MASK != 0 {
            return Err(VmError::InvalidParameter);
        }
        self.allocate_region(hint, zero_bits, requested_size, alloc_type, protect)
    }

    fn allocate_region(
        &mut self,
        hint: Address,
        zero_bits: u64,
        requested_size: u64,
        alloc_type: u32,
        protect: u32,
    ) -> Result<VmRange, VmError> {
        if requested_size > USER_SPACE_LIMIT {
            return Err(VmError::InvalidParameter);
        }
        let hinted = if hint == 0 {
            None
        } else {
            Some(hinted_range(hint, requested_size, alloc_type)?)
        };
        if alloc_type & (MEM_COMMIT | MEM_RESERVE | MEM_RESET) == 0 {
            return Err(VmError::InvalidParameter);
        }
        let commit = alloc_type & MEM_COMMIT != 0;
        if alloc_type & MEM_LARGE_PAGES != 0 && alloc_type & MEM_PHYSICAL == 0 {
            if !commit {
                return Err(VmError::InvalidParameter);
            }
            let effective_size = match hinted {
                Some(range) => range.size,
                None => match requested_size.checked_next_multiple_of(PAGE_SIZE) {
                    Some(size) => size,
                    None => return Err(VmError::InvalidParameter),
                },
            };
            if effective_size % LARGE_PAGE_MINIMUM != 0 {
                return Err(VmError::InvalidParameter);
            }
            return Err(VmError::PrivilegeNotHeld);
        }
        if alloc_type & ALLOC_UNSUPPORTED != 0 {
            return Err(VmError::NotSupported);
        }
        match hinted {
            None => {
                let page_protect = PageProtect::from_win32(protect)?;
                let no_cache = protect & PAGE_NOCACHE != 0;
                let size = requested_size.next_multiple_of(PAGE_SIZE);
                let top_down = alloc_type & MEM_TOP_DOWN != 0;
                let base = self
                    .place(size, placement_end(zero_bits), top_down)
                    .ok_or(VmError::NoMemory)?;
                let range = VmRange { base, size };
                self.insert_view(range, page_protect, no_cache, commit);
                Ok(range)
            }
            Some(range) if alloc_type & MEM_RESERVE != 0 => {
                let page_protect = PageProtect::from_win32(protect)?;
                let no_cache = protect & PAGE_NOCACHE != 0;
                if self.overlaps(range) {
                    return Err(VmError::ConflictingAddresses);
                }
                self.insert_view(range, page_protect, no_cache, commit);
                Ok(range)
            }
            Some(range) if alloc_type & MEM_RESET != 0 => self.check_mapped(range).map(|()| range),
            Some(range) => {
                let view = self.covering_view_mut(range)?;
                let protect = PageProtect::from_win32(protect)?;
                view.set_state(range, Some(protect));
                Ok(range)
            }
        }
    }

    /// Releases or decommits memory, as `NtFreeVirtualMemory` does for the
    /// current process. The address is rounded down to a page, and the size
    /// is rounded up from that address. A size of `0` is valid only at the
    /// base of a view; it releases the whole view for `MEM_RELEASE` and
    /// decommits the whole view for `MEM_DECOMMIT` while keeping the result size at zero.
    ///
    /// # Errors
    ///
    /// Returns `InvalidParameter` for a base of zero, an overflowing range, or
    /// a type that is not one of the accepted values. Returns
    /// `MemoryNotAllocated` when no view contains the address. Returns
    /// `FreeVmNotAtBase` for a zero size that is not at the view base. Returns
    /// `UnableToFreeVm` when the range extends past its view. Returns
    /// `InvalidParameter4` for `MEM_COALESCE_PLACEHOLDERS` on its own. Returns
    /// `NotSupported` for the placeholder combinations of `MEM_RELEASE`.
    pub fn free(&mut self, addr: Address, size: u64, free_type: u32) -> Result<VmRange, VmError> {
        let requested = if size == 0 {
            0
        } else {
            page_span(addr, size)?.size
        };
        let base = round_down(addr, PAGE_SIZE);
        if base == 0 {
            return Err(VmError::InvalidParameter);
        }
        let index = self
            .views
            .iter()
            .position(|view| view.contains(base))
            .ok_or(VmError::MemoryNotAllocated)?;
        let (view_base, view_end) = (self.views[index].base, self.views[index].end());
        if requested == 0 && base != view_base {
            return Err(VmError::FreeVmNotAtBase);
        }
        if view_end - base < requested && free_type & MEM_COALESCE_PLACEHOLDERS == 0 {
            return Err(VmError::UnableToFreeVm);
        }
        match free_type {
            MEM_DECOMMIT => {
                let decommit_range = VmRange {
                    base,
                    size: if requested == 0 {
                        view_end - view_base
                    } else {
                        requested
                    },
                };
                let result_range = VmRange {
                    base,
                    size: requested,
                };
                self.views[index].set_state(decommit_range, None);
                Ok(result_range)
            }
            MEM_RELEASE => {
                let size = if requested == 0 {
                    view_end - view_base
                } else {
                    requested
                };
                let range = VmRange { base, size };
                self.release(index, range);
                Ok(range)
            }
            RELEASE_PRESERVE | RELEASE_COALESCE => Err(VmError::NotSupported),
            MEM_COALESCE_PLACEHOLDERS => Err(VmError::InvalidParameter4),
            _ => Err(VmError::InvalidParameter),
        }
    }

    /// Changes the protection of committed memory, as `NtProtectVirtualMemory`
    /// does for the current process. The range is rounded to whole pages.
    ///
    /// # Errors
    ///
    /// Returns `InvalidParameter` for a zero size, an overflowing range, or a
    /// range that is not inside one view. Returns `NotCommitted` when any page
    /// of the range is reserved. Returns `InvalidPageProtection` for a protection
    /// that is not a valid non-copy-on-write access.
    pub fn protect(
        &mut self,
        addr: Address,
        size: u64,
        new_protect: u32,
    ) -> Result<ProtectOutcome, VmError> {
        if size == 0 {
            return Err(VmError::InvalidParameter);
        }
        let range = page_span(addr, size)?;
        let view = self
            .views
            .iter_mut()
            .find(|view| view.covers(range))
            .ok_or(VmError::InvalidParameter)?;
        let old = view.committed_protect(range).ok_or(VmError::NotCommitted)?;
        let old_protect = view.win32_protection(old);
        let page_protect = PageProtect::from_win32(new_protect)?;
        view.set_state(range, Some(page_protect));
        Ok(ProtectOutcome { range, old_protect })
    }

    /// Describes the region that contains `addr`, as `NtQueryVirtualMemory`
    /// does with `MemoryBasicInformation`.
    ///
    /// # Errors
    ///
    /// Returns `InvalidParameter` when the page of `addr` is at or above
    /// [`USER_SPACE_LIMIT`].
    pub fn query_basic(&self, addr: Address) -> Result<MemoryBasicInfo, VmError> {
        let base = round_down(addr, PAGE_SIZE);
        if base >= USER_SPACE_LIMIT {
            return Err(VmError::InvalidParameter);
        }
        let info = match self.views.iter().find(|view| view.contains(base)) {
            Some(view) => {
                let (region_size, run_state) = view.run_at(base);
                let (state, protect) = match run_state {
                    Some(committed) => (MemoryState::Committed, view.win32_protection(committed)),
                    None => (MemoryState::Reserved, 0),
                };
                MemoryBasicInfo {
                    base,
                    allocation_base: view.base,
                    allocation_protect: view.win32_protection(view.alloc_protect),
                    region_size,
                    state,
                    protect,
                    mem_type: MEM_PRIVATE,
                }
            }
            None => {
                // A free region runs up to the next view, or to the end of the
                // user address space when no view follows.
                let next = self
                    .views
                    .iter()
                    .find(|view| view.base > base)
                    .map_or(USER_SPACE_LIMIT, |view| view.base);
                MemoryBasicInfo {
                    base,
                    allocation_base: 0,
                    allocation_protect: 0,
                    region_size: next - base,
                    state: MemoryState::Free,
                    protect: PAGE_NOACCESS,
                    mem_type: 0,
                }
            }
        };
        Ok(info)
    }

    /// Describes the view that contains `addr`, as `NtQueryVirtualMemory` does
    /// with `MemoryRegionInformation`.
    ///
    /// # Errors
    ///
    /// Returns `InvalidParameter` when the page of `addr` is at or above
    /// [`USER_SPACE_LIMIT`]. Returns `InvalidAddress` when no view contains it.
    pub fn query_region(&self, addr: Address) -> Result<MemoryRegionInfo, VmError> {
        let base = round_down(addr, PAGE_SIZE);
        if base >= USER_SPACE_LIMIT {
            return Err(VmError::InvalidParameter);
        }
        let view = self
            .views
            .iter()
            .find(|view| view.contains(base))
            .ok_or(VmError::InvalidAddress)?;
        Ok(MemoryRegionInfo {
            allocation_base: view.base,
            allocation_protect: view.win32_protection(view.alloc_protect),
            region_size: view.size(),
            commit_size: view.committed_size(),
        })
    }

    fn insert_view(&mut self, range: VmRange, protect: PageProtect, no_cache: bool, commit: bool) {
        let view = View {
            base: range.base,
            alloc_protect: protect,
            no_cache,
            runs: vec![Run {
                pages: range.size / PAGE_SIZE,
                state: commit.then_some(protect),
            }],
        };
        let index = self.views.partition_point(|other| other.base < range.base);
        self.views.insert(index, view);
    }

    /// Removes `range` from the view at `index`. Any part of the view that is
    /// left over becomes a view of its own, with its own base.
    fn release(&mut self, index: usize, range: VmRange) {
        let view = self.views.remove(index);
        let mut kept = Vec::new();
        if range.base > view.base {
            kept.push(view.part(view.base, range.base));
        }
        if range.end() < view.end() {
            kept.push(view.part(range.end(), view.end()));
        }
        for (offset, piece) in kept.into_iter().enumerate() {
            self.views.insert(index + offset, piece);
        }
    }

    fn overlaps(&self, range: VmRange) -> bool {
        self.views
            .iter()
            .any(|view| view.base < range.end() && range.base < view.end())
    }

    fn check_mapped(&self, range: VmRange) -> Result<(), VmError> {
        if self.views.iter().any(|view| view.covers(range)) {
            Ok(())
        } else {
            Err(VmError::NotMappedView)
        }
    }

    fn covering_view_mut(&mut self, range: VmRange) -> Result<&mut View, VmError> {
        self.views
            .iter_mut()
            .find(|view| view.covers(range))
            .ok_or(VmError::NotMappedView)
    }

    /// Finds the first gap that fits `size` between the granularity base and
    /// `end`. The gap is searched bottom-up, or top-down when `top_down` is set.
    fn place(&self, size: u64, end: Address, top_down: bool) -> Option<Address> {
        let gaps = self.free_gaps(ALLOCATION_GRANULARITY, end);
        if top_down {
            gaps.iter().rev().find_map(|&(start, gap_end)| {
                gap_end
                    .checked_sub(size)
                    .map(|top| round_down(top, ALLOCATION_GRANULARITY))
                    .filter(|&base| base >= start)
            })
        } else {
            // Every address here is below USER_SPACE_LIMIT, so these sums cannot
            // overflow.
            gaps.iter().find_map(|&(start, gap_end)| {
                let base = start.next_multiple_of(ALLOCATION_GRANULARITY);
                (base + size <= gap_end).then_some(base)
            })
        }
    }

    /// Lists the unmapped gaps in `lo..hi`, in ascending order.
    fn free_gaps(&self, lo: Address, hi: Address) -> Vec<(Address, Address)> {
        let mut gaps = Vec::new();
        let mut cursor = lo;
        for view in &self.views {
            let gap_end = view.base.min(hi);
            if cursor < gap_end {
                gaps.push((cursor, gap_end));
            }
            cursor = cursor.max(view.end());
        }
        if cursor < hi {
            gaps.push((cursor, hi));
        }
        gaps
    }
}
