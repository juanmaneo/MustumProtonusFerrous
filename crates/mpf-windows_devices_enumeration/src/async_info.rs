//! Portable `IAsyncInfo`, operation, and action state machines from Wine's `async.c`.

use crate::{
    failed, HResult, InterfaceId, E_ILLEGAL_DELEGATE_ASSIGNMENT, E_ILLEGAL_METHOD_CALL,
    E_ILLEGAL_STATE_CHANGE, E_NOINTERFACE, S_OK,
};

pub const ASYNC_OPERATION_CLASS_NAME: &str = "Windows.Foundation.IAsyncOperation`1<IInspectable>";
/// Wine's `IAsyncAction::GetRuntimeClassName` quirk: it reports a Boolean operation name.
pub const ASYNC_ACTION_CLASS_NAME: &str = "Windows.Foundation.IAsyncOperation`1<Boolean>";
pub const STATUS_PENDING: HResult = 0x0000_0103;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum AsyncStatus {
    Started = 0,
    Completed = 1,
    Canceled = 2,
    Error = 3,
    Closed = 4,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallbackResult<R> {
    pub hr: HResult,
    pub value: Option<R>,
}

pub type Callback<R> = fn(called_async: bool) -> CallbackResult<R>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invoke<H> {
    pub handler: H,
    pub status: AsyncStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Completion<H> {
    Pending,
    Done(Option<Invoke<H>>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsyncInterface {
    Operation,
    AsyncInfoImpl,
    AsyncInfo,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Handler<H> {
    NotSet,
    Null,
    Set(H),
}

#[derive(Debug)]
pub struct AsyncInfo<R, H> {
    callback: Callback<R>,
    status: AsyncStatus,
    handler: Handler<H>,
    result: Option<R>,
    hr: HResult,
}

impl<R, H> AsyncInfo<R, H> {
    pub fn new(callback: Callback<R>) -> Self {
        Self {
            callback,
            status: AsyncStatus::Started,
            handler: Handler::NotSet,
            result: None,
            hr: S_OK,
        }
    }

    pub fn query_interface(&self, iid: InterfaceId) -> Result<AsyncInterface, HResult> {
        if iid.is_base() || iid == InterfaceId::AsyncInfoImpl {
            Ok(AsyncInterface::AsyncInfoImpl)
        } else if iid == InterfaceId::AsyncInfo {
            Ok(AsyncInterface::AsyncInfo)
        } else {
            Err(E_NOINTERFACE)
        }
    }

    /// Runs the synchronous callback; `STATUS_PENDING` leaves the operation started.
    pub fn start(&mut self) -> Completion<H> {
        self.complete(false)
    }

    /// Models a threadpool callback when `called_async` is true. Wine does not preserve a
    /// canceled state on completion, but a closed state remains closed.
    pub fn complete(&mut self, called_async: bool) -> Completion<H> {
        let CallbackResult { hr, value } = (self.callback)(called_async);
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
        self.result = value;
        self.hr = hr;
        match std::mem::replace(&mut self.handler, Handler::Null) {
            Handler::Set(handler) => Completion::Done(Some(Invoke {
                handler,
                status: self.status,
            })),
            slot => {
                self.handler = slot;
                Completion::Done(None)
            }
        }
    }

    /// A `None` handler is a NULL delegate and consumes Wine's one-shot handler slot.
    pub fn put_completed(&mut self, handler: Option<H>) -> Result<Option<Invoke<H>>, HResult> {
        if self.status == AsyncStatus::Closed {
            return Err(E_ILLEGAL_METHOD_CALL);
        }
        if !matches!(self.handler, Handler::NotSet) {
            return Err(E_ILLEGAL_DELEGATE_ASSIGNMENT);
        }
        self.handler = Handler::Null;
        match handler {
            Some(handler) if self.status != AsyncStatus::Started => Ok(Some(Invoke {
                handler,
                status: self.status,
            })),
            Some(handler) => {
                self.handler = Handler::Set(handler);
                Ok(None)
            }
            None => Ok(None),
        }
    }

    pub fn get_result(&self) -> (HResult, Option<&R>) {
        match self.status {
            AsyncStatus::Completed | AsyncStatus::Error => (self.hr, self.result.as_ref()),
            _ => (E_ILLEGAL_METHOD_CALL, None),
        }
    }

    pub fn get_id(&self) -> (HResult, u32) {
        (self.open_hr(), 1)
    }
    pub fn get_status(&self) -> (HResult, AsyncStatus) {
        (self.open_hr(), self.status)
    }
    pub fn get_error_code(&self) -> (HResult, HResult) {
        if self.status == AsyncStatus::Closed {
            (E_ILLEGAL_METHOD_CALL, E_ILLEGAL_METHOD_CALL)
        } else {
            (S_OK, self.hr)
        }
    }
    pub fn cancel(&mut self) -> HResult {
        let hr = self.open_hr();
        if self.status == AsyncStatus::Started {
            self.status = AsyncStatus::Canceled;
        }
        hr
    }
    pub fn close(&mut self) -> HResult {
        if self.status == AsyncStatus::Started {
            return E_ILLEGAL_STATE_CHANGE;
        }
        self.status = AsyncStatus::Closed;
        S_OK
    }
    pub fn status(&self) -> AsyncStatus {
        self.status
    }
    fn open_hr(&self) -> HResult {
        if self.status == AsyncStatus::Closed {
            E_ILLEGAL_METHOD_CALL
        } else {
            S_OK
        }
    }
}

impl<R, H: Clone> AsyncInfo<R, H> {
    pub fn get_completed(&self) -> (HResult, Option<H>) {
        let handler = match &self.handler {
            Handler::Set(handler) => Some(handler.clone()),
            _ => None,
        };
        (self.open_hr(), handler)
    }
}

fn outer_query<R, H>(
    own: InterfaceId,
    info: &AsyncInfo<R, H>,
    iid: InterfaceId,
) -> Result<AsyncInterface, HResult> {
    if iid.is_base() || iid == own {
        Ok(AsyncInterface::Operation)
    } else {
        info.query_interface(iid)
    }
}

#[derive(Debug)]
pub struct AsyncOperation<R, H> {
    iid: InterfaceId,
    info: AsyncInfo<R, H>,
}

impl<R, H> AsyncOperation<R, H> {
    /// Creates and synchronously starts an operation, returning the callback outcome.
    pub fn create(iid: InterfaceId, callback: Callback<R>) -> (Self, Completion<H>) {
        let mut info = AsyncInfo::new(callback);
        let completion = info.start();
        (Self { iid, info }, completion)
    }
    pub fn query_interface(&self, iid: InterfaceId) -> Result<AsyncInterface, HResult> {
        outer_query(self.iid, &self.info, iid)
    }
    pub fn async_info(&self) -> &AsyncInfo<R, H> {
        &self.info
    }
    pub fn async_info_mut(&mut self) -> &mut AsyncInfo<R, H> {
        &mut self.info
    }
    pub fn put_completed(&mut self, handler: Option<H>) -> Result<Option<Invoke<H>>, HResult> {
        self.info.put_completed(handler)
    }
    pub fn get_iids(&self) -> HResult {
        crate::E_NOTIMPL
    }
    pub fn get_trust_level(&self) -> HResult {
        crate::E_NOTIMPL
    }
    pub fn get_runtime_class_name(&self) -> Vec<u16> {
        hstring_with_nul(ASYNC_OPERATION_CLASS_NAME)
    }
}

impl<R, H: Clone> AsyncOperation<R, H> {
    pub fn get_completed(&self) -> (HResult, Option<H>) {
        self.info.get_completed()
    }
}

impl<R: Clone, H> AsyncOperation<R, H> {
    /// Wine's outer `GetResults` returns no value when the callback HRESULT failed.
    pub fn get_results(&self) -> (HResult, Option<R>) {
        match self.info.get_result() {
            (hr, value) if !failed(hr) => (hr, value.cloned()),
            (hr, _) => (hr, None),
        }
    }
}

#[derive(Debug)]
pub struct AsyncAction<H> {
    info: AsyncInfo<(), H>,
}

impl<H> AsyncAction<H> {
    pub fn create(callback: Callback<()>) -> (Self, Completion<H>) {
        let mut info = AsyncInfo::new(callback);
        let completion = info.start();
        (Self { info }, completion)
    }
    pub fn query_interface(&self, iid: InterfaceId) -> Result<AsyncInterface, HResult> {
        outer_query(InterfaceId::AsyncAction, &self.info, iid)
    }
    pub fn async_info(&self) -> &AsyncInfo<(), H> {
        &self.info
    }
    pub fn async_info_mut(&mut self) -> &mut AsyncInfo<(), H> {
        &mut self.info
    }
    pub fn put_completed(&mut self, handler: Option<H>) -> Result<Option<Invoke<H>>, HResult> {
        self.info.put_completed(handler)
    }
    pub fn get_results(&self) -> HResult {
        self.info.get_result().0
    }
    pub fn get_iids(&self) -> HResult {
        crate::E_NOTIMPL
    }
    pub fn get_trust_level(&self) -> HResult {
        crate::E_NOTIMPL
    }
    pub fn get_runtime_class_name(&self) -> Vec<u16> {
        hstring_with_nul(ASYNC_ACTION_CLASS_NAME)
    }
}

impl<H: Clone> AsyncAction<H> {
    pub fn get_completed(&self) -> (HResult, Option<H>) {
        self.info.get_completed()
    }
}

fn hstring_with_nul(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}
