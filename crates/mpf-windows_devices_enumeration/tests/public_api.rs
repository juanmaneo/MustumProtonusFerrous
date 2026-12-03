use mpf_windows_devices_enumeration::access::{
    AccessInterface, DeviceAccessInformationStatics, DeviceAccessStatus,
    DEVICE_ACCESS_INFORMATION_CLASS_NAME,
};
use mpf_windows_devices_enumeration::async_info::{
    AsyncAction, AsyncInterface, AsyncStatus, CallbackResult, Completion, Invoke, STATUS_PENDING,
};
use mpf_windows_devices_enumeration::factory::{
    activation_factory_get_iids, property_description, DeviceInformationStatics,
    DEVICE_INFORMATION_CLASS_NAME,
};
use mpf_windows_devices_enumeration::vector::{Vector, VectorIids};
use mpf_windows_devices_enumeration::watcher::{
    DeviceInformationKind, DeviceObjectType, WatcherInterface,
};
use mpf_windows_devices_enumeration::{
    InterfaceId, E_BOUNDS, E_ILLEGAL_DELEGATE_ASSIGNMENT, E_ILLEGAL_METHOD_CALL, E_NOINTERFACE,
    E_NOTIMPL, S_OK, TYPE_E_ELEMENTNOTFOUND,
};

fn iids() -> VectorIids {
    VectorIids {
        vector: InterfaceId::VectorInspectable,
        view: InterfaceId::VectorViewDeviceInformation,
        iterable: InterfaceId::IterableDeviceInformation,
        iterator: InterfaceId::IteratorDeviceInformation,
    }
}

#[test]
fn access_objects_and_factories_expose_expected_public_contracts() {
    let statics = DeviceAccessInformationStatics;
    assert_eq!(
        statics.create_from_device_class_id(7).current_status(),
        DeviceAccessStatus::Allowed
    );
    assert_eq!(
        statics.create_from_device_class(3).current_status(),
        DeviceAccessStatus::Allowed
    );
    assert_eq!(statics.activate_instance(), E_NOTIMPL);
    assert_eq!(statics.get_iids(), E_NOTIMPL);
    assert_eq!(statics.get_trust_level(), E_NOTIMPL);
    assert_eq!(statics.get_runtime_class_name(), E_NOTIMPL);

    let object = statics.create_from_id("device");
    assert_eq!(
        object.query_interface(InterfaceId::IUnknown),
        Ok(AccessInterface::DeviceAccessInformation)
    );
    assert_eq!(
        object.query_interface(InterfaceId::ActivationFactory),
        Err(E_NOINTERFACE)
    );
    assert_eq!(object.get_trust_level(), E_NOTIMPL);
    assert_eq!(
        String::from_utf16_lossy(&object.get_runtime_class_name()),
        format!("{DEVICE_ACCESS_INFORMATION_CLASS_NAME}\0")
    );

    let factory = mpf_windows_devices_enumeration::factory::get_activation_factory(
        DEVICE_INFORMATION_CLASS_NAME,
    )
    .expect("device factory should be available");
    assert_eq!(
        factory.query_interface(InterfaceId::DeviceAccessInformationStatics),
        Err(E_NOINTERFACE)
    );
    let access_factory = mpf_windows_devices_enumeration::factory::get_activation_factory(
        DEVICE_ACCESS_INFORMATION_CLASS_NAME,
    )
    .expect("access factory should be available");
    assert_eq!(access_factory.query_interface(InterfaceId::DeviceAccessInformationStatics), Ok(mpf_windows_devices_enumeration::factory::StaticsInterface::DeviceAccessInformationStatics));
    assert_eq!(activation_factory_get_iids(), E_NOTIMPL);
    assert_eq!(
        DeviceInformationStatics.create_from_id_async_with_properties("id", &[]),
        E_NOTIMPL
    );
    assert_eq!(property_description("missing"), Err(TYPE_E_ELEMENTNOTFOUND));
}

#[test]
fn vector_public_methods_cover_mutation_search_and_snapshot_bounds() {
    let mut vector = Vector::new(iids());
    assert_eq!(vector.iids(), iids());
    assert_eq!(vector.get_iids(), E_NOTIMPL);
    assert_eq!(vector.get_runtime_class_name(), E_NOTIMPL);
    assert_eq!(vector.get_trust_level(), E_NOTIMPL);
    assert_eq!(
        vector.query_interface(InterfaceId::DeviceWatcher),
        Err(E_NOINTERFACE)
    );
    assert_eq!(vector.get_many(0, 1), Err(E_BOUNDS));
    assert_eq!(vector.set_at(0, "bad"), E_BOUNDS);
    assert_eq!(vector.append("one"), S_OK);
    assert_eq!(vector.append("two"), S_OK);
    assert_eq!(vector.index_of(&"two"), (true, 1));
    assert_eq!(vector.index_of(&"missing"), (false, 0));
    assert_eq!(vector.get_many(0, 1), Ok(vec!["one"]));
    assert_eq!(vector.remove_at(2), E_BOUNDS);
    assert_eq!(vector.remove_at(0), S_OK);
    assert_eq!(vector.get_at(0), Ok("two"));
    assert_eq!(vector.replace_all(&["x", "y"]), S_OK);
    let view = vector.get_view();
    assert_eq!(view.iids(), iids());
    assert_eq!(view.index_of(&"y"), (true, 1));
    assert_eq!(view.get_many(0, 2), Ok(vec!["x", "y"]));
    assert_eq!(view.get_many(2, 1), Err(E_BOUNDS));
    assert_eq!(
        view.query_interface(InterfaceId::DeviceWatcher),
        Err(E_NOINTERFACE)
    );
    assert_eq!(view.get_iids(), E_NOTIMPL);
    assert_eq!(view.get_runtime_class_name(), E_NOTIMPL);
    assert_eq!(view.get_trust_level(), E_NOTIMPL);
    assert_eq!(vector.clear(), S_OK);
    assert_eq!(vector.capacity(), 0);
}

fn pending(_called_async: bool) -> CallbackResult<()> {
    CallbackResult {
        hr: STATUS_PENDING,
        value: None,
    }
}

#[test]
fn async_action_handler_state_and_runtime_contract_are_observable() {
    let (mut action, completion): (AsyncAction<u8>, Completion<u8>) = AsyncAction::create(pending);
    assert_eq!(completion, Completion::Pending);
    assert_eq!(
        action.query_interface(InterfaceId::AsyncAction),
        Ok(AsyncInterface::Operation)
    );
    assert_eq!(
        action.query_interface(InterfaceId::AsyncInfo),
        Ok(AsyncInterface::AsyncInfo)
    );
    assert_eq!(
        action.query_interface(InterfaceId::DeviceWatcher),
        Err(E_NOINTERFACE)
    );
    assert_eq!(action.put_completed(Some(9)), Ok(None));
    assert_eq!(action.get_completed(), (S_OK, Some(9)));
    assert_eq!(action.async_info().status(), AsyncStatus::Started);
    assert_eq!(
        action.put_completed(Some(10)),
        Err(E_ILLEGAL_DELEGATE_ASSIGNMENT)
    );
    assert_eq!(
        action.async_info_mut().complete(true),
        Completion::Done(Some(Invoke {
            handler: 9,
            status: AsyncStatus::Completed
        }))
    );
    assert_eq!(action.get_results(), STATUS_PENDING);
    assert_eq!(action.async_info_mut().close(), S_OK);
    assert_eq!(action.put_completed(None), Err(E_ILLEGAL_METHOD_CALL));
    assert_eq!(action.get_iids(), E_NOTIMPL);
    assert_eq!(action.get_trust_level(), E_NOTIMPL);
    assert_eq!(
        String::from_utf16_lossy(&action.get_runtime_class_name()),
        "Windows.Foundation.IAsyncOperation`1<Boolean>\0"
    );
}

#[test]
fn watcher_public_api_maps_kinds_and_returns_stub_results() {
    assert_eq!(
        DeviceInformationKind::from_raw(0),
        DeviceInformationKind::Unknown
    );
    assert_eq!(
        DeviceInformationKind::from_raw(1),
        DeviceInformationKind::DeviceInterface
    );
    assert_eq!(
        DeviceInformationKind::from_raw(99),
        DeviceInformationKind::Unknown
    );
    let watcher = DeviceInformationStatics
        .create_watcher()
        .expect("empty query should create watcher");
    assert_eq!(
        watcher.query_interface(InterfaceId::DeviceWatcher),
        Ok(WatcherInterface::DeviceWatcher)
    );
    assert_eq!(
        watcher.query_interface(InterfaceId::ActivationFactory),
        Err(E_NOINTERFACE)
    );
    assert_eq!(watcher.get_iids(), E_NOTIMPL);
    assert_eq!(watcher.get_runtime_class_name(), E_NOTIMPL);
    assert_eq!(watcher.get_trust_level(), E_NOTIMPL);
    assert_eq!(watcher.add_updated_stub(), S_OK);
    assert_eq!(watcher.remove_updated_stub(), E_NOTIMPL);
    assert_eq!(watcher.add_removed_stub(), E_NOTIMPL);
    assert_eq!(watcher.remove_removed_stub(), E_NOTIMPL);
    assert_eq!(
        DeviceObjectType::from(DeviceInformationKind::DevicePanel),
        DeviceObjectType::DevicePanel
    );
}
