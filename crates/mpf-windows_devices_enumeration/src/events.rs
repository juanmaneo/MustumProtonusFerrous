//! Portable typed-event registration from Wine's `event_handlers.c`.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use crate::{HResult, S_OK};

static NEXT_TOKEN: AtomicI64 = AtomicI64::new(1);

/// WinRT's signed 64-bit event registration cookie.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct EventRegistrationToken {
    pub value: i64,
}

type Handler<S, A> = Arc<dyn Fn(&S, &A) + Send + Sync + 'static>;

/// An ordered event-handler collection. Notification snapshots handlers before invoking them,
/// so registration/removal during a callback affects only the next notification.
pub struct EventSource<S, A> {
    handlers: Vec<(EventRegistrationToken, Handler<S, A>)>,
}

impl<S, A> Default for EventSource<S, A> {
    fn default() -> Self {
        Self {
            handlers: Vec::new(),
        }
    }
}

impl<S, A> EventSource<S, A> {
    /// Registers a handler and returns a process-wide monotonically increasing token.
    pub fn add(
        &mut self,
        handler: impl Fn(&S, &A) + Send + Sync + 'static,
    ) -> EventRegistrationToken {
        let token = EventRegistrationToken {
            value: NEXT_TOKEN.fetch_add(1, Ordering::Relaxed),
        };
        self.handlers.push((token, Arc::new(handler)));
        token
    }

    /// Removes the first matching token. Wine returns `S_OK` even if it was not registered.
    pub fn remove(&mut self, token: EventRegistrationToken) -> HResult {
        if let Some(index) = self
            .handlers
            .iter()
            .position(|(registered, _)| *registered == token)
        {
            self.handlers.remove(index);
        }
        S_OK
    }

    pub fn len(&self) -> usize {
        self.handlers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.handlers.is_empty()
    }

    /// Calls a snapshot of the current handler list, outside any registry mutation.
    pub fn notify(&self, sender: &S, args: &A) {
        let handlers: Vec<_> = self
            .handlers
            .iter()
            .map(|(_, handler)| Arc::clone(handler))
            .collect();
        for handler in handlers {
            handler(sender, args);
        }
    }

    pub fn clear(&mut self) {
        self.handlers.clear();
    }
}
