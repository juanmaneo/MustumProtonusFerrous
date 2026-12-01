use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

/// HRESULT returned by Wine's `IMalloc16_fnQueryInterface` for unsupported IIDs.
pub const OLE_E_ENUM_NOMORE: i32 = 0x8004_0002u32 as i32;

static NEXT_ALLOCATOR_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_ALLOCATION_ID: AtomicU64 = AtomicU64::new(1);

/// An opaque allocation owned by a [`MallocAllocator`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Allocation {
    allocator_id: u64,
    allocation_id: u64,
}

#[derive(Debug)]
struct AllocatorData {
    reference_count: u32,
    allocations: HashMap<u64, usize>,
}

/// Safe model of Wine's `IMalloc16` implementation.
///
/// It tracks allocation sizes and ownership; it does not model Win16 segmented pointers or heap
/// contents. Cloning a handle does not change the COM reference count: use [`add_ref`](Self::add_ref)
/// and [`release`](Self::release) to model the interface methods explicitly.
#[derive(Clone, Debug)]
pub struct MallocAllocator {
    id: u64,
    data: Arc<Mutex<AllocatorData>>,
}

impl MallocAllocator {
    /// Constructs a new standard allocator, as `CoCreateStandardMalloc16` does.
    #[must_use]
    pub fn create_standard() -> Self {
        Self {
            id: NEXT_ALLOCATOR_ID.fetch_add(1, Ordering::Relaxed),
            data: Arc::new(Mutex::new(AllocatorData {
                reference_count: 1,
                allocations: HashMap::new(),
            })),
        }
    }

    /// Returns this allocator's opaque identity for comparing allocator instances.
    #[must_use]
    pub const fn allocator_id(&self) -> u64 {
        self.id
    }

    /// Returns the current COM reference count.
    #[must_use]
    pub fn reference_count(&self) -> u32 {
        self.lock().reference_count
    }

    /// Adds one COM reference and returns the updated reference count.
    pub fn add_ref(&self) -> u32 {
        let mut data = self.lock();
        data.reference_count = data.reference_count.saturating_add(1);
        data.reference_count
    }

    /// Releases one COM reference and returns the remaining count.
    ///
    /// Calling this when the count is already zero leaves it at zero.
    pub fn release(&self) -> u32 {
        let mut data = self.lock();
        data.reference_count = data.reference_count.saturating_sub(1);
        data.reference_count
    }

    /// Records a successful allocation of `size` bytes.
    #[must_use]
    pub fn alloc(&self, size: usize) -> Option<Allocation> {
        let allocation_id = NEXT_ALLOCATION_ID.fetch_add(1, Ordering::Relaxed);
        self.lock().allocations.insert(allocation_id, size);
        Some(Allocation {
            allocator_id: self.id,
            allocation_id,
        })
    }

    /// Reallocates an allocation, matching `IMalloc16_fnRealloc`'s null/zero cases.
    ///
    /// A null allocation with a nonzero size allocates; a null allocation with size zero also
    /// allocates a zero-byte block, as the C implementation calls `Alloc` in this case. A non-null
    /// allocation with size zero is freed. Invalid or foreign allocations return `None`.
    pub fn realloc(&self, allocation: Option<Allocation>, size: usize) -> Option<Allocation> {
        match allocation {
            None => self.alloc(size),
            Some(allocation) if size == 0 => {
                self.free(allocation);
                None
            }
            Some(allocation) => {
                let mut data = self.lock();
                if allocation.allocator_id == self.id
                    && data.allocations.contains_key(&allocation.allocation_id)
                {
                    data.allocations.insert(allocation.allocation_id, size);
                    Some(allocation)
                } else {
                    None
                }
            }
        }
    }

    /// Frees an allocation if it belongs to this allocator.
    pub fn free(&self, allocation: Allocation) -> bool {
        if allocation.allocator_id != self.id {
            return false;
        }
        self.lock()
            .allocations
            .remove(&allocation.allocation_id)
            .is_some()
    }

    /// Returns the recorded size for an allocation owned by this allocator.
    #[must_use]
    pub fn get_size(&self, allocation: &Allocation) -> Option<usize> {
        if allocation.allocator_id != self.id {
            return None;
        }
        self.lock()
            .allocations
            .get(&allocation.allocation_id)
            .copied()
    }

    /// Queries the allocator for one of the two interfaces supported by Wine.
    ///
    /// Wine returns the same interface pointer for `IUnknown` and `IMalloc`, without incrementing
    /// its COM reference count. Unsupported IIDs return `OLE_E_ENUM_NOMORE`.
    pub fn query_interface(&self, iid: &crate::Guid) -> Result<Self, i32> {
        let supported = ["_IID_IUnknown", "_IID_IMalloc"]
            .into_iter()
            .filter_map(crate::legacy_guid)
            .any(|supported_iid| supported_iid == *iid);
        if supported {
            Ok(self.clone())
        } else {
            Err(OLE_E_ENUM_NOMORE)
        }
    }

    /// Returns -1 for every pointer, matching Wine's `IMalloc16_fnDidAlloc` body.
    #[must_use]
    pub const fn did_alloc(&self, _allocation: &Allocation) -> i16 {
        -1
    }

    /// Returns `None`, matching Wine's `IMalloc16_fnHeapMinimize` body.
    #[must_use]
    pub const fn heap_minimize(&self) -> Option<()> {
        None
    }

    fn lock(&self) -> MutexGuard<'_, AllocatorData> {
        match self.data.lock() {
            Ok(data) => data,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

/// Process-local model of `compobj_malloc`, the allocator shared by `CoGetMalloc16`.
#[derive(Debug, Default)]
pub struct MallocState {
    shared: Option<MallocAllocator>,
}

impl MallocState {
    /// Returns the shared allocator, adding a caller reference like `CoGetMalloc16`.
    pub fn get_malloc(&mut self) -> MallocAllocator {
        let allocator = self
            .shared
            .get_or_insert_with(MallocAllocator::create_standard);
        allocator.add_ref();
        allocator.clone()
    }

    /// Releases the shared allocator's process-held reference, as `CoUninitialize16` does.
    pub fn uninitialize(&mut self) -> u32 {
        match self.shared.as_ref() {
            Some(allocator) => {
                let remaining = allocator.release();
                if remaining == 0 {
                    self.shared = None;
                }
                remaining
            }
            None => 0,
        }
    }
}
