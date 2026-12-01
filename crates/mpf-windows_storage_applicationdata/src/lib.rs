//! Port of the portable logic in Wine's `dlls/windows.storage.applicationdata/`
//! (`applicationdata.c`, `main.c`, `private.h`, the `.spec` file), plus the default
//! `DllCanUnloadNow` from `libs/winecrt0/dll_canunload.c`.
//!
//! Ported:
//! - `DllGetActivationFactory` class-name dispatch: [`dll_get_activation_factory`].
//! - `DllGetClassObject`, which always fails: [`dll_get_class_object`].
//! - `DllCanUnloadNow` (winecrt0 default, `S_FALSE`): [`dll_can_unload_now`].
//! - `factory_QueryInterface`, also reached through the `IApplicationDataStatics`
//!   methods that `DEFINE_IINSPECTABLE` generates: [`ApplicationDataStatics::query_interface`].
//! - The `IActivationFactory` stubs, which return `E_NOTIMPL`. The `IApplicationDataStatics`
//!   `IInspectable` methods forward to the same functions.
//! - `application_data_statics_get_Current` and its NULL check:
//!   [`ApplicationDataStatics::get_current`].
//! - `application_data_QueryInterface`: [`ApplicationData::query_interface`].
//! - The `IApplicationData` stubs, which return `E_NOTIMPL`: the other methods of
//!   [`ApplicationData`].
//! - The interface IDs that the reference compares against, and the
//!   `ApplicationDataLocality` values from `include/windows.storage.idl`.
//!
//! Skipped:
//! - COM plumbing: the vtables, `CONTAINING_RECORD`, `AddRef` and `Release`, and freeing the
//!   object when its last reference is released. So the reference counts that
//!   `tests/data.c` checks (`ref == 2`, then `ref == 1`) are not modeled.
//! - `CleanupTemporaryState`, which is a `@ stub` in the `.spec` file. Calling it raises the
//!   winebuild stub exception, so there is no return value to port.
//! - HSTRING allocation, and `TRACE` and `FIXME` logging.
//!
//! Divergences from C:
//! - An HSTRING is passed as a UTF-16 slice. A NULL HSTRING is the empty slice, which is
//!   what `WindowsGetStringRawBuffer` returns for it (`L""`).
//! - The out pointer of `get_Current` is `Option<&mut Option<ApplicationData>>`. `None` is a
//!   NULL out pointer.
//! - The other out pointers are never written by the reference stubs, so the stub methods
//!   take no out parameter and return only the `HRESULT`.
//! - Out-of-memory paths (`calloc` failure in `get_Current`) are not reproduced.
//! - `ClearAsync` takes [`ApplicationDataLocality`]. The C function accepts any integer, but
//!   it ignores the value and always returns `E_NOTIMPL`.
//!
//! Reference behavior that is kept:
//! - `get_Current` returns `S_OK` and a new object. Windows returns
//!   `HRESULT_FROM_WIN32(APPMODEL_ERROR_NO_PACKAGE)` (`0x80073d54`) and no object for an
//!   unpackaged process. `tests/data.c` marks this `todo_wine`.
//! - The class name is compared with `wcscmp`, so it ends at the first NUL. Text after an
//!   embedded NUL is ignored.

/// `HRESULT`, as its 32-bit pattern.
pub type HResult = u32;

/// A GUID (`IID` or `CLSID`) written as one 128-bit number in its textual order, for example
/// `00000000-0000-0000-c000-000000000046` is `0x00000000_0000_0000_c000_000000000046`.
pub type Guid = u128;

pub const S_OK: HResult = 0;
pub const S_FALSE: HResult = 1;
pub const E_NOTIMPL: HResult = 0x8000_4001;
pub const E_NOINTERFACE: HResult = 0x8000_4002;
pub const E_OUTOFMEMORY: HResult = 0x8007_000E;
pub const E_INVALIDARG: HResult = 0x8007_0057;
pub const CLASS_E_CLASSNOTAVAILABLE: HResult = 0x8004_0111;
/// What `RoGetActivationFactory` returns on Windows versions without this class
/// (`tests/data.c` accepts it as `broken`).
pub const REGDB_E_CLASSNOTREG: HResult = 0x8004_0154;
/// Win32 error `APPMODEL_ERROR_NO_PACKAGE` from `include/winerror.h`.
pub const APPMODEL_ERROR_NO_PACKAGE: u32 = 15700;
/// `HRESULT_FROM_WIN32(APPMODEL_ERROR_NO_PACKAGE)`: what Windows returns from `get_Current`
/// in `tests/data.c`. Wine does not return it.
pub const HRESULT_APPMODEL_ERROR_NO_PACKAGE: HResult = 0x8007_3D54;

/// `RuntimeClass_Windows_Storage_ApplicationData`, the only class in `classes.idl`.
pub const RUNTIME_CLASS_APPLICATION_DATA: &str = "Windows.Storage.ApplicationData";

/// `IID_IUnknown` (`include/unknwn.idl`).
pub const IID_IUNKNOWN: Guid = 0x00000000_0000_0000_c000_000000000046;
/// `IID_IInspectable` (`include/inspectable.idl`).
pub const IID_IINSPECTABLE: Guid = 0xaf86e2e0_b12d_4c6a_9c5a_d7aa65101e90;
/// `IID_IAgileObject` (`include/objidlbase.idl`).
pub const IID_IAGILEOBJECT: Guid = 0x94ea2b94_e9cc_49e0_c0ff_ee64ca8f5b90;
/// `IID_IActivationFactory` (`include/activation.idl`).
pub const IID_IACTIVATIONFACTORY: Guid = 0x00000035_0000_0000_c000_000000000046;
/// `IID_IApplicationDataStatics` (`include/windows.storage.idl`).
pub const IID_IAPPLICATIONDATASTATICS: Guid = 0x5612147b_e843_45e3_94d8_06169e3c8e17;
/// `IID_IApplicationData` (`include/windows.storage.idl`).
pub const IID_IAPPLICATIONDATA: Guid = 0xc3da6fb7_b744_4b45_b0b8_223a0938d0dc;

/// `Windows.Storage.ApplicationDataLocality` (`include/windows.storage.idl`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplicationDataLocality {
    Local = 0,
    Roaming = 1,
    Temporary = 2,
    LocalCache = 3,
    SharedLocal = 4,
}

/// The interface of the static factory object that a successful `QueryInterface` returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FactoryInterface {
    /// `IActivationFactory_iface`, returned for `IUnknown`, `IInspectable`, `IAgileObject`
    /// and `IActivationFactory`.
    ActivationFactory,
    /// `IApplicationDataStatics_iface`.
    ApplicationDataStatics,
}

/// The static `application_data_statics` object: the activation factory of
/// `Windows.Storage.ApplicationData`, which also implements `IApplicationDataStatics`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApplicationDataStatics;

impl ApplicationDataStatics {
    /// `factory_QueryInterface`. The `IApplicationDataStatics` interface forwards here too.
    pub fn query_interface(&self, iid: Guid) -> Result<FactoryInterface, HResult> {
        match iid {
            IID_IUNKNOWN | IID_IINSPECTABLE | IID_IAGILEOBJECT | IID_IACTIVATIONFACTORY => {
                Ok(FactoryInterface::ActivationFactory)
            }
            IID_IAPPLICATIONDATASTATICS => Ok(FactoryInterface::ApplicationDataStatics),
            _ => Err(E_NOINTERFACE),
        }
    }

    /// `factory_GetIids`: a stub.
    pub fn get_iids(&self) -> HResult {
        E_NOTIMPL
    }

    /// `factory_GetRuntimeClassName`: a stub.
    pub fn get_runtime_class_name(&self) -> HResult {
        E_NOTIMPL
    }

    /// `factory_GetTrustLevel`: a stub.
    pub fn get_trust_level(&self) -> HResult {
        E_NOTIMPL
    }

    /// `factory_ActivateInstance`: a stub.
    pub fn activate_instance(&self) -> HResult {
        E_NOTIMPL
    }

    /// `application_data_statics_get_Current`. A NULL out pointer (`None`) gives
    /// `E_INVALIDARG` and nothing is created. Otherwise a new [`ApplicationData`] is stored.
    pub fn get_current(&self, value: Option<&mut Option<ApplicationData>>) -> HResult {
        match value {
            None => E_INVALIDARG,
            Some(out) => {
                *out = Some(ApplicationData);
                S_OK
            }
        }
    }
}

/// The `struct application_data` object that `get_Current` creates. Apart from
/// `QueryInterface`, every method is a stub that returns `E_NOTIMPL`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApplicationData;

impl ApplicationData {
    /// `application_data_QueryInterface`: `S_OK` for `IUnknown`, `IInspectable`,
    /// `IAgileObject` and `IApplicationData`, `E_NOINTERFACE` otherwise.
    pub fn query_interface(&self, iid: Guid) -> HResult {
        match iid {
            IID_IUNKNOWN | IID_IINSPECTABLE | IID_IAGILEOBJECT | IID_IAPPLICATIONDATA => S_OK,
            _ => E_NOINTERFACE,
        }
    }

    /// `application_data_GetIids`: a stub.
    pub fn get_iids(&self) -> HResult {
        E_NOTIMPL
    }

    /// `application_data_GetRuntimeClassName`: a stub.
    pub fn get_runtime_class_name(&self) -> HResult {
        E_NOTIMPL
    }

    /// `application_data_GetTrustLevel`: a stub.
    pub fn get_trust_level(&self) -> HResult {
        E_NOTIMPL
    }

    /// `application_data_get_Version`: a stub.
    pub fn get_version(&self) -> HResult {
        E_NOTIMPL
    }

    /// `application_data_SetVersionAsync`: a stub. The version is ignored.
    pub fn set_version_async(&self, _version: u32) -> HResult {
        E_NOTIMPL
    }

    /// `application_data_ClearAllAsync`: a stub.
    pub fn clear_all_async(&self) -> HResult {
        E_NOTIMPL
    }

    /// `application_data_ClearAsync`: a stub. The locality is ignored.
    pub fn clear_async(&self, _locality: ApplicationDataLocality) -> HResult {
        E_NOTIMPL
    }

    /// `application_data_get_LocalSettings`: a stub.
    pub fn get_local_settings(&self) -> HResult {
        E_NOTIMPL
    }

    /// `application_data_get_RoamingSettings`: a stub.
    pub fn get_roaming_settings(&self) -> HResult {
        E_NOTIMPL
    }

    /// `application_data_get_LocalFolder`: a stub.
    pub fn get_local_folder(&self) -> HResult {
        E_NOTIMPL
    }

    /// `application_data_get_RoamingFolder`: a stub.
    pub fn get_roaming_folder(&self) -> HResult {
        E_NOTIMPL
    }

    /// `application_data_get_TemporaryFolder`: a stub.
    pub fn get_temporary_folder(&self) -> HResult {
        E_NOTIMPL
    }

    /// `application_data_add_DataChanged`: a stub. No token is returned.
    pub fn add_data_changed(&self) -> HResult {
        E_NOTIMPL
    }

    /// `application_data_remove_DataChanged`: a stub. The token value is ignored.
    pub fn remove_data_changed(&self, _token: i64) -> HResult {
        E_NOTIMPL
    }

    /// `application_data_SignalDataChanged`: a stub.
    pub fn signal_data_changed(&self) -> HResult {
        E_NOTIMPL
    }

    /// `application_data_get_RoamingStorageQuota`: a stub.
    pub fn get_roaming_storage_quota(&self) -> HResult {
        E_NOTIMPL
    }
}

/// `DllGetActivationFactory`. Like `wcscmp`, the class name ends at the first NUL. Only
/// [`RUNTIME_CLASS_APPLICATION_DATA`] matches, and the result is the factory's
/// `IActivationFactory` interface. Any other name gives `CLASS_E_CLASSNOTAVAILABLE`.
pub fn dll_get_activation_factory(class_id: &[u16]) -> Result<ApplicationDataStatics, HResult> {
    let end = class_id
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(class_id.len());
    let name = &class_id[..end];
    if !name
        .iter()
        .copied()
        .eq(RUNTIME_CLASS_APPLICATION_DATA.encode_utf16())
    {
        return Err(CLASS_E_CLASSNOTAVAILABLE);
    }
    // The reference asks the factory for `IID_IActivationFactory`, which always succeeds.
    Ok(ApplicationDataStatics)
}

/// `DllGetClassObject`: a stub that returns `CLASS_E_CLASSNOTAVAILABLE` for any arguments.
pub fn dll_get_class_object(_clsid: Guid, _riid: Guid) -> HResult {
    CLASS_E_CLASSNOTAVAILABLE
}

/// `DllCanUnloadNow`. The DLL does not define it, so the winecrt0 default is used, and it
/// returns `S_FALSE`.
pub fn dll_can_unload_now() -> HResult {
    S_FALSE
}

pub const MODULE: &str = "windows.storage.applicationdata.dll";
pub const IMPORTS: &str = "combase";
pub const EXPORT_DECLARATIONS: usize = 4;
pub const STUB_DECLARATIONS: usize = 1;
pub const BUILD_INPUTS: usize = 3;

#[cfg(test)]
mod edge_checks;
