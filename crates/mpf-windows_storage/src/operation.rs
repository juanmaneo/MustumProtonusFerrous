//! The two `IAsyncOperationWithProgress` instantiations in `async.c`.

use crate::{
    AsyncInfo, AsyncStatus, Buffer, Completion, Handler, Hresult, Interface, E_NOINTERFACE,
    E_NOTIMPL, S_OK,
};

/// The result of a callback, in lieu of a `PROPVARIANT`.
#[derive(Clone, Debug)]
pub struct CallbackOutput<R> {
    pub hr: Hresult,
    pub value: Option<R>,
}

/// An `IAsyncOperationWithProgress`, without COM or threadpool plumbing.
#[derive(Clone, Debug)]
pub struct AsyncOperation<R> {
    info: AsyncInfo<R>,
    kind: Interface,
}

/// `IAsyncOperationWithProgress<IBuffer*, UINT32>`.
pub type ReadOperation = AsyncOperation<Buffer>;
/// `IAsyncOperationWithProgress<UINT32, UINT32>`.
pub type WriteOperation = AsyncOperation<u32>;

impl<R: Clone> AsyncOperation<R> {
    fn start_with_kind(kind: Interface, output: CallbackOutput<R>) -> (Self, Completion) {
        let mut op = Self {
            info: AsyncInfo::new(),
            kind,
        };
        let completion = op.info.complete(false, output.hr, output.value);
        (op, completion)
    }

    /// The step run by the threadpool after a synchronous `STATUS_PENDING` result.
    pub fn complete_async(&mut self, output: CallbackOutput<R>) -> Completion {
        self.info.complete(true, output.hr, output.value)
    }

    /// `QueryInterface` (also models `IAsyncInfoImpl_QueryInterface`).
    pub fn query_interface(&self, iid: Interface) -> Result<Interface, Hresult> {
        match iid {
            Interface::IUnknown | Interface::IInspectable | Interface::IAgileObject => {
                Ok(self.kind)
            }
            Interface::IAsyncInfo | Interface::IAsyncInfoImpl => Ok(iid),
            _ if iid == self.kind => Ok(self.kind),
            _ => Err(E_NOINTERFACE),
        }
    }

    /// `GetIids`: a stub.
    pub fn get_iids(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `GetTrustLevel`: a stub.
    pub fn get_trust_level(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `put_Progress`: a stub.
    pub fn put_progress(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `get_Progress`: a stub.
    pub fn get_progress(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `async_impl_put_Completed`.
    pub fn put_completed(&mut self, handler: Handler) -> Result<Option<AsyncStatus>, Hresult> {
        self.info.put_completed(handler)
    }

    /// `async_impl_get_Completed`.
    pub fn get_completed(&self) -> (Hresult, bool) {
        self.info.get_completed()
    }

    /// `IAsyncInfo` of the operation.
    pub fn info(&self) -> &AsyncInfo<R> {
        &self.info
    }

    /// Mutable `IAsyncInfo` of the operation.
    pub fn info_mut(&mut self) -> &mut AsyncInfo<R> {
        &mut self.info
    }
}

impl ReadOperation {
    /// `GetRuntimeClassName`, with the terminating NUL included by `ARRAY_SIZE` in `async.c`.
    pub const RUNTIME_CLASS_NAME: &'static str =
        "Windows.Foundation.IAsyncOperationWithProgress`2<IBuffer,UInt32>\0";

    /// `creation_fn` / `Start`, supplied with the synchronous callback's output.
    pub fn start(output: CallbackOutput<Buffer>) -> (Self, Completion) {
        Self::start_with_kind(Interface::IAsyncOperationWithProgressBufferUInt32, output)
    }

    /// `GetResults`: returns a NULL buffer when the result variant is empty or unavailable.
    pub fn get_results(&self) -> (Hresult, Option<Buffer>) {
        self.info.get_result()
    }

    /// A read operation that has already run the synchronous `memory_stream_input_async`.
    pub(crate) fn finished(hr: Hresult, buffer: Option<Buffer>) -> Self {
        Self::start(CallbackOutput { hr, value: buffer }).0
    }

    pub fn runtime_class_name(&self) -> &'static str {
        Self::RUNTIME_CLASS_NAME
    }
}

impl WriteOperation {
    /// `GetRuntimeClassName`, with the terminating NUL included by `ARRAY_SIZE` in `async.c`.
    pub const RUNTIME_CLASS_NAME: &'static str =
        "Windows.Foundation.IAsyncOperationWithProgress`2<UInt32,UInt32>\0";

    /// `creation_fn` / `Start`, supplied with the synchronous callback's output.
    pub fn start(output: CallbackOutput<u32>) -> (Self, Completion) {
        Self::start_with_kind(Interface::IAsyncOperationWithProgressUInt32UInt32, output)
    }

    /// `GetResults`: an empty or unavailable result variant yields a count of zero.
    pub fn get_results(&self) -> (Hresult, u32) {
        let (hr, value) = self.info.get_result();
        (hr, value.unwrap_or(0))
    }

    /// A write operation that has already run the synchronous `memory_stream_output_async`.
    pub(crate) fn finished(hr: Hresult, count: Option<u32>) -> Self {
        Self::start(CallbackOutput { hr, value: count }).0
    }

    pub fn runtime_class_name(&self) -> &'static str {
        Self::RUNTIME_CLASS_NAME
    }
}

/// Successful synchronous callbacks return `S_OK` even when they have no result.
pub(crate) fn empty_write() -> WriteOperation {
    WriteOperation::finished(S_OK, None)
}
