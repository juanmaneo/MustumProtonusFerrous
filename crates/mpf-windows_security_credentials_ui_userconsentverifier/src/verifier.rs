//! The activation factory and statics from `main.c`, and the
//! `IAsyncOperation<UserConsentVerifierAvailability>` wrapper from `async.c`.

use crate::async_info::{
    AsyncInfo, AsyncInterface, Callback, CallbackResult, HandlerId, Invocation,
};
use crate::{
    Hresult, UserConsentVerifierAvailability, CLASS_E_CLASSNOTAVAILABLE, E_NOINTERFACE, E_NOTIMPL,
    STATUS_PENDING, S_FALSE, S_OK,
};

/// `RuntimeClass_Windows_Security_Credentials_UI_UserConsentVerifier`.
pub const RUNTIME_CLASS_USER_CONSENT_VERIFIER: &str =
    "Windows.Security.Credentials.UI.UserConsentVerifier";

/// The HSTRING that `async_user_consent_verifier_availability_GetRuntimeClassName` creates. Its
/// length is `ARRAY_SIZE` of the literal, so it ends with the literal's NUL terminator.
pub const ASYNC_AVAILABILITY_CLASS_NAME: &str = "Windows.Foundation.IAsyncOperation`1<Windows.Security.Credentials.UI.UserConsentVerifierAvailability>\0";

/// An interface that `QueryInterface` can be asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interface {
    IUnknown,
    IInspectable,
    IAgileObject,
    IActivationFactory,
    IUserConsentVerifierStatics,
    IAsyncInfo,
    /// Wine's private `Wine.Internal.IAsyncInfoImpl`.
    IAsyncInfoImpl,
    IAsyncOperationUserConsentVerifierAvailability,
    /// Any other interface.
    Other,
}

impl Interface {
    /// The IID, for the interfaces whose `uuid(...)` is written in Wine's IDL files.
    pub fn iid(self) -> Option<&'static str> {
        match self {
            Self::IUnknown => Some("00000000-0000-0000-c000-000000000046"),
            Self::IInspectable => Some("af86e2e0-b12d-4c6a-9c5a-d7aa65101e90"),
            Self::IAgileObject => Some("94ea2b94-e9cc-49e0-c0ff-ee64ca8f5b90"),
            Self::IActivationFactory => Some("00000035-0000-0000-c000-000000000046"),
            Self::IUserConsentVerifierStatics => Some("af4f3f91-564c-4ddc-b8b5-973447627c65"),
            Self::IAsyncInfo => Some("00000036-0000-0000-c000-000000000046"),
            Self::IAsyncInfoImpl => Some("d81ab70d-82e0-481c-983d-401225d98a2c"),
            Self::IAsyncOperationUserConsentVerifierAvailability | Self::Other => None,
        }
    }
}

/// The interface pointer that the factory's `QueryInterface` returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FactoryInterface {
    ActivationFactory,
    Statics,
}

/// `HRESULT WINAPI DllCanUnloadNow(void)` from winecrt0 (`libs/winecrt0/dll_canunload.c`).
pub fn dll_can_unload_now() -> Hresult {
    S_FALSE
}

/// `DllGetClassObject`: a stub for every class.
pub fn dll_get_class_object() -> Hresult {
    CLASS_E_CLASSNOTAVAILABLE
}

/// `DllGetActivationFactory`. `class_id` is the HSTRING contents. The reference compares the raw
/// buffer with `wcscmp`, which stops at the first NUL.
pub fn dll_get_activation_factory(class_id: &str) -> Result<UserConsentVerifierStatics, Hresult> {
    let raw = class_id.split_once('\0').map_or(class_id, |(head, _)| head);
    if raw == RUNTIME_CLASS_USER_CONSENT_VERIFIER {
        Ok(UserConsentVerifierStatics)
    } else {
        Err(CLASS_E_CLASSNOTAVAILABLE)
    }
}

/// `check_availability_async`: pending when called synchronously, then `DeviceNotPresent`.
pub fn check_availability_async(called_async: bool) -> CallbackResult {
    if !called_async {
        return CallbackResult {
            hr: STATUS_PENDING,
            value: None,
        };
    }
    CallbackResult {
        hr: S_OK,
        value: Some(UserConsentVerifierAvailability::DeviceNotPresent as u32),
    }
}

/// The static `user_consent_verifier_statics` object, both as `IActivationFactory` and as
/// `IUserConsentVerifierStatics`. The statics forward the `IInspectable` methods to the factory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UserConsentVerifierStatics;

impl UserConsentVerifierStatics {
    /// `factory_QueryInterface`.
    pub fn query_interface(&self, iid: Interface) -> Result<FactoryInterface, Hresult> {
        match iid {
            Interface::IUnknown | Interface::IInspectable | Interface::IActivationFactory => {
                Ok(FactoryInterface::ActivationFactory)
            }
            Interface::IUserConsentVerifierStatics => Ok(FactoryInterface::Statics),
            _ => Err(E_NOINTERFACE),
        }
    }

    /// `factory_GetIids`: a stub.
    pub fn get_iids(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `factory_GetRuntimeClassName`: a stub.
    pub fn get_runtime_class_name(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `factory_GetTrustLevel`: a stub.
    pub fn get_trust_level(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `factory_ActivateInstance`: a stub.
    pub fn activate_instance(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `user_consent_verifier_statics_CheckAvailabilityAsync`. It always returns `S_OK`.
    pub fn check_availability_async(&self) -> AvailabilityOperation {
        AvailabilityOperation::create(check_availability_async)
    }

    /// `user_consent_verifier_statics_RequestVerificationAsync`: a stub that ignores `message`.
    pub fn request_verification_async(&self, _message: &str) -> Hresult {
        E_NOTIMPL
    }
}

/// `struct async_user_consent_verifier_availability`: the outer operation object around an
/// [`AsyncInfo`].
#[derive(Debug)]
pub struct AvailabilityOperation {
    inner: AsyncInfo,
}

impl AvailabilityOperation {
    /// `async_operation_user_consent_verifier_availability_create`: creates and starts the
    /// operation.
    pub fn create(callback: Callback) -> Self {
        Self {
            inner: AsyncInfo::start(callback),
        }
    }

    /// The inner `IAsyncInfo` / `IAsyncInfoImpl` state.
    pub fn info(&self) -> &AsyncInfo {
        &self.inner
    }

    /// The inner state, for `Cancel`, `Close` and the threadpool work.
    pub fn info_mut(&mut self) -> &mut AsyncInfo {
        &mut self.inner
    }

    /// `async_user_consent_verifier_availability_QueryInterface`. Unknown interfaces are
    /// forwarded to the inner `IAsyncInfoImpl`.
    pub fn query_interface(&self, iid: Interface) -> Result<AsyncInterface, Hresult> {
        match iid {
            Interface::IUnknown
            | Interface::IInspectable
            | Interface::IAgileObject
            | Interface::IAsyncOperationUserConsentVerifierAvailability => {
                Ok(AsyncInterface::Operation)
            }
            _ => self.inner.query_interface(iid),
        }
    }

    /// `async_user_consent_verifier_availability_GetIids`: a stub.
    pub fn get_iids(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `async_user_consent_verifier_availability_GetRuntimeClassName`, which returns `S_OK`.
    pub fn get_runtime_class_name(&self) -> &'static str {
        ASYNC_AVAILABILITY_CLASS_NAME
    }

    /// `async_user_consent_verifier_availability_GetTrustLevel`: a stub.
    pub fn get_trust_level(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `async_user_consent_verifier_availability_put_Completed`.
    pub fn put_completed(
        &mut self,
        handler: Option<HandlerId>,
    ) -> Result<Option<Invocation>, Hresult> {
        self.inner.put_completed(handler)
    }

    /// `async_user_consent_verifier_availability_get_Completed`.
    pub fn get_completed(&self) -> (Hresult, Option<HandlerId>) {
        self.inner.get_completed()
    }

    /// `async_user_consent_verifier_availability_GetResults`. The value starts as 0
    /// (`{.vt = VT_UI4}`), so it stays 0 when no result is available.
    pub fn get_results(&self) -> (Hresult, u32) {
        let (hr, value) = self.inner.get_result();
        (hr, value.unwrap_or(0))
    }
}
