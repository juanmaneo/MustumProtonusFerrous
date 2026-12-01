//! The `IAsyncInfoImpl` / `IAsyncInfo` state machine (`struct async_info`) from `async.c`.

use crate::verifier::Interface;
use crate::{
    failed, Hresult, E_ILLEGAL_DELEGATE_ASSIGNMENT, E_ILLEGAL_METHOD_CALL, E_ILLEGAL_STATE_CHANGE,
    E_NOINTERFACE, STATUS_PENDING, S_OK,
};

/// `AsyncStatus`, plus Wine's private `Closed` value (`#define Closed 4` in `async.c`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum AsyncStatus {
    Started = 0,
    Completed = 1,
    Canceled = 2,
    Error = 3,
    Closed = 4,
}

/// What an `async_operation_callback` produced: its `HRESULT` and the `VT_UI4` value it wrote
/// to the result `PROPVARIANT` (`None` leaves it `VT_EMPTY`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallbackResult {
    pub hr: Hresult,
    pub value: Option<u32>,
}

/// `async_operation_callback`, without the `invoker` and `param` objects.
pub type Callback = fn(called_async: bool) -> CallbackResult;

/// An opaque completed handler (`IAsyncOperationCompletedHandlerImpl *`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandlerId(pub u32);

/// One call of a completed handler's `Invoke`, with the status it receives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Invocation {
    pub handler: HandlerId,
    pub status: AsyncStatus,
}

/// The result of [`AsyncInfo::run_pending_work`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkOutcome {
    /// `Start` did not submit threadpool work, or the work has already run.
    NotQueued,
    /// The work ran `async_info_complete( impl, TRUE )`. `invoked` is the handler call it
    /// made, if a handler was stored.
    Ran { invoked: Option<Invocation> },
}

/// The interface pointer that a `QueryInterface` call returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsyncInterface {
    /// The outer `IAsyncOperation<UserConsentVerifierAvailability>`.
    Operation,
    /// The inner `IAsyncInfoImpl`.
    AsyncInfoImpl,
    /// The inner `IAsyncInfo`.
    AsyncInfo,
}

/// The `handler` field. `HANDLER_NOT_SET` and NULL are different states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HandlerSlot {
    NotSet,
    Null,
    Set(HandlerId),
}

/// State behind one `struct async_info`.
#[derive(Debug)]
pub struct AsyncInfo {
    callback: Callback,
    status: AsyncStatus,
    handler: HandlerSlot,
    result: Option<u32>,
    hr: Hresult,
    work_pending: bool,
}

impl AsyncInfo {
    /// `async_info_create` followed by `async_impl_Start`. The object starts as `Started`, with
    /// no handler, an empty result and `hr` 0. `Start` runs the callback synchronously. If that
    /// returns `STATUS_PENDING`, the work is queued for [`AsyncInfo::run_pending_work`].
    pub fn start(callback: Callback) -> Self {
        let mut info = Self {
            callback,
            status: AsyncStatus::Started,
            handler: HandlerSlot::NotSet,
            result: None,
            hr: S_OK,
            work_pending: false,
        };
        // No handler can be stored yet, so a synchronous completion invokes nothing.
        info.work_pending = info.complete(false).is_none();
        info
    }

    /// Whether `Start` submitted threadpool work that has not run yet.
    pub fn has_pending_work(&self) -> bool {
        self.work_pending
    }

    /// `async_info_callback`: runs the submitted threadpool work. `CloseThreadpoolWork` does not
    /// cancel submitted work, so this also runs after `Close`.
    pub fn run_pending_work(&mut self) -> WorkOutcome {
        if !self.work_pending {
            return WorkOutcome::NotQueued;
        }
        self.work_pending = false;
        // The threadpool call never stays pending, so `complete` always returns `Some` here.
        WorkOutcome::Ran {
            invoked: self.complete(true).flatten(),
        }
    }

    /// `async_impl_QueryInterface`.
    pub fn query_interface(&self, iid: Interface) -> Result<AsyncInterface, Hresult> {
        match iid {
            Interface::IUnknown
            | Interface::IInspectable
            | Interface::IAgileObject
            | Interface::IAsyncInfoImpl => Ok(AsyncInterface::AsyncInfoImpl),
            Interface::IAsyncInfo => Ok(AsyncInterface::AsyncInfo),
            _ => Err(E_NOINTERFACE),
        }
    }

    /// `async_impl_put_Completed`. If the operation has already left `Started`, the handler is
    /// invoked at once and the slot becomes NULL.
    pub fn put_completed(
        &mut self,
        handler: Option<HandlerId>,
    ) -> Result<Option<Invocation>, Hresult> {
        if self.status == AsyncStatus::Closed {
            return Err(E_ILLEGAL_METHOD_CALL);
        }
        if self.handler != HandlerSlot::NotSet {
            return Err(E_ILLEGAL_DELEGATE_ASSIGNMENT);
        }
        let Some(handler) = handler else {
            self.handler = HandlerSlot::Null;
            return Ok(None);
        };
        if self.status == AsyncStatus::Started {
            self.handler = HandlerSlot::Set(handler);
            return Ok(None);
        }
        self.handler = HandlerSlot::Null;
        Ok(Some(Invocation {
            handler,
            status: self.status,
        }))
    }

    /// `async_impl_get_Completed`. The handler is returned even when the call fails.
    pub fn get_completed(&self) -> (Hresult, Option<HandlerId>) {
        let handler = match self.handler {
            HandlerSlot::Set(handler) => Some(handler),
            HandlerSlot::NotSet | HandlerSlot::Null => None,
        };
        (self.open_hr(), handler)
    }

    /// `async_impl_get_Result`: the stored result and `hr` once `Completed` or `Error`.
    /// Otherwise `E_ILLEGAL_METHOD_CALL`, and the caller's `PROPVARIANT` is left as it was.
    pub fn get_result(&self) -> (Hresult, Option<u32>) {
        match self.status {
            AsyncStatus::Completed | AsyncStatus::Error => (self.hr, self.result),
            _ => (E_ILLEGAL_METHOD_CALL, None),
        }
    }

    /// `async_info_get_Id`: every operation has id 1.
    pub fn get_id(&self) -> (Hresult, u32) {
        (self.open_hr(), 1)
    }

    /// `async_info_get_Status`.
    pub fn get_status(&self) -> (Hresult, AsyncStatus) {
        (self.open_hr(), self.status)
    }

    /// `async_info_get_ErrorCode`. On a closed operation both the call and the out value are
    /// `E_ILLEGAL_METHOD_CALL`.
    pub fn get_error_code(&self) -> (Hresult, Hresult) {
        match self.open_hr() {
            S_OK => (S_OK, self.hr),
            hr => (hr, hr),
        }
    }

    /// `async_info_Cancel`: only a started operation becomes `Canceled`.
    pub fn cancel(&mut self) -> Hresult {
        if self.status == AsyncStatus::Started {
            self.status = AsyncStatus::Canceled;
        }
        self.open_hr()
    }

    /// `async_info_Close`: a started operation cannot be closed. Closing twice succeeds.
    pub fn close(&mut self) -> Hresult {
        if self.status == AsyncStatus::Started {
            return E_ILLEGAL_STATE_CHANGE;
        }
        self.status = AsyncStatus::Closed;
        S_OK
    }

    /// `async_info_complete`. Returns `None` when the synchronous call is still pending (the C
    /// function returns `FALSE`), otherwise the handler call it made, if any.
    fn complete(&mut self, called_async: bool) -> Option<Option<Invocation>> {
        let CallbackResult { hr, value } = (self.callback)(called_async);
        if !called_async && hr == STATUS_PENDING {
            return None;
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
        let HandlerSlot::Set(handler) = self.handler else {
            return Some(None);
        };
        self.handler = HandlerSlot::Null;
        Some(Some(Invocation {
            handler,
            status: self.status,
        }))
    }

    fn open_hr(&self) -> Hresult {
        if self.status == AsyncStatus::Closed {
            E_ILLEGAL_METHOD_CALL
        } else {
            S_OK
        }
    }
}
