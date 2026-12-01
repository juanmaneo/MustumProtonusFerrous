//! `DllGetActivationFactory` (`main.c`) and the two activation factories in `streams.c`.

use crate::{
    Hresult, MemoryStream, CLASS_E_CLASSNOTAVAILABLE, E_NOINTERFACE, E_NOTIMPL, E_POINTER, S_OK,
};

/// `RuntimeClass_Windows_Storage_Streams_RandomAccessStreamReference`.
pub const RUNTIME_CLASS_RANDOM_ACCESS_STREAM_REFERENCE: &str =
    "Windows.Storage.Streams.RandomAccessStreamReference";
/// `RuntimeClass_Windows_Storage_Streams_InMemoryRandomAccessStream`.
pub const RUNTIME_CLASS_IN_MEMORY_RANDOM_ACCESS_STREAM: &str =
    "Windows.Storage.Streams.InMemoryRandomAccessStream";

/// The interfaces that the objects of this DLL are queried for. A successful query resolves to
/// the interface whose vtable is returned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interface {
    IUnknown,
    IInspectable,
    IAgileObject,
    IActivationFactory,
    IRandomAccessStreamReferenceStatics,
    IRandomAccessStreamReference,
    IRandomAccessStream,
    IInputStream,
    IOutputStream,
    IClosable,
    IBufferByteAccess,
    IAsyncInfo,
    /// Wine's private `Wine.Internal.IAsyncInfoImpl`.
    IAsyncInfoImpl,
    /// `IAsyncOperationWithProgress<IBuffer*, UINT32>`.
    IAsyncOperationWithProgressBufferUInt32,
    /// `IAsyncOperationWithProgress<UINT32, UINT32>`.
    IAsyncOperationWithProgressUInt32UInt32,
}

/// The activation factories that `DllGetActivationFactory` hands out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivationFactory {
    /// `random_access_stream_reference_factory`.
    RandomAccessStreamReference,
    /// `memory_stream_activation_factory`.
    InMemoryRandomAccessStream,
}

/// `DllGetClassObject`: a stub for every class.
pub fn dll_get_class_object() -> Hresult {
    CLASS_E_CLASSNOTAVAILABLE
}

/// `DllGetActivationFactory`. The class id is compared with `wcscmp`, so it is case-sensitive
/// and ends at its first NUL.
pub fn dll_get_activation_factory(class_id: &str) -> Result<ActivationFactory, Hresult> {
    let class_id = class_id
        .split_once('\0')
        .map_or(class_id, |(prefix, _)| prefix);
    match class_id {
        RUNTIME_CLASS_RANDOM_ACCESS_STREAM_REFERENCE => {
            Ok(ActivationFactory::RandomAccessStreamReference)
        }
        RUNTIME_CLASS_IN_MEMORY_RANDOM_ACCESS_STREAM => {
            Ok(ActivationFactory::InMemoryRandomAccessStream)
        }
        _ => Err(CLASS_E_CLASSNOTAVAILABLE),
    }
}

impl ActivationFactory {
    /// `factory_QueryInterface` and `memory_stream_activation_factory_QueryInterface`.
    pub fn query_interface(self, iid: Interface) -> Result<Interface, Hresult> {
        match (self, iid) {
            (
                _,
                Interface::IUnknown
                | Interface::IInspectable
                | Interface::IAgileObject
                | Interface::IActivationFactory,
            ) => Ok(Interface::IActivationFactory),
            (Self::RandomAccessStreamReference, Interface::IRandomAccessStreamReferenceStatics) => {
                Ok(Interface::IRandomAccessStreamReferenceStatics)
            }
            _ => Err(E_NOINTERFACE),
        }
    }

    /// `GetIids`: a stub.
    pub fn get_iids(self) -> Hresult {
        E_NOTIMPL
    }

    /// `GetRuntimeClassName`: a stub.
    pub fn get_runtime_class_name(self) -> Hresult {
        E_NOTIMPL
    }

    /// `GetTrustLevel`: a stub.
    pub fn get_trust_level(self) -> Hresult {
        E_NOTIMPL
    }

    /// `ActivateInstance`. The `RandomAccessStreamReference` factory is a stub that returns
    /// `S_OK` without writing an instance (`None`). The `InMemoryRandomAccessStream` factory
    /// creates a new, empty stream.
    pub fn activate_instance(self) -> (Hresult, Option<MemoryStream>) {
        match self {
            Self::RandomAccessStreamReference => (S_OK, None),
            Self::InMemoryRandomAccessStream => (S_OK, Some(MemoryStream::new())),
        }
    }
}

/// `IRandomAccessStreamReferenceStatics` of the `RandomAccessStreamReference` factory.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RandomAccessStreamReferenceStatics;

impl RandomAccessStreamReferenceStatics {
    /// The `IInspectable` methods forward to the factory's `IActivationFactory`.
    pub fn query_interface(self, iid: Interface) -> Result<Interface, Hresult> {
        ActivationFactory::RandomAccessStreamReference.query_interface(iid)
    }

    /// `CreateFromFile`: a stub that leaves the out pointer alone.
    pub fn create_from_file(self) -> Hresult {
        E_NOTIMPL
    }

    /// `CreateFromUri`: a stub that leaves the out pointer alone.
    pub fn create_from_uri(self) -> Hresult {
        E_NOTIMPL
    }

    /// `CreateFromStream`: writes NULL, then fails with `E_POINTER` for a NULL stream and
    /// `E_NOTIMPL` otherwise.
    pub fn create_from_stream(self, stream: Option<&MemoryStream>) -> Hresult {
        match stream {
            None => E_POINTER,
            Some(_) => E_NOTIMPL,
        }
    }
}
