//! The `IAsyncInfo` state machine and the `IAsyncOperation<IInspectable*>` and `IAsyncAction`
//! objects from Wine's `dlls/windows.devices.radios/async.c`.

use crate::{
    failed, Hresult, Iid, Inspectable, E_ILLEGAL_DELEGATE_ASSIGNMENT, E_ILLEGAL_METHOD_CALL,
    E_ILLEGAL_STATE_CHANGE, E_NOINTERFACE, STATUS_PENDING, S_OK,
};

/// `async_inspectable_GetRuntimeClassName`.
pub const ASYNC_OPERATION_CLASS_NAME: &str = "Windows.Foundation.IAsyncOperation`1<IInspectable>";
/// `async_action_GetRuntimeClassName` (the reference names an operation, not an action).
pub const ASYNC_ACTION_CLASS_NAME: &str = "Windows.Foundation.IAsyncOperation`1<Boolean>";

/// `AsyncStatus`, plus Wine's private `Closed` value (`#define Closed 4`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsyncStatus {
    Started = 0,
    Completed = 1,
    Canceled = 2,
    Error = 3,
    Closed = 4,
}

/// What an `async_operation_callback` produced: its `HRESULT`, and the value it stored in
/// the result `PROPVARIANT` (`None` leaves it empty).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallbackResult<R> {
    pub hr: Hresult,
    pub value: Option<R>,
}

/// `async_operation_callback`, without the invoker and parameter objects.
pub type Callback<R> = fn(called_async: bool) -> CallbackResult<R>;

/// A completed handler that the reference invokes at this point, and the status it passes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invoke<H> {
    pub handler: H,
    pub status: AsyncStatus,
}

/// Outcome of one run of `async_info_complete`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Completion<H> {
    /// The synchronous callback returned `STATUS_PENDING`, so `Start` submits the work to
    /// the threadpool.
    Pending,
    /// The callback finished. Holds the handler to invoke, if one was set.
    Done(Option<Invoke<H>>),
}

/// The interface pointer that an async object's `QueryInterface` hands out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsyncInterface {
    /// The outer `IAsyncOperation` or `IAsyncAction` interface.
    Operation,
    /// The inner `IAsyncInfoImpl` interface.
    AsyncInfoImpl,
    /// The inner `IAsyncInfo` interface.
    AsyncInfo,
}

/// The handler slot. `HANDLER_NOT_SET` is `NotSet`; a NULL handler is `Null`.
#[derive(Clone, Debug, PartialEq, Eq)]
enum HandlerSlot<H> {
    NotSet,
    Null,
    Set(H),
}

/// State behind one `IAsyncInfo` (`struct async_info`).
#[derive(Debug)]
pub struct AsyncInfo<R, H> {
    callback: Callback<R>,
    status: AsyncStatus,
    handler: HandlerSlot<H>,
    result: Option<R>,
    hr: Hresult,
}

impl<R, H> AsyncInfo<R, H> {
    /// `async_info_create`: status `Started`, handler not set, result empty, `hr` zero.
    pub fn new(callback: Callback<R>) -> Self {
        Self {
            callback,
            status: AsyncStatus::Started,
            handler: HandlerSlot::NotSet,
            result: None,
            hr: S_OK,
        }
    }

    /// `async_impl_QueryInterface`.
    pub fn query_interface(&self, iid: Iid) -> Result<AsyncInterface, Hresult> {
        if iid.is_base() || iid == Iid::AsyncInfoImpl {
            Ok(AsyncInterface::AsyncInfoImpl)
        } else if iid == Iid::AsyncInfo {
            Ok(AsyncInterface::AsyncInfo)
        } else {
            Err(E_NOINTERFACE)
        }
    }

    /// `async_impl_Start`: runs the callback synchronously.
    pub fn start(&mut self) -> Completion<H> {
        self.complete(false)
    }

    /// `async_info_complete`: runs the callback and records its result.
    pub fn complete(&mut self, called_async: bool) -> Completion<H> {
        let CallbackResult { hr, value } = (self.callback)(called_async);
        // Only the synchronous call can stay pending. A threadpool call that returns
        // STATUS_PENDING completes with that success code as its hr.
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
        match std::mem::replace(&mut self.handler, HandlerSlot::Null) {
            HandlerSlot::Set(handler) => Completion::Done(Some(Invoke {
                handler,
                status: self.status,
            })),
            other => {
                self.handler = other;
                Completion::Done(None)
            }
        }
    }

    /// `async_impl_put_Completed`. `None` is a NULL handler. If the operation has already
    /// finished, the handler is to be invoked at once, and the slot becomes NULL.
    pub fn put_completed(&mut self, handler: Option<H>) -> Result<Option<Invoke<H>>, Hresult> {
        if self.status == AsyncStatus::Closed {
            return Err(E_ILLEGAL_METHOD_CALL);
        }
        if !matches!(self.handler, HandlerSlot::NotSet) {
            return Err(E_ILLEGAL_DELEGATE_ASSIGNMENT);
        }
        self.handler = HandlerSlot::Null;
        match handler {
            Some(handler) if self.status != AsyncStatus::Started => Ok(Some(Invoke {
                handler,
                status: self.status,
            })),
            Some(handler) => {
                self.handler = HandlerSlot::Set(handler);
                Ok(None)
            }
            None => Ok(None),
        }
    }

    /// `async_impl_get_Result`: the result is available only once completed or errored. The
    /// returned `HRESULT` is then the callback's, even when it is a failure.
    pub fn get_result(&self) -> (Hresult, Option<&R>) {
        match self.status {
            AsyncStatus::Completed | AsyncStatus::Error => (self.hr, self.result.as_ref()),
            _ => (E_ILLEGAL_METHOD_CALL, None),
        }
    }

    /// `async_info_get_Id`: every operation reports id 1, even when the call fails.
    pub fn get_id(&self) -> (Hresult, u32) {
        (self.open_hr(), 1)
    }

    /// `async_info_get_Status`: the status is returned even when the call fails.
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

    /// `async_info_Close`: a started operation cannot be closed. Closing twice succeeds.
    pub fn close(&mut self) -> Hresult {
        if self.status == AsyncStatus::Started {
            return E_ILLEGAL_STATE_CHANGE;
        }
        self.status = AsyncStatus::Closed;
        S_OK
    }

    fn open_hr(&self) -> Hresult {
        if self.status == AsyncStatus::Closed {
            E_ILLEGAL_METHOD_CALL
        } else {
            S_OK
        }
    }
}

impl<R, H: Clone> AsyncInfo<R, H> {
    /// `async_impl_get_Completed`. The handler is returned even when the call fails.
    pub fn get_completed(&self) -> (Hresult, Option<H>) {
        let handler = match &self.handler {
            HandlerSlot::Set(handler) => Some(handler.clone()),
            _ => None,
        };
        (self.open_hr(), handler)
    }
}

/// The outer `QueryInterface` shared by `async_inspectable` and `async_action`: the base
/// interfaces and the object's own IID, then the inner `IAsyncInfoImpl`.
fn outer_query_interface<R, H>(
    own: Iid,
    inner: &AsyncInfo<R, H>,
    iid: Iid,
) -> Result<AsyncInterface, Hresult> {
    if iid.is_base() || iid == own {
        Ok(AsyncInterface::Operation)
    } else {
        inner.query_interface(iid)
    }
}

/// `struct async_inspectable`: an `IAsyncOperation<IInspectable*>` under the IID `iid`.
#[derive(Debug)]
pub struct AsyncOperation<R, H> {
    iid: Iid,
    info: AsyncInfo<R, H>,
}

impl<R, H> AsyncOperation<R, H> {
    /// `async_operation_inspectable_create`: creates the operation and starts it.
    pub fn create(iid: Iid, callback: Callback<R>) -> (Self, Completion<H>) {
        let mut info = AsyncInfo::new(callback);
        let completion = info.start();
        (Self { iid, info }, completion)
    }

    /// `async_inspectable_QueryInterface`.
    pub fn query_interface(&self, iid: Iid) -> Result<AsyncInterface, Hresult> {
        outer_query_interface(self.iid, &self.info, iid)
    }

    /// The `IAsyncInfo` / `IAsyncInfoImpl` state.
    pub fn async_info(&self) -> &AsyncInfo<R, H> {
        &self.info
    }

    /// Mutable access to the `IAsyncInfo` / `IAsyncInfoImpl` state.
    pub fn async_info_mut(&mut self) -> &mut AsyncInfo<R, H> {
        &mut self.info
    }

    /// `async_inspectable_put_Completed`.
    pub fn put_completed(&mut self, handler: Option<H>) -> Result<Option<Invoke<H>>, Hresult> {
        self.info.put_completed(handler)
    }
}

impl<R, H: Clone> AsyncOperation<R, H> {
    /// `async_inspectable_get_Completed`.
    pub fn get_completed(&self) -> (Hresult, Option<H>) {
        self.info.get_completed()
    }
}

impl<R: Clone, H> AsyncOperation<R, H> {
    /// `async_inspectable_GetResults`: the result is returned only when the `HRESULT`
    /// succeeds, so an `Error` operation yields its failure code and no value.
    pub fn get_results(&self) -> (Hresult, Option<R>) {
        match self.info.get_result() {
            (hr, value) if !failed(hr) => (hr, value.cloned()),
            (hr, _) => (hr, None),
        }
    }
}

impl<R, H> Inspectable for AsyncOperation<R, H> {
    fn get_runtime_class_name(&self) -> Result<Vec<u16>, Hresult> {
        Ok(hstring_with_nul(ASYNC_OPERATION_CLASS_NAME))
    }
}

/// `struct async_action`: an `IAsyncAction`. The callback's value is discarded.
#[derive(Debug)]
pub struct AsyncAction<H> {
    info: AsyncInfo<(), H>,
}

impl<H> AsyncAction<H> {
    /// `async_action_create`: creates the action and starts it.
    pub fn create(callback: Callback<()>) -> (Self, Completion<H>) {
        let mut info = AsyncInfo::new(callback);
        let completion = info.start();
        (Self { info }, completion)
    }

    /// `async_action_QueryInterface`.
    pub fn query_interface(&self, iid: Iid) -> Result<AsyncInterface, Hresult> {
        outer_query_interface(Iid::AsyncAction, &self.info, iid)
    }

    /// The `IAsyncInfo` / `IAsyncInfoImpl` state.
    pub fn async_info(&self) -> &AsyncInfo<(), H> {
        &self.info
    }

    /// Mutable access to the `IAsyncInfo` / `IAsyncInfoImpl` state.
    pub fn async_info_mut(&mut self) -> &mut AsyncInfo<(), H> {
        &mut self.info
    }

    /// `async_action_put_Completed`.
    pub fn put_completed(&mut self, handler: Option<H>) -> Result<Option<Invoke<H>>, Hresult> {
        self.info.put_completed(handler)
    }

    /// `async_action_GetResults`.
    pub fn get_results(&self) -> Hresult {
        self.info.get_result().0
    }
}

impl<H: Clone> AsyncAction<H> {
    /// `async_action_get_Completed`.
    pub fn get_completed(&self) -> (Hresult, Option<H>) {
        self.info.get_completed()
    }
}

impl<H> Inspectable for AsyncAction<H> {
    fn get_runtime_class_name(&self) -> Result<Vec<u16>, Hresult> {
        Ok(hstring_with_nul(ASYNC_ACTION_CLASS_NAME))
    }
}

/// `WindowsCreateString(s, ARRAY_SIZE(s), ...)`: the length counts the terminating NUL, so
/// the HSTRING contents end with a NUL code unit.
fn hstring_with_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
