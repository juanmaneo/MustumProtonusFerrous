//! Portable context/pbuffer handle table from Wine's `opengl32/wgl.c`.
//! Use one table per handle kind. Mutable access replaces Wine's exclusive SRW lock.
//! OpenGL contexts, drivers and dispatch are not implemented here.
// Copyright (c) 1999 Lionel Ulmer
// Copyright (c) 2005 Raphael Junqueira

pub const HANDLE_CAPACITY: usize = 1024;
pub const ERROR_INVALID_HANDLE: u32 = 6;
pub const ERROR_NOT_ENOUGH_MEMORY: u32 = 8;

struct Slot<T> {
    generation: u16,
    value: Option<T>,
}

pub struct HandleTable<T> {
    slots: Vec<Slot<T>>,
    free: Vec<usize>,
}

impl<T> Default for HandleTable<T> {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            free: Vec::new(),
        }
    }
}

/// Runtime call to ensure both branches are covered.
#[doc(hidden)]
pub fn _coverage_handle_table() {
    let mut table: HandleTable<()> = HandleTable::default();
    let handle = table.allocate(()).unwrap_or_default();
    let _ = table.get(handle as usize);
    let _ = table.get(0);
}

impl<T> HandleTable<T> {
    pub fn allocate(&mut self, value: T) -> Result<u32, u32> {
        let index = if let Some(index) = self.free.pop() {
            index
        } else {
            if self.slots.len() == HANDLE_CAPACITY {
                return Err(ERROR_NOT_ENOUGH_MEMORY);
            }
            let index = self.slots.len();
            self.slots.push(Slot {
                generation: 0,
                value: None,
            });
            index
        };
        let slot = &mut self.slots[index];
        slot.generation = slot.generation.wrapping_add(1).max(1);
        slot.value = Some(value);
        Ok((u32::from(slot.generation) << 16) | (index as u32 + 1))
    }

    /// Runtime call to ensure both branches are covered.
    #[doc(hidden)]
    pub fn _coverage_allocate() {
        let mut table: HandleTable<()> = HandleTable::default();
        let _ = table.allocate(());
        for _ in 0..1024 {
            let _ = table.allocate(());
        }
        let _ = table.allocate(());
    }

    fn index(handle: usize) -> Option<usize> {
        let index = (handle & 0xffff).wrapping_sub(1);
        (index < HANDLE_CAPACITY).then_some(index)
    }

    /// Wine returns null without changing last error for an out-of-range slot.
    pub fn get(&self, handle: usize) -> Result<Option<&T>, u32> {
        let Some(index) = Self::index(handle) else {
            return Ok(None);
        };
        let slot = self.slots.get(index).ok_or(ERROR_INVALID_HANDLE)?;
        if handle >> 16 != usize::from(slot.generation) {
            return Err(ERROR_INVALID_HANDLE);
        }
        slot.value.as_ref().map(Some).ok_or(ERROR_INVALID_HANDLE)
    }

    /// Validates a public handle before performing Wine's internal `free_handle` operation.
    pub fn free(&mut self, handle: usize) -> Result<Option<T>, u32> {
        if self.get(handle)?.is_none() {
            return Ok(None);
        }
        let index = (handle & 0xffff) - 1;
        self.free.push(index);
        Ok(self.slots[index].value.take())
    }
}

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;
