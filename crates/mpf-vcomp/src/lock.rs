//! The `omp_lock_t` and `omp_nest_lock_t` operations of Wine's `main.c`.
//!
//! Wine backs each OpenMP lock with a critical section. The model keeps the owner and the
//! recursion depth, and the caller passes the identity of the calling thread. A caller that
//! would block gets [`Acquire::Blocked`] instead, because this crate does not own a scheduler.

use thiserror::Error;

/// A lock operation that the C code rejects or aborts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum LockError {
    /// `omp_set_lock` on a lock the calling thread already holds. The C code logs an error and
    /// exits the process.
    #[error("omp_set_lock called while holding the lock")]
    HeldBySelf,
    /// `omp_unset_lock` or `omp_unset_nest_lock` by a thread that does not hold the lock.
    #[error("the calling thread does not hold the lock")]
    NotOwner,
}

/// The result of asking for a lock that another thread may hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Acquire {
    /// The lock is now held by the calling thread.
    Acquired,
    /// Another thread holds the lock, so the caller must wait.
    Blocked,
}

/// The state behind one `omp_lock_t` or `omp_nest_lock_t`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OmpLock {
    owner: Option<u32>,
    depth: u32,
}

impl OmpLock {
    /// `omp_init_lock` and `omp_init_nest_lock`: an unheld lock.
    pub fn new() -> Self {
        Self::default()
    }

    /// The thread that holds the lock, if any.
    pub fn owner(&self) -> Option<u32> {
        self.owner
    }

    /// `omp_set_lock`: acquires the lock, failing if the caller already holds it.
    ///
    /// # Errors
    /// Returns [`LockError::HeldBySelf`] when `thread` already holds the lock.
    pub fn set(&mut self, thread: u32) -> Result<Acquire, LockError> {
        if self.owner == Some(thread) {
            Err(LockError::HeldBySelf)
        } else {
            Ok(self.enter(thread))
        }
    }

    /// `omp_set_nest_lock`: acquires the lock, counting a recursive acquire by the holder.
    pub fn set_nest(&mut self, thread: u32) -> Acquire {
        self.enter(thread)
    }

    /// `omp_unset_lock`: releases one level of the lock.
    ///
    /// # Errors
    /// Returns [`LockError::NotOwner`] when `thread` does not hold the lock.
    pub fn unset(&mut self, thread: u32) -> Result<(), LockError> {
        self.release(thread).map(|_| ())
    }

    /// `omp_unset_nest_lock`: releases one level and returns the depth still held.
    ///
    /// # Errors
    /// Returns [`LockError::NotOwner`] when `thread` does not hold the lock.
    pub fn unset_nest(&mut self, thread: u32) -> Result<u32, LockError> {
        self.release(thread)
    }

    /// `omp_test_lock`: acquires the lock if it is free. A lock the caller already holds reports
    /// failure rather than recursing.
    pub fn test(&mut self, thread: u32) -> bool {
        if self.owner == Some(thread) {
            return false;
        }
        self.try_enter(thread)
    }

    /// `omp_test_nest_lock`: the recursion depth after acquiring the lock, or 0 when another
    /// thread holds it.
    pub fn test_nest(&mut self, thread: u32) -> u32 {
        if self.try_enter(thread) {
            self.depth
        } else {
            0
        }
    }

    fn enter(&mut self, thread: u32) -> Acquire {
        if self.try_enter(thread) {
            Acquire::Acquired
        } else {
            Acquire::Blocked
        }
    }

    // A critical section lets its owner enter again, so a free or self-held lock succeeds.
    fn try_enter(&mut self, thread: u32) -> bool {
        match self.owner {
            None => {
                self.owner = Some(thread);
                self.depth = 1;
                true
            }
            Some(owner) if owner == thread => {
                self.depth = self.depth.wrapping_add(1);
                true
            }
            Some(_) => false,
        }
    }

    fn release(&mut self, thread: u32) -> Result<u32, LockError> {
        if self.owner != Some(thread) {
            return Err(LockError::NotOwner);
        }
        self.depth = self.depth.wrapping_sub(1);
        if self.depth == 0 {
            self.owner = None;
        }
        Ok(self.depth)
    }
}
