//! Port of `network_information.c`: the `NetworkInformation` statics and the
//! `ConnectionProfile` returned by `GetInternetConnectionProfile`.

use crate::{
    Guid, HResult, E_NOINTERFACE, E_NOTIMPL, E_POINTER, IID_IACTIVATIONFACTORY, IID_IAGILEOBJECT,
    IID_ICONNECTIONPROFILE, IID_ICONNECTIONPROFILE2, IID_IINSPECTABLE,
    IID_INETWORKINFORMATIONSTATICS, IID_IUNKNOWN, S_OK,
};

/// `NLM_CONNECTIVITY` flags from `netlistmgr.idl`.
pub const NLM_CONNECTIVITY_DISCONNECTED: u32 = 0x0000;
pub const NLM_CONNECTIVITY_IPV4_NOTRAFFIC: u32 = 0x0001;
pub const NLM_CONNECTIVITY_IPV6_NOTRAFFIC: u32 = 0x0002;
pub const NLM_CONNECTIVITY_IPV4_SUBNET: u32 = 0x0010;
pub const NLM_CONNECTIVITY_IPV4_LOCALNETWORK: u32 = 0x0020;
pub const NLM_CONNECTIVITY_IPV4_INTERNET: u32 = 0x0040;
pub const NLM_CONNECTIVITY_IPV6_SUBNET: u32 = 0x0100;
pub const NLM_CONNECTIVITY_IPV6_LOCALNETWORK: u32 = 0x0200;
pub const NLM_CONNECTIVITY_IPV6_INTERNET: u32 = 0x0400;

/// `Windows.Networking.Connectivity.NetworkConnectivityLevel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum NetworkConnectivityLevel {
    None = 0,
    LocalAccess = 1,
    ConstrainedInternetAccess = 2,
    InternetAccess = 3,
}

/// The mapping in `connection_profile_GetNetworkConnectivityLevel`.
pub fn connectivity_level(connectivity: u32) -> NetworkConnectivityLevel {
    if connectivity == NLM_CONNECTIVITY_DISCONNECTED {
        NetworkConnectivityLevel::None
    } else if connectivity & (NLM_CONNECTIVITY_IPV4_INTERNET | NLM_CONNECTIVITY_IPV6_INTERNET) != 0
    {
        NetworkConnectivityLevel::InternetAccess
    } else if connectivity
        & (NLM_CONNECTIVITY_IPV4_LOCALNETWORK
            | NLM_CONNECTIVITY_IPV6_LOCALNETWORK
            | NLM_CONNECTIVITY_IPV4_NOTRAFFIC
            | NLM_CONNECTIVITY_IPV6_NOTRAFFIC)
        != 0
    {
        NetworkConnectivityLevel::LocalAccess
    } else {
        NetworkConnectivityLevel::ConstrainedInternetAccess
    }
}

/// The interface pointer handed out by the `NetworkInformation` factory object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FactoryInterface {
    /// `&impl->IActivationFactory_iface`.
    ActivationFactory,
    /// `&impl->INetworkInformationStatics_iface`.
    NetworkInformationStatics,
}

/// `factory_QueryInterface`, which `network_information_statics_QueryInterface` forwards to.
pub fn factory_query_interface(iid: &Guid) -> Result<FactoryInterface, HResult> {
    if [
        IID_IUNKNOWN,
        IID_IINSPECTABLE,
        IID_IAGILEOBJECT,
        IID_IACTIVATIONFACTORY,
    ]
    .contains(iid)
    {
        Ok(FactoryInterface::ActivationFactory)
    } else if *iid == IID_INETWORKINFORMATIONSTATICS {
        Ok(FactoryInterface::NetworkInformationStatics)
    } else {
        Err(E_NOINTERFACE)
    }
}

/// The interface pointer handed out by a `connection_profile` object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileInterface {
    /// `&impl->IConnectionProfile_iface`.
    ConnectionProfile,
    /// `&impl->IConnectionProfile2_iface`.
    ConnectionProfile2,
}

/// `connection_profile_QueryInterface`, which `connection_profile2_QueryInterface` forwards to.
pub fn connection_profile_query_interface(iid: &Guid) -> Result<ProfileInterface, HResult> {
    if [
        IID_IUNKNOWN,
        IID_IINSPECTABLE,
        IID_IAGILEOBJECT,
        IID_ICONNECTIONPROFILE,
    ]
    .contains(iid)
    {
        Ok(ProfileInterface::ConnectionProfile)
    } else if *iid == IID_ICONNECTIONPROFILE2 {
        Ok(ProfileInterface::ConnectionProfile2)
    } else {
        Err(E_NOINTERFACE)
    }
}

/// The part of `INetworkListManager` used by the reference: `GetConnectivity`.
pub trait NetworkListManager {
    /// The `NLM_CONNECTIVITY` flags, or the failure `HRESULT`.
    fn get_connectivity(&self) -> Result<u32, HResult>;
}

impl<F: Fn() -> Result<u32, HResult>> NetworkListManager for F {
    fn get_connectivity(&self) -> Result<u32, HResult> {
        self()
    }
}

/// `struct connection_profile`, holding its `INetworkListManager`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionProfile<M> {
    network_list_manager: M,
}

impl<M> ConnectionProfile<M> {
    pub fn new(network_list_manager: M) -> Self {
        Self {
            network_list_manager,
        }
    }

    pub fn network_list_manager(&self) -> &M {
        &self.network_list_manager
    }
}

impl<M: NetworkListManager> ConnectionProfile<M> {
    /// `GetNetworkConnectivityLevel` with a valid out pointer.
    pub fn network_connectivity_level(&self) -> Result<NetworkConnectivityLevel, HResult> {
        self.network_list_manager
            .get_connectivity()
            .map(connectivity_level)
    }

    /// `connection_profile_GetNetworkConnectivityLevel`: `E_POINTER` for a NULL `value` (checked
    /// before the list manager is queried), the `GetConnectivity` failure, or `S_OK`. `value` is
    /// left untouched on failure.
    pub fn get_network_connectivity_level(
        &self,
        value: Option<&mut NetworkConnectivityLevel>,
    ) -> HResult {
        let Some(value) = value else {
            return E_POINTER;
        };
        match self.network_connectivity_level() {
            Ok(level) => {
                *value = level;
                S_OK
            }
            Err(hr) => hr,
        }
    }

    /// `connection_profile2_get_IsWwanConnectionProfile`: always `FALSE` with `S_OK`.
    pub fn is_wwan_connection_profile(&self) -> bool {
        false
    }

    /// `connection_profile2_get_IsWlanConnectionProfile`: always `FALSE` with `S_OK`.
    pub fn is_wlan_connection_profile(&self) -> bool {
        false
    }
}

/// The `IConnectionProfile`/`IConnectionProfile2` methods that are `E_NOTIMPL` stubs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileStub {
    GetIids,
    GetRuntimeClassName,
    GetTrustLevel,
    ProfileName,
    GetNetworkNames,
    GetConnectionCost,
    GetDataPlanStatus,
    NetworkAdapter,
    GetLocalUsage,
    GetLocalUsagePerRoamingStates,
    NetworkSecuritySettings,
    WwanConnectionProfileDetails,
    WlanConnectionProfileDetails,
    ServiceProviderGuid,
    GetSignalBars,
    GetDomainConnectivityLevel,
    GetNetworkUsageAsync,
    GetConnectivityIntervalsAsync,
}

impl ProfileStub {
    pub const ALL: [ProfileStub; 18] = [
        ProfileStub::GetIids,
        ProfileStub::GetRuntimeClassName,
        ProfileStub::GetTrustLevel,
        ProfileStub::ProfileName,
        ProfileStub::GetNetworkNames,
        ProfileStub::GetConnectionCost,
        ProfileStub::GetDataPlanStatus,
        ProfileStub::NetworkAdapter,
        ProfileStub::GetLocalUsage,
        ProfileStub::GetLocalUsagePerRoamingStates,
        ProfileStub::NetworkSecuritySettings,
        ProfileStub::WwanConnectionProfileDetails,
        ProfileStub::WlanConnectionProfileDetails,
        ProfileStub::ServiceProviderGuid,
        ProfileStub::GetSignalBars,
        ProfileStub::GetDomainConnectivityLevel,
        ProfileStub::GetNetworkUsageAsync,
        ProfileStub::GetConnectivityIntervalsAsync,
    ];

    /// The `HRESULT` returned by the stub.
    pub const fn hresult(self) -> HResult {
        E_NOTIMPL
    }
}

/// The factory and `INetworkInformationStatics` methods that are `E_NOTIMPL` stubs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaticsStub {
    GetIids,
    GetRuntimeClassName,
    GetTrustLevel,
    ActivateInstance,
    GetConnectionProfiles,
    GetLanIdentifiers,
    GetHostNames,
    GetProxyConfigurationAsync,
    GetSortedEndpointPairs,
}

impl StaticsStub {
    pub const ALL: [StaticsStub; 9] = [
        StaticsStub::GetIids,
        StaticsStub::GetRuntimeClassName,
        StaticsStub::GetTrustLevel,
        StaticsStub::ActivateInstance,
        StaticsStub::GetConnectionProfiles,
        StaticsStub::GetLanIdentifiers,
        StaticsStub::GetHostNames,
        StaticsStub::GetProxyConfigurationAsync,
        StaticsStub::GetSortedEndpointPairs,
    ];

    /// The `HRESULT` returned by the stub.
    pub const fn hresult(self) -> HResult {
        E_NOTIMPL
    }
}

/// `EventRegistrationToken`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventRegistrationToken {
    pub value: i64,
}

/// `dummy_cookie`, handed out by every `add_NetworkStatusChanged`.
pub const DUMMY_COOKIE: EventRegistrationToken = EventRegistrationToken { value: 0xdead_beef };

/// `network_information_statics_add_NetworkStatusChanged`: `S_OK` with [`DUMMY_COOKIE`].
pub fn add_network_status_changed() -> EventRegistrationToken {
    DUMMY_COOKIE
}

/// `network_information_statics_remove_NetworkStatusChanged`: `S_OK` for any cookie.
pub fn remove_network_status_changed(_cookie: EventRegistrationToken) -> HResult {
    S_OK
}

/// `network_information_statics_GetInternetConnectionProfile`.
///
/// `list_manager` is the result of `CoCreateInstance(CLSID_NetworkListManager)`; its failure is
/// returned as is. A failure of `GetNetworkConnectivityLevel` is returned as is. A level of
/// `None` gives `Ok(None)`: the reference returns `S_OK` with a NULL profile.
pub fn get_internet_connection_profile<M: NetworkListManager>(
    list_manager: Result<M, HResult>,
) -> Result<Option<ConnectionProfile<M>>, HResult> {
    let profile = ConnectionProfile::new(list_manager?);
    match profile.network_connectivity_level()? {
        NetworkConnectivityLevel::None => Ok(None),
        _ => Ok(Some(profile)),
    }
}
