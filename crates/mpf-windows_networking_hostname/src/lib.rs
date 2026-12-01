//! Port of the deterministic logic in Wine's `dlls/windows.networking.hostname`: the
//! `Windows.Networking.HostName` activation factory (`hostname.c`) and the DLL entry points
//! from `main.c`.
//!
//! Ported:
//! - `DllGetActivationFactory`: [`get_activation_factory`], with the `wcscmp` match on the
//!   class id ([`is_hostname_class_id`]).
//! - `DllGetClassObject`: [`get_class_object`], which always returns
//!   `CLASS_E_CLASSNOTAVAILABLE`.
//! - The `QueryInterface` interface tables of the factory and of a host name:
//!   [`ActivationFactory::query_interface`] and [`HostName::query_interface`].
//! - `hostname_factory_CreateHostName`, with its argument checks in the reference order:
//!   [`ActivationFactory::create_host_name`] and [`ActivationFactory::create`].
//! - `hostname_get_RawName`: [`HostName::get_raw_name`] and [`HostName::raw_name`].
//! - The `E_NOTIMPL` stubs: `GetIids`, `GetRuntimeClassName`, `GetTrustLevel`,
//!   `ActivateInstance`, `get_IPInformation`, `get_DisplayName`, `get_CanonicalName`,
//!   `get_Type` and `IsEqual`.
//! - The export table of the `.spec` file: [`STUB_EXPORTS`] and [`PRIVATE_EXPORTS`].
//!
//! Skipped:
//! - COM plumbing: the vtables, `AddRef`/`Release` reference counting, the `DEFINE_IINSPECTABLE`
//!   forwarding (both factory interfaces are one [`ActivationFactory`] value here) and the
//!   `HSTRING` reference counting of `WindowsDuplicateString`.
//! - The `@ stub` exports (`CreateHostNameFromString`, ...), which only raise an exception.
//! - `DllCanUnloadNow`, `DllMain`, `DllRegisterServer` and `DllUnregisterServer`, which are not
//!   defined in the reference sources (they come from the Wine build tools and do registry I/O).
//!
//! Reference quirks that are kept:
//! - A NULL `HSTRING` is the empty string, so `CreateHostName` with an empty name returns
//!   `E_INVALIDARG` (`WindowsCreateString` with length 0 gives NULL).
//! - `CreateHostName` checks the out pointer before the name: NULL for both gives `E_POINTER`
//!   (tests/hostname.c).
//! - `DllGetActivationFactory` compares the class id with `wcscmp`, so it stops at the first
//!   embedded NUL: `"Windows.Networking.HostName\0x"` still matches.
//! - On failure, out parameters are left untouched.
//!
//! Divergences from C:
//! - `HSTRING` contents are UTF-16 code-unit slices; the empty slice stands for NULL.
//! - NULL out pointers are modeled as `None` where the reference checks for them
//!   (`CreateHostName`, `get_RawName`). The ones the reference dereferences unchecked
//!   (`DllGetActivationFactory`'s `factory`) are not modeled.
//! - Out-of-memory paths (`calloc`, `WindowsDuplicateString` failures) are not reproduced.

/// `HRESULT`, as its 32-bit pattern.
pub type HResult = u32;

pub const S_OK: HResult = 0;
pub const E_NOTIMPL: HResult = 0x8000_4001;
pub const E_NOINTERFACE: HResult = 0x8000_4002;
pub const E_POINTER: HResult = 0x8000_4003;
pub const E_OUTOFMEMORY: HResult = 0x8007_000E;
pub const E_INVALIDARG: HResult = 0x8007_0057;
pub const CLASS_E_CLASSNOTAVAILABLE: HResult = 0x8004_0111;

/// A COM `GUID`.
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

/// `{00000000-0000-0000-c000-000000000046}` (`unknwn.idl`).
pub const IID_IUNKNOWN: Guid = Guid::new(0, 0, 0, [0xc0, 0, 0, 0, 0, 0, 0, 0x46]);
/// `{af86e2e0-b12d-4c6a-9c5a-d7aa65101e90}` (`inspectable.idl`).
pub const IID_IINSPECTABLE: Guid = Guid::new(
    0xaf86_e2e0,
    0xb12d,
    0x4c6a,
    [0x9c, 0x5a, 0xd7, 0xaa, 0x65, 0x10, 0x1e, 0x90],
);
/// `{94ea2b94-e9cc-49e0-c0ff-ee64ca8f5b90}` (`objidlbase.idl`).
pub const IID_IAGILEOBJECT: Guid = Guid::new(
    0x94ea_2b94,
    0xe9cc,
    0x49e0,
    [0xc0, 0xff, 0xee, 0x64, 0xca, 0x8f, 0x5b, 0x90],
);
/// `{00000035-0000-0000-c000-000000000046}` (`activation.idl`).
pub const IID_IACTIVATIONFACTORY: Guid = Guid::new(0x35, 0, 0, [0xc0, 0, 0, 0, 0, 0, 0, 0x46]);
/// `{458c23ed-712f-4576-adf1-c20b2c643558}` (`windows.networking.idl`).
pub const IID_IHOSTNAMEFACTORY: Guid = Guid::new(
    0x458c_23ed,
    0x712f,
    0x4576,
    [0xad, 0xf1, 0xc2, 0x0b, 0x2c, 0x64, 0x35, 0x58],
);
/// `{bf8ecaad-ed96-49a7-9084-d416cae88dcb}` (`windows.networking.idl`).
pub const IID_IHOSTNAME: Guid = Guid::new(
    0xbf8e_caad,
    0xed96,
    0x49a7,
    [0x90, 0x84, 0xd4, 0x16, 0xca, 0xe8, 0x8d, 0xcb],
);

/// `RuntimeClass_Windows_Networking_HostName`.
pub const RUNTIME_CLASS_HOSTNAME: &str = "Windows.Networking.HostName";

/// The `@ stub` exports of `windows.networking.hostname.spec`.
pub const STUB_EXPORTS: [&str; STUB_DECLARATIONS] = [
    "CreateEndpointPairFromSockAddrs",
    "CreateHostNameFromSockAddr",
    "CreateHostNameFromString",
    "CreateNetworkAdapterFromGuid",
    "GetAllHostNames",
    "GetSortedEndpointPairs",
];

/// The `@ stdcall -private` exports of `windows.networking.hostname.spec`.
pub const PRIVATE_EXPORTS: [&str; EXPORT_DECLARATIONS - STUB_DECLARATIONS] = [
    "DllCanUnloadNow",
    "DllGetActivationFactory",
    "DllGetClassObject",
    "DllMain",
    "DllRegisterServer",
    "DllUnregisterServer",
];

/// `Windows.Networking.HostNameType` (`windows.networking.idl`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum HostNameType {
    DomainName = 0,
    Ipv4 = 1,
    Ipv6 = 2,
    Bluetooth = 3,
}

/// The interface a successful factory `QueryInterface` hands out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FactoryInterface {
    /// `IActivationFactory_iface`, also returned for `IUnknown`, `IInspectable` and
    /// `IAgileObject`.
    ActivationFactory,
    /// `IHostNameFactory_iface`.
    HostNameFactory,
}

/// `wcscmp( WindowsGetStringRawBuffer( classid ), RuntimeClass_Windows_Networking_HostName )`
/// is zero: the class id up to its first NUL is the runtime class name.
pub fn is_hostname_class_id(class_id: &[u16]) -> bool {
    let end = class_id
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(class_id.len());
    class_id[..end]
        .iter()
        .copied()
        .eq(RUNTIME_CLASS_HOSTNAME.encode_utf16())
}

/// `DllGetActivationFactory`.
pub fn get_activation_factory(class_id: &[u16]) -> Result<ActivationFactory, HResult> {
    if is_hostname_class_id(class_id) {
        Ok(ActivationFactory)
    } else {
        Err(CLASS_E_CLASSNOTAVAILABLE)
    }
}

/// `DllGetClassObject`: a FIXME stub.
pub fn get_class_object(_clsid: &Guid, _riid: &Guid) -> HResult {
    CLASS_E_CLASSNOTAVAILABLE
}

/// The `hostname_statics` object, seen through `IActivationFactory` or `IHostNameFactory`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ActivationFactory;

impl ActivationFactory {
    /// `factory_QueryInterface` (and the forwarding `hostname_factory_QueryInterface`).
    pub fn query_interface(&self, iid: &Guid) -> Result<FactoryInterface, HResult> {
        if [
            IID_IUNKNOWN,
            IID_IINSPECTABLE,
            IID_IAGILEOBJECT,
            IID_IACTIVATIONFACTORY,
        ]
        .contains(iid)
        {
            Ok(FactoryInterface::ActivationFactory)
        } else if *iid == IID_IHOSTNAMEFACTORY {
            Ok(FactoryInterface::HostNameFactory)
        } else {
            Err(E_NOINTERFACE)
        }
    }

    /// `factory_GetIids`: a FIXME stub.
    pub fn get_iids(&self) -> HResult {
        E_NOTIMPL
    }

    /// `factory_GetRuntimeClassName`: a FIXME stub.
    pub fn get_runtime_class_name(&self) -> HResult {
        E_NOTIMPL
    }

    /// `factory_GetTrustLevel`: a FIXME stub.
    pub fn get_trust_level(&self) -> HResult {
        E_NOTIMPL
    }

    /// `factory_ActivateInstance`: a FIXME stub.
    pub fn activate_instance(&self) -> HResult {
        E_NOTIMPL
    }

    /// `hostname_factory_CreateHostName`. `name` is the `HSTRING` contents (empty for NULL) and
    /// `value` the out pointer (`None` for NULL). `value` is only written on success.
    pub fn create_host_name(&self, name: &[u16], value: Option<&mut Option<HostName>>) -> HResult {
        let Some(value) = value else {
            return E_POINTER;
        };
        match self.create(name) {
            Ok(host_name) => {
                *value = Some(host_name);
                S_OK
            }
            Err(hr) => hr,
        }
    }

    /// `hostname_factory_CreateHostName` with a non-NULL out pointer.
    pub fn create(&self, name: &[u16]) -> Result<HostName, HResult> {
        if name.is_empty() {
            return Err(E_INVALIDARG);
        }
        Ok(HostName {
            raw_name: name.to_vec(),
        })
    }
}

/// A `struct hostname`: an `IHostName` holding the name it was created with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostName {
    raw_name: Vec<u16>,
}

impl HostName {
    /// `hostname_QueryInterface`.
    pub fn query_interface(&self, iid: &Guid) -> HResult {
        if [
            IID_IUNKNOWN,
            IID_IINSPECTABLE,
            IID_IAGILEOBJECT,
            IID_IHOSTNAME,
        ]
        .contains(iid)
        {
            S_OK
        } else {
            E_NOINTERFACE
        }
    }

    /// `hostname_GetIids`: a FIXME stub.
    pub fn get_iids(&self) -> HResult {
        E_NOTIMPL
    }

    /// `hostname_GetRuntimeClassName`: a FIXME stub.
    pub fn get_runtime_class_name(&self) -> HResult {
        E_NOTIMPL
    }

    /// `hostname_GetTrustLevel`: a FIXME stub.
    pub fn get_trust_level(&self) -> HResult {
        E_NOTIMPL
    }

    /// `hostname_get_IPInformation`: a FIXME stub.
    pub fn get_ip_information(&self) -> HResult {
        E_NOTIMPL
    }

    /// `hostname_get_RawName`: copies the stored name into `value` (`None` for a NULL out
    /// pointer, which gives `E_INVALIDARG` and writes nothing).
    pub fn get_raw_name(&self, value: Option<&mut Vec<u16>>) -> HResult {
        match value {
            Some(value) => {
                value.clone_from(&self.raw_name);
                S_OK
            }
            None => E_INVALIDARG,
        }
    }

    /// The stored `raw_name`, never empty.
    pub fn raw_name(&self) -> &[u16] {
        &self.raw_name
    }

    /// `hostname_get_DisplayName`: a FIXME stub.
    pub fn get_display_name(&self) -> HResult {
        E_NOTIMPL
    }

    /// `hostname_get_CanonicalName`: a FIXME stub.
    pub fn get_canonical_name(&self) -> HResult {
        E_NOTIMPL
    }

    /// `hostname_get_Type`: a FIXME stub; no [`HostNameType`] is ever reported.
    pub fn get_type(&self) -> HResult {
        E_NOTIMPL
    }

    /// `hostname_IsEqual`: a FIXME stub.
    pub fn is_equal(&self, _name: &HostName) -> HResult {
        E_NOTIMPL
    }
}

pub const MODULE: &str = "windows.networking.hostname.dll";
pub const IMPORTS: &str = "combase";
pub const EXPORT_DECLARATIONS: usize = 12;
pub const STUB_DECLARATIONS: usize = 6;
pub const BUILD_INPUTS: usize = 3;

#[cfg(test)]
mod edge_checks;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.networking.hostname.dll");
        assert_eq!(IMPORTS, "combase");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (12, 6, 3)
        );
    }
}
