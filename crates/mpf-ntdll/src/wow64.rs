//! Safe model of the pure parts of Wine `dlls/ntdll/process.c` used by the
//! WOW64 entry points: the cross-process work list
//! (`RtlWow64PopAllCrossProcessWorkFromWorkList`,
//! `RtlWow64PopCrossProcessWorkFromFreeList`,
//! `RtlWow64PushCrossProcessWorkOntoFreeList`,
//! `RtlWow64PushCrossProcessWorkOntoWorkList` and
//! `RtlWow64RequestCrossProcessHeavyFlush`) and `RtlWow64GetCpuAreaInfo`.
//!
//! Port notes:
//! - The C list header is one 64-bit word updated by compare-and-swap. Here
//!   [`CrossProcessWorkList`] is an owned value, and mutating calls take
//!   `&mut self`.
//! - C heads and links are byte positions relative to the header. Here they are
//!   entry indices. A position is computed only by
//!   [`CrossProcessWorkList::header`], the one place where the
//!   `CROSS_PROCESS_WORK_LIST` layout is visible: a 48-byte prologue, 40-byte
//!   entries, the free list header at offset 0 and the work list header at
//!   offset 8.
//! - Every successful list operation increments the counter, as in C. A pop
//!   from an empty list changes nothing.
//! - Indices are converted with `u32 as usize`. This is lossless on Windows
//!   targets, which have a `usize` of 32 bits or more.
//! - The CPU area reads the machine from the `WOW64_CPURESERVED` bytes and works
//!   on a plain address. C writes the result into the caller's `info` structure;
//!   here it is returned as [`CpuAreaInfo`].
//!
//! # Out of scope
//!
//! - Live processes and the shared section that holds the list
//!   (`RtlOpenCrossProcessEmulatorWorkConnection`, `process.c` lines 315-352).
//!   The list is never mapped into another process.
//! - Lock-free concurrency. The compare-and-swap loops become plain mutation.
//! - `ProcessPendingCrossProcessEmulatorWork` and the notification payloads
//!   (`CROSS_PROCESS_NOTIFICATION`). A work entry carries an opaque `id`,
//!   `addr`, `size` and `args`. Their meaning is left to the caller.
//! - Shared WOW64 info queries, and thread context conversion in
//!   `unix/signal_i386.c` and `unix/signal_x86_64.c`. [`cpu_area_info`] reports
//!   where a context lives and which flag bit marks it. The register contents
//!   are not modelled.
//!
//! # Deviations
//!
//! - C returns an entry pointer for any index. Here an index outside the list
//!   is [`Wow64Error::EntryOutOfRange`].
//! - The `unknown` out-parameter of `RtlWow64PushCrossProcessWorkOntoWorkList`
//!   is always NULL in C. It is not modelled.
//! - Entry links are not written into the entry bytes. The entry fields are
//!   [`WorkEntry`], and the link is kept beside them in the list.
//! - [`Wow64Error::TooLarge`] and [`Wow64Error::AddressOverflow`] report
//!   inputs where C silently wraps or truncates.
//! - The 32-bit context truncation that Wine accepts with `broken()` is not
//!   modelled. The context address is always full width.
//! - Counter wrap at 2^32 follows C's `UINT` arithmetic. It needs 2^32
//!   operations to test, so it has no test.

use crate::ntstatus::{NtStatus, STATUS_INVALID_PARAMETER};
use std::fmt;

const CROSS_PROCESS_LIST_FLUSH: u32 = 0x8000_0000;
/// Two 8-byte headers and `unknown[4]` precede the first entry.
const LIST_PROLOGUE_LEN: u32 = 48;
/// `next`, `id`, `addr`, `size` and `args[4]`.
const WORK_ENTRY_LEN: u32 = 40;
/// Positions must fit below the flush flag in bit 31.
const MAX_LIST_POSITION: u32 = 0x7FFF_FFFF;

/// Largest entry count for which every entry position fits below the flush flag.
pub const MAX_ENTRIES: u32 = (MAX_LIST_POSITION - LIST_PROLOGUE_LEN) / WORK_ENTRY_LEN;

/// One of the two list headers at the start of `CROSS_PROCESS_WORK_LIST`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListHead {
    /// `free_list`, at offset 0.
    Free,
    /// `work_list`, at offset 8.
    Work,
}

impl ListHead {
    /// Offset of the header in the C structure. Positions are relative to the
    /// header, so the same entry has a position 8 smaller in the work list.
    const fn offset(self) -> u32 {
        match self {
            Self::Free => 0,
            Self::Work => 8,
        }
    }
}

/// The C `CROSS_PROCESS_WORK_HDR` of one list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListHeader {
    /// Position of the first entry relative to the header, with the flush flag
    /// in bit 31. Zero when the list is empty and no flush is pending.
    pub first: u32,
    /// Number of list operations so far, wrapping at 2^32.
    pub counter: u32,
}

/// The fields of one `CROSS_PROCESS_WORK_ENTRY`, except its link.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WorkEntry {
    /// Work item identifier.
    pub id: u32,
    /// Address the work applies to.
    pub addr: u64,
    /// Size of the range the work applies to.
    pub size: u64,
    /// Work arguments.
    pub args: [u32; 4],
}

/// The result of [`CrossProcessWorkList::pop_all_work`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkBatch {
    /// Whether a heavy flush was requested since the previous pop.
    pub flush: bool,
    /// The oldest entry that was pushed. Follow
    /// [`CrossProcessWorkList::next_of`] for the rest of the batch.
    pub head: Option<u32>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Chain {
    head: Option<u32>,
    flush: bool,
    counter: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Slot {
    entry: WorkEntry,
    next: Option<u32>,
}

/// The cross-process work list: a free list and a work list over one array of
/// entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossProcessWorkList {
    count: u32,
    slots: Vec<Slot>,
    free: Chain,
    work: Chain,
}

impl CrossProcessWorkList {
    /// Creates a list of `entry_count` entries. None of them is on a list yet,
    /// as after the C `calloc`. Entries are added with [`Self::push_free`].
    ///
    /// # Errors
    ///
    /// Returns [`Wow64Error::TooLarge`] when `entry_count` is above
    /// [`MAX_ENTRIES`]. Nothing is allocated in that case.
    pub fn new(entry_count: u32) -> Result<Self, Wow64Error> {
        if entry_count > MAX_ENTRIES {
            return Err(Wow64Error::TooLarge {
                entries: entry_count,
            });
        }
        Ok(Self {
            count: entry_count,
            slots: (0..entry_count).map(|_| Slot::default()).collect(),
            free: Chain::default(),
            work: Chain::default(),
        })
    }

    /// Number of entries in the list.
    #[must_use]
    pub fn entry_count(&self) -> u32 {
        self.count
    }

    /// The header of `list`, with its first position and counter.
    #[must_use]
    pub fn header(&self, list: ListHead) -> ListHeader {
        let chain = self.chain(list);
        let position = match chain.head {
            // Heads are below `count <= MAX_ENTRIES`, so this sum fits in u32.
            Some(index) => LIST_PROLOGUE_LEN + WORK_ENTRY_LEN * index - list.offset(),
            None => 0,
        };
        let flush = if chain.flush {
            CROSS_PROCESS_LIST_FLUSH
        } else {
            0
        };
        ListHeader {
            first: position | flush,
            counter: chain.counter,
        }
    }

    /// Pushes entry `index` onto the free list.
    ///
    /// # Errors
    ///
    /// Returns [`Wow64Error::EntryOutOfRange`] when `index` is not an entry of
    /// this list. The list is then unchanged.
    pub fn push_free(&mut self, index: u32) -> Result<(), Wow64Error> {
        self.push(ListHead::Free, index)
    }

    /// Pushes entry `index` onto the work list. The list pops newest first. A
    /// pending heavy flush stays pending.
    ///
    /// # Errors
    ///
    /// Returns [`Wow64Error::EntryOutOfRange`] when `index` is not an entry of
    /// this list. The list is then unchanged.
    pub fn push_work(&mut self, index: u32) -> Result<(), Wow64Error> {
        self.push(ListHead::Work, index)
    }

    /// Pops the entry at the head of the free list. Returns `None` and leaves
    /// the counter alone when the free list is empty. The popped entry's link
    /// is cleared and its fields are kept.
    #[must_use]
    pub fn pop_free(&mut self) -> Option<u32> {
        let index = self.free.head?;
        // The head is an index this list linked in, so it is in range.
        let slot = &mut self.slots[index as usize];
        self.free.head = slot.next.take();
        self.free.counter = self.free.counter.wrapping_add(1);
        Some(index)
    }

    /// Takes every entry from the work list, oldest first, along with the
    /// pending flush flag, and clears both. An empty work list with no flush
    /// pending is left as it is, and the counter is not changed.
    #[must_use]
    pub fn pop_all_work(&mut self) -> WorkBatch {
        let flush = self.work.flush;
        let mut cursor = self.work.head;
        if cursor.is_none() && !flush {
            return WorkBatch { flush, head: None };
        }
        self.work.head = None;
        self.work.flush = false;
        self.work.counter = self.work.counter.wrapping_add(1);

        let mut reversed = None;
        while let Some(index) = cursor {
            // As in `pop_free`, every linked index is in range.
            let slot = &mut self.slots[index as usize];
            cursor = slot.next;
            slot.next = reversed;
            reversed = Some(index);
        }
        WorkBatch {
            flush,
            head: reversed,
        }
    }

    /// Requests a heavy flush. The next [`Self::pop_all_work`] reports it.
    pub fn request_heavy_flush(&mut self) {
        self.work.flush = true;
        self.work.counter = self.work.counter.wrapping_add(1);
    }

    /// The fields of entry `index`.
    ///
    /// # Errors
    ///
    /// Returns [`Wow64Error::EntryOutOfRange`] when `index` is not an entry of
    /// this list.
    pub fn entry(&self, index: u32) -> Result<WorkEntry, Wow64Error> {
        Ok(self.slot(index)?.entry)
    }

    /// Replaces the fields of entry `index`. Its link is kept.
    ///
    /// # Errors
    ///
    /// Returns [`Wow64Error::EntryOutOfRange`] when `index` is not an entry of
    /// this list.
    pub fn set_entry(&mut self, index: u32, entry: WorkEntry) -> Result<(), Wow64Error> {
        self.slot_mut(index)?.entry = entry;
        Ok(())
    }

    /// The entry linked after `index`, or `None` at the end of its list.
    ///
    /// # Errors
    ///
    /// Returns [`Wow64Error::EntryOutOfRange`] when `index` is not an entry of
    /// this list.
    pub fn next_of(&self, index: u32) -> Result<Option<u32>, Wow64Error> {
        Ok(self.slot(index)?.next)
    }

    fn push(&mut self, list: ListHead, index: u32) -> Result<(), Wow64Error> {
        let previous = self.chain(list).head;
        let slot = self.slot_mut(index)?;
        slot.next = previous;
        let chain = self.chain_mut(list);
        chain.head = Some(index);
        chain.counter = chain.counter.wrapping_add(1);
        Ok(())
    }

    fn slot(&self, index: u32) -> Result<&Slot, Wow64Error> {
        self.slots
            .get(index as usize)
            .ok_or(Wow64Error::EntryOutOfRange {
                index,
                count: self.count,
            })
    }

    fn slot_mut(&mut self, index: u32) -> Result<&mut Slot, Wow64Error> {
        self.slots
            .get_mut(index as usize)
            .ok_or(Wow64Error::EntryOutOfRange {
                index,
                count: self.count,
            })
    }

    fn chain(&self, list: ListHead) -> &Chain {
        match list {
            ListHead::Free => &self.free,
            ListHead::Work => &self.work,
        }
    }

    fn chain_mut(&mut self, list: ListHead) -> &mut Chain {
        match list {
            ListHead::Free => &mut self.free,
            ListHead::Work => &mut self.work,
        }
    }
}

/// Errors of the WOW64 model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Wow64Error {
    /// `index` is not an entry of a list with `count` entries.
    EntryOutOfRange { index: u32, count: u32 },
    /// `entries` is above [`MAX_ENTRIES`].
    TooLarge { entries: u32 },
    /// `machine` has no CPU area layout. C has none for ARM and THUMB.
    UnknownMachine { machine: u16 },
    /// A CPU area offset for the block at `cpu_addr` would wrap the address space.
    AddressOverflow { cpu_addr: usize },
    /// The reserved block has `len` bytes, and `WOW64_CPURESERVED` needs 4.
    ShortCpuReserved { len: usize },
}

impl Wow64Error {
    /// The NTSTATUS that the C API returns for this error. Every variant is an
    /// invalid argument, so the status is always `STATUS_INVALID_PARAMETER`.
    #[must_use]
    pub fn status(self) -> NtStatus {
        STATUS_INVALID_PARAMETER
    }
}

impl fmt::Display for Wow64Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EntryOutOfRange { index, count } => {
                write!(f, "list entry {index} is out of range for {count} entries")
            }
            Self::TooLarge { entries } => {
                write!(
                    f,
                    "{entries} list entries exceed the limit of {MAX_ENTRIES}"
                )
            }
            Self::UnknownMachine { machine } => {
                write!(f, "machine {machine:#06x} has no WOW64 CPU area")
            }
            Self::AddressOverflow { cpu_addr } => {
                write!(f, "CPU area of the block at {cpu_addr:#x} overflows")
            }
            Self::ShortCpuReserved { len } => {
                write!(f, "WOW64_CPURESERVED needs 4 bytes, got {len}")
            }
        }
    }
}

impl std::error::Error for Wow64Error {}

const IMAGE_FILE_MACHINE_I386: u16 = 0x014c;
const IMAGE_FILE_MACHINE_AMD64: u16 = 0x8664;
const IMAGE_FILE_MACHINE_ARMNT: u16 = 0x01c4;
const IMAGE_FILE_MACHINE_ARM64: u16 = 0xaa64;

/// `WOW64_CPURESERVED` is two `USHORT`s, `Flags` and `Machine`.
const CPU_RESERVED_LEN: usize = 4;
/// `ContextEx` is aligned to `sizeof(void *)` in the 64-bit build.
const POINTER_ALIGN: usize = 8;

#[derive(Debug, Clone, Copy)]
struct ContextLayout {
    machine: u16,
    align: usize,
    size: usize,
    flags_offset: usize,
    context_flag: u32,
}

const CONTEXT_LAYOUTS: [ContextLayout; 4] = [
    ContextLayout {
        machine: IMAGE_FILE_MACHINE_I386,
        align: 4,
        size: 0x2cc,
        flags_offset: 0x00,
        context_flag: 0x0001_0000,
    },
    ContextLayout {
        machine: IMAGE_FILE_MACHINE_AMD64,
        align: 16,
        size: 0x4d0,
        flags_offset: 0x30,
        context_flag: 0x0010_0000,
    },
    ContextLayout {
        machine: IMAGE_FILE_MACHINE_ARMNT,
        align: 8,
        size: 0x1a0,
        flags_offset: 0x00,
        context_flag: 0x0020_0000,
    },
    ContextLayout {
        machine: IMAGE_FILE_MACHINE_ARM64,
        align: 16,
        size: 0x390,
        flags_offset: 0x00,
        context_flag: 0x0040_0000,
    },
];

/// Where the x86-64 side finds one WOW64 CPU context.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuAreaInfo {
    /// Address of the context, aligned for its machine.
    pub context: usize,
    /// Address of the extended context that follows, aligned to a pointer.
    pub context_ex: usize,
    /// Address of the context's `ContextFlags` word.
    pub context_flags_location: usize,
    /// The reserved block the information was computed from.
    pub cpu_reserved: usize,
    /// The bit that marks the context as valid in `ContextFlags`.
    pub context_flag: u32,
    /// The machine of the context.
    pub machine: u16,
}

/// Computes where the CPU context for the block at `cpu_addr` lives, as
/// `RtlWow64GetCpuAreaInfo` does.
///
/// `reserved` holds the `WOW64_CPURESERVED` bytes at `cpu_addr`. Its `Flags`
/// halfword is ignored. Only the `Machine` halfword at bytes 2..4 is read,
/// little-endian.
///
/// # Errors
///
/// - [`Wow64Error::ShortCpuReserved`] when `reserved` has fewer than 4 bytes.
/// - [`Wow64Error::UnknownMachine`] for a machine with no layout, which is
///   ARM and THUMB.
/// - [`Wow64Error::AddressOverflow`] when the context or extended context
///   would wrap the address space.
pub fn cpu_area_info(cpu_addr: usize, reserved: &[u8]) -> Result<CpuAreaInfo, Wow64Error> {
    let machine = machine_of(reserved)?;
    let layout = context_layout(machine)?;
    let after_reserved = cpu_addr
        .checked_add(CPU_RESERVED_LEN)
        .ok_or(Wow64Error::AddressOverflow { cpu_addr })?;
    let context = align_up(after_reserved, layout.align, cpu_addr)?;
    let context_end = context
        .checked_add(layout.size)
        .ok_or(Wow64Error::AddressOverflow { cpu_addr })?;
    let context_ex = align_up(context_end, POINTER_ALIGN, cpu_addr)?;
    Ok(CpuAreaInfo {
        context,
        context_ex,
        // The flags word lies inside the context, below `context_end`, which
        // was checked above, so this sum cannot wrap.
        context_flags_location: context + layout.flags_offset,
        cpu_reserved: cpu_addr,
        context_flag: layout.context_flag,
        machine,
    })
}

fn machine_of(reserved: &[u8]) -> Result<u16, Wow64Error> {
    let [_, _, lo, hi, ..] = reserved else {
        return Err(Wow64Error::ShortCpuReserved {
            len: reserved.len(),
        });
    };
    Ok(u16::from_le_bytes([*lo, *hi]))
}

fn context_layout(machine: u16) -> Result<ContextLayout, Wow64Error> {
    CONTEXT_LAYOUTS
        .iter()
        .find(|layout| layout.machine == machine)
        .copied()
        .ok_or(Wow64Error::UnknownMachine { machine })
}

/// Rounds `addr` up to a multiple of `align`, which is a power of two. The
/// addition is checked because it can wrap just below the top of the address
/// space.
fn align_up(addr: usize, align: usize, cpu_addr: usize) -> Result<usize, Wow64Error> {
    let mask = align - 1;
    let rounded = addr
        .checked_add(mask)
        .ok_or(Wow64Error::AddressOverflow { cpu_addr })?;
    Ok(rounded & !mask)
}
