//! `DllGetActivationFactory`, `DllGetClassObject`, and `IRadioStatics` from Wine's
//! `dlls/windows.devices.radios/main.c`.

use crate::{
    AsyncOperation, CallbackResult, Hresult, Iid, Inspectable, Vector, VectorIids, VectorView,
    CLASS_E_CLASSNOTAVAILABLE, E_NOINTERFACE, E_NOTIMPL, E_POINTER, S_OK,
};

/// `RuntimeClass_Windows_Devices_Radios_Radio` (`classes.idl`, `tests/radios.c`).
pub const RADIO_CLASS_NAME: &str = "Windows.Devices.Radios.Radio";

/// The four IIDs that `get_radios_async` passes to `vector_create`.
pub const RADIO_VECTOR_IIDS: VectorIids = VectorIids {
    iterable: Iid::IterableRadio,
    iterator: Iid::IteratorRadio,
    vector: Iid::VectorInspectable,
    view: Iid::VectorViewRadio,
};

/// A radio value. The reference never creates a radio: its `get_radios_async` stub returns
/// an empty vector view. The unit type prevents inventing radio properties.
pub type Radio = ();

/// The operation returned by `IRadioStatics_GetRadiosAsync`.
pub type RadiosAsyncOperation<H> = AsyncOperation<VectorView<Radio>, H>;

/// The interface pointer returned by the statics object's `QueryInterface`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StaticsInterface {
    ActivationFactory,
    RadioStatics,
}

/// The singleton `struct radio_statics`, without COM reference counting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RadioStatics;

impl RadioStatics {
    /// `factory_QueryInterface` and its `radio_statics_QueryInterface` forwarder.
    pub fn query_interface(&self, iid: Iid) -> Result<StaticsInterface, Hresult> {
        if iid.is_base() || iid == Iid::ActivationFactory {
            Ok(StaticsInterface::ActivationFactory)
        } else if iid == Iid::RadioStatics {
            Ok(StaticsInterface::RadioStatics)
        } else {
            Err(E_NOINTERFACE)
        }
    }

    /// `factory_ActivateInstance` is a stub.
    pub fn activate_instance(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `radio_statics_GetRadiosAsync`: checks the out pointer, then starts the operation.
    /// The callback completes synchronously with an empty vector view.
    pub fn get_radios_async<H>(
        &self,
        value: Option<&mut Option<RadiosAsyncOperation<H>>>,
    ) -> Hresult {
        let Some(value) = value else {
            return E_POINTER;
        };
        let (operation, _) = AsyncOperation::create(
            Iid::AsyncOperationVectorViewRadio,
            get_radios_async_callback,
        );
        *value = Some(operation);
        S_OK
    }

    /// `radio_statics_GetDeviceSelector` is a stub.
    pub fn get_device_selector(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `radio_statics_FromIdAsync` is a stub, regardless of the id.
    pub fn from_id_async(&self, _id: &[u16]) -> Hresult {
        E_NOTIMPL
    }

    /// `radio_statics_RequestAccessAsync` is a stub.
    pub fn request_access_async(&self) -> Hresult {
        E_NOTIMPL
    }
}

impl Inspectable for RadioStatics {}

/// `get_radios_async`: `vector_create` followed by `GetView`, with no elements ever added.
/// Returns `VT_UNKNOWN` containing the empty view in the reference.
pub fn get_radios_async_callback(_called_async: bool) -> CallbackResult<VectorView<Radio>> {
    let vector = Vector::new(RADIO_VECTOR_IIDS);
    CallbackResult {
        hr: S_OK,
        value: Some(vector.get_view()),
    }
}

/// `DllGetActivationFactory`: a case-sensitive UTF-16 `wcscmp` against the one registered
/// runtime class, terminating at the first NUL (as `WindowsGetStringRawBuffer` does for this
/// comparison). Unknown classes give `CLASS_E_CLASSNOTAVAILABLE`.
pub fn dll_get_activation_factory(classid: &[u16]) -> Result<RadioStatics, Hresult> {
    if classid
        .iter()
        .copied()
        .take_while(|&c| c != 0)
        .eq(RADIO_CLASS_NAME.encode_utf16())
    {
        Ok(RadioStatics)
    } else {
        Err(CLASS_E_CLASSNOTAVAILABLE)
    }
}

/// `DllGetClassObject` is unconditionally a stub.
pub fn dll_get_class_object() -> Hresult {
    CLASS_E_CLASSNOTAVAILABLE
}
