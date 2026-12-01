//! Port of the portable logic in Wine's
//! `dlls/windows.security.credentials.ui.userconsentverifier/` (`main.c`, `async.c`).
//!
//! The DLL exposes one WinRT runtime class, `Windows.Security.Credentials.UI.UserConsentVerifier`.
//! Its statics report that no verifier device is present, through an `IAsyncOperation` that
//! completes on the threadpool.
//!
//! Ported:
//! - The build contract: [`MODULE`], [`IMPORTS`], [`EXPORT_DECLARATIONS`],
//!   [`STUB_DECLARATIONS`] and [`BUILD_INPUTS`].
//! - `DllGetActivationFactory`, which dispatches on the class name:
//!   [`dll_get_activation_factory`]. `DllGetClassObject`: [`dll_get_class_object`]. The winecrt0
//!   `DllCanUnloadNow` that the spec exports: [`dll_can_unload_now`].
//! - The activation factory and `IUserConsentVerifierStatics` (`main.c`):
//!   [`UserConsentVerifierStatics`]. This covers the interfaces `QueryInterface` accepts, the
//!   `E_NOTIMPL` stubs, `CheckAvailabilityAsync` and the stubbed `RequestVerificationAsync`.
//! - The `check_availability_async` callback: [`check_availability_async`].
//! - The `IAsyncInfoImpl` / `IAsyncInfo` state machine (`async.c`): [`AsyncInfo`]. This covers
//!   `Start`, the threadpool completion, `put_Completed`, `get_Completed`, `get_Result`,
//!   `get_Id`, `get_Status`, `get_ErrorCode`, `Cancel`, `Close` and `QueryInterface`.
//! - `IAsyncOperation<UserConsentVerifierAvailability>`: [`AvailabilityOperation`], with its
//!   runtime class name ([`ASYNC_AVAILABILITY_CLASS_NAME`]) and `GetResults`.
//! - The values of the `AsyncStatus` enum (including Wine's private `Closed = 4`),
//!   `UserConsentVerifierAvailability`, `UserConsentVerificationResult` and the literal
//!   interface IDs.
//!
//! Skipped:
//! - COM plumbing: the vtables, `AddRef` / `Release` reference counts, the `IInspectable` outer
//!   pointer, the critical section and `DEFINE_IINSPECTABLE` forwarding. The statics object is
//!   a static singleton in C, so here it is a unit struct.
//! - Threadpool submission. [`AsyncInfo::run_pending_work`] runs the work that `Start` would
//!   submit with `SubmitThreadpoolWork`, so the caller chooses when it runs.
//! - The `invoker` and `param` objects passed to the callback. Neither is used by
//!   `check_availability_async` (`param` is NULL in the reference).
//! - Out-of-memory and `CreateThreadpoolWork` failures in `async_info_create` and
//!   `async_operation_user_consent_verifier_availability_create`. Without them, creation and
//!   `Start` always succeed, so the constructors return the object directly.
//!
//! Reference quirks that are kept:
//! - `DllGetActivationFactory` compares the class name with `wcscmp`, so it ignores anything
//!   after an embedded NUL in the HSTRING.
//! - The async runtime class name is created with `ARRAY_SIZE`, so the HSTRING ends with an
//!   embedded NUL code unit. [`ASYNC_AVAILABILITY_CLASS_NAME`] includes it.
//! - The callback returns `STATUS_PENDING` when it is called synchronously, so every
//!   `CheckAvailabilityAsync` operation starts as `Started` and completes on the threadpool with
//!   `DeviceNotPresent`.
//! - The threadpool completion overwrites a `Canceled` status with `Completed` or `Error`. Only
//!   `Closed` is kept.
//! - A handler stored on a started operation that is canceled and then closed is invoked with
//!   status `Closed` (4) when the work runs.
//! - `put_Completed` with a NULL handler occupies the slot, so a later `put_Completed` fails
//!   with `E_ILLEGAL_DELEGATE_ASSIGNMENT`.
//! - `get_Completed` on a closed operation fails with `E_ILLEGAL_METHOD_CALL` but still returns
//!   the stored handler. `get_Id` and `get_Status` also fill in their outputs when they fail.
//! - `IAsyncInfoImpl::QueryInterface` returns `IAsyncInfoImpl` itself for `IUnknown`,
//!   `IInspectable` and `IAgileObject`, not the outer operation.
//!
//! Divergences from C:
//! - A completed handler is an opaque [`HandlerId`]. An invocation is returned as an
//!   [`Invocation`] value instead of calling the handler.
//! - Interfaces are named by [`Interface`] instead of IIDs. The IID of the parameterized
//!   `IAsyncOperation<UserConsentVerifierAvailability>` is computed by widl from its signature
//!   and is not in the sources, so [`Interface::iid`] returns `None` for it.
//! - NULL out pointers cannot be passed, so the reference's NULL dereferences are not
//!   reproduced. A NULL class-name HSTRING has an empty raw buffer, so it is the empty string.
//! - The `PROPVARIANT` result is `Option<u32>`: `Some` for `VT_UI4` and `None` for `VT_EMPTY`.

mod async_info;
mod verifier;

pub use async_info::{
    AsyncInfo, AsyncInterface, AsyncStatus, Callback, CallbackResult, HandlerId, Invocation,
    WorkOutcome,
};
pub use verifier::{
    check_availability_async, dll_can_unload_now, dll_get_activation_factory, dll_get_class_object,
    AvailabilityOperation, FactoryInterface, Interface, UserConsentVerifierStatics,
    ASYNC_AVAILABILITY_CLASS_NAME, RUNTIME_CLASS_USER_CONSENT_VERIFIER,
};

pub const MODULE: &str = "windows.security.credentials.ui.userconsentverifier.dll";
pub const IMPORTS: &str = "combase";
pub const EXPORT_DECLARATIONS: usize = 3;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 4;

/// `HRESULT`, as a signed 32-bit value so that [`failed`] is a sign test.
pub type Hresult = i32;

pub const S_OK: Hresult = 0;
pub const S_FALSE: Hresult = 1;
pub const E_ILLEGAL_STATE_CHANGE: Hresult = 0x8000_000Du32 as i32;
pub const E_ILLEGAL_METHOD_CALL: Hresult = 0x8000_000Eu32 as i32;
pub const E_ILLEGAL_DELEGATE_ASSIGNMENT: Hresult = 0x8000_0018u32 as i32;
pub const E_NOTIMPL: Hresult = 0x8000_4001u32 as i32;
pub const E_NOINTERFACE: Hresult = 0x8000_4002u32 as i32;
pub const CLASS_E_CLASSNOTAVAILABLE: Hresult = 0x8004_0111u32 as i32;
/// `STATUS_PENDING`, which the callback returns to defer its work to the threadpool.
pub const STATUS_PENDING: Hresult = 0x0000_0103;

/// `FAILED(hr)`.
pub fn failed(hr: Hresult) -> bool {
    hr < 0
}

/// `Windows.Security.Credentials.UI.UserConsentVerifierAvailability`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum UserConsentVerifierAvailability {
    Available = 0,
    DeviceNotPresent = 1,
    NotConfiguredForUser = 2,
    DisabledByPolicy = 3,
    DeviceBusy = 4,
}

impl UserConsentVerifierAvailability {
    /// Reads the raw value that `GetResults` returns. Values outside the enum give `None`.
    pub fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::Available),
            1 => Some(Self::DeviceNotPresent),
            2 => Some(Self::NotConfiguredForUser),
            3 => Some(Self::DisabledByPolicy),
            4 => Some(Self::DeviceBusy),
            _ => None,
        }
    }
}

/// `Windows.Security.Credentials.UI.UserConsentVerificationResult`, the result type of the
/// stubbed `RequestVerificationAsync`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum UserConsentVerificationResult {
    Verified = 0,
    DeviceNotPresent = 1,
    NotConfiguredForUser = 2,
    DisabledByPolicy = 3,
    DeviceBusy = 4,
    RetriesExhausted = 5,
    Canceled = 6,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(
            MODULE,
            "windows.security.credentials.ui.userconsentverifier.dll"
        );
        assert_eq!(IMPORTS, "combase");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (3, 0, 4)
        );
    }
}

#[cfg(test)]
mod edge_checks;
