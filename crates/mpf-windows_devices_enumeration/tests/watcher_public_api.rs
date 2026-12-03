use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use mpf_windows_devices_enumeration::aqs::Filter;
use mpf_windows_devices_enumeration::watcher::{
    DeviceInformationKind, DeviceObjectType, DeviceQuery, DeviceWatcher, QueryState,
    WatcherEventKind, WatcherStatus,
};
use mpf_windows_devices_enumeration::{
    InterfaceId, E_ILLEGAL_METHOD_CALL, E_INVALIDARG, E_NOINTERFACE, E_NOTIMPL, S_OK,
};

fn watcher(all_whitespace: bool) -> DeviceWatcher {
    DeviceWatcher::new(DeviceQuery {
        kind: DeviceInformationKind::DeviceInterface,
        object_type: DeviceObjectType::DeviceInterfaceDisplay,
        filter: if all_whitespace { " \t" } else { "query" }.to_owned(),
        filters: Vec::<Filter>::new(),
        property_keys: Vec::new(),
        all_whitespace,
    })
}

#[test]
fn public_kind_mapping_covers_every_defined_value_and_unknown_fallback() {
    let kinds = [
        DeviceInformationKind::Unknown,
        DeviceInformationKind::DeviceInterface,
        DeviceInformationKind::DeviceContainer,
        DeviceInformationKind::Device,
        DeviceInformationKind::DeviceInterfaceClass,
        DeviceInformationKind::AssociationEndpoint,
        DeviceInformationKind::AssociationEndpointContainer,
        DeviceInformationKind::AssociationEndpointService,
        DeviceInformationKind::DevicePanel,
    ];
    let object_types = [
        DeviceObjectType::Unknown,
        DeviceObjectType::DeviceInterfaceDisplay,
        DeviceObjectType::DeviceContainerDisplay,
        DeviceObjectType::Device,
        DeviceObjectType::DeviceInterfaceClass,
        DeviceObjectType::AssociationEndpoint,
        DeviceObjectType::AssociationEndpointContainer,
        DeviceObjectType::AssociationEndpointService,
        DeviceObjectType::DevicePanel,
    ];
    for (raw, (kind, object_type)) in kinds.into_iter().zip(object_types).enumerate() {
        let raw = raw as u32;
        assert_eq!(DeviceInformationKind::from_raw(raw), kind);
        assert_eq!(DeviceObjectType::from(kind), object_type);
    }
    assert_eq!(
        DeviceInformationKind::from_raw(9),
        DeviceInformationKind::Unknown
    );
    assert_eq!(
        DeviceInformationKind::from_raw(u32::MAX),
        DeviceInformationKind::Unknown
    );
}

#[test]
fn public_watcher_status_transitions_reject_repeated_and_stopping_operations() {
    let mut watcher = watcher(false);
    assert_eq!(watcher.status(), WatcherStatus::Created);
    assert_eq!(watcher.stop(), E_ILLEGAL_METHOD_CALL);
    for iid in [
        InterfaceId::IUnknown,
        InterfaceId::IInspectable,
        InterfaceId::DeviceWatcher,
    ] {
        assert!(watcher.query_interface(iid).is_ok());
    }
    assert_eq!(
        watcher.query_interface(InterfaceId::AsyncInfo),
        Err(E_NOINTERFACE)
    );

    assert_eq!(watcher.start(), S_OK);
    assert_eq!(watcher.start(), E_ILLEGAL_METHOD_CALL);
    assert_eq!(watcher.stop(), S_OK);
    assert_eq!(watcher.status(), WatcherStatus::Stopping);
    assert_eq!(watcher.start(), E_ILLEGAL_METHOD_CALL);
    assert_eq!(watcher.stop(), E_ILLEGAL_METHOD_CALL);

    watcher.query_state_changed(QueryState::Aborted);
    assert_eq!(watcher.status(), WatcherStatus::Aborted);
    assert_eq!(watcher.stop(), S_OK);
    assert_eq!(watcher.start(), S_OK);
    watcher.query_state_changed(QueryState::EnumerationCompleted);
    assert_eq!(watcher.start(), E_ILLEGAL_METHOD_CALL);
    assert_eq!(watcher.stop(), S_OK);
    watcher.query_state_changed(QueryState::Closed);
    assert_eq!(watcher.status(), WatcherStatus::Stopped);
    assert_eq!(watcher.start(), S_OK);
}

#[test]
fn public_watcher_rejects_whitespace_and_exposes_added_and_stub_contracts() {
    let mut blank = watcher(true);
    assert_eq!(blank.start(), E_INVALIDARG);
    assert_eq!(blank.status(), WatcherStatus::Created);

    let mut watcher = watcher(false);
    assert_eq!(watcher.get_iids(), E_NOTIMPL);
    assert_eq!(watcher.get_runtime_class_name(), E_NOTIMPL);
    assert_eq!(watcher.get_trust_level(), E_NOTIMPL);
    assert_eq!(watcher.add_updated_stub(), S_OK);
    assert_eq!(watcher.remove_updated_stub(), E_NOTIMPL);
    assert_eq!(watcher.add_removed_stub(), E_NOTIMPL);
    assert_eq!(watcher.remove_removed_stub(), E_NOTIMPL);

    let calls = Arc::new(AtomicUsize::new(0));
    let calls_in_handler = Arc::clone(&calls);
    let token = watcher.add_added(move |_, args| {
        assert_eq!(args.kind, WatcherEventKind::Added);
        assert_eq!(args.device_id.as_deref(), Some("device-42"));
        calls_in_handler.fetch_add(1, Ordering::SeqCst);
    });
    watcher.device_added("device-42");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(watcher.added_handler_count(), 1);
    assert_eq!(watcher.remove_added(token), S_OK);
    assert_eq!(watcher.remove_added(token), S_OK);
    assert_eq!(watcher.added_handler_count(), 0);
}
