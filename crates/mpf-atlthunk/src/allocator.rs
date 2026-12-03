use crate::{pool_capacity, AtlThunkError, ThunkData, ThunkHandle, ThunkPool};

/// Safe model of the global `current_pool` in Wine's `atlthunk.c`.
///
/// `AtlThunk_AllocateData` opens a pool when none is current and retires it once
/// its last slot is claimed. A retired pool keeps its page until every slot is
/// released by `AtlThunk_FreeData`. The model is an instance rather than a
/// process global, so each allocator tracks its own pools.
#[derive(Debug)]
pub struct ThunkAllocator {
    code_size: Option<usize>,
    current: Option<ThunkPool>,
    retired: Vec<ThunkPool>,
}

impl ThunkAllocator {
    /// Creates an allocator for thunks of `code_size` bytes. Fails when the
    /// encoding is zero-sized or does not fit in one 4096-byte page.
    pub fn new(code_size: usize) -> Result<Self, AtlThunkError> {
        if pool_capacity(code_size) == 0 {
            return Err(AtlThunkError::InvalidCodeSize(code_size));
        }
        Ok(Self {
            code_size: Some(code_size),
            current: None,
            retired: Vec::new(),
        })
    }

    /// Creates the allocator of a build for an architecture without thunk
    /// support, the `#else` branch of `atlthunk.c`. Every allocation fails.
    pub fn unsupported_architecture() -> Self {
        Self {
            code_size: None,
            current: None,
            retired: Vec::new(),
        }
    }

    /// `AtlThunk_AllocateData`: claims the next slot, opening a new pool when the
    /// current one is absent or exhausted.
    pub fn allocate(&mut self) -> Result<ThunkHandle, AtlThunkError> {
        let pool = self.open_pool()?;
        let handle = pool.allocate().ok_or(AtlThunkError::PoolExhausted);
        if pool.is_exhausted() {
            self.retire_current();
        }
        handle
    }

    /// `AtlThunk_DataToCode`: byte offset of the handle's thunk in its pool.
    pub fn data_to_code(&self, handle: &ThunkHandle) -> Result<usize, AtlThunkError> {
        self.pool(handle)?
            .data_to_code(handle)
            .ok_or(AtlThunkError::InvalidHandle)
    }

    /// Reads the procedure and forwarded argument stored for the handle.
    pub fn data(&self, handle: &ThunkHandle) -> Result<&ThunkData, AtlThunkError> {
        self.pool(handle)?
            .data(handle)
            .ok_or(AtlThunkError::InvalidHandle)
    }

    /// `AtlThunk_InitData`: stores the target procedure and replacement argument.
    pub fn init_data(
        &mut self,
        handle: &ThunkHandle,
        proc_: u64,
        arg: u64,
    ) -> Result<(), AtlThunkError> {
        if self.pool_mut(handle)?.init_data(handle, proc_, arg) {
            Ok(())
        } else {
            Err(AtlThunkError::InvalidHandle)
        }
    }

    /// `AtlThunk_FreeData`. Returns `true` when this release freed the pool's last
    /// slot and its page was released. Only retired pools can reach that state,
    /// because a pool is retired before any of its slots can be freed in full.
    pub fn free(&mut self, handle: &ThunkHandle) -> Result<bool, AtlThunkError> {
        let released = self
            .pool_mut(handle)?
            .free(handle)
            .ok_or(AtlThunkError::InvalidHandle)?;
        if released {
            self.retired.retain(|pool| !pool.owns(handle));
        }
        Ok(released)
    }

    /// `DllMain` at `DLL_PROCESS_DETACH`: releases the current pool when no slot
    /// is outstanding. Like Wine, it leaves retired pools in place. Returns `true`
    /// when the current pool was released. `reserved` is the `DllMain` argument
    /// whose non-null state skips the release.
    pub fn process_detach(&mut self, reserved: bool) -> bool {
        if reserved {
            return false;
        }
        let releasable = self.current.as_ref().is_some_and(ThunkPool::is_releasable);
        if releasable {
            self.current = None;
        }
        releasable
    }

    /// Number of pool pages still held: the current pool plus retired pools.
    pub fn pool_count(&self) -> usize {
        usize::from(self.current.is_some()) + self.retired.len()
    }

    fn open_pool(&mut self) -> Result<&mut ThunkPool, AtlThunkError> {
        let code_size = self
            .code_size
            .ok_or(AtlThunkError::UnsupportedArchitecture)?;
        if self.current.is_none() {
            self.current = ThunkPool::new(code_size);
        }
        self.current
            .as_mut()
            .ok_or(AtlThunkError::InvalidCodeSize(code_size))
    }

    fn retire_current(&mut self) {
        self.retired.extend(self.current.take());
    }

    fn pool(&self, handle: &ThunkHandle) -> Result<&ThunkPool, AtlThunkError> {
        self.current
            .iter()
            .chain(&self.retired)
            .find(|pool| pool.owns(handle))
            .ok_or(AtlThunkError::InvalidHandle)
    }

    fn pool_mut(&mut self, handle: &ThunkHandle) -> Result<&mut ThunkPool, AtlThunkError> {
        if let Some(pool) = self.current.as_mut().filter(|pool| pool.owns(handle)) {
            return Ok(pool);
        }
        self.retired
            .iter_mut()
            .find(|pool| pool.owns(handle))
            .ok_or(AtlThunkError::InvalidHandle)
    }
}
