//! Critical sections: `RtlInitializeCriticalSection` / `Enter` / `Leave` /
//! `TryEnter` equivalents, mirroring `dlls/ntdll/sync.c` semantics
//! (recursive, owned by one thread).

use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::{Condvar, Mutex};
use std::thread::ThreadId;

struct State {
    recursion: u32,
    owner: Option<ThreadId>,
}

pub struct CriticalSection {
    state: Mutex<State>,
    available: Condvar,
}

impl CriticalSection {
    pub fn new() -> Self {
        CriticalSection {
            state: Mutex::new(State {
                recursion: 0,
                owner: None,
            }),
            available: Condvar::new(),
        }
    }

    /// RtlInitializeCriticalSection equivalent.
    pub fn initialize(&mut self) {
        *self = Self::new();
    }

    /// RtlDeleteCriticalSection equivalent (no-op for a safe wrapper).
    pub fn delete(&mut self) {}

    pub fn enter(&self) -> CriticalSectionGuard<'_> {
        let id = std::thread::current().id();
        let mut state = self.state.lock().unwrap();
        loop {
            match state.owner {
                Some(owner) if owner == id => {
                    state.recursion += 1;
                    break;
                }
                Some(_) => {
                    state = self.available.wait(state).unwrap();
                }
                None => {
                    state.owner = Some(id);
                    state.recursion = 1;
                    break;
                }
            }
        }
        CriticalSectionGuard {
            cs: self,
            _thread_bound: PhantomData,
        }
    }

    pub fn try_enter(&self) -> Option<CriticalSectionGuard<'_>> {
        let id = std::thread::current().id();
        let mut state = self.state.lock().unwrap();
        match state.owner {
            Some(owner) if owner == id => {
                state.recursion += 1;
                Some(CriticalSectionGuard {
                    cs: self,
                    _thread_bound: PhantomData,
                })
            }
            None => {
                state.owner = Some(id);
                state.recursion = 1;
                Some(CriticalSectionGuard {
                    cs: self,
                    _thread_bound: PhantomData,
                })
            }
            Some(_) => None,
        }
    }

    /// Reports whether any thread currently owns this critical section.
    ///
    /// Matches Wine's `RtlIsCriticalSectionLocked`: the recursion count must be
    /// nonzero, regardless of which thread calls this method.
    #[must_use]
    pub fn is_locked(&self) -> bool {
        // Poisoning marks unwinding, but does not invalidate this read-only ownership snapshot.
        let state_guard = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state_guard.recursion != 0
    }

    /// Reports whether the calling thread currently owns this critical section.
    ///
    /// Matches Wine's `RtlIsCriticalSectionLockedByThread`: a nonzero recursion
    /// count and the current thread as owner are both required.
    #[must_use]
    pub fn is_locked_by_current_thread(&self) -> bool {
        let current_thread = std::thread::current().id();
        // Poisoning marks unwinding, but does not invalidate this read-only ownership snapshot.
        let state_guard = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state_guard.owner == Some(current_thread) && state_guard.recursion != 0
    }

    fn leave(&self) -> bool {
        let id = std::thread::current().id();
        let mut state = self.state.lock().unwrap();
        if state.owner == Some(id) && state.recursion > 0 {
            state.recursion -= 1;
            if state.recursion == 0 {
                state.owner = None;
                self.available.notify_one();
            }
            true
        } else {
            false
        }
    }
}

impl Default for CriticalSection {
    fn default() -> Self {
        Self::new()
    }
}

/// RAII guard for a critical section, bound to the thread that acquired it.
///
/// The guard cannot be sent to another thread:
///
/// ```compile_fail
/// use mpf_ntdll::critical_section::{CriticalSection, CriticalSectionGuard};
///
/// fn requires_send<T: Send>(_: T) {}
///
/// let section = CriticalSection::new();
/// let guard: CriticalSectionGuard<'_> = section.enter();
/// requires_send(guard);
/// ```
pub struct CriticalSectionGuard<'a> {
    cs: &'a CriticalSection,
    _thread_bound: PhantomData<Rc<()>>,
}

impl Drop for CriticalSectionGuard<'_> {
    fn drop(&mut self) {
        self.cs.leave();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn recursive_enter_from_same_thread() {
        let cs = CriticalSection::new();
        let g1 = cs.enter();
        let g2 = cs.enter();
        let g3 = cs.try_enter().unwrap();
        drop(g3);
        drop(g2);
        drop(g1);
        // Fully released: try_enter succeeds again.
        assert!(cs.try_enter().is_some());
    }

    #[test]
    fn try_enter_fails_while_held_by_another_thread() {
        let cs = Arc::new(CriticalSection::new());
        let g = cs.enter();
        let cs2 = Arc::clone(&cs);
        let other = std::thread::spawn(move || cs2.try_enter().is_none());
        assert!(other.join().unwrap());
        drop(g);
    }

    #[test]
    fn enter_waits_until_another_thread_releases_the_section() {
        let cs = Arc::new(CriticalSection::new());
        let guard = cs.enter();
        let cs2 = Arc::clone(&cs);
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (entered_tx, entered_rx) = std::sync::mpsc::channel();
        let other = std::thread::spawn(move || {
            started_tx.send(()).unwrap();
            let _guard = cs2.enter();
            entered_tx.send(()).unwrap();
        });

        started_rx.recv().unwrap();
        assert!(entered_rx
            .recv_timeout(std::time::Duration::from_millis(20))
            .is_err());
        drop(guard);
        entered_rx
            .recv_timeout(std::time::Duration::from_secs(1))
            .unwrap();
        other.join().unwrap();
    }

    #[test]
    fn leave_rejects_a_thread_that_does_not_own_the_section() {
        let cs = CriticalSection::new();
        let guard = cs.enter();
        let cs_ref = &cs;
        let result = std::thread::scope(|scope| scope.spawn(|| cs_ref.leave()).join().unwrap());
        assert!(!result);
        drop(guard);
    }

    #[test]
    fn counter_is_protected_across_threads() {
        let cs = Arc::new(CriticalSection::new());
        let counter = Arc::new(Mutex::new(0u32));
        let mut handles = Vec::new();
        for _ in 0..4 {
            let cs = Arc::clone(&cs);
            let counter = Arc::clone(&counter);
            handles.push(std::thread::spawn(move || {
                for _ in 0..1000 {
                    let _g = cs.enter();
                    let mut c = counter.lock().unwrap();
                    *c += 1;
                }
            }));
        }
        for h in handles {
            h.join().unwrap();
        }
        assert_eq!(*counter.lock().unwrap(), 4000);
    }

    #[test]
    fn default_section_is_unowned() {
        let cs = CriticalSection::default();
        assert!(cs.try_enter().is_some());
    }

    #[test]
    fn initialize_resets_state() {
        let mut cs = CriticalSection::new();
        {
            let _g = cs.enter();
        }
        cs.initialize();
        assert!(cs.try_enter().is_some());
        cs.delete();
    }
}
