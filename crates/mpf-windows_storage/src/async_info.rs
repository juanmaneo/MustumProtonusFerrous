//! The `IAsyncInfo` state machine from `async.c` (`struct async_info`).

use crate::{
    failed, Hresult, E_ILLEGAL_DELEGATE_ASSIGNMENT, E_ILLEGAL_METHOD_CALL, E_ILLEGAL_STATE_CHANGE,
    STATUS_PENDING, S_OK,
};

/// `AsyncStatus`, plus Wine's private `Closed` value (`#define Closed 4`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsyncStatus {
    Started = 0,
    Completed = 1,
    Canceled = 2,
    Error = 3,
    Closed = 4,
}

/// A completed handler passed to `put_Completed`: NULL or a real handler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handler {
    Null,
    Set,
}

/// Outcome of one run of `async_info_complete`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Completion {
    /// The synchronous callback returned `STATUS_PENDING`; `Start` submits the threadpool work.
    Pending,
    /// The callback finished. `invoked` is the status the completed handler was invoked with,
    /// or `None` if no handler was set.
    Done { invoked: Option<AsyncStatus> },
}

/// State behind one `IAsyncInfo`. `R` is the value the callback stores in the `PROPVARIANT`;
/// `None` is an empty `PROPVARIANT`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsyncInfo<R> {
    status: AsyncStatus,
    /// `None` is `HANDLER_NOT_SET`.
    handler: Option<Handler>,
    result: Option<R>,
    hr: Hresult,
}

impl<R> Default for AsyncInfo<R> {
    fn default() -> Self {
        Self::new()
    }
}

impl<R: Clone> AsyncInfo<R> {
    /// `async_impl_get_Result`: the result is only available once completed or errored.
    pub fn get_result(&self) -> (Hresult, Option<R>) {
        match self.status {
            AsyncStatus::Completed | AsyncStatus::Error => (self.hr, self.result.clone()),
            _ => (E_ILLEGAL_METHOD_CALL, None),
        }
    }
}

impl<R> AsyncInfo<R> {
    /// `async_info_create`: `Started`, handler not set, empty result, `S_OK`.
    pub fn new() -> Self {
        Self {
            status: AsyncStatus::Started,
            handler: None,
            result: None,
            hr: S_OK,
        }
    }

    /// `async_info_complete`, given what the callback returned.
    pub fn complete(&mut self, called_async: bool, hr: Hresult, result: Option<R>) -> Completion {
        if !called_async && hr == STATUS_PENDING {
            return Completion::Pending;
        }
        if self.status != AsyncStatus::Closed {
            self.status = if failed(hr) {
                AsyncStatus::Error
            } else {
                AsyncStatus::Completed
            };
        }
        self.result = result;
        self.hr = hr;
        let invoked = match self.handler {
            Some(Handler::Set) => {
                self.handler = Some(Handler::Null);
                Some(self.status)
            }
            _ => None,
        };
        Completion::Done { invoked }
    }

    /// `async_impl_put_Completed`. If the operation is no longer started, a real handler is
    /// invoked at once; its status is returned and the slot becomes NULL.
    pub fn put_completed(&mut self, handler: Handler) -> Result<Option<AsyncStatus>, Hresult> {
        if self.status == AsyncStatus::Closed {
            return Err(E_ILLEGAL_METHOD_CALL);
        }
        if self.handler.is_some() {
            return Err(E_ILLEGAL_DELEGATE_ASSIGNMENT);
        }
        self.handler = Some(handler);
        if handler == Handler::Set && self.status != AsyncStatus::Started {
            self.handler = Some(Handler::Null);
            return Ok(Some(self.status));
        }
        Ok(None)
    }

    /// `async_impl_get_Completed`: whether a real handler is held. The handler is written even
    /// when the call fails.
    pub fn get_completed(&self) -> (Hresult, bool) {
        (self.open_hr(), self.handler == Some(Handler::Set))
    }

    /// `async_info_get_Id`: always 1.
    pub fn get_id(&self) -> (Hresult, u32) {
        (self.open_hr(), 1)
    }

    /// `async_info_get_Status`: the status is written even when the call fails.
    pub fn get_status(&self) -> (Hresult, AsyncStatus) {
        (self.open_hr(), self.status)
    }

    /// `async_info_get_ErrorCode`: a closed operation fails both the call and the value.
    pub fn get_error_code(&self) -> (Hresult, Hresult) {
        if self.status == AsyncStatus::Closed {
            (E_ILLEGAL_METHOD_CALL, E_ILLEGAL_METHOD_CALL)
        } else {
            (S_OK, self.hr)
        }
    }

    /// `async_info_Cancel`: only a started operation becomes `Canceled`.
    pub fn cancel(&mut self) -> Hresult {
        let hr = self.open_hr();
        if self.status == AsyncStatus::Started {
            self.status = AsyncStatus::Canceled;
        }
        hr
    }

    /// `async_info_Close`: a started operation cannot be closed; closing twice succeeds.
    pub fn close(&mut self) -> Hresult {
        match self.status {
            AsyncStatus::Started => E_ILLEGAL_STATE_CHANGE,
            _ => {
                self.status = AsyncStatus::Closed;
                S_OK
            }
        }
    }

    fn open_hr(&self) -> Hresult {
        if self.status == AsyncStatus::Closed {
            E_ILLEGAL_METHOD_CALL
        } else {
            S_OK
        }
    }
}
