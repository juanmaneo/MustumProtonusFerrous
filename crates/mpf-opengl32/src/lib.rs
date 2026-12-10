//! Portable handle tables and bounded context-attribute parsing from Wine 11.22.
//! Use one table per handle kind. Mutable access replaces Wine's exclusive SRW lock.
//! [`context_attribs`] models only local request parsing/normalization, not creation.
//! OpenGL contexts, drivers and dispatch are not implemented here.
// Copyright (c) 1999 Lionel Ulmer
// Copyright (c) 2005 Raphael Junqueira

/// Bounded `wglCreateContextAttribsARB` request parsing and local validation.
pub mod context_attribs;

/// Maximum number of simultaneously allocated handles in one table.
pub const HANDLE_CAPACITY: usize = 1024;
/// Win32 error for an unallocated, freed, or mismatched in-range handle.
pub const ERROR_INVALID_HANDLE: u32 = 6;
/// Win32 error returned when every slot in the table is occupied.
pub const ERROR_NOT_ENOUGH_MEMORY: u32 = 8;

#[derive(Debug)]
struct Slot<T> {
    generation: u16,
    value: Option<T>,
}

/// One Wine WGL handle namespace, owning caller-supplied client data.
///
/// Handles contain a one-based slot in the low word and a nonzero generation in
/// the high word. Freed slots are reused in LIFO order, before unused slots.
/// Generations wrap from `0xffff` to `1`, so sufficiently old handles can alias
/// again after a full cycle, just as in Wine.
///
/// Wine 11.22 uses separate context and pbuffer tables, not type bits in a shared
/// table. Use a separate instance for each kind: identical numeric handles can
/// be valid in both instances and resolve to each instance's own data.
///
/// This models `get_handle_ptr`, not the API-specific null/error policies of
/// `get_context_from_handle`, `get_pbuffer_from_handle`, or WGL entry points.
#[derive(Debug)]
pub struct HandleTable<T> {
    slots: Vec<Slot<T>>,
    free: Vec<u16>,
    count: u16,
}

impl<T> Default for HandleTable<T> {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            free: Vec::new(),
            count: 0,
        }
    }
}

impl<T> HandleTable<T> {
    /// Stores client data under a new handle, advancing the chosen slot's generation.
    ///
    /// # Errors
    /// Returns [`ERROR_NOT_ENOUGH_MEMORY`] when all [`HANDLE_CAPACITY`] slots are
    /// occupied, without changing existing handles. The supplied value is dropped
    /// on failure. As with other `Vec`-backed containers, host allocation failure
    /// follows the Rust allocator's policy rather than returning a Win32 error.
    pub fn allocate(&mut self, value: T) -> Result<u32, u32> {
        let index = if let Some(free_index) = self.free.pop() {
            free_index
        } else {
            if usize::from(self.count) == HANDLE_CAPACITY {
                return Err(ERROR_NOT_ENOUGH_MEMORY);
            }
            let fresh_index = self.count;
            self.slots.push(Slot {
                generation: 0,
                value: None,
            });
            self.count += 1;
            fresh_index
        };
        let slot = &mut self.slots[usize::from(index)];
        slot.generation = slot.generation.wrapping_add(1).max(1);
        slot.value = Some(value);
        Ok((u32::from(slot.generation) << 16) | (u32::from(index) + 1))
    }

    fn index(handle: usize) -> Option<u16> {
        let handle_bytes = handle.to_le_bytes();
        let slot_number = u16::from_le_bytes([handle_bytes[0], handle_bytes[1]]);
        let index = slot_number.wrapping_sub(1);
        (usize::from(index) < HANDLE_CAPACITY).then_some(index)
    }

    fn live_index(&self, handle: usize) -> Result<Option<u16>, u32> {
        let Some(index) = Self::index(handle) else {
            return Ok(None);
        };
        let slot = self
            .slots
            .get(usize::from(index))
            .ok_or(ERROR_INVALID_HANDLE)?;
        // Compare all upper bits, including those above Wine's 32-bit handle.
        if handle >> 16 != usize::from(slot.generation) || slot.value.is_none() {
            return Err(ERROR_INVALID_HANDLE);
        }
        Ok(Some(index))
    }

    /// Borrows the data identified by an exact live handle.
    ///
    /// Returns `Ok(None)` for a low word outside `1..=HANDLE_CAPACITY`, including
    /// null and Wine's `0xffff` freed-slot marker. This represents Wine returning
    /// null without changing last error; this crate does not maintain last error.
    ///
    /// # Errors
    /// Returns [`ERROR_INVALID_HANDLE`] for an in-range but never allocated,
    /// freed, stale, or otherwise mismatched handle. Nonzero bits above bit 31
    /// are rejected rather than truncated when the low word is in range.
    pub fn get(&self, handle: usize) -> Result<Option<&T>, u32> {
        let Some(index) = self.live_index(handle)? else {
            return Ok(None);
        };
        Ok(self.slots[usize::from(index)].value.as_ref())
    }

    /// Mutably borrows the data identified by an exact live handle.
    ///
    /// Validation and out-of-range behavior are identical to [`Self::get`].
    /// Updating the data leaves the handle and its generation unchanged. The
    /// exclusive borrow prevents freeing or reusing the slot while it is borrowed.
    ///
    /// # Errors
    /// Returns [`ERROR_INVALID_HANDLE`] for an in-range but never allocated,
    /// freed, stale, or otherwise mismatched handle, without modifying the table.
    pub fn get_mut(&mut self, handle: usize) -> Result<Option<&mut T>, u32> {
        let Some(index) = self.live_index(handle)? else {
            return Ok(None);
        };
        Ok(self.slots[usize::from(index)].value.as_mut())
    }

    /// Removes client data and makes its slot the next one to be reused.
    ///
    /// Validates a public handle before performing Wine's internal `free_handle`
    /// operation. Returns the owned value on success, or `Ok(None)` for the same
    /// out-of-range low words as [`Self::get`].
    ///
    /// # Errors
    /// Returns [`ERROR_INVALID_HANDLE`] for an in-range but never allocated,
    /// freed, stale, or otherwise mismatched handle, without modifying the table.
    pub fn free(&mut self, handle: usize) -> Result<Option<T>, u32> {
        let Some(index) = self.live_index(handle)? else {
            return Ok(None);
        };
        self.free.push(index);
        Ok(self.slots[usize::from(index)].value.take())
    }
}
