//! `async.c`: deterministic IAsyncInfo/operation state without a threadpool.
use crate::{
    HResult, E_ILLEGAL_DELEGATE_ASSIGNMENT, E_ILLEGAL_METHOD_CALL, E_ILLEGAL_STATE_CHANGE,
    STATUS_PENDING, S_OK,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum AsyncStatus {
    Started,
    Completed,
    Canceled,
    Error,
    Closed,
}

/// A NULL completed delegate is represented by `None`; both Some and None are one assignment.
pub struct AsyncInfo<T> {
    status: AsyncStatus,
    handler: Handler<T>,
    hr: HResult,
    result: Option<T>,
}
/// Completion delegates may inspect results or close the operation during invocation.
pub type CompletionHandler<T> = Box<dyn FnMut(AsyncStatus, &mut AsyncInfo<T>)>;

enum Handler<T> {
    NotSet,
    Null,
    Set(CompletionHandler<T>),
}
impl<T> Default for AsyncInfo<T> {
    fn default() -> Self {
        Self::new()
    }
}
impl<T> AsyncInfo<T> {
    pub fn new() -> Self {
        Self {
            status: AsyncStatus::Started,
            handler: Handler::NotSet,
            hr: S_OK,
            result: None,
        }
    }
    pub fn put_completed(&mut self, handler: Option<CompletionHandler<T>>) -> HResult {
        if self.status == AsyncStatus::Closed {
            return E_ILLEGAL_METHOD_CALL;
        }
        if !matches!(self.handler, Handler::NotSet) {
            return E_ILLEGAL_DELEGATE_ASSIGNMENT;
        }
        self.handler = match handler {
            Some(handler) => Handler::Set(handler),
            None => Handler::Null,
        };
        if self.status != AsyncStatus::Started {
            self.invoke_handler();
        }
        S_OK
    }
    /// Returns (HRESULT, whether a non-NULL delegate is still installed).
    pub fn get_completed(&self) -> (HResult, bool) {
        (
            if self.status == AsyncStatus::Closed {
                E_ILLEGAL_METHOD_CALL
            } else {
                S_OK
            },
            matches!(self.handler, Handler::Set(_)),
        )
    }
    fn invoke_handler(&mut self) {
        match std::mem::replace(&mut self.handler, Handler::Null) {
            Handler::Set(mut handler) => handler(self.status, self),
            unassigned => self.handler = unassigned,
        }
    }
    pub fn complete(&mut self, hr: HResult, result: Option<T>) {
        if self.status != AsyncStatus::Closed {
            self.status = if hr & 0x8000_0000 != 0 {
                AsyncStatus::Error
            } else {
                AsyncStatus::Completed
            };
        }
        self.hr = hr;
        self.result = result;
        self.invoke_handler();
    }
    /// `async_impl_Start`: a pending first callback is explicitly resumed by the caller.
    pub fn start(&mut self, mut callback: impl FnMut(bool) -> (HResult, Option<T>)) -> bool {
        let (hr, result) = callback(false);
        if hr == STATUS_PENDING {
            true
        } else {
            self.complete(hr, result);
            false
        }
    }
    pub fn finish(&mut self, callback: impl FnOnce() -> (HResult, Option<T>)) {
        let (hr, result) = callback();
        self.complete(hr, result);
    }
    pub fn get_result(&self) -> Result<Option<&T>, HResult> {
        if matches!(self.status, AsyncStatus::Completed | AsyncStatus::Error) {
            if self.hr & 0x8000_0000 != 0 {
                Err(self.hr)
            } else {
                Ok(self.result.as_ref())
            }
        } else {
            Err(E_ILLEGAL_METHOD_CALL)
        }
    }
    pub fn id(&self) -> (HResult, u32) {
        (
            if self.status == AsyncStatus::Closed {
                E_ILLEGAL_METHOD_CALL
            } else {
                S_OK
            },
            1,
        )
    }
    pub fn status(&self) -> (HResult, AsyncStatus) {
        (
            if self.status == AsyncStatus::Closed {
                E_ILLEGAL_METHOD_CALL
            } else {
                S_OK
            },
            self.status,
        )
    }
    pub fn error_code(&self) -> (HResult, HResult) {
        if self.status == AsyncStatus::Closed {
            (E_ILLEGAL_METHOD_CALL, E_ILLEGAL_METHOD_CALL)
        } else {
            (S_OK, self.hr)
        }
    }
    pub fn cancel(&mut self) -> HResult {
        if self.status == AsyncStatus::Closed {
            return E_ILLEGAL_METHOD_CALL;
        }
        if self.status == AsyncStatus::Started {
            self.status = AsyncStatus::Canceled;
        }
        S_OK
    }
    pub fn close(&mut self) -> HResult {
        if self.status == AsyncStatus::Started {
            return E_ILLEGAL_STATE_CHANGE;
        }
        self.status = AsyncStatus::Closed;
        S_OK
    }
}

pub const BOOLEAN_OPERATION_CLASS: &str = "Windows.Foundation.IAsyncOperation`1<Boolean>";
pub const INSPECTABLE_OPERATION_CLASS: &str = "Windows.Foundation.IAsyncOperation`1<IInspectable>";
