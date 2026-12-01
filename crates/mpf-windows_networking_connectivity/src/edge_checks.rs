//! Expectations from `dlls/windows.networking.connectivity/{main.c,network_information.c}` and
//! `tests/connectivity.c`.

use std::cell::Cell;

use super::network_information::*;
use super::*;

/// `HRESULT_FROM_WIN32(ERROR_UNHANDLED_EXCEPTION)`, the "Internet disconnect after
/// GetInternetConnectionProfile" result accepted by tests/connectivity.c:172.
const HR_DISCONNECT: HResult = 0x8007_023e;

const IID_UNKNOWN_OTHER: Guid = Guid::new(1, 2, 3, [4, 5, 6, 7, 8, 9, 10, 11]);

#[test]
fn spec_exports_match_contract() {
    assert_eq!(SPEC_EXPORTS.len(), EXPORT_DECLARATIONS);
    let stubs = SPEC_EXPORTS.iter().filter(|(_, stub)| *stub).count();
    assert_eq!(stubs, STUB_DECLARATIONS);
    assert_eq!(SPEC_EXPORTS[2], ("DllGetActivationFactory", false));
    assert_eq!(SPEC_EXPORTS[0], ("SetHostNameMediaStreamingMode", true));
}

#[test]
fn activation_factory_lookup() {
    // tests/connectivity.c:67-69: RoGetActivationFactory on the class name succeeds.
    assert_eq!(
        get_activation_factory("Windows.Networking.Connectivity.NetworkInformation"),
        Ok(FactoryInterface::ActivationFactory)
    );
    // main.c:39: wcscmp stops at the first NUL of the HSTRING buffer.
    assert_eq!(
        get_activation_factory("Windows.Networking.Connectivity.NetworkInformation\0junk"),
        Ok(FactoryInterface::ActivationFactory)
    );
    // main.c:42-43: anything else is CLASS_E_CLASSNOTAVAILABLE (case-sensitive, exact).
    for name in [
        "",
        "windows.networking.connectivity.networkinformation",
        "Windows.Networking.Connectivity.NetworkInformation2",
        "Windows.Networking.Connectivity",
        "\0Windows.Networking.Connectivity.NetworkInformation",
    ] {
        assert_eq!(
            get_activation_factory(name),
            Err(CLASS_E_CLASSNOTAVAILABLE),
            "{name:?}"
        );
    }
    assert_ne!(CLASS_E_CLASSNOTAVAILABLE, REGDB_E_CLASSNOTREG);
}

#[test]
fn class_object_is_never_available() {
    // main.c:27-28.
    assert_eq!(
        get_class_object(&CLSID_NETWORKLISTMANAGER, &IID_IUNKNOWN),
        CLASS_E_CLASSNOTAVAILABLE
    );
    assert_eq!(
        get_class_object(&IID_UNKNOWN_OTHER, &IID_IACTIVATIONFACTORY),
        CLASS_E_CLASSNOTAVAILABLE
    );
}

#[test]
fn factory_query_interface_table() {
    // tests/connectivity.c:76-78 (check_interface) and :80-81.
    for iid in [
        IID_IUNKNOWN,
        IID_IINSPECTABLE,
        IID_IAGILEOBJECT,
        IID_IACTIVATIONFACTORY,
    ] {
        assert_eq!(
            factory_query_interface(&iid),
            Ok(FactoryInterface::ActivationFactory)
        );
    }
    assert_eq!(
        factory_query_interface(&IID_INETWORKINFORMATIONSTATICS),
        Ok(FactoryInterface::NetworkInformationStatics)
    );
    // network_information.c:61-63.
    for iid in [
        IID_ICONNECTIONPROFILE,
        IID_ICONNECTIONPROFILE2,
        IID_INETWORKLISTMANAGER,
        IID_UNKNOWN_OTHER,
    ] {
        assert_eq!(factory_query_interface(&iid), Err(E_NOINTERFACE));
    }
}

#[test]
fn connection_profile_query_interface_identity() {
    let qi = |iid: Guid| connection_profile_query_interface(&iid);
    // tests/connectivity.c:120-142: every query succeeds.
    let unknown = qi(IID_IUNKNOWN).unwrap();
    let inspectable = qi(IID_IINSPECTABLE).unwrap();
    let agile = qi(IID_IAGILEOBJECT).unwrap();
    let profile1 = qi(IID_ICONNECTIONPROFILE).unwrap();
    let profile2 = qi(IID_ICONNECTIONPROFILE2).unwrap();
    let connection_profile = ProfileInterface::ConnectionProfile;
    // :144-155.
    assert_ne!(connection_profile, profile2);
    assert_eq!(connection_profile, unknown);
    assert_eq!(connection_profile, inspectable);
    // :148 is todo_wine: Wine hands out the same pointer for IAgileObject.
    assert_eq!(connection_profile, agile);
    assert_eq!(profile2, ProfileInterface::ConnectionProfile2);
    assert_eq!(connection_profile, profile1);
    // network_information.c:157-159.
    for iid in [
        IID_IACTIVATIONFACTORY,
        IID_INETWORKINFORMATIONSTATICS,
        IID_UNKNOWN_OTHER,
    ] {
        assert_eq!(qi(iid), Err(E_NOINTERFACE));
    }
}

#[test]
fn connectivity_level_mapping() {
    use NetworkConnectivityLevel as L;
    // network_information.c:221-228, mirrored by tests/connectivity.c:181-188.
    let cases = [
        (NLM_CONNECTIVITY_DISCONNECTED, L::None),
        (NLM_CONNECTIVITY_IPV4_INTERNET, L::InternetAccess),
        (NLM_CONNECTIVITY_IPV6_INTERNET, L::InternetAccess),
        (
            NLM_CONNECTIVITY_IPV4_INTERNET | NLM_CONNECTIVITY_IPV4_LOCALNETWORK,
            L::InternetAccess,
        ),
        (
            NLM_CONNECTIVITY_IPV6_INTERNET | NLM_CONNECTIVITY_IPV4_NOTRAFFIC,
            L::InternetAccess,
        ),
        (NLM_CONNECTIVITY_IPV4_LOCALNETWORK, L::LocalAccess),
        (NLM_CONNECTIVITY_IPV6_LOCALNETWORK, L::LocalAccess),
        (NLM_CONNECTIVITY_IPV4_NOTRAFFIC, L::LocalAccess),
        (NLM_CONNECTIVITY_IPV6_NOTRAFFIC, L::LocalAccess),
        (
            NLM_CONNECTIVITY_IPV4_SUBNET | NLM_CONNECTIVITY_IPV6_NOTRAFFIC,
            L::LocalAccess,
        ),
        (NLM_CONNECTIVITY_IPV4_SUBNET, L::ConstrainedInternetAccess),
        (NLM_CONNECTIVITY_IPV6_SUBNET, L::ConstrainedInternetAccess),
        (0x8000_0000, L::ConstrainedInternetAccess),
        (0xdead_beef, L::InternetAccess),
        (u32::MAX, L::InternetAccess),
    ];
    for (connectivity, level) in cases {
        assert_eq!(connectivity_level(connectivity), level, "{connectivity:#x}");
    }
    // windows.networking.connectivity.idl enum values.
    assert_eq!(
        [
            L::None as i32,
            L::LocalAccess as i32,
            L::ConstrainedInternetAccess as i32,
            L::InternetAccess as i32
        ],
        [0, 1, 2, 3]
    );
}

#[test]
fn get_network_connectivity_level_checks_pointer_first() {
    let calls = Cell::new(0u32);
    let source = || {
        calls.set(calls.get() + 1);
        Ok(NLM_CONNECTIVITY_IPV4_INTERNET)
    };
    let profile = ConnectionProfile::new(source);
    // tests/connectivity.c:168-169; network_information.c:218 runs before GetConnectivity.
    assert_eq!(profile.get_network_connectivity_level(None), E_POINTER);
    assert_eq!(calls.get(), 0);

    let mut level = NetworkConnectivityLevel::None;
    assert_eq!(
        profile.get_network_connectivity_level(Some(&mut level)),
        S_OK
    );
    assert_eq!(level, NetworkConnectivityLevel::InternetAccess);
    assert_eq!(calls.get(), 1);
    assert_eq!((profile.network_list_manager())(), Ok(0x40));
    assert_eq!(calls.get(), 2);
}

#[test]
fn get_network_connectivity_level_propagates_failure() {
    // network_information.c:219; tests/connectivity.c:172 accepts 0x8007023e.
    let profile = ConnectionProfile::new(|| Err(HR_DISCONNECT));
    let mut level = NetworkConnectivityLevel::LocalAccess;
    assert_eq!(
        profile.get_network_connectivity_level(Some(&mut level)),
        HR_DISCONNECT
    );
    assert_eq!(level, NetworkConnectivityLevel::LocalAccess);
    assert_eq!(profile.network_connectivity_level(), Err(HR_DISCONNECT));
}

#[test]
fn profile2_flags_and_stubs() {
    let calls = Cell::new(0);
    let profile = ConnectionProfile::new(|| {
        calls.set(calls.get() + 1);
        Ok(NLM_CONNECTIVITY_IPV6_INTERNET)
    });
    assert_eq!(
        profile.network_connectivity_level(),
        Ok(NetworkConnectivityLevel::InternetAccess)
    );
    // network_information.c:338-350: *value = 0, S_OK.
    assert!(!profile.is_wwan_connection_profile());
    assert!(!profile.is_wlan_connection_profile());
    assert_eq!(calls.get(), 1); // The flag stubs do not query the list manager.
                                // Every remaining IConnectionProfile/IConnectionProfile2 method is an E_NOTIMPL stub.
    assert_eq!(ProfileStub::ALL.len(), 18);
    for stub in ProfileStub::ALL {
        assert_eq!(stub.hresult(), E_NOTIMPL, "{stub:?}");
    }
}

#[test]
fn statics_stubs_and_events() {
    for stub in StaticsStub::ALL {
        assert_eq!(stub.hresult(), E_NOTIMPL, "{stub:?}");
    }
    // network_information.c:26 and :491.
    let cookie = add_network_status_changed();
    assert_eq!(cookie, DUMMY_COOKIE);
    assert_eq!(cookie.value, 0xdead_beef);
    assert_eq!(add_network_status_changed(), cookie);
    // network_information.c:495-498.
    assert_eq!(remove_network_status_changed(cookie), S_OK);
    assert_eq!(
        remove_network_status_changed(EventRegistrationToken { value: -1 }),
        S_OK
    );
}

#[test]
fn internet_connection_profile_results() {
    type Source = fn() -> Result<u32, HResult>;

    // network_information.c:437: CoCreateInstance failure is returned.
    let created: Result<Source, HResult> = Err(REGDB_E_CLASSNOTREG);
    assert_eq!(
        get_internet_connection_profile(created).err(),
        Some(REGDB_E_CLASSNOTREG)
    );

    // :450-454: a GetConnectivity failure is returned.
    let failing: Source = || Err(HR_DISCONNECT);
    assert_eq!(
        get_internet_connection_profile(Ok(failing)).err(),
        Some(HR_DISCONNECT)
    );

    // :450-454 and tests/connectivity.c:99-101: disconnected gives S_OK and no profile.
    let disconnected: Source = || Ok(NLM_CONNECTIVITY_DISCONNECTED);
    assert_eq!(
        get_internet_connection_profile(Ok(disconnected)).map(|p| p.is_some()),
        Ok(false)
    );

    let connected: Source = || Ok(NLM_CONNECTIVITY_IPV4_INTERNET);
    assert!(get_internet_connection_profile(Ok(connected))
        .unwrap()
        .is_some());

    // :457-459: any other level gives a profile with S_OK.
    for connectivity in [
        NLM_CONNECTIVITY_IPV4_INTERNET,
        NLM_CONNECTIVITY_IPV6_LOCALNETWORK,
        NLM_CONNECTIVITY_IPV4_SUBNET,
    ] {
        let calls = Cell::new(0u32);
        let source = || {
            calls.set(calls.get() + 1);
            Ok(connectivity)
        };
        let profile = get_internet_connection_profile(Ok(source))
            .unwrap()
            .unwrap();
        assert_eq!(calls.get(), 1);
        assert_eq!(
            profile.network_connectivity_level(),
            Ok(connectivity_level(connectivity))
        );
    }
}

#[test]
fn profile_observes_connectivity_changes() {
    // network_information.c:219 queries the retained manager on each call; there is no cache.
    // tests/connectivity.c:172 explicitly permits a later disconnect failure.
    let state = Cell::new(Ok(NLM_CONNECTIVITY_IPV4_INTERNET));
    let profile = get_internet_connection_profile(Ok(|| state.get()))
        .unwrap()
        .unwrap();
    for (flags, expected) in [
        (0x40, NetworkConnectivityLevel::InternetAccess),
        (0x20, NetworkConnectivityLevel::LocalAccess),
        (0x10, NetworkConnectivityLevel::ConstrainedInternetAccess),
        (0, NetworkConnectivityLevel::None),
    ] {
        state.set(Ok(flags));
        assert_eq!(profile.network_connectivity_level(), Ok(expected));
    }
    state.set(Err(HR_DISCONNECT));
    assert_eq!(profile.network_connectivity_level(), Err(HR_DISCONNECT));
    state.set(Ok(0x400));
    assert_eq!(
        profile.network_connectivity_level(),
        Ok(NetworkConnectivityLevel::InternetAccess)
    );
}

#[test]
fn debug_and_clone_impls() {
    let profile = ConnectionProfile::new(1u8);
    let copy = profile.clone();
    assert_eq!(profile, copy);
    assert!(format!("{copy:?}").contains("network_list_manager"));
    // Exercise Guid::new at runtime; IID constants alone are const-evaluated.
    let runtime_guid = Guid::new(1, 2, 3, [4, 5, 6, 7, 8, 9, 10, 11]);
    assert_eq!(runtime_guid, IID_UNKNOWN_OTHER);
    assert!(format!("{:?}", IID_IUNKNOWN).contains("data1"));
    assert_eq!(
        format!("{:?}", FactoryInterface::NetworkInformationStatics),
        "NetworkInformationStatics"
    );
    assert_eq!(
        format!("{:?}", ProfileInterface::ConnectionProfile2),
        "ConnectionProfile2"
    );
    assert_eq!(
        format!("{:?}", NetworkConnectivityLevel::LocalAccess),
        "LocalAccess"
    );
    assert_eq!(format!("{:?}", StaticsStub::GetHostNames), "GetHostNames");
    assert!(format!("{DUMMY_COOKIE:?}").contains("3735928559"));
}
