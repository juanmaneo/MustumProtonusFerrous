use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use super::access::{
    DeviceAccessInformationStatics, DeviceAccessStatus, DEVICE_ACCESS_INFORMATION_CLASS_NAME,
};
use super::aqs::{parse_query, property_description, Value};
use super::async_info::{AsyncStatus, Completion};
use super::events::{EventRegistrationToken, EventSource};
use super::factory::{
    get_activation_factory, ActivationFactory, DeviceInformationStatics, StaticsInterface,
    DEVICE_INFORMATION_CLASS_NAME,
};
use super::vector::{CollectionInterface, Vector, VectorIids};
use super::watcher::{DeviceInformationKind, QueryState, WatcherEventKind, WatcherStatus};
use super::{
    InterfaceId, CLASS_E_CLASSNOTAVAILABLE, E_BOUNDS, E_ILLEGAL_METHOD_CALL,
    E_ILLEGAL_STATE_CHANGE, E_INVALIDARG, E_NOTIMPL, S_OK, TYPE_E_ELEMENTNOTFOUND,
};

#[test]
fn activation_factories_dispatch_and_access_defaults_match_wine() {
    let device = get_activation_factory(DEVICE_INFORMATION_CLASS_NAME).unwrap();
    assert_eq!(
        device.query_interface(InterfaceId::IUnknown),
        Ok(StaticsInterface::ActivationFactory)
    );
    assert_eq!(
        device.query_interface(InterfaceId::DeviceInformationStatics2),
        Ok(StaticsInterface::DeviceInformationStatics2)
    );
    assert_eq!(
        get_activation_factory(DEVICE_ACCESS_INFORMATION_CLASS_NAME).unwrap(),
        ActivationFactory::DeviceAccessInformation(DeviceAccessInformationStatics)
    );
    let ActivationFactory::DeviceAccessInformation(statics) =
        get_activation_factory(DEVICE_ACCESS_INFORMATION_CLASS_NAME).unwrap()
    else {
        unreachable!()
    };
    let access = statics.create_from_id("any device id");
    assert_eq!(access.current_status(), DeviceAccessStatus::Allowed);
    assert_eq!(access.add_access_changed(), 0xdead_beef);
    assert_eq!(access.remove_access_changed(17), S_OK);
    assert_eq!(access.get_iids(), E_NOTIMPL);
    assert_eq!(
        get_activation_factory("Windows.Devices.Enumeration.Missing"),
        Err(CLASS_E_CLASSNOTAVAILABLE)
    );
}

#[test]
fn watcher_query_properties_events_and_state_transitions_are_portable() {
    let statics = DeviceInformationStatics;
    assert!(matches!(
        statics.create_watcher_with_kind_and_properties(
            "",
            &[],
            DeviceInformationKind::AssociationEndpoint,
        ),
        Err(E_NOTIMPL)
    ));
    let extras = vec![
        "System.Devices.InterfaceEnabled".to_owned(),
        "System.Devices.ModelName".to_owned(),
        "System.Devices.ModelName".to_owned(),
    ];
    let mut watcher = statics
        .create_watcher_with_filter_and_properties(
            "SYSTEM.DEVICES.INTERFACEENABLED := System.StructuredQueryType.Boolean#True",
            &extras,
        )
        .unwrap();
    let query = watcher.query();
    assert_eq!(query.filters.len(), 1);
    assert_eq!(query.property_keys.len(), 3); // two defaults plus one distinct extra
    assert_eq!(query.kind, DeviceInformationKind::DeviceInterface);
    assert_eq!(
        query.object_type,
        super::watcher::DeviceObjectType::DeviceInterfaceDisplay
    );
    assert_eq!(watcher.status(), WatcherStatus::Created);

    let added = Arc::new(AtomicUsize::new(0));
    let added_count = Arc::clone(&added);
    watcher.add_added(move |_, args| {
        assert_eq!(args.kind, WatcherEventKind::Added);
        assert_eq!(args.device_id.as_deref(), Some("portable-device"));
        added_count.fetch_add(1, Ordering::SeqCst);
    });
    let enumerated = Arc::new(AtomicUsize::new(0));
    let enumerated_count = Arc::clone(&enumerated);
    watcher.add_enumeration_completed(move |_, args| {
        assert_eq!(args.kind, WatcherEventKind::EnumerationCompleted);
        enumerated_count.fetch_add(1, Ordering::SeqCst);
    });
    let stopped = Arc::new(AtomicUsize::new(0));
    let stopped_count = Arc::clone(&stopped);
    watcher.add_stopped(move |_, args| {
        assert_eq!(args.kind, WatcherEventKind::Stopped);
        stopped_count.fetch_add(1, Ordering::SeqCst);
    });

    watcher.device_added("portable-device");
    assert_eq!(added.load(Ordering::SeqCst), 1);
    assert_eq!(watcher.start(), S_OK);
    assert_eq!(watcher.start(), E_ILLEGAL_METHOD_CALL);
    watcher.query_state_changed(QueryState::EnumerationCompleted);
    assert_eq!(enumerated.load(Ordering::SeqCst), 1);
    assert_eq!(watcher.status(), WatcherStatus::EnumerationCompleted);
    assert_eq!(watcher.stop(), S_OK);
    watcher.query_state_changed(QueryState::Closed);
    assert_eq!(stopped.load(Ordering::SeqCst), 1);
    assert_eq!(watcher.status(), WatcherStatus::Stopped);
    assert_eq!(watcher.start(), S_OK);
}

#[test]
fn whitespace_watchers_and_aqs_errors_follow_wine_entry_point_behavior() {
    let statics = DeviceInformationStatics;
    let mut watcher = statics.create_watcher_with_filter(" \t\n").unwrap();
    assert!(watcher.query().all_whitespace);
    assert_eq!(watcher.start(), E_INVALIDARG);
    assert_eq!(
        statics.find_all_async(" \t", &[]).unwrap_err(),
        E_INVALIDARG
    );

    let parsed =
        parse_query("SYSTEM.DEVICES.INTERFACEENABLED := System.StructuredQueryType.Boolean#True")
            .unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].value, Value::Boolean(true));
    assert_eq!(
        parse_query("System.Devices.InterfaceEnabled :not true"),
        Err(E_INVALIDARG)
    );
    assert_eq!(
        property_description("system.devices.interfaceenabled"),
        Err(TYPE_E_ELEMENTNOTFOUND)
    );
}

#[test]
fn find_all_validates_query_and_completes_with_an_empty_snapshot() {
    let (mut request, initial) = DeviceInformationStatics.find_all_async("", &[]).unwrap();
    assert_eq!(initial, Completion::Pending);
    assert_eq!(request.filters, Vec::new());
    assert_eq!(request.property_keys.len(), 2);
    assert_eq!(
        request.operation.async_info().status(),
        AsyncStatus::Started
    );
    assert_eq!(
        request.operation.async_info_mut().complete(true),
        Completion::Done(None)
    );
    let (hr, result) = request.operation.get_results();
    assert_eq!(hr, S_OK);
    let result = result.unwrap();
    assert_eq!(result.size(), 0);
    assert_eq!(result.get_at(0), Err(E_BOUNDS));
    assert_eq!(request.operation.async_info_mut().close(), S_OK);
    assert_eq!(
        request.operation.async_info().get_id().0,
        E_ILLEGAL_METHOD_CALL
    );
    assert_eq!(
        DeviceInformationStatics.create_from_id_async("id"),
        E_NOTIMPL
    );
}

#[test]
fn vector_views_iterators_and_event_tokens_preserve_wine_semantics() {
    let iids = VectorIids {
        vector: InterfaceId::VectorInspectable,
        view: InterfaceId::VectorViewDeviceInformation,
        iterable: InterfaceId::IterableDeviceInformation,
        iterator: InterfaceId::IteratorDeviceInformation,
    };
    let mut vector = Vector::new(iids);
    assert_eq!(vector.remove_at_end(), S_OK);
    assert_eq!(vector.append(String::from("first")), S_OK);
    assert_eq!(vector.append(String::from("second")), S_OK);
    assert_eq!(vector.capacity(), 32);
    assert_eq!(vector.get_at(2), Err(E_BOUNDS));
    assert_eq!(vector.insert_at(3, String::from("bad")), E_BOUNDS);
    let view = vector.get_view();
    vector.set_at(0, String::from("changed"));
    assert_eq!(view.get_at(0).unwrap(), "first");
    assert_eq!(
        vector.query_interface(InterfaceId::IterableDeviceInformation),
        Ok(CollectionInterface::Iterable)
    );
    let mut iterator = view.first();
    assert_eq!(iterator.current().unwrap(), "first");
    assert!(iterator.move_next());
    assert_eq!(iterator.current().unwrap(), "second");
    assert!(!iterator.move_next());
    assert_eq!(iterator.current(), Err(E_BOUNDS));

    let mut source = EventSource::<(), ()>::default();
    let count = Arc::new(AtomicUsize::new(0));
    let count_in_handler = Arc::clone(&count);
    let token: EventRegistrationToken = source.add(move |_, _| {
        count_in_handler.fetch_add(1, Ordering::SeqCst);
    });
    source.notify(&(), &());
    assert_eq!(count.load(Ordering::SeqCst), 1);
    assert_eq!(source.remove(token), S_OK);
    source.notify(&(), &());
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[test]
fn async_and_watcher_illegal_state_calls_return_the_wine_hresult() {
    let mut watcher = DeviceInformationStatics.create_watcher().unwrap();
    assert_eq!(watcher.stop(), E_ILLEGAL_METHOD_CALL);
    watcher.query_state_changed(QueryState::Aborted);
    assert_eq!(watcher.status(), WatcherStatus::Aborted);
    assert_eq!(watcher.stop(), S_OK);
    assert_eq!(watcher.start(), S_OK);

    fn pending(_called_async: bool) -> super::async_info::CallbackResult<()> {
        super::async_info::CallbackResult {
            hr: super::async_info::STATUS_PENDING,
            value: None,
        }
    }
    let mut info = super::async_info::AsyncInfo::<(), ()>::new(pending);
    assert_eq!(info.close(), E_ILLEGAL_STATE_CHANGE);
    assert_eq!(info.cancel(), S_OK);
    assert_eq!(info.status(), AsyncStatus::Canceled);
    assert_eq!(info.close(), S_OK);
}
