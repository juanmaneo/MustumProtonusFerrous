//! Port of the deterministic logic in Wine's `dlls/windows.system.profile.systemid/main.c`: the
//! `Windows.System.Profile.SystemIdentification` activation factory, its
//! `ISystemIdentificationStatics` methods and the `ISystemIdentificationInfo` object they return.
//!
//! Ported:
//! - `DllGetActivationFactory`, including the `wcscmp` class-name match:
//!   [`dll_get_activation_factory`].
//! - `DllGetClassObject` (always `CLASS_E_CLASSNOTAVAILABLE`): [`dll_get_class_object`].
//! - `DllCanUnloadNow`, which the spec file exports and the default implementation in
//!   `libs/winecrt0/dll_canunload.c` answers with `S_FALSE`: [`dll_can_unload_now`].
//! - The interface tables of `factory_QueryInterface` and
//!   `system_identification_info_QueryInterface`: [`SystemIdStatics::query_interface`] and
//!   [`SystemIdentificationInfo::query_interface`].
//! - The `E_NOTIMPL` stubs (`GetIids`, `GetRuntimeClassName`, `GetTrustLevel`,
//!   `ActivateInstance` and `GetSystemIdForUser`).
//! - `GetSystemIdForPublisher` with its `get_system_id` helper, and `get_Id` / `get_Source` with
//!   their NULL-pointer checks: [`SystemIdStatics::get_system_id_for_publisher`],
//!   [`SystemIdentificationInfo::id`] and [`SystemIdentificationInfo::source`].
//! - The observable state of the `Windows.Storage.Streams.Buffer` that `get_system_id` creates
//!   (from `dlls/wintypes/buffer.c`): capacity, length, `put_Length` validation and the byte
//!   access: [`Buffer`].
//!
//! Skipped:
//! - COM plumbing: vtables, `AddRef`/`Release` reference counting, `CONTAINING_RECORD`, the
//!   `DEFINE_IINSPECTABLE` forwarding wrappers (their results are reproduced directly), and
//!   `IAgileObject`/`IBuffer` interface queries on the wintypes buffer.
//! - OS work: `WindowsCreateString`, `RoGetActivationFactory` and the `IBufferFactory` lookup in
//!   `get_system_id`. Their failure propagation is kept through
//!   [`SystemIdStatics::get_system_id_for_publisher_with`], which takes the buffer constructor.
//! - Tracing (`TRACE`/`FIXME`).
//!
//! Reference behavior that is kept (Wine, not Windows):
//! - The system ID is an empty buffer (capacity 0, length 0) and the source is
//!   [`SystemIdentificationSource::None`]. `tests/systemid.c` marks the Windows expectations
//!   (`SystemIdentificationSource_Uefi` and a non-zero capacity) as `todo_wine`.
//! - Each `get_Id` call returns the same buffer object.
//! - The class-name match uses `wcscmp` on the raw `HSTRING` buffer, so it is case-sensitive and
//!   stops at the first embedded NUL.
//!
//! Divergences from C:
//! - Nullable out pointers are `Option<&mut T>`; `None` is the NULL pointer. The factory out
//!   pointer of `DllGetActivationFactory` is not NULL-checked by the reference, so it is a
//!   `Result` here.
//! - A NULL `HSTRING` is the empty string, as `WindowsGetStringRawBuffer` returns `L""` for it.
//! - The `user` argument of `GetSystemIdForUser` is not modeled; the reference ignores it.
//! - Buffer storage is zero-filled (the reference uses uninitialised `malloc` memory) and an
//!   allocation failure aborts instead of returning `E_OUTOFMEMORY`.

use std::cell::Cell;
use std::rc::Rc;

pub const MODULE: &str = "windows.system.profile.systemid.dll";
pub const IMPORTS: &str = "combase";
pub const EXPORT_DECLARATIONS: usize = 3;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 2;

/// `HRESULT`, as its 32-bit pattern.
pub type HResult = u32;

pub const S_OK: HResult = 0;
pub const S_FALSE: HResult = 1;
pub const E_NOTIMPL: HResult = 0x8000_4001;
pub const E_NOINTERFACE: HResult = 0x8000_4002;
pub const E_INVALIDARG: HResult = 0x8007_0057;
pub const CLASS_E_CLASSNOTAVAILABLE: HResult = 0x8004_0111;

/// `RuntimeClass_Windows_System_Profile_SystemIdentification`.
pub const RUNTIME_CLASS_SYSTEM_IDENTIFICATION: &str = "Windows.System.Profile.SystemIdentification";
/// The runtime class `get_system_id` activates to create the ID buffer.
pub const RUNTIME_CLASS_BUFFER: &str = "Windows.Storage.Streams.Buffer";
/// The capacity `get_system_id` passes to `IBufferFactory_Create`.
pub const SYSTEM_ID_CAPACITY: u32 = 0;

/// A COM interface identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }
}

/// `include/unknwn.idl`.
pub const IID_IUNKNOWN: Guid = Guid::new(0, 0, 0, [0xc0, 0, 0, 0, 0, 0, 0, 0x46]);
/// `include/inspectable.idl`.
pub const IID_IINSPECTABLE: Guid = Guid::new(
    0xaf86e2e0,
    0xb12d,
    0x4c6a,
    [0x9c, 0x5a, 0xd7, 0xaa, 0x65, 0x10, 0x1e, 0x90],
);
/// `include/activation.idl`.
pub const IID_IACTIVATION_FACTORY: Guid = Guid::new(0x35, 0, 0, [0xc0, 0, 0, 0, 0, 0, 0, 0x46]);
/// `include/objidlbase.idl`.
pub const IID_IAGILE_OBJECT: Guid = Guid::new(
    0x94ea2b94,
    0xe9cc,
    0x49e0,
    [0xc0, 0xff, 0xee, 0x64, 0xca, 0x8f, 0x5b, 0x90],
);
/// `include/windows.system.profile.idl`.
pub const IID_ISYSTEM_IDENTIFICATION_INFO: Guid = Guid::new(
    0x0c659e7d,
    0xc3c2,
    0x4d33,
    [0xa2, 0xdf, 0x21, 0xbc, 0x41, 0x91, 0x6e, 0xb3],
);
/// `include/windows.system.profile.idl`.
pub const IID_ISYSTEM_IDENTIFICATION_STATICS: Guid = Guid::new(
    0x5581f42a,
    0xd3df,
    0x4d93,
    [0xa3, 0x7d, 0xc4, 0x1a, 0x61, 0x6c, 0x6d, 0x01],
);

/// `Windows.System.Profile.SystemIdentificationSource`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SystemIdentificationSource {
    None = 0,
    Tpm = 1,
    Uefi = 2,
    Registry = 3,
}

impl SystemIdentificationSource {
    /// The enum's numeric value.
    pub const fn raw(self) -> u32 {
        self as u32
    }

    /// The source for a numeric value, if it is one of the declared values.
    pub const fn from_raw(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::None),
            1 => Some(Self::Tpm),
            2 => Some(Self::Uefi),
            3 => Some(Self::Registry),
            _ => None,
        }
    }
}

/// The observable state of a `Windows.Storage.Streams.Buffer` (`dlls/wintypes/buffer.c`).
#[derive(Debug, PartialEq, Eq)]
pub struct Buffer {
    capacity: u32,
    length: Cell<u32>,
    data: Box<[u8]>,
}

impl Buffer {
    /// `IBufferFactory_Create`: a buffer with the given capacity and a length of 0.
    pub fn create(capacity: u32) -> Result<Rc<Self>, HResult> {
        Ok(Rc::new(Self {
            capacity,
            length: Cell::new(0),
            data: vec![0; capacity as usize].into_boxed_slice(),
        }))
    }

    /// `IBuffer_get_Capacity`.
    pub fn capacity(&self) -> u32 {
        self.capacity
    }

    /// `IBuffer_get_Length`.
    pub fn length(&self) -> u32 {
        self.length.get()
    }

    /// `IBuffer_put_Length`: `E_INVALIDARG` when `value` exceeds the capacity.
    pub fn set_length(&self, value: u32) -> HResult {
        if value > self.capacity {
            return E_INVALIDARG;
        }
        self.length.set(value);
        S_OK
    }

    /// `IBufferByteAccess_Buffer`: the `capacity` bytes of storage.
    pub fn bytes(&self) -> &[u8] {
        &self.data
    }
}

/// The interfaces `factory_QueryInterface` hands out. Both are views of the same static object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaticsInterface {
    /// `IUnknown`, `IInspectable` or `IActivationFactory`.
    ActivationFactory,
    /// `ISystemIdentificationStatics`.
    SystemIdentificationStatics,
}

/// The static `system_id_statics` object: the activation factory and
/// `ISystemIdentificationStatics`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SystemIdStatics;

impl SystemIdStatics {
    /// `factory_QueryInterface`; the statics interface forwards to it.
    pub fn query_interface(&self, iid: &Guid) -> Result<StaticsInterface, HResult> {
        if *iid == IID_IUNKNOWN || *iid == IID_IINSPECTABLE || *iid == IID_IACTIVATION_FACTORY {
            return Ok(StaticsInterface::ActivationFactory);
        }
        if *iid == IID_ISYSTEM_IDENTIFICATION_STATICS {
            return Ok(StaticsInterface::SystemIdentificationStatics);
        }
        Err(E_NOINTERFACE)
    }

    /// `factory_GetIids` (stub).
    pub fn get_iids(&self) -> HResult {
        E_NOTIMPL
    }

    /// `factory_GetRuntimeClassName` (stub).
    pub fn get_runtime_class_name(&self) -> HResult {
        E_NOTIMPL
    }

    /// `factory_GetTrustLevel` (stub).
    pub fn get_trust_level(&self) -> HResult {
        E_NOTIMPL
    }

    /// `factory_ActivateInstance` (stub).
    pub fn activate_instance(&self) -> HResult {
        E_NOTIMPL
    }

    /// `system_id_statics_GetSystemIdForPublisher`, with the buffer created by
    /// [`Buffer::create`].
    pub fn get_system_id_for_publisher(
        &self,
        result: Option<&mut Option<SystemIdentificationInfo>>,
    ) -> HResult {
        self.get_system_id_for_publisher_with(result, Buffer::create)
    }

    /// `system_id_statics_GetSystemIdForPublisher`, with `create_buffer` standing in for the
    /// `IBufferFactory_Create` call (and the activation steps before it) in `get_system_id`.
    ///
    /// `E_INVALIDARG` for a NULL `result`, which is checked before the buffer is created. A
    /// failure from `create_buffer` is returned and leaves `result` untouched.
    pub fn get_system_id_for_publisher_with<F>(
        &self,
        result: Option<&mut Option<SystemIdentificationInfo>>,
        create_buffer: F,
    ) -> HResult
    where
        F: FnOnce(u32) -> Result<Rc<Buffer>, HResult>,
    {
        let Some(result) = result else {
            return E_INVALIDARG;
        };
        match create_buffer(SYSTEM_ID_CAPACITY) {
            Ok(system_id) => {
                *result = Some(SystemIdentificationInfo {
                    system_id,
                    system_id_source: SystemIdentificationSource::None,
                });
                S_OK
            }
            Err(hr) => hr,
        }
    }

    /// `system_id_statics_GetSystemIdForUser` (stub; `result` is not written).
    pub fn get_system_id_for_user(
        &self,
        _result: Option<&mut Option<SystemIdentificationInfo>>,
    ) -> HResult {
        E_NOTIMPL
    }
}

/// `struct system_identification_info`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemIdentificationInfo {
    system_id: Rc<Buffer>,
    system_id_source: SystemIdentificationSource,
}

impl SystemIdentificationInfo {
    /// `system_identification_info_QueryInterface`: `S_OK` for `IUnknown`, `IInspectable` and
    /// `ISystemIdentificationInfo`, otherwise `E_NOINTERFACE`.
    pub fn query_interface(&self, iid: &Guid) -> HResult {
        if *iid == IID_IUNKNOWN
            || *iid == IID_IINSPECTABLE
            || *iid == IID_ISYSTEM_IDENTIFICATION_INFO
        {
            return S_OK;
        }
        E_NOINTERFACE
    }

    /// `system_identification_info_GetIids` (stub).
    pub fn get_iids(&self) -> HResult {
        E_NOTIMPL
    }

    /// `system_identification_info_GetRuntimeClassName` (stub).
    pub fn get_runtime_class_name(&self) -> HResult {
        E_NOTIMPL
    }

    /// `system_identification_info_GetTrustLevel` (stub).
    pub fn get_trust_level(&self) -> HResult {
        E_NOTIMPL
    }

    /// `system_identification_info_get_Id`: the shared ID buffer, or `E_INVALIDARG` for NULL.
    pub fn id(&self, value: Option<&mut Option<Rc<Buffer>>>) -> HResult {
        let Some(value) = value else {
            return E_INVALIDARG;
        };
        *value = Some(Rc::clone(&self.system_id));
        S_OK
    }

    /// `system_identification_info_get_Source`: the ID source, or `E_INVALIDARG` for NULL.
    pub fn source(&self, value: Option<&mut SystemIdentificationSource>) -> HResult {
        let Some(value) = value else {
            return E_INVALIDARG;
        };
        *value = self.system_id_source;
        S_OK
    }
}

/// `DllGetActivationFactory`: the factory for
/// [`RUNTIME_CLASS_SYSTEM_IDENTIFICATION`], otherwise `CLASS_E_CLASSNOTAVAILABLE`.
///
/// The name is compared with `wcscmp`, so it is case-sensitive and ends at the first NUL.
pub fn dll_get_activation_factory(classid: &str) -> Result<SystemIdStatics, HResult> {
    let name = classid.find('\0').map_or(classid, |end| &classid[..end]);
    if name == RUNTIME_CLASS_SYSTEM_IDENTIFICATION {
        return Ok(SystemIdStatics);
    }
    Err(CLASS_E_CLASSNOTAVAILABLE)
}

/// `DllGetClassObject` (stub).
pub fn dll_get_class_object(_clsid: &Guid, _riid: &Guid) -> HResult {
    CLASS_E_CLASSNOTAVAILABLE
}

/// `DllCanUnloadNow`, from `libs/winecrt0/dll_canunload.c`.
pub fn dll_can_unload_now() -> HResult {
    S_FALSE
}

#[cfg(test)]
mod edge_checks;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.system.profile.systemid.dll");
        assert_eq!(IMPORTS, "combase");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (3, 0, 2)
        );
    }
}
