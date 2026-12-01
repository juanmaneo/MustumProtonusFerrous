//! Port of the deterministic logic in Wine's `dlls/windows.networking.connectivity`
//! (`main.c` and `network_information.c`): the `NetworkInformation` activation factory, its
//! `INetworkInformationStatics` methods, and the `ConnectionProfile` it returns.
//!
//! Ported:
//! - `DllGetActivationFactory` (class-name lookup) and `DllGetClassObject` (always
//!   `CLASS_E_CLASSNOTAVAILABLE`): [`get_activation_factory`] and [`get_class_object`].
//! - The interface tables of `factory_QueryInterface` (shared by the `INetworkInformationStatics`
//!   forwarders) and `connection_profile_QueryInterface` (shared by `connection_profile2_*`):
//!   [`network_information::factory_query_interface`] and
//!   [`network_information::connection_profile_query_interface`]. They return which interface
//!   pointer the reference hands out, so the identity checks in `tests/connectivity.c` can be
//!   expressed as equality of the returned values.
//! - The `NLM_CONNECTIVITY` to `NetworkConnectivityLevel` mapping of
//!   `connection_profile_GetNetworkConnectivityLevel`:
//!   [`network_information::connectivity_level`], plus the `E_POINTER` check and the error
//!   propagation from `INetworkListManager::GetConnectivity`:
//!   [`network_information::ConnectionProfile::get_network_connectivity_level`].
//! - `network_information_statics_GetInternetConnectionProfile`, including the "no profile, `S_OK`"
//!   result when the level is `None`: [`network_information::get_internet_connection_profile`].
//! - The stubs with fixed results: `get_IsWwanConnectionProfile`/`get_IsWlanConnectionProfile`
//!   (`FALSE`, `S_OK`), `add_NetworkStatusChanged` (token `0xdeadbeef`, `S_OK`),
//!   `remove_NetworkStatusChanged` (`S_OK`), and the `E_NOTIMPL` stubs, enumerated by
//!   [`network_information::ProfileStub`] and [`network_information::StaticsStub`].
//! - The `.spec` export table: [`SPEC_EXPORTS`].
//!
//! Skipped:
//! - COM plumbing: vtables, `AddRef`/`Release` reference counting (including the static factory's
//!   counter and the `free` on the last release), and the `IInspectable` forwarders.
//! - `CoCreateInstance(CLSID_NetworkListManager)` and the real `INetworkListManager`: the caller
//!   supplies the creation result and the connectivity source through
//!   [`network_information::NetworkListManager`].
//! - `DllCanUnloadNow`, `DllRegisterServer` and `DllUnregisterServer`, which come from winecrt0
//!   and are not in this directory, and the five `@ stub` exports.
//! - TRACE/FIXME logging.
//!
//! Reference quirks that are kept:
//! - Class-name matching uses `wcscmp` on the raw `HSTRING` buffer, so the comparison stops at the
//!   first embedded NUL and is case-sensitive.
//! - `IAgileObject` yields the same pointer as `IConnectionProfile` (the test marks the
//!   expected inequality as `todo_wine`).
//! - Connectivity bits that are neither internet, local-network nor no-traffic bits (for example
//!   only `NLM_CONNECTIVITY_IPV4_SUBNET`) map to `ConstrainedInternetAccess`.
//! - `GetInternetConnectionProfile` returns `S_OK` with no profile when the level is `None`.
//!
//! Divergences from C:
//! - NULL out pointers are not representable, except for the tested `E_POINTER` case of
//!   `GetNetworkConnectivityLevel`, which takes an `Option`. The reference dereferences a NULL out
//!   pointer in the other methods; that crash is not reproduced.
//! - The `E_OUTOFMEMORY` path of the profile allocation is not reproduced.
//! - Class names are `&str` rather than UTF-16 `HSTRING`s; a missing `HSTRING` is the empty string,
//!   as `WindowsGetStringRawBuffer(NULL)` returns `L""`.

pub mod network_information;

pub const MODULE: &str = "windows.networking.connectivity.dll";
pub const IMPORTS: &str = "combase";
pub const EXPORT_DECLARATIONS: usize = 10;
pub const STUB_DECLARATIONS: usize = 5;
pub const BUILD_INPUTS: usize = 3;

/// The entries of `windows.networking.connectivity.spec`, in order, as `(name, is_stub)`.
pub const SPEC_EXPORTS: [(&str, bool); EXPORT_DECLARATIONS] = [
    ("SetHostNameMediaStreamingMode", true),
    ("DllCanUnloadNow", false),
    ("DllGetActivationFactory", false),
    ("DllGetClassObject", false),
    ("DllRegisterServer", false),
    ("DllUnregisterServer", false),
    ("FixDisabledComponentsForTeredo", true),
    ("RefreshTeredoClientState", true),
    ("TeredoExtAcquireTeredoConsumerHandle", true),
    ("TeredoExtReleaseTeredoConsumerHandle", true),
];

/// `HRESULT`, as its 32-bit pattern.
pub type HResult = u32;

pub const S_OK: HResult = 0;
pub const E_NOTIMPL: HResult = 0x8000_4001;
pub const E_NOINTERFACE: HResult = 0x8000_4002;
pub const E_POINTER: HResult = 0x8000_4003;
pub const E_OUTOFMEMORY: HResult = 0x8007_000E;
pub const CLASS_E_CLASSNOTAVAILABLE: HResult = 0x8004_0111;
pub const REGDB_E_CLASSNOTREG: HResult = 0x8004_0154;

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

pub const IID_IUNKNOWN: Guid = Guid::new(
    0x0000_0000,
    0x0000,
    0x0000,
    [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
);
pub const IID_IINSPECTABLE: Guid = Guid::new(
    0xaf86_e2e0,
    0xb12d,
    0x4c6a,
    [0x9c, 0x5a, 0xd7, 0xaa, 0x65, 0x10, 0x1e, 0x90],
);
pub const IID_IAGILEOBJECT: Guid = Guid::new(
    0x94ea_2b94,
    0xe9cc,
    0x49e0,
    [0xc0, 0xff, 0xee, 0x64, 0xca, 0x8f, 0x5b, 0x90],
);
pub const IID_IACTIVATIONFACTORY: Guid = Guid::new(
    0x0000_0035,
    0x0000,
    0x0000,
    [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
);
pub const IID_INETWORKINFORMATIONSTATICS: Guid = Guid::new(
    0x5074_f851,
    0x950d,
    0x4165,
    [0x9c, 0x15, 0x36, 0x56, 0x19, 0x48, 0x1e, 0xea],
);
pub const IID_ICONNECTIONPROFILE: Guid = Guid::new(
    0x71ba_143c,
    0x598e,
    0x49d0,
    [0x84, 0xeb, 0x8f, 0xeb, 0xae, 0xdc, 0xc1, 0x95],
);
pub const IID_ICONNECTIONPROFILE2: Guid = Guid::new(
    0xe204_5145,
    0x4c9f,
    0x400c,
    [0x91, 0x50, 0x7e, 0xc7, 0xd6, 0xe2, 0x88, 0x8a],
);
pub const IID_INETWORKLISTMANAGER: Guid = Guid::new(
    0xdcb0_0000,
    0x570f,
    0x4a9b,
    [0x8d, 0x69, 0x19, 0x9f, 0xdb, 0xa5, 0x72, 0x3b],
);
pub const CLSID_NETWORKLISTMANAGER: Guid = Guid::new(
    0xdcb0_0c01,
    0x570f,
    0x4a9b,
    [0x8d, 0x69, 0x19, 0x9f, 0xdb, 0xa5, 0x72, 0x3b],
);

/// `RuntimeClass_Windows_Networking_Connectivity_NetworkInformation`.
pub const RUNTIME_CLASS_NETWORK_INFORMATION: &str =
    "Windows.Networking.Connectivity.NetworkInformation";

/// `DllGetActivationFactory`: the factory for `class_id`, as the `IActivationFactory` interface.
///
/// The name is compared like `wcscmp` on the raw `HSTRING` buffer: case-sensitive and up to the
/// first NUL.
pub fn get_activation_factory(
    class_id: &str,
) -> Result<network_information::FactoryInterface, HResult> {
    let buffer = class_id.split('\0').next().unwrap_or_default();
    if buffer == RUNTIME_CLASS_NETWORK_INFORMATION {
        // `IActivationFactory_QueryInterface(..., &IID_IActivationFactory, ...)` always succeeds.
        Ok(network_information::FactoryInterface::ActivationFactory)
    } else {
        Err(CLASS_E_CLASSNOTAVAILABLE)
    }
}

/// `DllGetClassObject`: a FIXME stub that fails for every class and interface.
pub fn get_class_object(_clsid: &Guid, _riid: &Guid) -> HResult {
    CLASS_E_CLASSNOTAVAILABLE
}

#[cfg(test)]
mod edge_checks;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.networking.connectivity.dll");
        assert_eq!(IMPORTS, "combase");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (10, 5, 3)
        );
    }
}
