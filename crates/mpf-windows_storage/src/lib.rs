//! Port of the deterministic logic in Wine's `dlls/windows.storage` (`main.c`, `streams.c` and
//! `async.c`): activation factory dispatch, the `InMemoryRandomAccessStream` state machine and
//! the `IAsyncInfo` / `IAsyncOperationWithProgress` state machine behind its `ReadAsync` and
//! `WriteAsync`.
//!
//! Ported:
//! - `DllGetActivationFactory` class-name dispatch and `DllGetClassObject`:
//!   [`dll_get_activation_factory`], [`dll_get_class_object`], [`ActivationFactory`].
//! - The `QueryInterface` tables of every object, as which interface a query resolves to:
//!   [`Interface`].
//! - `IActivationFactory` methods of both factories, including `ActivateInstance`:
//!   [`ActivationFactory::activate_instance`].
//! - `IRandomAccessStreamReferenceStatics` (`CreateFromFile`, `CreateFromUri`,
//!   `CreateFromStream`, all stubs with their argument checks):
//!   [`RandomAccessStreamReferenceStatics`].
//! - `InMemoryRandomAccessStream` (`memory_stream_*` in `streams.c`): size, position, seek,
//!   capacity growth (`memory_stream_require_capacity`), reads, writes, close and the stubbed
//!   methods: [`MemoryStream`].
//! - `async.c`: the `IAsyncInfo` state machine ([`AsyncInfo`], [`AsyncStatus`], [`Handler`],
//!   [`Completion`]) and the two `IAsyncOperationWithProgress` instantiations
//!   ([`AsyncOperation`], [`ReadOperation`], [`WriteOperation`]), including
//!   `GetRuntimeClassName` and `GetResults`.
//! - The parts of `IBuffer` (from `dlls/wintypes/buffer.c`) that the stream relies on:
//!   [`Buffer`].
//!
//! Skipped:
//! - COM plumbing: vtables, reference counts, `IInspectable` outer objects, the critical section,
//!   and the `IAgileObject` marshalling semantics.
//! - Threadpool submission. An operation whose synchronous callback returns `STATUS_PENDING`
//!   stays `Started`; the caller runs the threadpool step with
//!   [`AsyncOperation::complete_async`]. The stream callbacks in `streams.c` never return
//!   `STATUS_PENDING` (they `assert( !called_async )`), so its operations complete at creation.
//! - The completed handlers themselves. A handler is a [`Handler`] marker, and an invocation is
//!   reported as the status it would receive.
//! - Trace and FIXME output.
//!
//! Reference quirks that are kept:
//! - `wcscmp` stops at the first NUL, so a class id with an embedded NUL matches on its prefix.
//! - The `RandomAccessStreamReference` factory's `ActivateInstance` returns `S_OK` without
//!   writing an instance.
//! - `CreateFromStream` checks for a NULL stream (`E_POINTER`) before failing with `E_NOTIMPL`.
//! - `get_Size` on a closed stream writes 0, but `get_Position` still writes the position.
//!   `get_CanRead` and `get_CanWrite` are `TRUE` even when closed.
//! - `Seek` accepts any position, including past the end. Reading past the end reads nothing.
//! - `put_Size` never shrinks or clears the backing store, so bytes beyond a shrunk size come
//!   back when the size grows again.
//! - A zero-length write completes with `S_OK` and leaves the `PROPVARIANT` empty, so its
//!   result is 0 and the position is unchanged even past the end.
//! - The operation runtime class names are created with `ARRAY_SIZE`, so they include the
//!   terminating NUL: [`ReadOperation::RUNTIME_CLASS_NAME`].
//! - `Cancel` only marks a started operation; a later completion overwrites `Canceled` with
//!   `Completed` or `Error`. A closed operation stays `Closed` when it completes.
//! - Setting a NULL completed handler still counts as an assignment, so a second
//!   `put_Completed` fails with `E_ILLEGAL_DELEGATE_ASSIGNMENT`.
//!
//! Divergences from C:
//! - NULL out pointers are not representable; the methods return their values. A NULL input
//!   (buffer or stream) is an `Option`.
//! - A failed `realloc` in `memory_stream_require_capacity` is a failed
//!   [`Vec::try_reserve_exact`]; both give `HRESULT_FROM_WIN32(ERROR_DISK_FULL)`. A `UINT64`
//!   size that does not fit in `usize` fails the same way instead of being truncated by the
//!   `size_t` conversion (only reachable on 32-bit hosts).
//! - The bytes of a new [`Buffer`] are zeroed; `wintypes` leaves them uninitialized.
//! - Out-of-memory paths for object allocation are not reproduced.

mod activation;
mod async_info;
mod buffer;
mod memory_stream;
mod operation;

pub use activation::{
    dll_get_activation_factory, dll_get_class_object, ActivationFactory, Interface,
    RandomAccessStreamReferenceStatics, RUNTIME_CLASS_IN_MEMORY_RANDOM_ACCESS_STREAM,
    RUNTIME_CLASS_RANDOM_ACCESS_STREAM_REFERENCE,
};
pub use async_info::{AsyncInfo, AsyncStatus, Completion, Handler};
pub use buffer::Buffer;
pub use memory_stream::{MemoryStream, INPUT_STREAM_OPTIONS_NONE};
pub use operation::{AsyncOperation, CallbackOutput, ReadOperation, WriteOperation};

pub const MODULE: &str = "windows.storage.dll";
pub const IMPORTS: &str = "shell32 combase";
pub const EXPORT_DECLARATIONS: usize = 323;
pub const STUB_DECLARATIONS: usize = 235;
pub const BUILD_INPUTS: usize = 5;

/// `HRESULT`, as a signed 32-bit value so that [`failed`] is a sign test.
pub type Hresult = i32;

pub const S_OK: Hresult = 0;
pub const E_NOTIMPL: Hresult = 0x8000_4001u32 as i32;
pub const E_NOINTERFACE: Hresult = 0x8000_4002u32 as i32;
pub const E_POINTER: Hresult = 0x8000_4003u32 as i32;
pub const E_INVALIDARG: Hresult = 0x8007_0057u32 as i32;
pub const E_ILLEGAL_STATE_CHANGE: Hresult = 0x8000_000Du32 as i32;
pub const E_ILLEGAL_METHOD_CALL: Hresult = 0x8000_000Eu32 as i32;
pub const RO_E_CLOSED: Hresult = 0x8000_0013u32 as i32;
pub const E_ILLEGAL_DELEGATE_ASSIGNMENT: Hresult = 0x8000_0018u32 as i32;
pub const CLASS_E_CLASSNOTAVAILABLE: Hresult = 0x8004_0111u32 as i32;
/// `HRESULT_FROM_WIN32(ERROR_DISK_FULL)`, with `ERROR_DISK_FULL` = 112.
pub const HRESULT_ERROR_DISK_FULL: Hresult = 0x8007_0070u32 as i32;
pub const STATUS_PENDING: Hresult = 0x0000_0103;

/// `FAILED(hr)`.
pub fn failed(hr: Hresult) -> bool {
    hr < 0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.storage.dll");
        assert_eq!(IMPORTS, "shell32 combase");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (323, 235, 5)
        );
    }
}

#[cfg(test)]
mod edge_checks;
