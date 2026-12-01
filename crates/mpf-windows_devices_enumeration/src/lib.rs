//! Portable portion of Wine's `dlls/windows.devices.enumeration`.
//!
//! Ported:
//! - AQS tokenization, Bison grammar/actions, filter ordering and property-value conversion
//!   (`aqs.c`, `aqs.y`): [`aqs::parse_query`].
//! - Watcher creation, property-key selection and status transitions (`main.c`): [`watcher`].
//! - Async-info completion, cancellation and handler assignment (`async.c`): [`async_info`].
//! - Vector/iterator bounds and mutation (`vector.c`), handler tokens (`event_handlers.c`),
//!   access defaults (`access.c`) and activation-class dispatch (`main.c`).
//!
//! Skipped: COM vtables/refcounts, weak references, threadpool, device query callbacks,
//! actual OS device enumeration, and the Windows property-system service. No threads or I/O.
//!
//! Divergences: Rust strings are UTF-8 (Wine scans UTF-16), allocation failures and NULL
//! pointer checks are not modeled. Property lookup uses the ten built-in descriptions in Wine's
//! `propsys/propsys_main.c`; other installed property schemas cannot be queried. Watcher query
//! state changes are explicitly supplied by the caller rather than delivered asynchronously.
//! The reference's `Start` query-creation failure path (which returns S_OK without changing
//! status due to a shadowed HRESULT) is not exposed without OS query creation.

pub mod access;
pub mod aqs;
mod aqs_tables;
pub mod async_info;
pub mod events;
pub mod factory;
pub mod vector;
pub mod watcher;

pub type HResult = u32;

/// Interface identities used by the portable WinRT object models in this crate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InterfaceId {
    IUnknown,
    IInspectable,
    AgileObject,
    ActivationFactory,
    DeviceInformation,
    DeviceInformationStatics,
    DeviceInformationStatics2,
    DeviceAccessInformation,
    DeviceAccessInformationStatics,
    DeviceWatcher,
    AsyncInfoImpl,
    AsyncInfo,
    AsyncAction,
    AsyncOperationDeviceInformation,
    AsyncOperationDeviceInformationCollection,
    VectorInspectable,
    VectorViewDeviceInformation,
    IterableDeviceInformation,
    IteratorDeviceInformation,
}

impl InterfaceId {
    pub const fn is_base(self) -> bool {
        matches!(
            self,
            Self::IUnknown | Self::IInspectable | Self::AgileObject
        )
    }
}

pub const S_OK: HResult = 0;
pub const E_NOTIMPL: HResult = 0x8000_4001;
pub const E_NOINTERFACE: HResult = 0x8000_4002;
pub const E_INVALIDARG: HResult = 0x8007_0057;
pub const E_BOUNDS: HResult = 0x8000_000b;
pub const E_ILLEGAL_METHOD_CALL: HResult = 0x8000_000e;
pub const E_ILLEGAL_STATE_CHANGE: HResult = 0x8000_000d;
pub const E_ILLEGAL_DELEGATE_ASSIGNMENT: HResult = 0x8000_0018;
pub const TYPE_E_ELEMENTNOTFOUND: HResult = 0x8002_802b;
pub const CLASS_E_CLASSNOTAVAILABLE: HResult = 0x8004_0111;

pub const fn failed(hr: HResult) -> bool {
    (hr as i32) < 0
}

pub const MODULE: &str = "windows.devices.enumeration.dll";
pub const IMPORTS: &str = "cfgmgr32 combase propsys uuid";
pub const EXPORT_DECLARATIONS: usize = 3;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 11;

#[cfg(test)]
mod edge_checks;
