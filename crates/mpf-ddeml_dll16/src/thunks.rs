/// Maximum number of simultaneous 16-bit callback thunks in Wine's implementation.
pub const MAX_THUNKS: usize = 32;

/// The mutable data stored in one generated callback thunk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Thunk {
    pub callback16: u32,
    pub instance_id: u32,
}

/// Safe state model of the fixed-size thunk array in `ddeml.dll16/ddeml.c`.
///
/// The caller is responsible for serializing access (the C implementation uses a critical
/// section) and for invoking the underlying DDEML API before marking an instance initialized or
/// removing it. This type models slot selection and bookkeeping only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThunkPool {
    slots: [Thunk; MAX_THUNKS],
}

impl Default for ThunkPool {
    fn default() -> Self {
        Self {
            slots: [Thunk::default(); MAX_THUNKS],
        }
    }
}

impl ThunkPool {
    /// Finds the slot for an existing instance or the first empty slot, and updates its callback.
    /// Returns `None` when every slot belongs to another instance.
    pub fn add(&mut self, instance_id: u32, callback16: u32) -> Option<usize> {
        let index = self
            .slots
            .iter()
            .position(|slot| slot.instance_id == instance_id)?;
        self.slots[index].callback16 = callback16;
        Some(index)
    }

    /// Records successful `DdeInitialize16` completion for a previously selected slot.
    pub fn mark_initialized(&mut self, index: usize, instance_id: u32) -> bool {
        let Some(slot) = self.slots.get_mut(index) else {
            return false;
        };
        slot.instance_id = instance_id;
        true
    }

    /// Clears the first thunk for an instance after successful `DdeUninitialize16`.
    /// The callback address is retained, matching the C code; the next `add` overwrites it.
    pub fn remove(&mut self, instance_id: u32) -> bool {
        let Some(slot) = self
            .slots
            .iter_mut()
            .find(|slot| slot.instance_id == instance_id)
        else {
            return false;
        };
        slot.instance_id = 0;
        true
    }

    pub fn slot(&self, index: usize) -> Option<Thunk> {
        self.slots.get(index).copied()
    }
}
