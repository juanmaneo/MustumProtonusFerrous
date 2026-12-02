use std::sync::Arc;

use crate::ThunkData;

/// `THUNK_POOL_SIZE`: how many thunks fit in one 4096-byte page. Returns 0 for a
/// zero-sized encoding instead of dividing by zero.
pub fn pool_capacity(code_size: usize) -> usize {
    4096usize.checked_div(code_size).unwrap_or(0)
}

/// Byte offset of thunk `index` from the start of the code array
/// (`AtlThunk_DataToCode`).
pub fn thunk_code_offset(index: usize, code_size: usize) -> usize {
    index * code_size
}

/// `first_free` and `free_count` of `struct thunk_pool`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PoolCounters {
    pub first_free: u32,
    pub free_count: u32,
}

impl PoolCounters {
    /// Claims the next slot (`AtlThunk_AllocateData`). Returns the slot index and
    /// whether the pool is now exhausted, in which case the caller clears
    /// `current_pool`.
    pub fn allocate(&mut self, capacity: u32) -> (u32, bool) {
        let index = self.first_free;
        self.first_free += 1;
        (index, self.first_free == capacity)
    }

    /// Records one released slot (`AtlThunk_FreeData`). Returns true when every
    /// slot of the pool has been released and the page should be freed.
    pub fn free(&mut self, capacity: u32) -> bool {
        self.free_count += 1;
        self.free_count == capacity
    }

    /// `DllMain` test: the current pool may be released at process detach when
    /// no slot is outstanding.
    pub fn is_releasable(&self) -> bool {
        self.free_count == self.first_free
    }
}

/// An allocated slot in a [`ThunkPool`]. Handles are tied to the pool that
/// created them and become invalid after release.
#[derive(Debug, Clone)]
pub struct ThunkHandle {
    pool: Arc<()>,
    index: usize,
}

impl ThunkHandle {
    /// Slot index used by `AtlThunk_DataToCode` to find its thunk code.
    pub fn index(&self) -> usize {
        self.index
    }
}

#[derive(Debug, Default)]
struct Slot {
    data: ThunkData,
    released: bool,
}

/// Safe model of one Wine thunk pool. It models the fixed-capacity allocation
/// order, data/code association, and pool release counters; it does not allocate
/// executable memory or invoke the generated machine code.
#[derive(Debug)]
pub struct ThunkPool {
    code_size: usize,
    slots: Vec<Slot>,
    counters: PoolCounters,
    identity: Arc<()>,
}

impl ThunkPool {
    /// Creates a pool for a thunk encoding of `code_size` bytes. Returns `None`
    /// for zero-sized encodings or encodings larger than one 4096-byte page.
    pub fn new(code_size: usize) -> Option<Self> {
        if code_size == 0 {
            return None;
        }

        let capacity = pool_capacity(code_size);
        let capacity_u32 = u32::try_from(capacity).ok()?;
        if capacity_u32 == 0 {
            return None;
        }

        Some(Self {
            code_size,
            slots: (0..capacity).map(|_| Slot::default()).collect(),
            counters: PoolCounters::default(),
            identity: Arc::new(()),
        })
    }

    /// Number of slots in the pool (`THUNK_POOL_SIZE`).
    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    /// True once every slot has been claimed by `allocate`.
    pub fn is_exhausted(&self) -> bool {
        self.counters.first_free as usize == self.slots.len()
    }

    /// True when `handle` was issued by this pool.
    pub(crate) fn owns(&self, handle: &ThunkHandle) -> bool {
        Arc::ptr_eq(&self.identity, &handle.pool)
    }

    /// Claims the next data slot, returning `None` after the pool is exhausted.
    /// Like Wine, freed slots are not reused.
    pub fn allocate(&mut self) -> Option<ThunkHandle> {
        if self.counters.first_free as usize == self.slots.len() {
            return None;
        }

        let (index, _) = self.counters.allocate(self.slots.len() as u32);
        Some(ThunkHandle {
            pool: Arc::clone(&self.identity),
            index: index as usize,
        })
    }

    /// `AtlThunk_DataToCode`: byte offset of this slot's thunk in the code page.
    pub fn data_to_code(&self, handle: &ThunkHandle) -> Option<usize> {
        self.active_slot(handle)?;
        Some(thunk_code_offset(handle.index, self.code_size))
    }

    /// Reads the slot's procedure and forwarded argument, if it is still active.
    pub fn data(&self, handle: &ThunkHandle) -> Option<&ThunkData> {
        Some(&self.active_slot(handle)?.data)
    }

    /// `AtlThunk_InitData`: stores the target procedure and replacement argument.
    pub fn init_data(&mut self, handle: &ThunkHandle, proc_: u64, arg: u64) -> bool {
        let Some(slot) = self.active_slot_mut(handle) else {
            return false;
        };
        slot.data.init_data(proc_, arg);
        true
    }

    /// `AtlThunk_FreeData`: marks a slot released and records the pool counter.
    /// Returns `Some(true)` when the final pool slot has been freed, `Some(false)`
    /// for a valid non-final release, and `None` for an invalid or repeated free.
    pub fn free(&mut self, handle: &ThunkHandle) -> Option<bool> {
        let slot = self.active_slot_mut(handle)?;
        slot.released = true;
        Some(self.counters.free(self.slots.len() as u32))
    }

    /// `DllMain`'s detach test (`free_count == first_free`).
    pub fn is_releasable(&self) -> bool {
        self.counters.is_releasable()
    }

    fn active_slot(&self, handle: &ThunkHandle) -> Option<&Slot> {
        if !Arc::ptr_eq(&self.identity, &handle.pool) {
            return None;
        }
        let slot = self.slots.get(handle.index)?;
        (!slot.released && (handle.index as u32) < self.counters.first_free).then_some(slot)
    }

    fn active_slot_mut(&mut self, handle: &ThunkHandle) -> Option<&mut Slot> {
        if !Arc::ptr_eq(&self.identity, &handle.pool) {
            return None;
        }
        let slot = self.slots.get_mut(handle.index)?;
        (!slot.released && (handle.index as u32) < self.counters.first_free).then_some(slot)
    }
}
