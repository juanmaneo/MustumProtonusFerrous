//! `event_handlers.c`: process-wide registration tokens and insertion-order notification.
//!
//! The reference keeps a single `next_token` counter (starting at 1, `event_handlers.c` line 30)
//! shared by every handler list in the process; tokens are therefore unique across all
//! recognizer sessions, not just within one list.
use crate::{HResult, E_INVALIDARG, S_OK};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_TOKEN: AtomicU64 = AtomicU64::new(1);

/// Boxed callback invoked with the event arguments.
pub type Handler<T> = Box<dyn FnMut(&T)>;

/// Ordered list of registered handlers (`typed_event_handlers_*`).
pub struct EventHandlers<T> {
    entries: Vec<(u64, Handler<T>)>,
}

impl<T> Default for EventHandlers<T> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
}

impl<T> std::fmt::Debug for EventHandlers<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EventHandlers")
            .field("len", &self.entries.len())
            .finish()
    }
}

impl<T> EventHandlers<T> {
    pub fn new() -> Self {
        Self::default()
    }

    /// `typed_event_handlers_append` (event_handlers.c 54–69). A `None` handler mirrors the
    /// `if (!handler) return E_INVALIDARG;` check done by the callers in `recognizer.c`
    /// (`session_add_Completed` / `session_add_ResultGenerated`; `tests/speech.c` 1430, 1442).
    pub fn append(&mut self, handler: Option<Handler<T>>) -> Result<u64, HResult> {
        let handler = handler.ok_or(E_INVALIDARG)?;
        let token = NEXT_TOKEN.fetch_add(1, Ordering::Relaxed);
        self.entries.push((token, handler));
        Ok(token)
    }

    /// `typed_event_handlers_remove` (event_handlers.c 71–92): unknown tokens are ignored and
    /// the call always succeeds.
    pub fn remove(&mut self, token: u64) -> HResult {
        if let Some(index) = self.entries.iter().position(|entry| entry.0 == token) {
            drop(self.entries.remove(index));
        }
        S_OK
    }

    /// `typed_event_handlers_notify` (event_handlers.c 94–118): handlers run in registration
    /// order.
    pub fn notify(&mut self, args: &T) -> HResult {
        for (_, handler) in &mut self.entries {
            handler(args);
        }
        S_OK
    }

    /// `typed_event_handlers_clear` (event_handlers.c 120–134).
    pub fn clear(&mut self) -> HResult {
        self.entries.clear();
        S_OK
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Registered tokens in registration order.
    pub fn tokens(&self) -> Vec<u64> {
        self.entries.iter().map(|entry| entry.0).collect()
    }
}
