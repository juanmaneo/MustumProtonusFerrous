use mpf_windows_devices_enumeration::factory::{
    activation_factory_get_iids, get_activation_factory, property_description, ActivationFactory,
    DeviceInformationStatics, StaticsInterface, DEVICE_INFORMATION_CLASS_NAME,
};
use mpf_windows_devices_enumeration::watcher::{DeviceInformationKind, DeviceObjectType};
use mpf_windows_devices_enumeration::{
    InterfaceId, CLASS_E_CLASSNOTAVAILABLE, E_INVALIDARG, E_NOTIMPL, TYPE_E_ELEMENTNOTFOUND,
};

const GUID: &str = "{00112233-4455-6677-8899-aabbccddeeff}";

#[test]
fn public_factory_dispatch_and_interface_queries_are_exact() {
    let device = get_activation_factory(DEVICE_INFORMATION_CLASS_NAME).unwrap();
    assert_eq!(
        device,
        ActivationFactory::DeviceInformation(DeviceInformationStatics)
    );
    for iid in [
        InterfaceId::IUnknown,
        InterfaceId::IInspectable,
        InterfaceId::AgileObject,
        InterfaceId::ActivationFactory,
    ] {
        assert_eq!(
            device.query_interface(iid),
            Ok(StaticsInterface::ActivationFactory)
        );
    }
    assert_eq!(
        device.query_interface(InterfaceId::DeviceInformationStatics),
        Ok(StaticsInterface::DeviceInformationStatics)
    );
    assert_eq!(
        device.query_interface(InterfaceId::DeviceInformationStatics2),
        Ok(StaticsInterface::DeviceInformationStatics2)
    );
    assert_eq!(
        device.query_interface(InterfaceId::DeviceAccessInformationStatics),
        Err(mpf_windows_devices_enumeration::E_NOINTERFACE)
    );

    let access = get_activation_factory(
        mpf_windows_devices_enumeration::access::DEVICE_ACCESS_INFORMATION_CLASS_NAME,
    )
    .unwrap();
    assert_eq!(
        access.query_interface(InterfaceId::DeviceAccessInformationStatics),
        Ok(StaticsInterface::DeviceAccessInformationStatics)
    );
    assert_eq!(
        access.query_interface(InterfaceId::ActivationFactory),
        Ok(StaticsInterface::ActivationFactory)
    );
    assert_eq!(
        get_activation_factory("windows.devices.enumeration.DeviceInformation"),
        Err(CLASS_E_CLASSNOTAVAILABLE)
    );
    assert_eq!(activation_factory_get_iids(), E_NOTIMPL);
}

#[test]
fn public_watcher_factories_preserve_filter_properties_and_whitespace_rules() {
    let statics = DeviceInformationStatics;
    assert_eq!(
        property_description("System.Devices.DeviceInstanceId")
            .unwrap()
            .name,
        "System.Devices.DeviceInstanceId"
    );
    assert_eq!(property_description("missing"), Err(TYPE_E_ELEMENTNOTFOUND));

    let direct = statics.create_watcher().unwrap();
    assert_eq!(direct.query().kind, DeviceInformationKind::DeviceInterface);
    assert_eq!(
        direct.query().object_type,
        DeviceObjectType::DeviceInterfaceDisplay
    );
    assert!(!direct.query().all_whitespace);

    let whitespace = statics.create_watcher_with_filter(" \t\n").unwrap();
    assert!(whitespace.query().all_whitespace);
    assert!(whitespace.query().filters.is_empty());
    assert_eq!(
        statics
            .create_watcher_with_filter("System.ItemNameDisplay:=\"x\"")
            .unwrap()
            .query()
            .filters
            .len(),
        1
    );
    assert_eq!(
        statics
            .create_watcher_with_filter("System.ItemNameDisplay:")
            .err(),
        Some(E_INVALIDARG)
    );

    let properties = [
        "System.Devices.ModelName".to_owned(),
        "System.Devices.ModelName".to_owned(),
        format!("{GUID},9"),
        format!("{GUID}:9"),
    ];
    let configured = statics
        .create_watcher_with_filter_and_properties("", &properties)
        .unwrap();
    assert_eq!(configured.query().property_keys.len(), 4);
    assert_eq!(configured.query().property_keys[3].pid, 9);
    assert_eq!(
        statics
            .create_watcher_with_kind_and_properties("", &[], DeviceInformationKind::Device)
            .err(),
        Some(E_NOTIMPL)
    );
}

#[test]
fn public_find_all_checks_properties_before_filter_and_keeps_duplicate_keys_unique() {
    let statics = DeviceInformationStatics;
    let (request, completion) = statics
        .find_all_async(
            "",
            &[
                "System.Devices.ModelName".to_owned(),
                "System.Devices.ModelName".to_owned(),
                format!("{GUID},9"),
            ],
        )
        .unwrap();
    assert_eq!(
        completion,
        mpf_windows_devices_enumeration::async_info::Completion::Pending
    );
    assert_eq!(request.property_keys.len(), 4);
    assert!(request.filters.is_empty());

    assert_eq!(
        statics
            .find_all_async("bad query", &["missing".to_owned()])
            .err(),
        Some(TYPE_E_ELEMENTNOTFOUND),
        "additional-property resolution happens before AQS parsing"
    );
    for invalid_key in [
        "{00112233-4455-6677-8899-aabbccddeeff".to_owned(),
        format!("{GUID}9"),
        format!("{GUID},"),
        format!("{GUID}:4294967296"),
    ] {
        assert_eq!(
            statics
                .create_watcher_with_filter_and_properties("", std::slice::from_ref(&invalid_key))
                .err(),
            Some(E_INVALIDARG),
            "invalid property key {invalid_key:?} should fail"
        );
    }
}
