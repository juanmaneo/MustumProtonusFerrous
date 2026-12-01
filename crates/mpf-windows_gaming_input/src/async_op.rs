//! `async.c` status transitions and `event_handlers.c` token registry.

use crate::{
    HResult, E_ILLEGAL_DELEGATE_ASSIGNMENT, E_ILLEGAL_METHOD_CALL, E_ILLEGAL_STATE_CHANGE,
    E_INVALIDARG, S_OK,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Started,
    Completed,
    Canceled,
    Error,
    /// Wine-private status 4.
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Handler {
    NotSet,
    Set,
    /// Null delegate assigned, or an invoked handler that was cleared.
    Null,
}

/// Completion/handler bookkeeping; `complete` replaces the threadpool callback.
#[derive(Clone, Debug)]
pub struct AsyncOperation<T> {
    status: Status,
    handler: Handler,
    result: Option<T>,
    hr: HResult,
}

impl<T: Clone> Default for AsyncOperation<T> {
    fn default() -> Self {
        Self {
            status: Status::Started,
            handler: Handler::NotSet,
            result: None,
            hr: S_OK,
        }
    }
}

impl<T: Clone> AsyncOperation<T> {
    pub fn new() -> Self {
        Self::default()
    }

    pub const fn id(&self) -> (HResult, u32) {
        (self.closed_hr(), 1)
    }

    const fn closed_hr(&self) -> HResult {
        if matches!(self.status, Status::Closed) {
            E_ILLEGAL_METHOD_CALL
        } else {
            S_OK
        }
    }

    pub const fn status(&self) -> (HResult, Status) {
        (self.closed_hr(), self.status)
    }

    pub const fn error_code(&self) -> (HResult, HResult) {
        match self.status {
            Status::Closed => (E_ILLEGAL_METHOD_CALL, E_ILLEGAL_METHOD_CALL),
            _ => (S_OK, self.hr),
        }
    }

    /// Returns true when the (already completed) operation invoked the handler immediately.
    pub fn put_completed(&mut self, handler: bool) -> Result<bool, HResult> {
        if self.status == Status::Closed {
            return Err(E_ILLEGAL_METHOD_CALL);
        }
        if self.handler != Handler::NotSet {
            return Err(E_ILLEGAL_DELEGATE_ASSIGNMENT);
        }
        if !handler {
            self.handler = Handler::Null;
            return Ok(false);
        }
        if self.status != Status::Started {
            self.handler = Handler::Null;
            return Ok(true);
        }
        self.handler = Handler::Set;
        Ok(false)
    }

    pub const fn completed(&self) -> (HResult, bool) {
        (self.closed_hr(), matches!(self.handler, Handler::Set))
    }

    /// `async_info_complete`: returns whether a handler was invoked.
    pub fn complete(&mut self, hr: HResult, result: T) -> bool {
        if self.status != Status::Closed {
            self.status = if hr & 0x8000_0000 != 0 {
                Status::Error
            } else {
                Status::Completed
            };
        }
        self.result = Some(result);
        self.hr = hr;
        if self.handler == Handler::Set {
            self.handler = Handler::Null;
            true
        } else {
            false
        }
    }

    /// `GetResults` is only valid for Completed or Error status.
    pub fn results(&self) -> Result<(HResult, T), HResult> {
        match (self.status, &self.result) {
            (Status::Completed | Status::Error, Some(r)) => Ok((self.hr, r.clone())),
            _ => Err(E_ILLEGAL_METHOD_CALL),
        }
    }

    pub fn cancel(&mut self) -> HResult {
        match self.status {
            Status::Closed => E_ILLEGAL_METHOD_CALL,
            Status::Started => {
                self.status = Status::Canceled;
                S_OK
            }
            _ => S_OK,
        }
    }

    pub fn close(&mut self) -> HResult {
        match self.status {
            Status::Started => E_ILLEGAL_STATE_CHANGE,
            Status::Closed => S_OK,
            _ => {
                self.status = Status::Closed;
                S_OK
            }
        }
    }
}

/// `event_handlers.c`: tokens come from one shared counter starting at 1.
#[derive(Debug, Default)]
pub struct EventHandlers<T> {
    entries: Vec<(u64, T)>,
}

#[derive(Debug)]
pub struct TokenSource {
    next: u64,
}

impl Default for TokenSource {
    fn default() -> Self {
        Self::new()
    }
}

impl TokenSource {
    pub const fn new() -> Self {
        Self { next: 1 }
    }
}

impl<T: Clone> EventHandlers<T> {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Statics' `add_*Added/Removed` reject a null handler before registering it.
    pub fn append(&mut self, tokens: &mut TokenSource, handler: Option<T>) -> Result<u64, HResult> {
        let handler = handler.ok_or(E_INVALIDARG)?;
        let token = tokens.next;
        tokens.next = tokens.next.wrapping_add(1);
        self.entries.push((token, handler));
        Ok(token)
    }

    /// Unknown tokens still return S_OK.
    pub fn remove(&mut self, token: u64) -> HResult {
        self.entries.retain(|(t, _)| *t != token);
        S_OK
    }

    /// `event_handlers_notify` invokes a snapshot in insertion order.
    pub fn snapshot(&self) -> Vec<T> {
        self.entries.iter().map(|(_, h)| h.clone()).collect()
    }
}
