use mpf_windows_devices_enumeration::access::{
    AccessInterface, AccessStaticsInterface, DeviceAccessInformationStatics, DeviceAccessStatus,
    ACCESS_CHANGED_DUMMY_TOKEN, DEVICE_ACCESS_INFORMATION_CLASS_NAME,
};
use mpf_windows_devices_enumeration::{InterfaceId, E_NOINTERFACE, E_NOTIMPL, S_OK};

#[test]
fn access_object_reports_default_status_interfaces_and_event_contract() {
    let object = DeviceAccessInformationStatics.create_from_id("device-id");

    for iid in [
        InterfaceId::IUnknown,
        InterfaceId::IInspectable,
        InterfaceId::AgileObject,
        InterfaceId::DeviceAccessInformation,
    ] {
        assert_eq!(
            object.query_interface(iid),
            Ok(AccessInterface::DeviceAccessInformation)
        );
    }
    assert_eq!(
        object.query_interface(InterfaceId::DeviceWatcher),
        Err(E_NOINTERFACE)
    );
    assert_eq!(object.current_status(), DeviceAccessStatus::Allowed);
    assert_eq!(object.add_access_changed(), ACCESS_CHANGED_DUMMY_TOKEN);
    assert_eq!(
        object.remove_access_changed(ACCESS_CHANGED_DUMMY_TOKEN),
        S_OK
    );
    assert_eq!(object.remove_access_changed(-17), S_OK);
    assert_eq!(object.get_iids(), E_NOTIMPL);
    assert_eq!(object.get_trust_level(), E_NOTIMPL);
    assert_eq!(
        String::from_utf16_lossy(&object.get_runtime_class_name()),
        format!("{DEVICE_ACCESS_INFORMATION_CLASS_NAME}\0")
    );
}

#[test]
fn access_statics_expose_only_their_supported_interfaces_and_creation_paths() {
    let statics = DeviceAccessInformationStatics;
    assert_eq!(
        statics.query_interface(InterfaceId::IUnknown),
        Ok(AccessStaticsInterface::ActivationFactory)
    );
    assert_eq!(
        statics.query_interface(InterfaceId::ActivationFactory),
        Ok(AccessStaticsInterface::ActivationFactory)
    );
    assert_eq!(
        statics.query_interface(InterfaceId::DeviceAccessInformationStatics),
        Ok(AccessStaticsInterface::DeviceAccessInformationStatics)
    );
    assert_eq!(
        statics.query_interface(InterfaceId::DeviceInformationStatics),
        Err(E_NOINTERFACE)
    );

    for object in [
        statics.create_from_id(""),
        statics.create_from_device_class_id(0),
        statics.create_from_device_class(u32::MAX),
    ] {
        assert_eq!(object.current_status(), DeviceAccessStatus::Allowed);
    }
    assert_eq!(statics.activate_instance(), E_NOTIMPL);
    assert_eq!(statics.get_iids(), E_NOTIMPL);
    assert_eq!(statics.get_trust_level(), E_NOTIMPL);
    assert_eq!(statics.get_runtime_class_name(), E_NOTIMPL);
}
