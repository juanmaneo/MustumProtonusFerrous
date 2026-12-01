use super::{
    get_activation_factory, get_class_object, is_hostname_class_id, ActivationFactory,
    FactoryInterface, Guid, HostName, HostNameType, CLASS_E_CLASSNOTAVAILABLE, EXPORT_DECLARATIONS,
    E_INVALIDARG, E_NOINTERFACE, E_NOTIMPL, E_POINTER, IID_IACTIVATIONFACTORY, IID_IAGILEOBJECT,
    IID_IHOSTNAME, IID_IHOSTNAMEFACTORY, IID_IINSPECTABLE, IID_IUNKNOWN, PRIVATE_EXPORTS,
    RUNTIME_CLASS_HOSTNAME, STUB_DECLARATIONS, STUB_EXPORTS, S_OK,
};

fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn host_name(name: &str) -> HostName {
    ActivationFactory.create(&w(name)).unwrap()
}

/// An IID neither object implements (`IID_IHostNameStatics`, windows.networking.idl).
const IID_IHOSTNAMESTATICS: Guid = Guid::new(
    0xf68c_d4bf,
    0xa388,
    0x4e8b,
    [0x91, 0xea, 0x54, 0xdd, 0x6d, 0xd9, 0x01, 0xc0],
);

#[test]
fn hresult_and_iid_values() {
    assert_eq!(
        (S_OK, E_NOTIMPL, E_NOINTERFACE, E_POINTER, E_INVALIDARG),
        (0, 0x8000_4001, 0x8000_4002, 0x8000_4003, 0x8007_0057)
    );
    assert_eq!(super::E_OUTOFMEMORY, 0x8007_000E);
    assert_eq!(CLASS_E_CLASSNOTAVAILABLE, 0x8004_0111);
    assert_eq!(IID_IUNKNOWN.data4, [0xc0, 0, 0, 0, 0, 0, 0, 0x46]);
    assert_eq!(IID_IACTIVATIONFACTORY.data1, 0x35);
    assert_eq!(IID_IINSPECTABLE.data1, 0xaf86_e2e0);
    assert_eq!(IID_IAGILEOBJECT.data3, 0x49e0);
    assert_eq!(IID_IHOSTNAMEFACTORY.data2, 0x712f);
    assert_eq!(IID_IHOSTNAME.data4[7], 0xcb);
    assert_ne!(IID_IHOSTNAME, IID_IHOSTNAMEFACTORY);
    let data1 = std::hint::black_box(0x35);
    assert_eq!(
        Guid::new(data1, 0, 0, [0xc0, 0, 0, 0, 0, 0, 0, 0x46]),
        IID_IACTIVATIONFACTORY
    );
}

#[test]
fn spec_exports() {
    // windows.networking.hostname.spec: six `@ stub` and six `-private` exports.
    assert_eq!(STUB_EXPORTS.len(), STUB_DECLARATIONS);
    assert_eq!(
        STUB_EXPORTS.len() + PRIVATE_EXPORTS.len(),
        EXPORT_DECLARATIONS
    );
    assert!(STUB_EXPORTS.contains(&"CreateHostNameFromString"));
    assert!(PRIVATE_EXPORTS.contains(&"DllGetActivationFactory"));
}

#[test]
fn host_name_type_values() {
    // windows.networking.idl: enum HostNameType.
    assert_eq!(HostNameType::DomainName as i32, 0);
    assert_eq!(HostNameType::Ipv4 as i32, 1);
    assert_eq!(HostNameType::Ipv6 as i32, 2);
    assert_eq!(HostNameType::Bluetooth as i32, 3);
}

#[test]
fn activation_factory_lookup() {
    // tests/hostname.c: RoGetActivationFactory(L"Windows.Networking.HostName") is S_OK.
    assert_eq!(
        get_activation_factory(&w(RUNTIME_CLASS_HOSTNAME)),
        Ok(ActivationFactory)
    );
    // main.c: anything else is CLASS_E_CLASSNOTAVAILABLE, including the NULL (empty) HSTRING.
    for class_id in [
        "",
        "Windows.Networking.Hostname",
        "Windows.Networking.HostNam",
        "Windows.Networking.HostNames",
        "Windows.Networking.Connectivity.NetworkInformation",
    ] {
        assert_eq!(
            get_activation_factory(&w(class_id)),
            Err(CLASS_E_CLASSNOTAVAILABLE),
            "{class_id:?}"
        );
    }
    // main.c uses wcscmp, which stops at the first embedded NUL.
    assert!(is_hostname_class_id(&w(
        "Windows.Networking.HostName\0junk"
    )));
    assert!(!is_hostname_class_id(&w("\0Windows.Networking.HostName")));
    // DllGetClassObject is a stub.
    assert_eq!(
        get_class_object(&IID_IUNKNOWN, &IID_IUNKNOWN),
        CLASS_E_CLASSNOTAVAILABLE
    );
}

#[test]
fn factory_query_interface() {
    let factory = ActivationFactory;
    // tests/hostname.c: check_interface on IUnknown, IInspectable, IAgileObject, and the
    // IHostNameFactory query.
    for iid in [
        IID_IUNKNOWN,
        IID_IINSPECTABLE,
        IID_IAGILEOBJECT,
        IID_IACTIVATIONFACTORY,
    ] {
        assert_eq!(
            factory.query_interface(&iid),
            Ok(FactoryInterface::ActivationFactory)
        );
    }
    assert_eq!(
        factory.query_interface(&IID_IHOSTNAMEFACTORY),
        Ok(FactoryInterface::HostNameFactory)
    );
    assert_eq!(factory.query_interface(&IID_IHOSTNAME), Err(E_NOINTERFACE));
    assert_eq!(
        factory.query_interface(&IID_IHOSTNAMESTATICS),
        Err(E_NOINTERFACE)
    );
}

#[test]
fn factory_stubs() {
    let factory = ActivationFactory;
    assert_eq!(factory.get_iids(), E_NOTIMPL);
    assert_eq!(factory.get_runtime_class_name(), E_NOTIMPL);
    assert_eq!(factory.get_trust_level(), E_NOTIMPL);
    assert_eq!(factory.activate_instance(), E_NOTIMPL);
}

#[test]
fn create_host_name_argument_order() {
    let factory = ActivationFactory;
    let ip = w("192.168.0.0");
    let mut out = None;
    // tests/hostname.c: CreateHostName(NULL, &hostname) is E_INVALIDARG.
    assert_eq!(factory.create_host_name(&[], Some(&mut out)), E_INVALIDARG);
    assert_eq!(out, None);
    // tests/hostname.c: CreateHostName(str, NULL) and (NULL, NULL) are E_POINTER.
    assert_eq!(factory.create_host_name(&ip, None), E_POINTER);
    assert_eq!(factory.create_host_name(&[], None), E_POINTER);
    // tests/hostname.c: CreateHostName(str, &hostname) is S_OK with a non-NULL hostname.
    assert_eq!(factory.create_host_name(&ip, Some(&mut out)), S_OK);
    assert_eq!(out.as_ref().map(HostName::raw_name), Some(ip.as_slice()));
    assert_eq!(factory.create(&[]), Err(E_INVALIDARG));
}

#[test]
fn create_host_name_failure_keeps_out_value() {
    let factory = ActivationFactory;
    let mut out = Some(host_name("old"));
    assert_eq!(factory.create_host_name(&[], Some(&mut out)), E_INVALIDARG);
    assert_eq!(out, Some(host_name("old")));
    assert_eq!(factory.create_host_name(&w("new"), Some(&mut out)), S_OK);
    assert_eq!(out, Some(host_name("new")));
}

#[test]
fn host_name_query_interface() {
    let name = host_name("192.168.0.0");
    // tests/hostname.c: check_interface on IUnknown, IInspectable, IAgileObject, IHostName.
    for iid in [
        IID_IUNKNOWN,
        IID_IINSPECTABLE,
        IID_IAGILEOBJECT,
        IID_IHOSTNAME,
    ] {
        assert_eq!(name.query_interface(&iid), S_OK);
    }
    assert_eq!(name.query_interface(&IID_IACTIVATIONFACTORY), E_NOINTERFACE);
    assert_eq!(name.query_interface(&IID_IHOSTNAMEFACTORY), E_NOINTERFACE);
}

#[test]
fn raw_name() {
    let ip = w("192.168.0.0");
    let name = host_name("192.168.0.0");
    // tests/hostname.c: get_RawName(NULL) is E_INVALIDARG.
    assert_eq!(name.get_raw_name(None), E_INVALIDARG);
    // tests/hostname.c: get_RawName gives S_OK and an ordinal-equal copy.
    let mut raw = w("previous");
    assert_eq!(name.get_raw_name(Some(&mut raw)), S_OK);
    assert_eq!(raw, ip);
    assert_eq!(name.raw_name(), ip.as_slice());
}

#[test]
fn raw_name_is_stored_verbatim() {
    // WindowsDuplicateString copies the code units, including embedded NULs and lone
    // surrogates; no parsing or normalization happens.
    let units = [0x20, 0, 0xd800, 0x41];
    let name = ActivationFactory.create(&units).unwrap();
    let mut raw = Vec::new();
    assert_eq!(name.get_raw_name(Some(&mut raw)), S_OK);
    assert_eq!(raw, units);
    assert_eq!(host_name(" Example.COM ").raw_name(), w(" Example.COM "));
}

#[test]
fn host_name_stubs() {
    let name = host_name("localhost");
    let other = host_name("localhost");
    assert_eq!(name.get_iids(), E_NOTIMPL);
    assert_eq!(name.get_runtime_class_name(), E_NOTIMPL);
    assert_eq!(name.get_trust_level(), E_NOTIMPL);
    assert_eq!(name.get_ip_information(), E_NOTIMPL);
    assert_eq!(name.get_display_name(), E_NOTIMPL);
    assert_eq!(name.get_canonical_name(), E_NOTIMPL);
    assert_eq!(name.get_type(), E_NOTIMPL);
    // hostname.c: IsEqual is a stub even for identical names.
    assert_eq!(name.is_equal(&other), E_NOTIMPL);
}
